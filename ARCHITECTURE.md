# Vitrine: Architecture

---

## Crate Map

| Crate | Type | Responsibility |
|---|---|---|
| vitrine | lib | Facade API that coordinates viewer windows and the local server behind a single `ViewerManager` entry point for Iced applications |
| vitrine-types | lib | Shared vocabulary of commands, events, overlays, regions, and configuration types serialized across the IPC boundary |
| vitrine-window | lib | Wry webview lifecycle management, IPC bridge serialization, and embedded HTML/JS asset delivery |
| vitrine-server | lib | Local IIIF-compliant HTTP server handling tile generation, tile caching, PDF rasterization, and asset serving |

---

## Dependency Graph

```mermaid
graph TD
    vitrine --> vitrine-window
    vitrine --> vitrine-server
    vitrine --> vitrine-types
    vitrine-window --> vitrine-types
    vitrine-server --> vitrine-types
```

---

## Public API Stubs

### vitrine-types

```rust
/// A unique identifier for a viewer window, used to route commands and events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ViewerId(pub u64);

/// Configuration for creating a new viewer window.
pub struct ViewerConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub dev_tools: bool,
    pub pdf_rasterize_dpi: u32,
}

/// How to source an image for display.
pub enum ImageSource {
    /// A remote IIIF Image API info.json URL.
    Iiif { info_json_url: String },
    /// A local file to be served through the built-in IIIF tile server.
    LocalTiled { file_path: PathBuf },
    /// A local file served directly without tiling (simple mode).
    LocalDirect { file_path: PathBuf },
}

/// PDF rendering mode.
pub enum PdfMode {
    /// PDF.js — text selection, search, page navigation.
    Interactive,
    /// Server-side rasterization displayed through OpenSeadragon with full overlay support.
    Rasterized,
}

/// A rectangle in normalized coordinates (0.0–1.0, origin top-left).
pub struct Region {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Geometric shape for an overlay, in normalized coordinates.
pub enum OverlayGeometry {
    Rect(Region),
    Circle { cx: f64, cy: f64, r: f64 },
    Polygon { points: Vec<(f64, f64)> },
}

/// Visual style for an overlay.
pub struct OverlayStyle {
    pub stroke_color: String,
    pub fill_color: Option<String>,
    pub stroke_width: f64,
}

/// A programmatic annotation overlay placed on an image or rasterized PDF page.
pub struct Overlay {
    pub id: String,
    pub group: Option<String>,
    pub geometry: OverlayGeometry,
    pub style: OverlayStyle,
    pub label: Option<String>,
    pub data: Option<serde_json::Value>,
    pub interactive: bool,
}

/// How a table column's values should be interpreted for sorting and filtering.
pub enum ColumnType { Text, Number, Date, Boolean, Tag }

/// Definition of a single column in a data table.
pub struct TableColumn {
    pub id: String,
    pub label: String,
    pub column_type: ColumnType,
    pub width: Option<u32>,
    pub sortable: bool,
    pub filterable: bool,
    pub editable: bool,
    pub visible: bool,
}

/// A single row of table data.
pub struct TableRow {
    pub id: String,
    pub cells: HashMap<String, String>,
}

/// Configuration for table display behavior.
pub struct TableConfig {
    pub row_height: Option<u32>,
    pub show_row_numbers: bool,
    pub enable_multi_select: bool,
    pub enable_inline_edit: bool,
    pub frozen_columns: Option<u32>,
}

/// Current state of a table column (for column picker sync).
pub struct TableColumnState {
    pub column_id: String,
    pub visible: bool,
    pub width: u32,
}

/// Commands sent from the Iced app to a viewer window.
pub enum ViewerCommand {
    LoadImage { source: ImageSource },
    LoadPdf { path: PathBuf, mode: PdfMode, initial_page: Option<u32> },
    PdfGotoPage { page: u32 },
    PdfSearch { query: String, highlight_all: bool },
    PdfSwitchMode { mode: PdfMode },
    AddOverlay(Overlay),
    RemoveOverlay { id: String },
    ClearOverlays { group: Option<String> },
    NavigateTo { region: Region, zoom: Option<f64> },
    HighlightRegion { region: Region, color: String, duration_ms: Option<u64> },
    SetDrawingMode { enabled: bool, style: OverlayStyle, group: Option<String> },
    LoadTable { columns: Vec<TableColumn>, rows: Vec<TableRow>, config: TableConfig },
    UpdateTableData { rows: Vec<TableRow> },
    SetTableSelection { row_ids: Vec<String> },
    SetTheme { tokens: HashMap<String, String> },
    SetColumnVisibility { column_id: String, visible: bool },
}

/// Events sent from a viewer window back to the Iced app.
pub enum ViewerEvent {
    Ready,
    ImageLoaded { width: u32, height: u32 },
    OverlayClicked { id: String, data: Option<serde_json::Value> },
    RegionSelected { region: Region },
    ViewportChanged { bounds: Region, zoom: f64 },
    OverlayCreated { id: String, geometry: OverlayGeometry },
    OverlayDeleted { id: String },
    PdfLoaded { page_count: u32, has_text: bool },
    PdfPageChanged { page: u32, total_pages: u32 },
    PdfTextSelected { text: String, page: u32, bounds: Region },
    PdfSearchResult { matches: u32, current: u32 },
    ModeSwitched { mode: PdfMode },
    TableReady { row_count: u32, column_count: u32 },
    TableRowClicked { row_id: String },
    TableRowDoubleClicked { row_id: String },
    TableCellEdited { row_id: String, column_id: String, old_value: String, new_value: String },
    TableSelectionChanged { row_ids: Vec<String> },
    TableSortChanged { column_id: String, ascending: bool },
    TableFilterChanged { column_id: String, value: String },
    TableColumnsChanged { columns: Vec<TableColumnState> },
    Error { message: String },
}
```

