//! IIIF Image API 3.0 tile serving.
//!
//! Generates tile pyramids from local images and rasterized PDF pages,
//! serves them through IIIF-compliant endpoints, and caches tiles to disk.
//! OpenSeadragon loads tiles via `info.json` URLs pointing at this module's
//! endpoints.
//!
//! See `ARCHITECTURE.md` ADR-005 (lazy tile generation with hash-based cache)
//! and `SPEC.md` §Local IIIF Image Server.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use image::DynamicImage;
use sha2::{Digest, Sha256};

use crate::ServerError;

/// Tile size in pixels. Matches OpenSeadragon's default and IIIF convention.
const TILE_SIZE: u32 = 256;

/// JPEG encoding quality for tiles (0-100).
const JPEG_QUALITY: u8 = 85;

/// Maximum number of decoded source images held in memory.
const SOURCE_CACHE_CAPACITY: usize = 5;

/// How a tile source was registered — either a local image file or a
/// rasterized PDF page.
#[derive(Debug, Clone)]
pub(crate) enum TileSource {
    /// A local image file (JPEG, PNG, TIFF, etc.).
    Image {
        /// Absolute path to the image file.
        path: PathBuf,
    },
    /// A rasterized PDF page.
    PdfPage {
        /// Absolute path to the PDF file.
        path: PathBuf,
        /// 0-indexed page number.
        page: u32,
        /// Rasterization DPI.
        dpi: u32,
    },
}

/// Thread-safe registry mapping IIIF identifiers to their tile sources.
///
/// Shared across all axum handlers via `Arc`. Holds the source registry,
/// cache directory path, decoded source image cache, and the server port
/// needed for constructing `info.json` `id` fields.
pub(crate) struct TileRegistry {
    /// Map from identifier (16-char hex hash) to tile source.
    sources: Mutex<HashMap<String, TileSource>>,
    /// Directory where tile cache files are stored.
    cache_dir: PathBuf,
    /// In-memory cache of decoded source images, keyed by identifier.
    /// Prevents re-decoding the same large image for concurrent tile requests.
    decoded_sources: Mutex<HashMap<String, Arc<DynamicImage>>>,
    /// Insertion order for LRU eviction of decoded sources.
    decoded_order: Mutex<Vec<String>>,
    /// The port the server is listening on (for info.json `id` field).
    port: u16,
}

impl TileRegistry {
    /// Create a new empty registry.
    pub(crate) fn new(cache_dir: PathBuf, port: u16) -> Self {
        Self {
            sources: Mutex::new(HashMap::new()),
            cache_dir,
            decoded_sources: Mutex::new(HashMap::new()),
            decoded_order: Mutex::new(Vec::new()),
            port,
        }
    }

    /// Register a local image file and return its IIIF identifier.
    ///
    /// The identifier is the first 16 hex characters of the SHA-256 hash
    /// of the canonical file path.
    pub(crate) fn register_image(&self, path: &Path) -> String {
        let canonical = path.to_string_lossy();
        let identifier = compute_identifier(&canonical);
        let mut sources = self.sources.lock().expect("sources lock poisoned"); // SAFETY: lock poisoning indicates a panic in another thread — unrecoverable
        sources.insert(
            identifier.clone(),
            TileSource::Image {
                path: path.to_path_buf(),
            },
        );
        identifier
    }

    /// Register a rasterized PDF page and return its IIIF identifier.
    ///
    /// The identifier is the first 16 hex characters of the SHA-256 hash
    /// of `"{path}:{page}:{dpi}"`.
    pub(crate) fn register_pdf_page(&self, path: &Path, page: u32, dpi: u32) -> String {
        let input = format!("{}:{}:{}", path.to_string_lossy(), page, dpi);
        let identifier = compute_identifier(&input);
        let mut sources = self.sources.lock().expect("sources lock poisoned"); // SAFETY: lock poisoning indicates a panic in another thread — unrecoverable
        sources.insert(
            identifier.clone(),
            TileSource::PdfPage {
                path: path.to_path_buf(),
                page,
                dpi,
            },
        );
        identifier
    }

    /// Look up the tile source for an identifier.
    pub(crate) fn get_source(&self, identifier: &str) -> Option<TileSource> {
        let sources = self.sources.lock().expect("sources lock poisoned"); // SAFETY: lock poisoning indicates a panic in another thread — unrecoverable
        sources.get(identifier).cloned()
    }

