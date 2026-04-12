//! Local HTTP server for serving raw images, embedded static assets, and
//! (in future sessions) IIIF tiles and rasterized PDF pages.
//!
//! Binds exclusively to `127.0.0.1` on an OS-assigned port. All static
//! assets (HTML, JS, CSS, images) are embedded at compile time — the server
//! serves them from memory, never from the filesystem.
//!
//! See `ARCHITECTURE.md` §vitrine-server and ADR-007 for the localhost-only
//! binding rationale.

pub mod iiif;
pub mod pdf;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::extract::{Path, Query, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::IntoResponse;
use tokio::task::JoinHandle;

/// Configuration for the local HTTP server.
///
/// Controls which directory the `/raw/{filename}` endpoint serves files from
/// and where the IIIF tile cache is stored.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// Directory containing image files served by the `/raw/{filename}` endpoint.
    pub image_directory: PathBuf,
    /// Directory for the IIIF tile disk cache. Defaults to `.tile_cache`
    /// next to the image directory if `None`.
    pub cache_dir: Option<PathBuf>,
}

/// A handle to a running local HTTP server.
///
/// Returned by [`start`]. Provides access to the bound port and a method
/// to shut down the server cleanly. Dropping without calling [`ServerHandle::shutdown`]
/// will abort the server task.
pub struct ServerHandle {
    port: u16,
    shutdown_signal: tokio::sync::oneshot::Sender<()>,
    server_task: JoinHandle<()>,
}

impl ServerHandle {
    /// The port the server is listening on.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Signal the server to stop and wait for it to finish.
    pub async fn shutdown(self) {
        // Ignore send error — receiver may already be dropped if the server
        // exited on its own.
        let _ = self.shutdown_signal.send(());
        let _ = self.server_task.await;
    }
}

/// Errors produced by server operations.
#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    /// Failed to bind to a local port on 127.0.0.1.
    #[error("failed to bind to 127.0.0.1: {0}")]
    Bind(std::io::Error),

    /// A PDF page could not be rasterized.
    #[error("PDF rasterization failed for {path} page {page}: {message}")]
    PdfRasterization {
        /// Path to the PDF file.
        path: PathBuf,
        /// The page number that failed.
        page: u32,
        /// Human-readable error description.
        message: String,
    },

    /// The requested PDF file was not found in the image directory.
    #[error("PDF not found: {filename}")]
    PdfNotFound {
        /// The requested filename.
        filename: String,
    },

    /// An image file could not be read or decoded.
    #[error("image decode failed for {path}: {message}")]
    ImageDecode {
        /// Path to the image file.
        path: PathBuf,
        /// Human-readable error description.
        message: String,
    },

    /// The IIIF identifier was not found in the registry.
    #[error("IIIF identifier not found: {identifier}")]
    IiifIdentifierNotFound {
        /// The requested identifier.
        identifier: String,
    },

    /// A malformed IIIF request parameter.
    #[error("IIIF bad request: {message}")]
    IiifBadRequest {
        /// Human-readable error description.
        message: String,
    },
}

// --- Embedded assets ---
// Text assets embedded as &str, binary assets as &[u8].
// All paths are relative to the workspace `assets/` directory.

const VIEWER_HTML: &str = include_str!("../../../assets/viewer.html");
const BRIDGE_JS: &str = include_str!("../../../assets/bridge.js");
const VIEWER_CSS: &str = include_str!("../../../assets/viewer.css");
const OSD_JS: &str = include_str!("../../../assets/openseadragon/openseadragon.min.js");
const PDFJS_CORE: &str = include_str!("../../../assets/pdfjs/pdf.min.js");
const PDFJS_WORKER: &str = include_str!("../../../assets/pdfjs/pdf.worker.min.js");
const AG_GRID_JS: &str = include_str!("../../../assets/ag-grid/ag-grid-community.min.js");

/// Look up an embedded asset by its path (relative to `/assets/`).
///
/// Returns the asset bytes and MIME type, or `None` if the path does not
/// match any embedded asset.
fn lookup_embedded_asset(path: &str) -> Option<(&'static [u8], &'static str)> {
    // Text assets
    match path {
        "viewer.html" => return Some((VIEWER_HTML.as_bytes(), "text/html; charset=utf-8")),
        "bridge.js" => {
            return Some((
                BRIDGE_JS.as_bytes(),
                "application/javascript; charset=utf-8",
            ));
        }
        "viewer.css" => return Some((VIEWER_CSS.as_bytes(), "text/css; charset=utf-8")),
        "openseadragon/openseadragon.min.js" => {
            return Some((OSD_JS.as_bytes(), "application/javascript; charset=utf-8"));
        }
        "pdfjs/pdf.min.js" => {
            return Some((
                PDFJS_CORE.as_bytes(),
                "application/javascript; charset=utf-8",
            ));
        }
        "pdfjs/pdf.worker.min.js" => {
            return Some((
                PDFJS_WORKER.as_bytes(),
                "application/javascript; charset=utf-8",
            ));
        }
        "ag-grid/ag-grid-community.min.js" => {
            return Some((
                AG_GRID_JS.as_bytes(),
                "application/javascript; charset=utf-8",
            ));
        }
        _ => {}
    }

    // OSD button sprite PNGs — macro to avoid 40 lines of boilerplate
    macro_rules! osd_image {
        ($name:literal) => {
            if path == concat!("openseadragon/images/", $name) {
                return Some((
                    include_bytes!(concat!("../../../assets/openseadragon/images/", $name)),
                    "image/png",
                ));
            }
        };
    }

    osd_image!("button_grouphover.png");
    osd_image!("button_hover.png");
    osd_image!("button_pressed.png");
    osd_image!("button_rest.png");
    osd_image!("flip_grouphover.png");
    osd_image!("flip_hover.png");
    osd_image!("flip_pressed.png");
    osd_image!("flip_rest.png");
    osd_image!("fullpage_grouphover.png");
    osd_image!("fullpage_hover.png");
    osd_image!("fullpage_pressed.png");
    osd_image!("fullpage_rest.png");
    osd_image!("home_grouphover.png");
    osd_image!("home_hover.png");
    osd_image!("home_pressed.png");
    osd_image!("home_rest.png");
    osd_image!("next_grouphover.png");
    osd_image!("next_hover.png");
    osd_image!("next_pressed.png");
    osd_image!("next_rest.png");
    osd_image!("previous_grouphover.png");
    osd_image!("previous_hover.png");
    osd_image!("previous_pressed.png");
    osd_image!("previous_rest.png");
    osd_image!("rotateleft_grouphover.png");
    osd_image!("rotateleft_hover.png");
    osd_image!("rotateleft_pressed.png");
    osd_image!("rotateleft_rest.png");
    osd_image!("rotateright_grouphover.png");
    osd_image!("rotateright_hover.png");
    osd_image!("rotateright_pressed.png");
    osd_image!("rotateright_rest.png");
    osd_image!("zoomin_grouphover.png");
    osd_image!("zoomin_hover.png");
    osd_image!("zoomin_pressed.png");
    osd_image!("zoomin_rest.png");
    osd_image!("zoomout_grouphover.png");
    osd_image!("zoomout_hover.png");
    osd_image!("zoomout_pressed.png");
    osd_image!("zoomout_rest.png");

    None
}