### vitrine-window

```rust
/// The GUI-thread side of a viewer webview.
///
/// Holds the `wry::WebView` and a command receiver. **Not `Send`** — must
/// remain on the thread that created it (the platform GUI thread).
/// Created by `ViewerWindow::new()`, which also returns a `ViewerHandle`.
pub struct ViewerWindow { /* ... */ }

impl ViewerWindow {
    /// Attach a webview to an existing window and set up IPC channels.
    ///
    /// `window` must implement `HasWindowHandle` from `raw-window-handle 0.6`
    /// (satisfied by tao, winit, or any compatible windowing library).
    /// `server_port` is the port of the running local server.
    ///
    /// Returns `(ViewerWindow, ViewerHandle)`: the GUI-thread component
    /// and a thread-safe handle for cross-thread communication.
    pub fn new<W: HasWindowHandle>(
        window: &W,
        config: &ViewerConfig,
        server_port: u16,
    ) -> Result<(Self, ViewerHandle), WindowError>;

    /// Execute all pending commands queued by `ViewerHandle::send()`.
    ///
    /// Must be called on the GUI thread, typically inside the platform
    /// event loop callback.
    pub fn process_commands(&self);
}

/// Thread-safe handle for sending commands to and receiving events from
/// a `ViewerWindow`. `Send + Sync` — can be moved to any thread.
pub struct ViewerHandle { /* ... */ }

impl ViewerHandle {
    /// Send a command to the viewer's JavaScript layer.
    ///
    /// Serializes the command to JSON and queues it for execution by
    /// `ViewerWindow::process_commands()`. Non-blocking.
    pub fn send(&self, command: ViewerCommand) -> Result<(), WindowError>;

    /// Drain all pending events from the viewer.
    ///
    /// Returns events that have arrived since the last call. Non-blocking;
    /// returns an empty Vec if no events are pending.
    pub fn poll_events(&self) -> Vec<ViewerEvent>;

    /// Mark this handle as closed, dropping the command sender.
    pub fn close(self);
}

/// A child NSView embedded within an existing window's content view.
///
/// Unlike `NativeWindow` which creates a standalone NSWindow, `EmbeddedView`
/// creates a bare NSView and adds it as a subview of the parent window's
/// content view. The webview renders inside this child view.
pub struct EmbeddedView { /* ... */ }

impl EmbeddedView {
    /// Create an embedded view as a child of the given window.
    ///
    /// The child view is created at `(x, y)` relative to the parent's
    /// content view origin with the given dimensions.
    pub fn new(
        parent_handle: &impl HasWindowHandle,
        x: i32, y: i32,
        width: u32, height: u32,
    ) -> Result<Self, WindowError>;

    /// Reposition and resize the embedded view within its parent.
    pub fn set_frame(&self, x: i32, y: i32, width: u32, height: u32);

    /// Show or hide the embedded view.
    pub fn set_hidden(&self, hidden: bool);
}

/// Errors from viewer window operations.
pub enum WindowError {
    /// The native webview could not be created.
    WebviewCreation(String),
    /// The window has already been closed.
    Closed,
    /// Failed to serialize a command to JSON.
    Serialization(serde_json::Error),
    /// The JavaScript evaluate_script call failed.
    ScriptEvaluation(String),
}
```

