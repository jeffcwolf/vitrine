# Vitrine: Specification

---

## 1. Problem Statement

Developers building Iced desktop applications currently have no integrated Rust component for displaying high-resolution images and PDF documents with deep-zoom tiled viewing, IIIF image server integration, annotation overlays, and multi-mode PDF rendering. The individual pieces exist — wry for native webviews, OpenSeadragon for deep-zoom images, PDF.js for interactive PDF rendering — but no library wires them together behind a Rust IPC bridge with a clean API for Iced's message-passing architecture. Vitrine provides this integration: a single dependency that gives any Iced application a full viewer window with IIIF tile loading, canvas and HTML overlays, coordinate-system translation, PDF rasterization and interactive viewing, and side-by-side comparison — capabilities required by applications serving scholars and researchers who examine manuscript images and archival documents.

---

## 2. User Persona and Usage Context

**Primary user:** A Rust developer with intermediate experience and familiarity with building Iced applications. They are mid-build on a desktop application — such as a manuscript image analysis tool or a document reading environment — and need to give their users the ability to view high-resolution images and PDFs with deep zoom, overlays, and IIIF support. They do not want to build and maintain the wry/OpenSeadragon/PDF.js integration themselves; they want a single crate dependency with a clean API that fits Iced's message-passing model.

**The moment they reach for Vitrine:** They have an Iced app with domain logic (manuscript analysis, document management, metadata editing) and realize they need a viewer window. They look for a crate, find nothing that integrates these capabilities for Iced, and face the prospect of spending weeks wiring together wry, OpenSeadragon, IPC serialization, and overlay coordinate systems. Vitrine eliminates that work.

**Secondary user:** A humanities scholar using the finished application. They are not technical — they install a desktop app and expect it to work. They examine high-resolution manuscript images from archival collections (zooming, panning, inspecting overlaid feature annotations) or read PDF documents with text selection and search. They do not interact with Vitrine directly; they experience it as the viewer window inside their application.

---

## 3. V1 Feature List

1. **Open native viewer windows from an Iced app via a single crate dependency** — the Iced app adds `vitrine` to its `Cargo.toml` and uses `ViewerManager` to spawn, control, and close viewer windows.

2. **Deep-zoom pan and zoom for raster images** — OpenSeadragon-based tiled viewing allowing examination of high-resolution images at full detail.

3. **Load images from remote IIIF endpoints** — accepts a IIIF Image API `info.json` URL; OpenSeadragon handles tile fetching and zoom levels natively.

4. **Serve local images via a built-in localhost IIIF server** — TIFF, JPEG, and PNG files on disk are served through IIIF Image API endpoints, enabling tiled deep-zoom for large local images.

5. **Serve local images directly without IIIF tiling** — simple mode for images up to ~20 megapixels, served as a single file without tile generation.

6. **Generate and cache tile pyramids for large images** — on first access, generate a multi-resolution tile pyramid and cache to disk; subsequent requests serve pre-generated tiles.

7. **Render programmatic annotation overlays on images** — the Iced app sends `AddOverlay` commands specifying rectangles, circles, or polygons with style, labels, and click data; overlays render on the canvas and stay positioned during pan/zoom.

8. **User-drawn annotations in the viewer** — the user draws bounding boxes, rectangles, and selection regions directly on the image; the viewer sends annotation events back to the Iced app with coordinates and geometry.

9. **IPC bridge between Iced app and viewer window** — commands (load image, add overlay, navigate, etc.) are sent from Rust to JavaScript via JSON serialization; events (clicks, selections, viewport changes) are sent back. All coordinates use a normalized 0.0–1.0 system with automatic conversion.

10. **Multiple simultaneous viewer windows** — each window has a unique `ViewerId` and independent command/event channels; the Iced app manages them through `ViewerManager`.

11. **PDF interactive mode via PDF.js** — load and render PDFs with text selection, text search, page-by-page navigation, zoom, and fit-to-width/fit-to-page.

12. **PDF rasterized mode via server-side rasterization** — PDF pages are rasterized to images and served through the IIIF tile pipeline, enabling the full overlay system on scanned manuscripts in PDF containers.

13. **Auto-detection of content type and PDF mode** — file-extension-based detection of image vs. PDF; for PDFs, text-extraction heuristic determines whether to default to interactive mode (born-digital) or rasterized mode (scanned/image-only). The user can override.

---

## 4. Non-Features (V1)