/// Handler for `GET /assets/*path`.
///
/// Serves compile-time embedded assets (HTML, JS, CSS, images).
/// Returns 404 for paths not matching any embedded asset.
async fn serve_embedded_asset(Path(path): Path<String>) -> impl IntoResponse {
    match lookup_embedded_asset(&path) {
        Some((bytes, content_type)) => {
            let mut response = (StatusCode::OK, bytes).into_response();
            response
                .headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
            response
        }
        None => (StatusCode::NOT_FOUND, "asset not found").into_response(),
    }
}

/// Infer MIME type from a file extension.
fn mime_for_extension(ext: &str) -> &'static str {
    match ext {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "tif" | "tiff" => "image/tiff",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

/// Returns `true` if the filename contains path traversal characters (`..` or `/`).
fn contains_path_traversal(filename: &str) -> bool {
    filename.contains("..") || filename.contains('/')
}

/// Handler for `GET /raw/{filename}`.
///
/// Serves a file from the configured image directory. Rejects any filename
/// containing `..` or `/` to prevent path traversal.
async fn serve_raw_file(
    State(state): State<AppState>,
    Path(filename): Path<String>,
) -> impl IntoResponse {
    if contains_path_traversal(&filename) {
        return (StatusCode::BAD_REQUEST, "invalid filename").into_response();
    }

    let file_path = state.image_directory.join(&filename);
    match tokio::fs::read(&file_path).await {
        Ok(contents) => {
            let ext = file_path.extension().and_then(|e| e.to_str()).unwrap_or("");
            let content_type = mime_for_extension(ext);
            let mut response = (StatusCode::OK, contents).into_response();
            response
                .headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
            response
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            (StatusCode::NOT_FOUND, "file not found").into_response()
        }
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "read error").into_response(),
    }
}

/// Query parameters for the `/thumb/{filename}` endpoint.
#[derive(serde::Deserialize)]
struct ThumbQuery {
    /// Target thumbnail height in pixels. Defaults to 120.
    #[serde(rename = "h")]
    height: Option<u32>,
}

/// Default thumbnail height in pixels when no `?h=` parameter is provided.
/// 120px allows the CSS `max-height: 100px` to downscale for standard displays
/// while providing sufficient resolution for 2x retina screens.
const DEFAULT_THUMB_HEIGHT: u32 = 120;

/// JPEG encoding quality for thumbnails (0–100).
const THUMB_JPEG_QUALITY: u8 = 80;

/// Handler for `GET /thumb/{filename}`.
///
/// Decodes the image, resizes it to fit within the requested height
/// (preserving aspect ratio), and serves the result as JPEG.
async fn serve_thumbnail(
    State(state): State<AppState>,
    Path(filename): Path<String>,
    Query(query): Query<ThumbQuery>,
) -> impl IntoResponse {
    if contains_path_traversal(&filename) {
        return (StatusCode::BAD_REQUEST, "invalid filename").into_response();
    }

    let file_path = state.image_directory.join(&filename);
    let target_height = query.height.unwrap_or(DEFAULT_THUMB_HEIGHT);

    // Decode and resize on a blocking thread to avoid starving the async runtime.
    let result = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, String> {
        let img = image::open(&file_path).map_err(|e| format!("decode error: {e}"))?;
        let resized = img.resize(
            u32::MAX,
            target_height,
            // Triangle (bilinear) balances quality and speed for thumbnails.
            // Lanczos3 is sharper but ~3x slower; not worth it at ≤120px.
            image::imageops::FilterType::Triangle,
        );
        let mut buf = std::io::Cursor::new(Vec::new());
        let encoder =
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, THUMB_JPEG_QUALITY);
        resized
            .write_with_encoder(encoder)
            .map_err(|e| format!("encode error: {e}"))?;
        Ok(buf.into_inner())
    })
    .await;

    match result {
        Ok(Ok(jpeg_bytes)) => {
            let mut response = (StatusCode::OK, jpeg_bytes).into_response();
            response
                .headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static("image/jpeg"));
            response
        }
        Ok(Err(_)) => (StatusCode::NOT_FOUND, "file not found or decode error").into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("task join error: {e}"),
        )
            .into_response(),
    }
}

/// Response body for the `/pdf/{filename}/info` endpoint.
#[derive(serde::Serialize)]
struct PdfInfoResponse {
    page_count: u32,
    has_text: bool,
}

/// Handler for `GET /pdf/{filename}/info`.
///
/// Returns JSON metadata about a PDF file: page count and whether it
/// contains extractable text (born-digital heuristic).
async fn serve_pdf_info(
    State(state): State<AppState>,
    Path(filename): Path<String>,
) -> impl IntoResponse {
    if contains_path_traversal(&filename) {
        return (StatusCode::BAD_REQUEST, "invalid filename").into_response();
    }

    let file_path = state.image_directory.join(&filename);
    if !file_path.exists() {
        return (StatusCode::NOT_FOUND, "PDF not found").into_response();
    }

    // Rasterization is CPU-bound — run on a blocking thread to avoid
    // starving the async runtime.
    let result = tokio::task::spawn_blocking(move || pdf::pdf_info(&file_path)).await;

    match result {
        Ok(Ok(info)) => {
            let body = PdfInfoResponse {
                page_count: info.page_count,
                has_text: info.has_text,
            };
            axum::Json(body).into_response()
        }
        Ok(Err(e)) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("task join error: {e}"),
        )
            .into_response(),
    }
}