### vitrine-server

```rust
/// A running localhost HTTP server that serves IIIF tiles, rasterized
/// PDF pages, raw image files, and bundled JS/CSS assets.
///
/// Binds to `127.0.0.1` on a random available port. All tile generation
/// and PDF rasterization happen inside this server; callers interact
/// only through `start()`, `port()`, and `register_*` methods.
pub struct LocalServer { /* ... */ }

impl LocalServer {
    /// Start the local server on a background async task.
    ///
    /// Binds to `127.0.0.1:0` and begins accepting requests. The cache
    /// directory is created if it does not exist. Returns `Err` if the
    /// port cannot be bound or the cache directory is not writable.
    pub async fn start(cache_dir: PathBuf) -> Result<Self, ServerError>;

    /// The port the server is listening on.
    pub fn port(&self) -> u16;

    /// Register a local image file for IIIF tile serving.
    ///
    /// Returns the identifier that can be used to construct the
    /// `info.json` URL (`http://127.0.0.1:{port}/{identifier}/info.json`).
    /// Tiles are generated lazily on first request and cached to disk.
    pub fn register_image(&self, path: &Path) -> Result<String, ServerError>;

    /// Register a PDF for rasterized page serving.
    ///
    /// Extracts page count and dimensions. Each page becomes a separate
    /// IIIF tile source. Returns metadata including per-page identifiers
    /// and the text-detection heuristic result (born-digital vs scanned).
    pub fn register_pdf(&self, path: &Path, dpi: u32) -> Result<PdfRegistration, ServerError>;

    /// Shut down the server and release the port.
    pub async fn shutdown(self);
}

/// Metadata returned after registering a PDF for rasterized serving.
pub struct PdfRegistration {
    /// Number of pages in the PDF.
    pub page_count: u32,
    /// Whether the text-detection heuristic found substantial text content.
    pub has_text: bool,
    /// Per-page IIIF identifiers, indexed by page number (0-based).
    pub page_identifiers: Vec<String>,
}

/// Errors from server operations.
pub enum ServerError {
    /// Failed to bind to a local port.
    Bind(std::io::Error),
    /// The cache directory could not be created or is not writable.
    CacheDir(std::io::Error),
    /// The image file could not be read or decoded.
    ImageDecode { path: PathBuf, source: Box<dyn std::error::Error + Send + Sync> },
    /// The PDF could not be opened or rasterized.
    PdfProcessing { path: PathBuf, source: Box<dyn std::error::Error + Send + Sync> },
}
```

### vitrine (facade)

```rust
/// Top-level manager that coordinates viewer windows and the local server.
///
/// This is the primary entry point for Iced applications. It owns the
/// local server and all open viewer windows, routing commands by `ViewerId`
/// and collecting events tagged with their source window.
pub struct ViewerManager { /* ... */ }

impl ViewerManager {
    /// Start the local HTTP server and prepare for opening viewer windows.
    ///
    /// Creates a dedicated tokio runtime for the server, starts it on
    /// `127.0.0.1` with an OS-assigned port, and initializes the platform
    /// event loop for native window creation. Synchronous — safe to call
    /// from an Iced update handler.
    ///
    /// Returns `Err` if the local server cannot start.
    pub fn new(config: ServerConfig) -> Result<Self, VitrineError>;

    /// Open a new viewer window and return its unique identifier.
    ///
    /// The window is ready to receive commands once a `ViewerEvent::Ready`
    /// event is emitted. Returns `Err` if the window cannot be created.
    pub fn open(&mut self, config: ViewerConfig) -> Result<ViewerId, VitrineError>;

    /// Send a command to a specific viewer window.
    ///
    /// Returns `Err` if the viewer ID is unknown or the window has been closed.
    pub fn send(&self, id: ViewerId, command: ViewerCommand) -> Result<(), VitrineError>;

    /// Drain all pending events from all viewer windows.
    ///
    /// Each event is paired with the `ViewerId` of the window that produced it.
    /// Non-blocking; returns an empty Vec if no events are pending.
    pub fn poll_events(&self) -> Vec<(ViewerId, ViewerEvent)>;