1. **Standalone application or CLI tool** — Vitrine is a library crate consumed by Iced applications; a standalone app would require its own UI for file browsing, project management, and settings, which duplicates what the host app already provides.

2. **Image enhancement (contrast, sharpening, filters)** — these are image processing operations that belong in the host application's domain logic, not in a viewer component; OpenSeadragon has no built-in support and adding it would require a server-side processing pipeline.

3. **Image editing (crop, rotate, adjust)** — OpenSeadragon is a viewer, not an editor; adding editing requires building a capture-process-save pipeline with a separate UI, which is significant work orthogonal to the viewing problem.

4. **IIIF Presentation API manifest parsing** — Vitrine accepts individual image and `info.json` URLs; parsing multi-canvas manifests with metadata, ranges, and structures is a higher-level concern that belongs in the host application, which understands its own data model.

5. **JPEG2000 decoding** — the `image` crate does not natively support JPEG2000, and adding it requires a C library dependency (OpenJPEG); TIFF, JPEG, and PNG cover the vast majority of local manuscript images.

6. **Automatic selection between simple and tiled serving modes based on image size** — v1 requires the developer to choose the serving mode explicitly; automatic switching adds heuristic complexity and makes behavior harder to predict and debug.

7. **Background pre-generation of tile pyramids at import time** — v1 generates tiles lazily on first request; background pre-generation requires a task queue, progress reporting, and cancellation support that add complexity without blocking any core workflow.

8. **Arbitrary SVG paths, rich-text annotations, or animated overlays** — v1 supports rectangles, circles, and polygons with solid styling; arbitrary SVG and animation would require a significantly more complex rendering and serialization layer.

9. **Full freeform drawing tools (pen, brush, freehand polygon, text entry on canvas)** — v1 supports user-drawn bounding boxes and rectangular selections; freeform drawing requires the full Annotorious plugin or a custom drawing engine, adding substantial complexity to the JavaScript layer.

10. **Bidirectional streaming of continuous data to the viewer** — the IPC bridge is command/event based (discrete messages); streaming video frames or live data would require a fundamentally different transport layer (WebSocket or shared memory).

11. **Synchronized navigation between multiple viewer windows** — this requires a feedback-loop suppression mechanism (suppress events on programmatic navigation) and tight viewport-change coordination; v1 provides independent windows and the host app can implement sync if needed using the existing event/command API.

12. **PDF form filling, annotation editing, or print support** — these are specialized PDF interaction modes that add significant surface area to the IPC protocol and JavaScript layer; v1 focuses on viewing, text selection, and search.

13. **Runtime-configurable rasterization DPI** — v1 uses a DPI value set at launch via `ViewerConfig`; a UI control to change DPI mid-session would require re-rasterizing and re-caching all pages, adding complexity to the tile cache invalidation logic.

14. **Detection or rendering of other document types (EPUB, DJVU, HTML)** — each format requires its own rendering engine and IPC surface; v1 supports images and PDFs, which cover the primary use cases for manuscript scholarship.

15. **Side-by-side comparison mode** — displaying multiple images in a single viewer window with synchronized viewports requires multi-instance OpenSeadragon layout, shared navigation event handling, and feedback suppression; this is architecturally supported but deferred to reduce v1 complexity.

16. **IIIF Authentication API support** — login-gated IIIF resources require an authentication flow (cookie-based or token-based) that adds security and session-management complexity; v1 targets open-access IIIF endpoints and local files.

17. **Offline caching of remote IIIF tiles** — downloading and caching tile pyramids from remote servers for offline use requires a download manager, storage management, and cache invalidation strategy that are separate infrastructure concerns.

---

## 5. Success Criteria

1. An Iced application with `vitrine` as its only Vitrine-related dependency can compile and open a viewer window by calling `ViewerManager::open()`.

2. The viewer window emits a `Ready` event within 5 seconds of `ViewerManager::open()` being called.

3. A local JPEG, PNG, or TIFF file loaded via `LoadImage` displays in the viewer and can be panned and zoomed without visible tearing or loss of resolution at any zoom level.

4. A remote IIIF `info.json` URL loaded via `LoadImage` displays tiled content in the viewer with pan and zoom, fetching tiles on demand.

5. The built-in localhost server starts on a random port, responds to `GET /health` with 200, and serves local image files at `GET /raw/{filename}`.

