//! Local HTTP server for serving raw images, embedded static assets, and
//! (in future sessions) IIIF tiles and rasterized PDF pages.
//!
//! Binds exclusively to `127.0.0.1` on an OS-assigned port. All static
//! assets (HTML, JS, CSS, images) are embedded at compile time — the server
//! serves them from memory, never from the filesystem.
//!
//! See `ARCHITECTURE.md` §vitrine-server and ADR-007 for the localhost-only
//! binding rationale.

pub mod pdf;

use std::path::PathBuf;

use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::IntoResponse;
use tokio::task::JoinHandle;

/// Configuration for the local HTTP server.
///
/// Controls which directory the `/raw/{filename}` endpoint serves files from.
/// Additional configuration (cache directory, tile settings) will be added
/// in later sessions as those features are implemented.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// Directory containing image files served by the `/raw/{filename}` endpoint.
    pub image_directory: PathBuf,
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
    State(image_directory): State<PathBuf>,
    Path(filename): Path<String>,
) -> impl IntoResponse {
    if contains_path_traversal(&filename) {
        return (StatusCode::BAD_REQUEST, "invalid filename").into_response();
    }

    let file_path = image_directory.join(&filename);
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
    State(image_directory): State<PathBuf>,
    Path(filename): Path<String>,
) -> impl IntoResponse {
    if contains_path_traversal(&filename) {
        return (StatusCode::BAD_REQUEST, "invalid filename").into_response();
    }

    let file_path = image_directory.join(&filename);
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
    State(image_directory): State<PathBuf>,
    Path((filename, page_number)): Path<(String, u32)>,
    query: axum::extract::Query<PdfPageQuery>,
) -> impl IntoResponse {
    if contains_path_traversal(&filename) {
        return (StatusCode::BAD_REQUEST, "invalid filename").into_response();
    }

    let file_path = image_directory.join(&filename);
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

    let app = axum::Router::new()
        .route("/health", axum::routing::get(|| async { "ok" }))
        .route("/raw/{filename}", axum::routing::get(serve_raw_file))
        .route("/pdf/{filename}/info", axum::routing::get(serve_pdf_info))
        .route(
            "/pdf/{filename}/page/{page_number}",
            axum::routing::get(serve_pdf_page),
        )
        .route("/assets/{*path}", axum::routing::get(serve_embedded_asset))
        .with_state(config.image_directory);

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
        };
        let handle = start(config).await.expect("server should start");
        assert!(handle.port() > 0, "port must be nonzero");
        handle.shutdown().await;
    }

    #[tokio::test]
    async fn health_endpoint_returns_ok() {
        let config = ServerConfig {
            image_directory: std::path::PathBuf::from("/tmp/vitrine-test-images"),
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
        };
        let handle = start(config).await.expect("server should start");
        let url = format!("http://127.0.0.1:{}/pdf/..%2Ftest.pdf/info", handle.port());

        let response = reqwest::get(&url).await.expect("request should succeed");
        assert_eq!(response.status(), 400);

        handle.shutdown().await;
    }
}