    /// Close a specific viewer window.
    ///
    /// Returns `Err` if the viewer ID is unknown.
    pub fn close(&mut self, id: ViewerId) -> Result<(), VitrineError>;

    /// Shut down the viewer subsystem: close all windows and stop the server.
    /// Synchronous — blocks on the internal runtime to stop the server.
    pub fn shutdown(self);

    /// The port the local HTTP server is listening on.
    pub fn server_port(&self) -> u16;

    /// Reposition an open viewer window on screen.
    ///
    /// Coordinates use the platform's native coordinate system (macOS:
    /// bottom-left origin). Returns `Err(UnknownViewer)` if the viewer
    /// ID does not correspond to an open window.
    pub fn set_window_position(&mut self, id: ViewerId, x: i32, y: i32) -> Result<(), VitrineError>;

    /// Resize an open viewer window's content area.
    ///
    /// Returns `Err(UnknownViewer)` if the viewer ID does not correspond
    /// to an open window.
    pub fn set_window_size(&mut self, id: ViewerId, width: u32, height: u32) -> Result<(), VitrineError>;

    /// Open a viewer embedded as a child view within an existing window.
    ///
    /// The webview renders inside the host window. Returns the same ViewerId
    /// used for commands and events — all ViewerCommand/ViewerEvent types
    /// work identically for embedded and standalone viewers.
    pub fn open_embedded<W: HasWindowHandle>(
        &mut self, parent: &W, config: ViewerConfig,
    ) -> Result<ViewerId, VitrineError>;

    /// Reposition and resize an embedded viewer within its parent window.
    ///
    /// No-op if the viewer was opened with `open()` (standalone).
    pub fn set_embedded_frame(
        &mut self, id: ViewerId,
        x: i32, y: i32, width: u32, height: u32,
    ) -> Result<(), VitrineError>;

    /// Show or hide an embedded viewer.
    ///
    /// No-op if the viewer was opened with `open()` (standalone).
    pub fn set_embedded_hidden(
        &mut self, id: ViewerId, hidden: bool,
    ) -> Result<(), VitrineError>;
}