/// Handler for `GET /pdf/{filename}/page/{page_number}`.
///
/// Rasterizes a single PDF page to PNG and returns it with the appropriate
/// content type. Accepts an optional `?dpi=N` query parameter (default 300).
async fn serve_pdf_page(
    State(state): State<AppState>,
    Path((filename, page_number)): Path<(String, u32)>,
    query: axum::extract::Query<PdfPageQuery>,
) -> impl IntoResponse {
    if contains_path_traversal(&filename) {
        return (StatusCode::BAD_REQUEST, "invalid filename").into_response();
    }

    let file_path = state.image_directory.join(&filename);
    if !file_path.exists() {
        return (StatusCode::NOT_FOUND, "PDF not found").into_response();
    }

    let dpi = query.dpi.unwrap_or(300);

    // Rasterization is CPU-bound — run on a blocking thread.
    let result =
        tokio::task::spawn_blocking(move || pdf::rasterize_page(&file_path, page_number, dpi))
            .await;

    match result {
        Ok(Ok(page)) => {
            let mut response = (StatusCode::OK, page.png_data).into_response();
            response
                .headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static("image/png"));
            response
        }
        Ok(Err(e)) => {
            let status = if e.to_string().contains("out of range") {
                StatusCode::BAD_REQUEST
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            };
            (status, e.to_string()).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("task join error: {e}"),
        )
            .into_response(),
    }
}

/// Query parameters for the PDF page rasterization endpoint.
#[derive(serde::Deserialize)]
struct PdfPageQuery {
    /// Rasterization DPI (default 300).
    dpi: Option<u32>,
}

/// Shared application state for all axum handlers.
///
/// Routes that only need the image directory still extract `PathBuf`
/// via a nested state. IIIF routes access the full `AppState`.
#[derive(Clone)]
struct AppState {
    /// Directory containing image files for the `/raw/` endpoint.
    image_directory: PathBuf,
    /// IIIF tile registry, source cache, and disk cache config.
    tile_registry: Arc<iiif::TileRegistry>,
    /// File registry mapping opaque tokens to absolute filesystem paths.
    ///
    /// Allows serving files from arbitrary locations without copying them
    /// into `image_directory`. Tokens are 16-char hex SHA-256 prefixes of
    /// the canonical path. The registry is session-scoped (in-memory only).
    ///
    /// # Security
    ///
    /// This registry accepts any absolute path. This is safe because the
    /// server binds only to 127.0.0.1 (ADR-007) and is used by a desktop
    /// application where the user controls both the registering app and
    /// the viewer. Registration is in-memory only — no persistence.
    file_registry: Arc<Mutex<HashMap<String, PathBuf>>>,
}

/// Request body for `POST /iiif/register`.
#[derive(serde::Deserialize)]
struct RegisterRequest {
    /// Type of source: "image" or "pdf_page".
    source_type: String,
    /// File path (relative to image directory or absolute).
    path: String,
    /// Page number (required for pdf_page).
    page: Option<u32>,
    /// Rasterization DPI (required for pdf_page, default 300).
    dpi: Option<u32>,
}

/// Response body for `POST /iiif/register`.
#[derive(serde::Serialize)]
struct RegisterResponse {
    /// The IIIF identifier for the registered source.
    identifier: String,
}

/// Handler for `POST /iiif/register`.
///
/// Registers a tile source (image or PDF page) and returns its IIIF identifier.
/// The identifier is used to construct `info.json` and tile URLs.
async fn iiif_register(
    State(state): State<AppState>,
    axum::Json(body): axum::Json<RegisterRequest>,
) -> impl IntoResponse {
    let file_path = if std::path::Path::new(&body.path).is_absolute() {
        PathBuf::from(&body.path)
    } else {
        state.image_directory.join(&body.path)
    };

    if !file_path.exists() {
        return (StatusCode::NOT_FOUND, "file not found").into_response();
    }

    let identifier = match body.source_type.as_str() {
        "image" => state.tile_registry.register_image(&file_path),
        "pdf_page" => {
            let page = body.page.unwrap_or(0);
            let dpi = body.dpi.unwrap_or(300);
            state.tile_registry.register_pdf_page(&file_path, page, dpi)
        }
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                "source_type must be 'image' or 'pdf_page'",
            )
                .into_response();
        }
    };

    axum::Json(RegisterResponse { identifier }).into_response()
}

/// Request body for `POST /files/register`.
#[derive(serde::Deserialize)]
struct RegisterFileRequest {
    /// Absolute filesystem path to register for serving.
    path: String,
}

/// Response body for `POST /files/register`.
#[derive(serde::Serialize)]
struct RegisterFileResponse {
    /// Opaque 16-char hex token for retrieving the file via `GET /file/{token}`.
    token: String,
}

/// Handler for `POST /files/register`.
///
/// Registers an absolute filesystem path and returns an opaque token that
/// can be used with `GET /file/{token}` to retrieve the file. The path is
/// canonicalized at registration time; the token is a 16-char hex SHA-256
/// prefix of the canonical path. Registering the same path twice returns
/// the same token (idempotent).
///
/// # Security
///
/// Accepts any absolute path. Safe because the server is localhost-only
/// (ADR-007) and serves a desktop application where the user controls
/// both sides. See `AppState::file_registry` doc comment.
async fn register_file(
    State(state): State<AppState>,
    axum::Json(body): axum::Json<RegisterFileRequest>,
) -> impl IntoResponse {
    if body.path.is_empty() {
        return (StatusCode::BAD_REQUEST, "path must not be empty").into_response();
    }

    let path = std::path::Path::new(&body.path);
    let canonical = match std::fs::canonicalize(path) {
        Ok(p) => p,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return (StatusCode::NOT_FOUND, "file not found").into_response();
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("canonicalization failed: {e}"),
            )
                .into_response();
        }
    };

    let token = iiif::compute_identifier(&canonical.to_string_lossy());
    let mut registry = state
        .file_registry
        .lock()
        .expect("file_registry lock poisoned"); // SAFETY: lock poisoning indicates a panic in another thread — unrecoverable
    registry.insert(token.clone(), canonical);

    axum::Json(RegisterFileResponse { token }).into_response()
}