    /// Get or decode the source image for an identifier.
    ///
    /// On cache hit, returns the existing `Arc<DynamicImage>`. On miss,
    /// decodes the source (image file or rasterized PDF page), inserts
    /// into the cache, and evicts the oldest entry if capacity is exceeded.
    pub(crate) fn get_or_decode_source(
        &self,
        identifier: &str,
    ) -> Result<Arc<DynamicImage>, ServerError> {
        // Check cache first.
        {
            let cache = self
                .decoded_sources
                .lock()
                .expect("decoded_sources lock poisoned"); // SAFETY: unrecoverable
            if let Some(img) = cache.get(identifier) {
                return Ok(Arc::clone(img));
            }
        }

        let source =
            self.get_source(identifier)
                .ok_or_else(|| ServerError::IiifIdentifierNotFound {
                    identifier: identifier.to_string(),
                })?;

        let img = decode_source(&source)?;
        let arc_img = Arc::new(img);

        // Insert into cache with LRU eviction.
        {
            let mut cache = self
                .decoded_sources
                .lock()
                .expect("decoded_sources lock poisoned"); // SAFETY: unrecoverable
            let mut order = self
                .decoded_order
                .lock()
                .expect("decoded_order lock poisoned"); // SAFETY: unrecoverable

            // Evict oldest if at capacity.
            while order.len() >= SOURCE_CACHE_CAPACITY {
                if let Some(oldest) = order.first().cloned() {
                    cache.remove(&oldest);
                    order.remove(0);
                }
            }

            cache.insert(identifier.to_string(), Arc::clone(&arc_img));
            order.push(identifier.to_string());
        }

        Ok(arc_img)
    }

    /// The cache directory for this registry.
    pub(crate) fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    /// The server port (for info.json `id` field).
    pub(crate) fn port(&self) -> u16 {
        self.port
    }
}

/// Compute a 16-character hex identifier from an input string.
///
/// Uses the first 8 bytes of the SHA-256 hash, encoded as lowercase hex.
/// Used by both the tile registry and the file registry.
pub(crate) fn compute_identifier(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    let hash = hasher.finalize();
    hex_encode(&hash[..8])
}

/// Encode bytes as lowercase hex string.
fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Compute the scale factors for a tile pyramid.
///
/// Given image dimensions and tile size, returns the list of scale factors
/// (powers of 2) needed for the zoom levels. The lowest scale factor is 1
/// (full resolution). Each subsequent level halves the resolution until
/// the entire image fits within a single tile.
pub(crate) fn compute_scale_factors(width: u32, height: u32) -> Vec<u32> {
    let mut factors = vec![1];
    let mut level = 1u32;
    loop {
        let scale = 2u32.pow(level);
        let scaled_w = width / scale;
        let scaled_h = height / scale;
        if scaled_w <= TILE_SIZE && scaled_h <= TILE_SIZE {
            break;
        }
        factors.push(scale);
        level += 1;
    }
    factors
}

/// Generate the IIIF Image API 3.0 info.json content for a source.
pub(crate) fn generate_info_json(
    identifier: &str,
    width: u32,
    height: u32,
    port: u16,
) -> serde_json::Value {
    let scale_factors = compute_scale_factors(width, height);
    serde_json::json!({
        "@context": "http://iiif.io/api/image/3/context.json",
        "id": format!("http://127.0.0.1:{port}/iiif/{identifier}"),
        "type": "ImageService3",
        "protocol": "http://iiif.io/api/image",
        "width": width,
        "height": height,
        "tiles": [{
            "width": TILE_SIZE,
            "height": TILE_SIZE,
            "scaleFactors": scale_factors
        }],
        "profile": "level1"
    })
}

/// Read the dimensions of an image file without fully decoding it.
pub(crate) fn read_image_dimensions(path: &Path) -> Result<(u32, u32), ServerError> {
    let reader = image::ImageReader::open(path).map_err(|e| ServerError::ImageDecode {
        path: path.to_path_buf(),
        message: format!("failed to open image: {e}"),
    })?;
    let (w, h) = reader
        .into_dimensions()
        .map_err(|e| ServerError::ImageDecode {
            path: path.to_path_buf(),
            message: format!("failed to read dimensions: {e}"),
        })?;
    Ok((w, h))
}

/// Decode a tile source into a `DynamicImage`.
fn decode_source(source: &TileSource) -> Result<DynamicImage, ServerError> {
    match source {
        TileSource::Image { path } => image::open(path).map_err(|e| ServerError::ImageDecode {
            path: path.clone(),
            message: format!("failed to decode image: {e}"),
        }),
        TileSource::PdfPage { path, page, dpi } => {
            let rasterized = crate::pdf::rasterize_page(path, *page, *dpi)?;
            image::load_from_memory(&rasterized.png_data).map_err(|e| ServerError::ImageDecode {
                path: path.clone(),
                message: format!("failed to decode rasterized PDF page: {e}"),
            })
        }
    }
}