/// Errors from the Vitrine facade.
pub enum VitrineError {
    /// The local server failed to start or encountered an error.
    Server(ServerError),
    /// A viewer window could not be created or has been closed.
    Window(WindowError),
    /// The specified ViewerId does not correspond to an open window.
    UnknownViewer(ViewerId),
    /// The internal async runtime could not be created.
    Runtime(std::io::Error),
}
```

---

## Information Hiding Inventory

| Crate | Hides |
|---|---|
| vitrine-types | Serde serialization attributes, JSON field naming conventions, coordinate normalization invariants (0.0–1.0 range enforcement), enum tag format for IPC wire protocol, table column type mapping to AG Grid filter identifiers, TableColumnState as a snapshot type decoupled from AG Grid's internal column state representation |
| vitrine-window | Wry webview creation and platform-specific configuration (WebKit vs WebView2 vs WebKitGTK), command queuing and script evaluation via `process_commands()`, HTML/JS/CSS asset embedding and injection, IPC message deserialization from `postMessage`, JavaScript `handleCommand` dispatch protocol, coordinate conversion between normalized and OpenSeadragon viewport systems, drawing mode state machine (gesture tracking, minimum-size filtering, overlay creation, id generation), overlay deletion mechanics (right-click hit testing, keyboard shortcut handling, selected-overlay tracking), CSS custom property application via `SetTheme` (DOM `setProperty` calls, body background synchronization, `var(--pf-*, fallback)` cascade to AG Grid, metadata panel, controls panel, and status bar), embedded view lifecycle (NSView creation, subview attachment, frame repositioning, visibility toggling, cleanup via `removeFromSuperview`). The library does **not** own or create an event loop — the caller provides a window handle via `raw-window-handle` and drives the event loop. |
| vitrine-server | Axum server setup and routing, IIIF Image API 3.0 parameter parsing (`region`, `size`, `rotation`, `quality`, `format`), on-the-fly tile extraction and resizing via the `image` crate, tile pyramid generation and disk cache layout (hash-based directory naming, scale levels, tile grid), PDF rasterization via MuPDF/pdfium FFI, PDF text-extraction heuristic for born-digital vs scanned detection, cache invalidation via source-file hashing, AG Grid Community JS vendoring and asset serving |
| vitrine | Coordination between the local server and viewer windows (passing the server port at window creation), `ViewerId` allocation and routing, lifecycle ordering (server starts before windows open, windows close before server shuts down), aggregation of per-window event channels into a single polling interface, `ViewerHost` enum abstracting standalone windows vs embedded views (callers use the same `ViewerId` for both) |

Note: `vitrine-types` is the shallowest crate. Its existence is justified by the dependency graph (it breaks a cycle between `vitrine-window` and `vitrine-server`), not by depth.

---

## ADR-001: Four crates instead of fewer or more

**Context:** The SPEC describes four areas of complexity: shared types, webview window management, local HTTP serving/image processing, and a facade for Iced apps. These could be collapsed into fewer crates (one or two) or split further (e.g., separate crates for tile generation, PDF rasterization, IIIF endpoint handling).

**Decision:** Four crates: `vitrine-types`, `vitrine-window`, `vitrine-server`, `vitrine`.

**Consequences:** The `vitrine-window` and `vitrine-server` crates have completely disjoint heavy dependencies (`wry` vs `axum`/`image`/`mupdf`), so separating them keeps compile times lower and allows `vitrine-server` to be optional (remote-IIIF-only apps don't need it). The cost is an additional crate boundary and the need for `vitrine-types` to exist as a shared vocabulary crate — `vitrine-types` is shallow by design, justified by the dependency graph rather than by depth. Splitting `vitrine-server` further (e.g., tiles vs PDF vs HTTP) was rejected because all three concerns share the same axum server instance and the same cache directory — separating them would create artificial boundaries that require re-assembling at the server level.

## ADR-002: No `bin` crate in the workspace

**Context:** The write-architecture skill requires exactly one `bin` crate. Vitrine is a library consumed by Iced applications (SPEC §1, §4.1) — there is no CLI, no standalone binary.

**Decision:** The workspace contains only `lib` crates. The `examples/basic_viewer.rs` example binary serves as the build-validation and integration-test harness but is not a workspace member `bin` crate.

**Consequences:** Consuming Iced apps depend on `vitrine` as a library and own their own `main()`. This means Vitrine has no standalone demo that can be `cargo install`ed — a user must write a minimal Iced app to try it. This is acceptable because the SPEC explicitly excludes a standalone application (§4.1), and the example binary fills the demo role during development.

## ADR-003: Webview communicates with local server over HTTP, not Rust function calls

**Context:** The wry webview needs tiles, rasterized PDF pages, and JS/CSS assets. These could be served by the local HTTP server (the webview fetches them as URLs) or injected directly from Rust into the webview via `evaluate_script()` or custom protocol handlers.

**Decision:** The webview fetches all content from the local HTTP server over `http://127.0.0.1:{port}/...`. The only Rust→JS path is `evaluate_script()` for IPC commands.

**Consequences:** OpenSeadragon and PDF.js work unmodified — they expect to fetch tiles and assets via HTTP, which is exactly what they get. No custom protocol handler is needed, avoiding platform-specific webview quirks. The cost is that the local server must be running before any content can display, and there's a localhost network hop for every tile fetch. This is negligible for local requests and avoids the complexity of wry custom protocols, which have different behavior across WebKit, WebView2, and WebKitGTK (SPEC Risk 2). It also means `vitrine-window` has no dependency on `vitrine-server` — they communicate only through HTTP, which is the cleanest possible boundary.

## ADR-004: Normalized coordinates (0.0–1.0) as the sole public coordinate system

**Context:** SPEC §7.7 mandates normalized coordinates in the public API. OpenSeadragon uses a viewport coordinate system where width = 1.0 and height = aspect ratio. PDF.js uses PDF page points. Pixel coordinates exist at the tile level.

**Decision:** All public Rust types (`Region`, `OverlayGeometry`, `ViewerEvent` bounds) use normalized 0.0–1.0 coordinates for both axes, origin top-left. All conversion to/from OpenSeadragon viewport coordinates and PDF page coordinates happens inside `bridge.js` in the webview.

**Consequences:** The Iced app never needs to know the image's pixel dimensions or aspect ratio to position overlays or interpret click coordinates — everything is resolution-independent. The cost is that `bridge.js` must perform coordinate conversion correctly for every overlay operation and every event, and the conversion formulas differ between OpenSeadragon mode and PDF.js mode. A bug in `bridge.js` coordinate math would cause overlays to render in wrong positions. This risk is contained entirely in one file (SPEC Risk 3 mitigation) and is testable via coordinate round-trip validation.