/// Handler for `GET /file/{token}`.
///
/// Looks up a token in the file registry and serves the registered file
/// with the correct MIME type. Returns 404 if the token is unknown.
async fn serve_registered_file(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> impl IntoResponse {
    let file_path = {
        let registry = state
            .file_registry
            .lock()
            .expect("file_registry lock poisoned"); // SAFETY: lock poisoning indicates a panic in another thread — unrecoverable
        registry.get(&token).cloned()
    };

    let file_path = match file_path {
        Some(p) => p,
        None => return (StatusCode::NOT_FOUND, "unknown token").into_response(),
    };

    match tokio::fs::read(&file_path).await {
        Ok(contents) => {
            let ext = file_path.extension().and_then(|e| e.to_str()).unwrap_or("");
            let content_type = mime_for_extension(ext);
            let mut response = (StatusCode::OK, contents).into_response();
            response
                .headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
            response
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            (StatusCode::NOT_FOUND, "registered file no longer exists").into_response()
        }
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "read error").into_response(),
    }
}

/// Handler for `GET /iiif/{identifier}/info.json`.
///
/// Returns a IIIF Image API 3.0 info.json descriptor for the registered source.
/// On first request, reads the source image dimensions and caches the info.json
/// to disk. Subsequent requests serve from disk cache.
async fn serve_iiif_info(
    State(state): State<AppState>,
    Path(identifier): Path<String>,
) -> impl IntoResponse {
    // Check disk cache first.
    let cache_path = iiif::info_cache_path(state.tile_registry.cache_dir(), &identifier);
    if let Ok(data) = tokio::fs::read(&cache_path).await {
        let mut response = (StatusCode::OK, data).into_response();
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/ld+json"),
        );
        return response;
    }

    let source = match state.tile_registry.get_source(&identifier) {
        Some(s) => s,
        None => return (StatusCode::NOT_FOUND, "identifier not found").into_response(),
    };

    let port = state.tile_registry.port();
    let registry = Arc::clone(&state.tile_registry);
    let id = identifier.clone();

    let result =
        tokio::task::spawn_blocking(move || get_source_dimensions(&source, &registry, &id)).await;

    let (width, height) = match result {
        Ok(Ok(dims)) => dims,
        Ok(Err(e)) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("task join error: {e}"),
            )
                .into_response();
        }
    };

    let info = iiif::generate_info_json(&identifier, width, height, port);
    let json_bytes = serde_json::to_vec_pretty(&info).unwrap_or_default();

    // Cache to disk (best-effort).
    if let Some(parent) = cache_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&cache_path, &json_bytes);

    let mut response = (StatusCode::OK, json_bytes).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/ld+json"),
    );
    response
}

/// Get the pixel dimensions of a tile source.
///
/// For images, reads the file header. For PDF pages, decodes the rasterized
/// image to get dimensions.
fn get_source_dimensions(
    source: &iiif::TileSource,
    registry: &iiif::TileRegistry,
    identifier: &str,
) -> Result<(u32, u32), ServerError> {
    match source {
        iiif::TileSource::Image { path } => iiif::read_image_dimensions(path),
        iiif::TileSource::PdfPage { .. } => {
            // For PDF pages, decode the source to get dimensions.
            let img = registry.get_or_decode_source(identifier)?;
            Ok((img.width(), img.height()))
        }
    }
}

/// Handler for `GET /iiif/{identifier}/{region}/{size}/{rotation}/{quality}.{format}`.
///
/// Generates (or serves from cache) a IIIF tile. Only supports rotation=0,
/// quality=default, format=jpg.
async fn serve_iiif_tile(
    State(state): State<AppState>,
    Path((identifier, region_str, size_str, rotation, quality_format)): Path<(
        String,
        String,
        String,
        String,
        String,
    )>,
) -> impl IntoResponse {
    // Validate rotation.
    if rotation != "0" {
        return (StatusCode::BAD_REQUEST, "only rotation=0 is supported").into_response();
    }

    // Validate quality.format.
    if quality_format != "default.jpg" {
        return (StatusCode::BAD_REQUEST, "only default.jpg is supported").into_response();
    }

    // Check identifier exists.
    if state.tile_registry.get_source(&identifier).is_none() {
        return (StatusCode::NOT_FOUND, "identifier not found").into_response();
    }

    // Check disk cache.
    let cache_path = iiif::tile_cache_path(
        state.tile_registry.cache_dir(),
        &identifier,
        &region_str,
        &size_str,
    );
    if let Ok(data) = tokio::fs::read(&cache_path).await {
        let mut response = (StatusCode::OK, data).into_response();
        response
            .headers_mut()
            .insert(header::CONTENT_TYPE, HeaderValue::from_static("image/jpeg"));
        return response;
    }

    // Parse IIIF parameters.
    let region = match iiif::parse_region(&region_str) {
        Ok(r) => r,
        Err(e) => return (StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    };
    let size = match iiif::parse_size(&size_str) {
        Ok(s) => s,
        Err(e) => return (StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    };

    let registry = Arc::clone(&state.tile_registry);
    let id = identifier.clone();
    let cache = cache_path.clone();

    let result = tokio::task::spawn_blocking(move || {
        let source_img = registry.get_or_decode_source(&id)?;
        let tile_bytes = iiif::generate_tile(&source_img, &region, &size)?;

        // Write to disk cache (best-effort).
        if let Some(parent) = cache.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&cache, &tile_bytes);

        Ok::<Vec<u8>, ServerError>(tile_bytes)
    })
    .await;

    match result {
        Ok(Ok(data)) => {
            let mut response = (StatusCode::OK, data).into_response();
            response
                .headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static("image/jpeg"));
            response
        }
        Ok(Err(e)) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("task join error: {e}"),
        )
            .into_response(),
    }
}