/// Parsed IIIF region parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum IiifRegion {
    /// The full image.
    Full,
    /// A pixel-coordinate rectangle: x, y, width, height.
    Pixels { x: u32, y: u32, w: u32, h: u32 },
}

/// Parsed IIIF size parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum IiifSize {
    /// Maximum available size (same as the region).
    Max,
    /// Scale to a specific width, height auto-calculated.
    Width(u32),
}

/// Parse a IIIF region string.
///
/// Supports `full` and `x,y,w,h` (pixel coordinates).
pub(crate) fn parse_region(s: &str) -> Result<IiifRegion, ServerError> {
    if s == "full" {
        return Ok(IiifRegion::Full);
    }
    let parts: Vec<&str> = s.split(',').collect();
    if parts.len() != 4 {
        return Err(ServerError::IiifBadRequest {
            message: format!("invalid region: expected 'full' or 'x,y,w,h', got '{s}'"),
        });
    }
    let nums: Result<Vec<u32>, _> = parts.iter().map(|p| p.parse::<u32>()).collect();
    let nums = nums.map_err(|e| ServerError::IiifBadRequest {
        message: format!("invalid region coordinates: {e}"),
    })?;
    Ok(IiifRegion::Pixels {
        x: nums[0],
        y: nums[1],
        w: nums[2],
        h: nums[3],
    })
}

/// Parse a IIIF size string.
///
/// Supports `max` and `{w},` (width with auto height).
pub(crate) fn parse_size(s: &str) -> Result<IiifSize, ServerError> {
    if s == "max" {
        return Ok(IiifSize::Max);
    }
    if let Some(width_str) = s.strip_suffix(',') {
        let w = width_str
            .parse::<u32>()
            .map_err(|e| ServerError::IiifBadRequest {
                message: format!("invalid size width: {e}"),
            })?;
        return Ok(IiifSize::Width(w));
    }
    Err(ServerError::IiifBadRequest {
        message: format!("unsupported size format: '{s}' (supported: 'max' or '{{w}},' )"),
    })
}

/// Generate a tile: crop the source image to the given region, resize to
/// the requested size, and encode as JPEG.
///
/// Returns the JPEG bytes.
pub(crate) fn generate_tile(
    source: &DynamicImage,
    region: &IiifRegion,
    size: &IiifSize,
) -> Result<Vec<u8>, ServerError> {
    let (img_w, img_h) = (source.width(), source.height());

    // Crop to region.
    let cropped = match region {
        IiifRegion::Full => source.clone(),
        IiifRegion::Pixels { x, y, w, h } => {
            // Clamp to image bounds.
            let cx = (*x).min(img_w);
            let cy = (*y).min(img_h);
            let cw = (*w).min(img_w.saturating_sub(cx));
            let ch = (*h).min(img_h.saturating_sub(cy));
            if cw == 0 || ch == 0 {
                return Err(ServerError::IiifBadRequest {
                    message: "region has zero area after clamping to image bounds".to_string(),
                });
            }
            source.crop_imm(cx, cy, cw, ch)
        }
    };

    // Resize.
    let resized = match size {
        IiifSize::Max => cropped,
        IiifSize::Width(w) => {
            let aspect = cropped.height() as f64 / cropped.width() as f64;
            let new_h = ((*w as f64) * aspect).round() as u32;
            let new_h = new_h.max(1);
            cropped.resize_exact(*w, new_h, image::imageops::FilterType::Lanczos3)
        }
    };

    // Encode as JPEG with configured quality.
    let mut buf = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, JPEG_QUALITY);
    resized
        .write_with_encoder(encoder)
        .map_err(|e| ServerError::IiifBadRequest {
            message: format!("failed to encode tile as JPEG: {e}"),
        })?;

    Ok(buf)
}

/// Build the disk cache path for a tile.
///
/// Layout: `{cache_dir}/{identifier}/tiles/{region}_{size}.jpg`
pub(crate) fn tile_cache_path(
    cache_dir: &Path,
    identifier: &str,
    region: &str,
    size: &str,
) -> PathBuf {
    cache_dir
        .join(identifier)
        .join("tiles")
        .join(format!("{region}_{size}.jpg"))
}