6. The localhost server generates IIIF `info.json` descriptors and serves tiles at `GET /{identifier}/{region}/{size}/{rotation}/{quality}.{format}` for local images, with tile pyramids cached to disk after first generation.

7. An `AddOverlay` command with type `rect`, `circle`, or `polygon` renders a visible overlay on the image that maintains correct position and scale during pan and zoom.

8. Clicking an interactive overlay in the viewer causes an `OverlayClicked` event to arrive at the Iced app containing the overlay's `id` and `data` payload.

9. `ClearOverlays` removes all overlays (or those matching a specified group), and `RemoveOverlay` removes a single overlay by id, with immediate visual effect in the viewer.

10. The user can draw a bounding box or rectangular selection on the image, and the viewer sends an annotation event to the Iced app containing the geometry in normalized (0.0–1.0) coordinates.

11. A `NavigateTo` command pans and zooms the viewer to the specified region, and a `HighlightRegion` command renders a temporary highlight that fades after the specified duration.

12. Multiple viewer windows opened via `ViewerManager::open()` operate independently — commands sent to one do not affect others, and events are tagged with the correct `ViewerId`.

13. A born-digital PDF loaded via `LoadPdf` in interactive mode renders pages with a visible text layer that supports text selection (returning selected text via `PdfTextSelected` event), text search (returning match count via `PdfSearchResult` event), and page navigation (emitting `PdfPageChanged` event).

14. A scanned/image-only PDF loaded via `LoadPdf` in rasterized mode rasterizes pages server-side, serves them through the IIIF tile pipeline, and displays them in OpenSeadragon with full overlay support.

15. The auto-detection heuristic correctly defaults to interactive mode for a PDF with substantial text content and to rasterized mode for a PDF with image-only pages, and the user can override the mode via `PdfSwitchMode` command.

16. The viewer window runs on macOS (WebKit), Windows (WebView2), and Linux (WebKitGTK) without platform-specific code in the consuming Iced application.

17. The IPC bridge handles malformed or unexpected commands without crashing the viewer — an `Error` event is sent back to the Iced app instead.

---

## 6. Risk Register

### Risk 1: wry event loop conflicts with Iced's event loop

- **Failure mode:** wry requires ownership of the main thread's event loop on some platforms (especially Linux/GTK). If Iced also requires the main thread event loop, the two conflict, causing deadlocks or crashes.
- **Mitigation:** Run the wry window on the main thread and the Iced application on a spawned thread, or vice versa, depending on platform requirements. The Build Guide's Session 2 validates this before any other work proceeds.
- **Isolation:** `vitrine-window` is the only crate that touches wry. If the event loop strategy changes, only `vitrine-window` is modified. The `ViewerManager` facade in the `vitrine` crate hides the threading model from the consuming Iced app.

### Risk 2: WebView engine inconsistency across platforms

- **Failure mode:** WebKit (macOS/Linux) and WebView2 (Windows) have different JavaScript engine behaviors, CSS rendering, and IPC timing. Features that work on one platform may fail silently on another — particularly canvas overlay rendering, PDF.js worker loading, and `postMessage` serialization.
- **Mitigation:** Use only widely-supported web APIs. Vendor all JavaScript dependencies (no CDN loads). Test the IPC bridge with explicit JSON round-trip validation. The Build Guide defers multi-platform testing to Session 12 but the bridge.js error handling (try/catch with error events) is built in Session 2.
- **Isolation:** All platform-specific behavior is contained in `vitrine-window` (wry configuration) and `assets/bridge.js` (IPC bridge). The `vitrine-types` crate and `vitrine-server` crate are platform-independent. If a platform-specific workaround is needed, it lives in `bridge.js` behind a user-agent check or in `vitrine-window` behind a `cfg!(target_os)` gate.

### Risk 3: OpenSeadragon canvas overlay coordinate system mismatch

- **Failure mode:** Normalized coordinates (0.0–1.0) sent from the Iced app are incorrectly converted to OpenSeadragon's viewport coordinate system (where width = 1.0, height = aspect ratio). Overlays render in the wrong position, or click events report wrong coordinates back. This error may be subtle — off by a scaling factor — and hard to detect visually at certain zoom levels.
- **Mitigation:** Build explicit coordinate round-trip tests in Session 3: send a known overlay position, read it back via a click event, and verify the coordinates match within a tolerance. Document the conversion formulas in `bridge.js`.
- **Isolation:** All coordinate conversion lives in `bridge.js`. The Rust-side types in `vitrine-types` use only normalized coordinates. If the conversion is wrong, the fix is entirely in `bridge.js` without touching any Rust code.