## ADR-005: Lazy tile generation with hash-based disk cache

**Context:** Large images (50+ megapixels) and multi-page PDFs require tile pyramids for performant deep zoom. Tiles could be generated eagerly at registration time, lazily on first HTTP request, or on-demand without caching.

**Decision:** Tiles are generated lazily on first request and cached to disk in a directory keyed by the source file's content hash. No eager pre-generation in v1 (SPEC §4.7).

**Consequences:** First-view latency is higher for large images — the first tile request triggers pyramid generation. Subsequent views are fast. Hash-based directory naming means changed source files automatically get fresh caches (no invalidation logic needed), but unchanged files with different paths share no cache (each path gets its own hash). The cost of lazy generation is visible first-load delay; the benefit is no background task queue, no progress reporting, and no cancellation logic — significant complexity avoided in v1. The cache can grow unbounded on disk; v1 does not implement cache eviction (SPEC Risk 5), which is acceptable for a single-user desktop application.

## ADR-006: MuPDF for PDF rasterization with pdfium as fallback option

**Context:** SPEC Risk 4 identifies MuPDF Rust bindings as a build-complexity risk. PDF rasterization is needed for scanned-manuscript PDFs displayed through OpenSeadragon. Alternatives include `pdfium-render` (Chrome's PDF engine) and `poppler` bindings.

**Decision:** Use `mupdf` (via Rust bindings) as the primary PDF rasterization and text-extraction backend. The rasterization interface in `vitrine-server` is a concrete function signature (`register_pdf`), not a trait, but the MuPDF dependency is isolated to `vitrine-server` internals. If MuPDF bindings prove problematic, swap to `pdfium-render` by changing only `vitrine-server/src/pdf.rs`.

**Consequences:** MuPDF is fast and produces high-quality output. The cost is a C library dependency that must compile on all three platforms (macOS, Windows, Linux). If the C build fails on a platform, the fallback is `pdfium-render`, which has prebuilt binaries but a different API. Because PDF rasterization is Phase 2 work (after the core architecture is validated), this risk is deferred to the point where the rest of the system is known-working. No other crate is affected by a backend swap.

## ADR-007: Localhost-only server binding

**Context:** SPEC §7.3 requires the server to bind only to `127.0.0.1`. The server serves local files (potentially sensitive manuscript images and documents) to the local webview.

**Decision:** Hard-code the bind address to `127.0.0.1:0`. No configuration option to change this.

**Consequences:** The server is never network-accessible, eliminating an entire class of security concerns (unauthorized access to local files, CORS configuration, authentication). The cost is that the viewer cannot be accessed from another machine — but this is a desktop application serving a local webview, so remote access is not a use case. Making this non-configurable (no "bind address" in `ViewerConfig`) means it cannot be accidentally changed to `0.0.0.0`.

---

## ADR-008: Library does not own the event loop (raw-window-handle approach)

**Context:** On macOS, the tao `EventLoop` must be created on the main thread. Session 3's design spawned the event loop on a background thread, which crashes on macOS. Additionally, Session 5 will integrate with Iced, which runs its own winit event loop on main — two event loops cannot coexist on the same thread.

**Decision:** `vitrine-window` does not create or own an event loop. `ViewerWindow::new()` accepts any `&impl HasWindowHandle` (from `raw-window-handle 0.6`) and attaches a `wry::WebView` to the caller's window. The caller creates the window and drives the event loop. A separate `ViewerHandle` struct provides thread-safe command/event channels.

**Alternatives considered:** (A) This approach — library is event-loop-agnostic. (B) Library requires a `tao::EventLoopProxy` and the caller runs tao's event loop on main — rejected because it couples the library to tao and complicates Iced integration.

**Consequences:** The library works with any windowing library (tao, winit, SDL2) that implements `raw-window-handle 0.6`. The caller is responsible for calling `ViewerWindow::process_commands()` inside their event loop to flush queued commands. `tao` moves from a library dependency to a dev-dependency (used only in the example binary). The cost is a two-struct API (`ViewerWindow` + `ViewerHandle`) instead of a single handle, because `wry::WebView` is not `Send`.

## ADR-009: AG Grid Community for table rendering

**Context:** Vitrine needs a fourth rendering mode for tabular data alongside images, interactive PDF, and rasterized PDF. Options include building a custom HTML table renderer, using a lightweight table library, or using a full-featured data grid.

**Decision:** Use AG Grid Community v35.2.1 (MIT license), vendored as a single minified JS file embedded via `include_str!` in `vitrine-server`. AG Grid handles virtual scrolling, sorting, filtering, column resizing, and row selection out of the box.

**Alternatives considered:** (A) Custom HTML `<table>` — rejected because virtual scrolling for large datasets, sortable/filterable columns, and column resizing would require substantial custom JavaScript (effectively reimplementing a data grid). (B) A lighter library (e.g., Tabulator) — AG Grid Community is the industry standard with excellent documentation, and the MIT license is compatible.

**Consequences:** AG Grid's minified JS (~1.5MB) is embedded in the binary, consistent with OpenSeadragon and PDF.js. The `LoadTable` command maps Vitrine's `TableColumn`/`TableRow` types to AG Grid's `columnDefs`/`rowData` format in `bridge.js`. AG Grid's internal row identity uses a `_rowId` field derived from `TableRow::id` — this is an implementation detail hidden from the Rust API. Inline editing event wiring is deferred; the `editable` flag is passed through to AG Grid column defs but `onCellValueChanged` is not connected in v1.

---

## Design Checklist Audit

Checklist from `livery/standards/ousterhout.md` Part III, applied to the architecture defined above.

### Before writing implementation

- [x] **Can you state in one sentence what complexity each module hides?** Every crate has a one-sentence responsibility and a detailed hiding inventory. `vitrine-types` is shallow by design, justified by the dependency graph (ADR-001).
- [x] **Have you designed at least two alternative interfaces?** Key alternatives recorded in ADRs: four crates vs fewer/more (ADR-001), HTTP vs custom protocols (ADR-003), lazy vs eager tile generation (ADR-005), MuPDF vs pdfium (ADR-006).
- [x] **Is every public item truly public — does it have at least two callers?** Every type in `vitrine-types` is used by both `vitrine-window` and `vitrine-server`. The public APIs of `vitrine-window` and `vitrine-server` are called by `vitrine`. The facade's public API is called by consuming Iced applications.
- [x] **Are there any error conditions that could be eliminated by type constraints?** `ViewerId` is a newtype preventing misuse as a raw integer. `PdfMode` and `OverlayGeometry` are enums making invalid states unrepresentable. A `NormalizedF64` newtype for coordinates was considered and rejected — the 0.0–1.0 invariant is soft (values are clamped in `bridge.js`), and the newtype would add friction without meaningful safety improvement.

### After writing implementation

- [x] **Does any public function leak internal types or structures?** No. `ViewerWindow` hides wry types. `LocalServer` hides axum types. Error types wrap internal errors as `String` or `Box<dyn Error>`.
- [x] **Does every function do one thing, describable without "and"?** Yes. Every public function in the API stubs has a single-purpose description.
- [x] **Is there any repeated logic that belongs in a new method?** No. JSON serialization/dispatch is handled once in `ViewerWindow::send`. Event deserialization happens once in the IPC handler.
- [x] **Does any module have temporal decomposition?** No. Tile generation stages (read, extract, resize, encode, cache) all live inside `vitrine-server` as internal functions, not separate modules.
- [x] **Are there any pass-through methods?** No. `ViewerManager::send` adds ID validation and routing. `ViewerManager::poll_events` aggregates across windows and tags with `ViewerId`. These are coordination methods, not forwarding methods.
- [x] **Are there any conjoined methods that require a call sequence?** The only sequence (`init` → `open` → `send`) is enforced by ownership: `init` returns `ViewerManager`, `open` returns `ViewerId`, `send` requires `ViewerId`. The type system prevents misuse.

### Documentation

- [x] **Do doc comments describe contracts, not implementations?** Yes. All doc comments specify what is guaranteed, not how it is achieved internally.
- [x] **Does every public item have a doc comment that adds information beyond the name?** Yes. The weakest is `ViewerWindow::close` — but "release its resources" adds the synchronous cleanup guarantee.
- [x] **Are non-obvious decisions explained with comments that say why, not what?** At the architecture level, all decisions are recorded in ADRs with rationale. Implementation-level "why" comments will be written during coding.