/// Build the disk cache path for info.json.
///
/// Layout: `{cache_dir}/{identifier}/info.json`
pub(crate) fn info_cache_path(cache_dir: &Path, identifier: &str) -> PathBuf {
    cache_dir.join(identifier).join("info.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_from_image_path_is_16_hex_chars() {
        let id = compute_identifier("/home/user/photos/test.jpg");
        assert_eq!(id.len(), 16, "identifier should be 16 characters");
        assert!(
            id.chars().all(|c| c.is_ascii_hexdigit()),
            "identifier should contain only hex digits, got: {id}"
        );
    }

    #[test]
    fn identifier_is_deterministic() {
        let id1 = compute_identifier("/path/to/image.tiff");
        let id2 = compute_identifier("/path/to/image.tiff");
        assert_eq!(id1, id2, "same input should produce same identifier");
    }

    #[test]
    fn identifier_differs_for_different_paths() {
        let id1 = compute_identifier("/path/to/image1.jpg");
        let id2 = compute_identifier("/path/to/image2.jpg");
        assert_ne!(
            id1, id2,
            "different inputs should produce different identifiers"
        );
    }

    #[test]
    fn pdf_page_identifier_includes_page_and_dpi() {
        let id_p0 = compute_identifier("/doc.pdf:0:300");
        let id_p1 = compute_identifier("/doc.pdf:1:300");
        let id_dpi = compute_identifier("/doc.pdf:0:150");
        assert_ne!(
            id_p0, id_p1,
            "different pages should have different identifiers"
        );
        assert_ne!(
            id_p0, id_dpi,
            "different DPI should have different identifiers"
        );
    }

    #[test]
    fn scale_factors_for_small_image() {
        // 256x256 fits in one tile — only scale factor 1.
        let factors = compute_scale_factors(256, 256);
        assert_eq!(factors, vec![1]);
    }

    #[test]
    fn scale_factors_for_medium_image() {
        // 4000x3000: needs [1, 2, 4, 8] (at scale 8: 500x375 > 256, at 16: 250x187 <= 256)
        let factors = compute_scale_factors(4000, 3000);
        assert_eq!(factors, vec![1, 2, 4, 8]);
    }

    #[test]
    fn scale_factors_for_large_image() {
        // 15000x11000: needs [1, 2, 4, 8, 16, 32]
        let factors = compute_scale_factors(15000, 11000);
        assert_eq!(factors, vec![1, 2, 4, 8, 16, 32]);
    }

    #[test]
    fn scale_factors_for_512x512_image() {
        // 512/2 = 256 <= TILE_SIZE, so only [1]
        let factors = compute_scale_factors(512, 512);
        assert_eq!(factors, vec![1]);
    }

    #[test]
    fn scale_factors_for_513x513_image() {
        // 513/2 = 256 <= TILE_SIZE, so only [1]
        let factors = compute_scale_factors(513, 513);
        assert_eq!(factors, vec![1]);
    }

    #[test]
    fn info_json_has_required_iiif_fields() {
        let info = generate_info_json("abc123def456abcd", 4000, 3000, 8080);
        assert_eq!(info["@context"], "http://iiif.io/api/image/3/context.json");
        assert_eq!(info["type"], "ImageService3");
        assert_eq!(info["protocol"], "http://iiif.io/api/image");
        assert_eq!(info["width"], 4000);
        assert_eq!(info["height"], 3000);
        assert_eq!(info["profile"], "level1");
        assert_eq!(info["id"], "http://127.0.0.1:8080/iiif/abc123def456abcd");
    }

    #[test]
    fn info_json_tiles_field_has_correct_structure() {
        let info = generate_info_json("test", 4000, 3000, 8080);
        let tiles = &info["tiles"];
        assert!(tiles.is_array(), "tiles should be an array");
        let tile = &tiles[0];
        assert_eq!(tile["width"], 256);
        assert_eq!(tile["height"], 256);
        assert!(tile["scaleFactors"].is_array());
    }

    #[test]
    fn parse_region_full() {
        let r = parse_region("full").expect("should parse");
        assert_eq!(r, IiifRegion::Full);
    }

    #[test]
    fn parse_region_pixels() {
        let r = parse_region("0,0,256,256").expect("should parse");
        assert_eq!(
            r,
            IiifRegion::Pixels {
                x: 0,
                y: 0,
                w: 256,
                h: 256
            }
        );
    }

    #[test]
    fn parse_region_rejects_invalid() {
        let r = parse_region("invalid");
        assert!(r.is_err(), "should reject invalid region string");
    }

    #[test]
    fn parse_size_max() {
        let s = parse_size("max").expect("should parse");
        assert_eq!(s, IiifSize::Max);
    }

    #[test]
    fn parse_size_width() {
        let s = parse_size("256,").expect("should parse");
        assert_eq!(s, IiifSize::Width(256));
    }

    #[test]
    fn parse_size_rejects_invalid() {
        let s = parse_size("invalid");
        assert!(s.is_err(), "should reject invalid size string");
    }

    #[test]
    fn generate_tile_full_max_returns_jpeg() {
        // Create a small test image.
        let img = DynamicImage::new_rgb8(100, 80);
        let tile =
            generate_tile(&img, &IiifRegion::Full, &IiifSize::Max).expect("should generate tile");
        // JPEG magic bytes: FF D8
        assert_eq!(&tile[..2], &[0xFF, 0xD8], "output should be JPEG");
    }

    #[test]
    fn generate_tile_crops_and_resizes() {
        let img = DynamicImage::new_rgb8(1000, 800);
        let region = IiifRegion::Pixels {
            x: 0,
            y: 0,
            w: 500,
            h: 400,
        };
        let size = IiifSize::Width(256);
        let tile = generate_tile(&img, &region, &size).expect("should generate tile");
        assert!(!tile.is_empty(), "tile should have content");
        // Verify it's valid JPEG by checking magic bytes.
        assert_eq!(&tile[..2], &[0xFF, 0xD8]);
    }

    #[test]
    fn generate_tile_clamps_region_to_image_bounds() {
        let img = DynamicImage::new_rgb8(100, 80);
        // Region extends beyond image bounds.
        let region = IiifRegion::Pixels {
            x: 50,
            y: 50,
            w: 200,
            h: 200,
        };
        let tile =
            generate_tile(&img, &region, &IiifSize::Max).expect("should clamp and generate tile");
        assert!(!tile.is_empty());
    }

    #[test]
    fn tile_cache_path_has_expected_structure() {
        let path = tile_cache_path(Path::new("/tmp/cache"), "abc123", "0,0,256,256", "256,");
        assert_eq!(
            path,
            PathBuf::from("/tmp/cache/abc123/tiles/0,0,256,256_256,.jpg")
        );
    }

    #[test]
    fn info_cache_path_has_expected_structure() {
        let path = info_cache_path(Path::new("/tmp/cache"), "abc123");
        assert_eq!(path, PathBuf::from("/tmp/cache/abc123/info.json"));
    }

    #[test]
    fn registry_register_image_returns_consistent_id() {
        let dir = tempfile::tempdir().expect("should create temp dir");
        let registry = TileRegistry::new(dir.path().to_path_buf(), 8080);
        let id1 = registry.register_image(Path::new("/test/image.jpg"));
        let id2 = registry.register_image(Path::new("/test/image.jpg"));
        assert_eq!(id1, id2, "same path should produce same id");
        assert_eq!(id1.len(), 16);
    }

    #[test]
    fn registry_register_pdf_page_returns_consistent_id() {
        let dir = tempfile::tempdir().expect("should create temp dir");
        let registry = TileRegistry::new(dir.path().to_path_buf(), 8080);
        let id = registry.register_pdf_page(Path::new("/test/doc.pdf"), 0, 300);
        assert_eq!(id.len(), 16);
    }

    #[test]
    fn registry_get_source_returns_none_for_unknown() {
        let dir = tempfile::tempdir().expect("should create temp dir");
        let registry = TileRegistry::new(dir.path().to_path_buf(), 8080);
        assert!(registry.get_source("nonexistent").is_none());
    }

    #[test]
    fn registry_get_source_returns_registered_image() {
        let dir = tempfile::tempdir().expect("should create temp dir");
        let registry = TileRegistry::new(dir.path().to_path_buf(), 8080);
        let id = registry.register_image(Path::new("/test/image.jpg"));
        let source = registry.get_source(&id).expect("should find source");
        match source {
            TileSource::Image { path } => {
                assert_eq!(path, PathBuf::from("/test/image.jpg"));
            }
            other => panic!("expected Image, got: {other:?}"),
        }
    }

    #[test]
    fn read_image_dimensions_for_valid_png() {
        // Create a minimal valid PNG using the image crate.
        let dir = tempfile::tempdir().expect("should create temp dir");
        let path = dir.path().join("test.png");
        let img = image::RgbImage::new(640, 480);
        img.save(&path).expect("should save PNG");

        let (w, h) = read_image_dimensions(&path).expect("should read dimensions");
        assert_eq!(w, 640);
        assert_eq!(h, 480);
    }

    #[test]
    fn read_image_dimensions_returns_error_for_missing_file() {
        let result = read_image_dimensions(Path::new("/tmp/nonexistent_image.png"));
        match result {
            Err(ServerError::ImageDecode { path, .. }) => {
                assert_eq!(path, PathBuf::from("/tmp/nonexistent_image.png"));
            }
            other => panic!("expected ImageDecode error, got: {other:?}"),
        }
    }
}