### Risk 4: MuPDF Rust bindings stability and build complexity

- **Failure mode:** `mupdf-rs` (or whichever Rust binding is chosen) depends on a C library that must be compiled or linked at build time. The bindings may not compile on all platforms, may lag behind upstream MuPDF releases, or may have memory safety issues at the FFI boundary.
- **Mitigation:** MuPDF is only needed for PDF rasterized mode, which is Phase 2 (Session 7). By that point the rest of the architecture is validated. If MuPDF bindings prove problematic, `pdfium-render` is a drop-in alternative for the rasterization API. The spec documents this as an explicit decision point.
- **Isolation:** MuPDF is a dependency of `vitrine-server` only. No other crate imports it. The rasterization interface is a Rust trait or function signature (`fn rasterize_page(path, page, dpi) -> Image`), so swapping the backend is a single-crate change.

### Risk 5: Tile cache disk usage and invalidation

- **Failure mode:** Large images (50+ megapixels) and multi-page PDFs generate substantial tile caches. Cache grows unbounded. Stale caches are served after source images change. Cache corruption causes rendering failures.
- **Mitigation:** Hash-based cache directory naming (source file hash as directory key) ensures stale caches are naturally bypassed when source files change. The Build Guide defers tile caching to Session 6, after basic serving is validated.
- **Isolation:** All caching logic lives in `vitrine-server/tiles.rs`. The cache directory structure is an implementation detail not exposed through the public API. If the caching strategy changes, only `tiles.rs` is affected.

### Risk 6: User-drawn annotations require JavaScript complexity beyond basic IPC

- **Failure mode:** Supporting user-drawn bounding boxes and selections in the viewer requires canvas interaction handling (mousedown/mousemove/mouseup), visual feedback during drawing, and coordinate capture — on top of OpenSeadragon's own event handling. OSD's event system may intercept or conflict with drawing gestures, especially during pan operations.
- **Mitigation:** Use OpenSeadragon's built-in `MouseTracker` API to distinguish between pan gestures and drawing gestures (e.g., modifier key or mode toggle). Start with rectangular selection only — the simplest drawing interaction — and validate gesture disambiguation before adding more complex shapes.
- **Isolation:** All drawing interaction logic lives in `bridge.js` and `viewer.html`. The Rust side receives annotation events through the same `ViewerEvent` channel as all other events. If drawing interaction proves problematic, it can be replaced with an Annotorious-based approach without changing any Rust code.

---

## 7. Non-Negotiable Constraints

1. **Must compile on stable Rust** — no nightly-only features. Enforceable by CI building with `stable` toolchain.

2. **Must not panic on malformed IPC messages** — any malformed or unexpected JSON received by the Rust IPC handler or the JavaScript `handleCommand` function must result in an `Error` event, not a crash. Enforceable by sending garbage payloads in tests.

3. **Must run the localhost server on `127.0.0.1` only** — no binding to `0.0.0.0` or any externally reachable interface. The server serves local content to a local webview and must never be network-accessible. Enforceable by inspecting the bind address in server startup code.

4. **Must not require the consuming Iced application to depend on wry, axum, or any JavaScript library directly** — all integration goes through the `vitrine` facade crate. Enforceable by checking that `vitrine` is the only Vitrine-related entry in a consuming app's `Cargo.toml`.

5. **Must work on macOS, Windows, and Linux** — the viewer window must open and render content on all three platforms using their native web engines (WebKit, WebView2, WebKitGTK). Enforceable by running the test app on each platform.

6. **Must vendor all JavaScript dependencies** — OpenSeadragon, PDF.js, and any plugins are embedded in the binary at compile time. No CDN fetches, no network requests for assets. Enforceable by verifying that the viewer loads and renders with the network disabled.

7. **Must use normalized coordinates (0.0–1.0) in the public Rust API** — all overlay positions, region selections, and viewport bounds communicated between the Iced app and Vitrine use resolution-independent normalized coordinates. Pixel coordinates and OpenSeadragon viewport coordinates are internal implementation details. Enforceable by type signatures in `vitrine-types`.

8. **Must not block the Iced application's UI thread** — viewer window creation, command sending, and event polling must be non-blocking. Tile generation, PDF rasterization, and server requests run on background threads or async tasks. Enforceable by verifying that the Iced app remains responsive during heavy viewer operations.