/// Start the local HTTP server on `127.0.0.1:0`.
///
/// Binds to an OS-assigned port and begins accepting requests on a
/// background tokio task. The returned [`ServerHandle`] provides the
/// bound port and a shutdown mechanism.
pub async fn start(config: ServerConfig) -> Result<ServerHandle, ServerError> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(ServerError::Bind)?;

    let addr = listener.local_addr().map_err(ServerError::Bind)?;

    let cache_dir = config
        .cache_dir
        .unwrap_or_else(|| config.image_directory.join(".tile_cache"));

    let tile_registry = Arc::new(iiif::TileRegistry::new(cache_dir, addr.port()));

    let state = AppState {
        image_directory: config.image_directory,
        tile_registry,
        file_registry: Arc::new(Mutex::new(HashMap::new())),
    };

    let app = axum::Router::new()
        .route("/health", axum::routing::get(|| async { "ok" }))
        .route("/raw/{filename}", axum::routing::get(serve_raw_file))
        .route("/thumb/{filename}", axum::routing::get(serve_thumbnail))
        .route("/pdf/{filename}/info", axum::routing::get(serve_pdf_info))
        .route(
            "/pdf/{filename}/page/{page_number}",
            axum::routing::get(serve_pdf_page),
        )
        .route("/files/register", axum::routing::post(register_file))
        .route("/file/{token}", axum::routing::get(serve_registered_file))
        .route("/iiif/register", axum::routing::post(iiif_register))
        .route(
            "/iiif/{identifier}/info.json",
            axum::routing::get(serve_iiif_info),
        )
        .route(
            "/iiif/{identifier}/{region}/{size}/{rotation}/{quality_format}",
            axum::routing::get(serve_iiif_tile),
        )
        .route("/assets/{*path}", axum::routing::get(serve_embedded_asset))
        .with_state(state);

    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();

    let server_task = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = shutdown_rx.await;
            })
            .await
            .expect("server error"); // SAFETY: only panics if accept loop fails, which indicates a fatal OS error
    });

    Ok(ServerHandle {
        port: addr.port(),
        shutdown_signal: shutdown_tx,
        server_task,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn start_returns_handle_with_nonzero_port() {
        let config = ServerConfig {
            image_directory: std::path::PathBuf::from("/tmp/vitrine-test-images"),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        assert!(handle.port() > 0, "port must be nonzero");
        handle.shutdown().await;
    }

    #[tokio::test]
    async fn health_endpoint_returns_ok() {
        let config = ServerConfig {
            image_directory: std::path::PathBuf::from("/tmp/vitrine-test-images"),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!("http://127.0.0.1:{}/health", handle.port());

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 200);
        let body = response.text().await.expect("body should be text");
        assert_eq!(body, "ok");

        handle.shutdown().await;
    }

    /// Create a temporary directory with a test image and return the path.
    fn create_test_image_dir() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("should create temp dir");
        // Write a minimal JPEG file (SOI + EOI markers)
        let jpeg_data = [0xFF, 0xD8, 0xFF, 0xD9];
        std::fs::write(dir.path().join("test.jpg"), &jpeg_data).expect("should write test image");
        // Write a minimal PNG file (PNG signature + IHDR + IEND)
        let png_data = [
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, // PNG signature
        ];
        std::fs::write(dir.path().join("test.png"), &png_data).expect("should write test png");
        dir
    }

    #[tokio::test]
    async fn raw_endpoint_serves_image_file_with_content_type() {
        let test_dir = create_test_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!("http://127.0.0.1:{}/raw/test.jpg", handle.port());

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 200);
        assert_eq!(
            response.headers().get("content-type").unwrap(),
            "image/jpeg"
        );
        let body = response.bytes().await.expect("body should be bytes");
        assert_eq!(&body[..], &[0xFF, 0xD8, 0xFF, 0xD9]);

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn raw_endpoint_returns_404_for_missing_file() {
        let test_dir = create_test_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!("http://127.0.0.1:{}/raw/nonexistent.jpg", handle.port());

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 404);

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn raw_endpoint_rejects_path_traversal() {
        let test_dir = create_test_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");

        // Attempt path traversal with ..
        let url = format!(
            "http://127.0.0.1:{}/raw/..%2F..%2Fetc%2Fpasswd",
            handle.port()
        );
        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 400);

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn raw_endpoint_serves_png_with_correct_content_type() {
        let test_dir = create_test_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!("http://127.0.0.1:{}/raw/test.png", handle.port());

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers().get("content-type").unwrap(), "image/png");

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn assets_endpoint_serves_viewer_html() {
        let test_dir = create_test_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!("http://127.0.0.1:{}/assets/viewer.html", handle.port());

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 200);
        let content_type = response
            .headers()
            .get("content-type")
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(
            content_type.contains("text/html"),
            "expected text/html, got {content_type}"
        );
        let body = response.text().await.expect("body should be text");
        assert!(
            body.contains("OpenSeadragon"),
            "viewer.html should reference OpenSeadragon"
        );

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn assets_endpoint_serves_openseadragon_js() {
        let test_dir = create_test_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!(
            "http://127.0.0.1:{}/assets/openseadragon/openseadragon.min.js",
            handle.port()
        );

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 200);
        let content_type = response
            .headers()
            .get("content-type")
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(
            content_type.contains("javascript"),
            "expected javascript content-type, got {content_type}"
        );
        let body = response.text().await.expect("body should be text");
        assert!(!body.is_empty(), "OSD JS should not be empty");

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn assets_endpoint_serves_button_sprite_png() {
        let test_dir = create_test_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!(
            "http://127.0.0.1:{}/assets/openseadragon/images/zoomin_rest.png",
            handle.port()
        );

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 200);
        let content_type = response
            .headers()
            .get("content-type")
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(
            content_type.contains("image/png"),
            "expected image/png, got {content_type}"
        );
        let body = response.bytes().await.expect("body should be bytes");
        assert!(body.len() > 8, "PNG should have content");

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn assets_endpoint_returns_404_for_unknown_asset() {
        let test_dir = create_test_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!("http://127.0.0.1:{}/assets/nonexistent.js", handle.port());

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 404);

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn raw_endpoint_rejects_path_traversal_with_slash() {
        let test_dir = create_test_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");

        // Attempt path traversal with embedded slash
        let url = format!("http://127.0.0.1:{}/raw/subdir%2Ftest.jpg", handle.port());
        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 400);

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn shutdown_stops_server_from_accepting_requests() {
        let test_dir = create_test_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let port = handle.port();
        let url = format!("http://127.0.0.1:{port}/health");

        // Verify server is running
        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 200);

        // Shut down
        handle.shutdown().await;

        // Verify server is no longer accepting requests
        let result = reqwest::get(&url).await;
        assert!(result.is_err(), "request should fail after shutdown");
    }

    #[tokio::test]
    async fn raw_endpoint_serves_pdf_with_correct_content_type() {
        let dir = tempfile::tempdir().expect("should create temp dir");
        // Write a minimal PDF (just the header — enough to test MIME detection).
        std::fs::write(dir.path().join("test.pdf"), b"%PDF-1.4 test")
            .expect("should write test pdf");
        let config = ServerConfig {
            image_directory: dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!("http://127.0.0.1:{}/raw/test.pdf", handle.port());

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 200);
        assert_eq!(
            response.headers().get("content-type").unwrap(),
            "application/pdf",
            "PDF files must be served with application/pdf content type"
        );

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn assets_endpoint_serves_pdfjs_core() {
        let test_dir = create_test_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!("http://127.0.0.1:{}/assets/pdfjs/pdf.min.js", handle.port());

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 200);
        let content_type = response
            .headers()
            .get("content-type")
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(
            content_type.contains("javascript"),
            "expected javascript content-type, got {content_type}"
        );
        let body = response.text().await.expect("body should be text");
        assert!(!body.is_empty(), "PDF.js core should not be empty");

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn assets_endpoint_serves_pdfjs_worker() {
        let test_dir = create_test_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!(
            "http://127.0.0.1:{}/assets/pdfjs/pdf.worker.min.js",
            handle.port()
        );

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 200);
        let content_type = response
            .headers()
            .get("content-type")
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(
            content_type.contains("javascript"),
            "expected javascript content-type, got {content_type}"
        );
        let body = response.text().await.expect("body should be text");
        assert!(!body.is_empty(), "PDF.js worker should not be empty");

        handle.shutdown().await;
    }

    /// Create a temporary directory with a text-bearing test PDF.
    fn create_test_pdf_dir() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("should create temp dir");
        let pdf = b"%PDF-1.4
1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj
2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj
3 0 obj<</Type/Page/MediaBox[0 0 612 792]/Parent 2 0 R/Resources<</Font<</F1 4 0 R>>>>/Contents 5 0 R>>endobj
4 0 obj<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>endobj
5 0 obj<</Length 44>>stream
BT /F1 24 Tf 100 700 Td (Hello World) Tj ET
endstream endobj
xref
0 6
0000000000 65535 f \n0000000009 00000 n \n0000000058 00000 n \n0000000115 00000 n \n0000000266 00000 n \n0000000340 00000 n \ntrailer<</Size 6/Root 1 0 R>>
startxref
434
%%EOF";
        std::fs::write(dir.path().join("test.pdf"), pdf).expect("should write test PDF");
        dir
    }

    #[tokio::test]
    async fn pdf_info_endpoint_returns_json() {
        let test_dir = create_test_pdf_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!("http://127.0.0.1:{}/pdf/test.pdf/info", handle.port());

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 200);
        let body: serde_json::Value = response.json().await.expect("body should be JSON");
        assert_eq!(body["page_count"], 1, "should report 1 page");
        assert!(
            body["has_text"].is_boolean(),
            "has_text should be a boolean"
        );

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn pdf_page_endpoint_returns_png() {
        let test_dir = create_test_pdf_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!(
            "http://127.0.0.1:{}/pdf/test.pdf/page/0?dpi=72",
            handle.port()
        );

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers().get("content-type").unwrap(), "image/png");
        let body = response.bytes().await.expect("body should be bytes");
        assert_eq!(
            &body[..4],
            &[0x89, 0x50, 0x4E, 0x47],
            "response should be a valid PNG (magic bytes)"
        );

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn pdf_page_endpoint_returns_404_for_missing_file() {
        let test_dir = create_test_pdf_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!(
            "http://127.0.0.1:{}/pdf/nonexistent.pdf/page/0",
            handle.port()
        );

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 404);

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn pdf_page_endpoint_rejects_path_traversal() {
        let test_dir = create_test_pdf_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!(
            "http://127.0.0.1:{}/pdf/..%2F..%2Fetc%2Fpasswd/page/0",
            handle.port()
        );

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 400);

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn pdf_info_endpoint_rejects_path_traversal() {
        let test_dir = create_test_pdf_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!("http://127.0.0.1:{}/pdf/..%2Ftest.pdf/info", handle.port());

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 400);

        handle.shutdown().await;
    }

    /// Create a temporary directory with a valid test PNG image (640x480).
    fn create_test_png_image_dir() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("should create temp dir");
        let img = image::RgbImage::new(640, 480);
        img.save(dir.path().join("photo.png"))
            .expect("should save PNG");
        dir
    }

    #[tokio::test]
    async fn iiif_register_endpoint_returns_identifier() {
        let test_dir = create_test_png_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");

        let client = reqwest::Client::new();
        let url = format!("http://127.0.0.1:{}/iiif/register", handle.port());
        let body = serde_json::json!({
            "source_type": "image",
            "path": "photo.png"
        });

        let response = client
            .post(&url)
            .json(&body)
            .send()
            .await
            .expect("request should succeed");
        assert_eq!(response.status(), 200);
        let json: serde_json::Value = response.json().await.expect("body should be JSON");
        let id = json["identifier"].as_str().expect("should have identifier");
        assert_eq!(id.len(), 16, "identifier should be 16 hex chars");

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn iiif_info_endpoint_returns_valid_json() {
        let test_dir = create_test_png_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let client = reqwest::Client::new();

        // Register the image first.
        let reg_url = format!("http://127.0.0.1:{}/iiif/register", handle.port());
        let reg_body = serde_json::json!({
            "source_type": "image",
            "path": "photo.png"
        });
        let reg_resp = client
            .post(&reg_url)
            .json(&reg_body)
            .send()
            .await
            .expect("register should succeed");
        let reg_json: serde_json::Value = reg_resp.json().await.unwrap();
        let id = reg_json["identifier"].as_str().unwrap();

        // Fetch info.json.
        let info_url = format!("http://127.0.0.1:{}/iiif/{}/info.json", handle.port(), id);
        let response = reqwest::get(&info_url)
            .await
            .expect("request should succeed");
        assert_eq!(response.status(), 200);
        let info: serde_json::Value = response.json().await.expect("body should be JSON");
        assert_eq!(info["width"], 640);
        assert_eq!(info["height"], 480);
        assert_eq!(info["type"], "ImageService3");
        assert_eq!(info["profile"], "level1");

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn iiif_info_returns_404_for_unknown_identifier() {
        let test_dir = create_test_png_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");

        let url = format!(
            "http://127.0.0.1:{}/iiif/0000000000000000/info.json",
            handle.port()
        );
        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 404);

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn iiif_tile_endpoint_returns_jpeg() {
        let test_dir = create_test_png_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let client = reqwest::Client::new();

        // Register.
        let reg_url = format!("http://127.0.0.1:{}/iiif/register", handle.port());
        let reg_body = serde_json::json!({
            "source_type": "image",
            "path": "photo.png"
        });
        let reg_resp = client.post(&reg_url).json(&reg_body).send().await.unwrap();
        let reg_json: serde_json::Value = reg_resp.json().await.unwrap();
        let id = reg_json["identifier"].as_str().unwrap();

        // Request a tile (full image, width 256).
        let tile_url = format!(
            "http://127.0.0.1:{}/iiif/{}/full/256,/0/default.jpg",
            handle.port(),
            id
        );
        let response = reqwest::get(&tile_url)
            .await
            .expect("request should succeed");
        assert_eq!(response.status(), 200);
        assert_eq!(
            response.headers().get("content-type").unwrap(),
            "image/jpeg"
        );
        let body = response.bytes().await.expect("body should be bytes");
        assert_eq!(&body[..2], &[0xFF, 0xD8], "response should be JPEG");

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn iiif_tile_cached_on_second_request() {
        let test_dir = create_test_png_image_dir();
        let cache_dir = tempfile::tempdir().expect("should create cache dir");
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: Some(cache_dir.path().to_path_buf()),
        };
        let handle = start(config).await.expect("server should start");
        let client = reqwest::Client::new();

        // Register.
        let reg_url = format!("http://127.0.0.1:{}/iiif/register", handle.port());
        let reg_body = serde_json::json!({
            "source_type": "image",
            "path": "photo.png"
        });
        let reg_resp = client.post(&reg_url).json(&reg_body).send().await.unwrap();
        let reg_json: serde_json::Value = reg_resp.json().await.unwrap();
        let id = reg_json["identifier"].as_str().unwrap();

        // First tile request — generates and caches.
        let tile_url = format!(
            "http://127.0.0.1:{}/iiif/{}/0,0,256,256/256,/0/default.jpg",
            handle.port(),
            id
        );
        let response = reqwest::get(&tile_url)
            .await
            .expect("first request should succeed");
        assert_eq!(response.status(), 200);

        // Verify cache file exists.
        let cache_file = cache_dir
            .path()
            .join(id)
            .join("tiles")
            .join("0,0,256,256_256,.jpg");
        assert!(
            cache_file.exists(),
            "tile should be cached to disk at {}",
            cache_file.display()
        );

        // Second request — should serve from cache.
        let response2 = reqwest::get(&tile_url)
            .await
            .expect("second request should succeed");
        assert_eq!(response2.status(), 200);

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn iiif_tile_returns_404_for_unknown_identifier() {
        let test_dir = create_test_png_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");

        let url = format!(
            "http://127.0.0.1:{}/iiif/0000000000000000/full/256,/0/default.jpg",
            handle.port()
        );
        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 404);

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn iiif_tile_rejects_unsupported_rotation() {
        let test_dir = create_test_png_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let client = reqwest::Client::new();

        // Register.
        let reg_url = format!("http://127.0.0.1:{}/iiif/register", handle.port());
        let reg_resp = client
            .post(&reg_url)
            .json(&serde_json::json!({"source_type": "image", "path": "photo.png"}))
            .send()
            .await
            .unwrap();
        let reg_json: serde_json::Value = reg_resp.json().await.unwrap();
        let id = reg_json["identifier"].as_str().unwrap();

        let url = format!(
            "http://127.0.0.1:{}/iiif/{}/full/256,/90/default.jpg",
            handle.port(),
            id
        );
        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 400);

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn thumb_endpoint_returns_resized_jpeg() {
        let test_dir = create_test_png_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!("http://127.0.0.1:{}/thumb/photo.png", handle.port());

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 200);
        assert_eq!(
            response.headers().get("content-type").unwrap(),
            "image/jpeg",
            "thumbnails must be served as JPEG"
        );
        let body = response.bytes().await.expect("body should be bytes");
        assert_eq!(&body[..2], &[0xFF, 0xD8], "response should be JPEG");

        // Decode and verify dimensions — height should be ≤ 120 (default).
        let img = image::load_from_memory(&body).expect("should decode JPEG");
        assert!(
            img.height() <= 120,
            "thumbnail height should be ≤ 120, got {}",
            img.height()
        );

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn thumb_endpoint_returns_404_for_missing_file() {
        let test_dir = create_test_png_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!("http://127.0.0.1:{}/thumb/nonexistent.jpg", handle.port());

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 404);

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn thumb_endpoint_rejects_path_traversal() {
        let test_dir = create_test_png_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!(
            "http://127.0.0.1:{}/thumb/..%2F..%2Fetc%2Fpasswd",
            handle.port()
        );

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 400);

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn thumb_endpoint_respects_height_param() {
        let test_dir = create_test_png_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let url = format!("http://127.0.0.1:{}/thumb/photo.png?h=80", handle.port());

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 200);
        let body = response.bytes().await.expect("body should be bytes");
        let img = image::load_from_memory(&body).expect("should decode JPEG");
        assert!(
            img.height() <= 80,
            "thumbnail height should be ≤ 80 with ?h=80, got {}",
            img.height()
        );

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn iiif_register_returns_404_for_missing_file() {
        let test_dir = create_test_png_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");

        let client = reqwest::Client::new();
        let url = format!("http://127.0.0.1:{}/iiif/register", handle.port());
        let body = serde_json::json!({
            "source_type": "image",
            "path": "nonexistent.png"
        });
        let response = client
            .post(&url)
            .json(&body)
            .send()
            .await
            .expect("request should succeed");
        assert_eq!(response.status(), 404);

        handle.shutdown().await;
    }

    // --- File registry tests ---

    #[tokio::test]
    async fn register_file_returns_token() {
        let test_dir = create_test_image_dir();
        let test_file = test_dir.path().join("test.jpg");
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let client = reqwest::Client::new();
        let url = format!("http://127.0.0.1:{}/files/register", handle.port());

        let response = client
            .post(&url)
            .json(&serde_json::json!({ "path": test_file.to_str().unwrap() }))
            .send()
            .await
            .expect("request should succeed");
        assert_eq!(response.status(), 200);
        let json: serde_json::Value = response.json().await.expect("body should be JSON");
        let token = json["token"].as_str().expect("should have token");
        assert_eq!(token.len(), 16, "token should be 16 hex chars");
        assert!(
            token.chars().all(|c| c.is_ascii_hexdigit()),
            "token should contain only hex digits, got: {token}"
        );

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn register_same_file_returns_same_token() {
        let test_dir = create_test_image_dir();
        let test_file = test_dir.path().join("test.jpg");
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let client = reqwest::Client::new();
        let url = format!("http://127.0.0.1:{}/files/register", handle.port());
        let body = serde_json::json!({ "path": test_file.to_str().unwrap() });

        let resp1 = client
            .post(&url)
            .json(&body)
            .send()
            .await
            .expect("request should succeed");
        let json1: serde_json::Value = resp1.json().await.expect("body should be JSON");

        let resp2 = client
            .post(&url)
            .json(&body)
            .send()
            .await
            .expect("request should succeed");
        let json2: serde_json::Value = resp2.json().await.expect("body should be JSON");

        assert_eq!(
            json1["token"], json2["token"],
            "same file should produce same token"
        );

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn register_missing_file_returns_404() {
        let test_dir = create_test_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let client = reqwest::Client::new();
        let url = format!("http://127.0.0.1:{}/files/register", handle.port());

        let response = client
            .post(&url)
            .json(&serde_json::json!({ "path": "/nonexistent/image.png" }))
            .send()
            .await
            .expect("request should succeed");
        assert_eq!(response.status(), 404);

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn register_empty_path_returns_400() {
        let test_dir = create_test_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let client = reqwest::Client::new();
        let url = format!("http://127.0.0.1:{}/files/register", handle.port());

        let response = client
            .post(&url)
            .json(&serde_json::json!({ "path": "" }))
            .send()
            .await
            .expect("request should succeed");
        assert_eq!(response.status(), 400);

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn serve_registered_file_returns_content() {
        let test_dir = create_test_image_dir();
        let test_file = test_dir.path().join("test.jpg");
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let client = reqwest::Client::new();

        // Register the file.
        let reg_url = format!("http://127.0.0.1:{}/files/register", handle.port());
        let reg_resp = client
            .post(&reg_url)
            .json(&serde_json::json!({ "path": test_file.to_str().unwrap() }))
            .send()
            .await
            .expect("request should succeed");
        let reg_json: serde_json::Value = reg_resp.json().await.expect("body should be JSON");
        let token = reg_json["token"].as_str().expect("should have token");

        // Serve via token.
        let file_url = format!("http://127.0.0.1:{}/file/{}", handle.port(), token);
        let response = reqwest::get(&file_url)
            .await
            .expect("request should succeed");
        assert_eq!(response.status(), 200);
        let body = response.bytes().await.expect("body should be bytes");
        assert_eq!(
            &body[..],
            &[0xFF, 0xD8, 0xFF, 0xD9],
            "should serve the original file content"
        );

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn serve_registered_file_correct_mime() {
        let test_dir = create_test_image_dir();
        let test_file = test_dir.path().join("test.png");
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");
        let client = reqwest::Client::new();

        // Register the PNG file.
        let reg_url = format!("http://127.0.0.1:{}/files/register", handle.port());
        let reg_resp = client
            .post(&reg_url)
            .json(&serde_json::json!({ "path": test_file.to_str().unwrap() }))
            .send()
            .await
            .expect("request should succeed");
        let reg_json: serde_json::Value = reg_resp.json().await.expect("body should be JSON");
        let token = reg_json["token"].as_str().expect("should have token");

        // Serve via token — should have image/png content type.
        let file_url = format!("http://127.0.0.1:{}/file/{}", handle.port(), token);
        let response = reqwest::get(&file_url)
            .await
            .expect("request should succeed");
        assert_eq!(response.status(), 200);
        assert_eq!(
            response.headers().get("content-type").unwrap(),
            "image/png",
            "PNG file should be served with image/png content type"
        );

        handle.shutdown().await;
    }

    #[tokio::test]
    async fn serve_unknown_token_returns_404() {
        let test_dir = create_test_image_dir();
        let config = ServerConfig {
            image_directory: test_dir.path().to_path_buf(),
            cache_dir: None,
        };
        let handle = start(config).await.expect("server should start");

        let url = format!("http://127.0.0.1:{}/file/abcdef1234567890", handle.port());
        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 404);

        handle.shutdown().await;
    }

    #[test]
    fn ag_grid_asset_is_served() {
        let result = lookup_embedded_asset("ag-grid/ag-grid-community.min.js");
        assert!(result.is_some(), "AG Grid asset should be found");
        let (bytes, mime) = result.unwrap();
        assert_eq!(
            mime, "application/javascript; charset=utf-8",
            "AG Grid should be served as JavaScript"
        );
        assert!(!bytes.is_empty(), "AG Grid asset bytes should not be empty");
    }
}
