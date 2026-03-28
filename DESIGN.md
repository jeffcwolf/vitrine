# Vitrine: IIIF Image & Document Viewer for Iced Applications

*A glass surface through which you examine things carefully.*

## Overview

A standalone document and image viewer window built on **wry**, **OpenSeadragon**, and **PDF.js**, designed to be launched from an Iced desktop application. Vitrine runs as a separate native window, communicating with the host Iced app over a Rust channel-based IPC bridge. It can display images from remote IIIF repositories, a local IIIF image server, plain local image files, and PDF documents.

The viewer operates in three rendering modes, selected automatically based on content type:

1. **Image mode** (OpenSeadragon): Deep-zoom tiled viewing for raster images and IIIF endpoints, with annotation overlays.
2. **PDF interactive mode** (PDF.js): Full PDF rendering with text selection, search, form interaction, and page navigation.
3. **PDF rasterized mode** (OpenSeadragon via server-side rasterization): PDF pages converted to images and displayed through OpenSeadragon, enabling the full overlay and comparison system. Best for scanned manuscripts in PDF containers.

This viewer is a general-purpose component. While designed initially for a manuscript matching tool, it is reusable across any Iced application that needs a high-quality image/document viewer with annotation overlays.

---

## Workspace Structure

Vitrine is a Cargo workspace with four crates, designed for clean separation of concerns and minimal dependency footprint for consuming applications.

```
vitrine/
├── Cargo.toml                  # Workspace root
├── LICENSE
├── README.md
│
├── vitrine/                    # Facade crate — the public API
│   ├── Cargo.toml              #   re-exports everything, this is what apps depend on
│   └── src/
│       └── lib.rs              #   ViewerManager, convenience constructors
│
├── vitrine-window/             # The wry webview window lifecycle
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs
│       ├── window.rs           #   wry window creation, positioning, lifecycle
│       └── ipc.rs              #   command/event serialization, JS dispatch
│
├── vitrine-server/             # Local HTTP server (IIIF tiles + PDF + assets)
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs
│       ├── server.rs           #   axum server setup, routing
│       ├── iiif.rs             #   IIIF Image API endpoint handlers
│       ├── tiles.rs            #   tile pyramid generation and cache management
│       ├── pdf.rs              #   PDF rasterization, page extraction, metadata
│       └── assets.rs           #   serving bundled JS/CSS assets
│
├── vitrine-types/              # Shared types across all crates
│   ├── Cargo.toml
│   └── src/
│       └── lib.rs              #   Overlay, Region, ImageSource, PdfMode,
│                               #   ViewerCommand, ViewerEvent, ViewerConfig
│
└── assets/                     # Vendored JS/CSS, embedded at compile time
    ├── viewer.html             #   Main viewer page with IPC bridge + renderer switching
    ├── viewer.css              #   Viewer styles (both modes)
    ├── bridge.js               #   IPC bridge (shared by both renderers)
    ├── openseadragon/
    │   ├── openseadragon.min.js
    │   └── images/             #   OSD navigation button sprites
    ├── pdfjs/
    │   ├── pdf.min.js          #   PDF.js core library
    │   ├── pdf.worker.min.js   #   PDF.js web worker
    │   └── pdf_viewer.min.css  #   PDF.js default viewer styles
    └── plugins/
        ├── osd-canvas-overlay.min.js
        ├── annotorious.min.js  #   optional
        └── annotorious.min.css #   optional
```

### Crate Responsibilities

| Crate | Dependencies | Role |
|---|---|---|
| **vitrine-types** | `serde`, `serde_json` | Shared vocabulary: commands, events, overlays, regions, config types. Compiles fast, no heavy dependencies. |
| **vitrine-window** | `wry`, `vitrine-types` | wry webview lifecycle. Creates windows, manages IPC, embeds HTML/JS assets at compile time. |
| **vitrine-server** | `axum`, `tokio`, `image`, `mupdf`, `vitrine-types` | Local HTTP server for IIIF tile serving, PDF rasterization, and asset delivery. Optional — not needed if only viewing remote IIIF content. |
| **vitrine** | Re-exports all of the above | Facade crate. Provides `ViewerManager` that ties window + server together. This is what Iced apps depend on. |

### Usage from an Iced Application

```toml
# App's Cargo.toml
[dependencies]
iced = "0.14"
vitrine = "0.1"
```

No direct contact with wry, axum, or JavaScript. The app creates a `ViewerManager`, opens viewer windows, sends commands, and receives events through Iced's subscription system.

---

## Architecture

```
┌─────────────────────────────┐       channels        ┌──────────────────────────────────┐
│        Iced Application     │◄─────────────────────► │       Viewer Window (wry)        │
│                             │   ViewerCommand ──►    │                                  │
│  - Cluster browser          │   ◄── ViewerEvent      │  ┌────────────┐ ┌─────────────┐  │
│  - Metadata editor          │                        │  │OpenSeadragon│ │   PDF.js    │  │
│  - Match results            │                        │  │+ Overlays   │ │+ Text/Search│  │
│  - Analysis controls        │                        │  └────────────┘ └─────────────┘  │
│                             │                        │    (images,       (interactive    │
│                             │                        │     IIIF,          PDF viewing)   │
│                             │                        │     rasterized                    │
│                             │                        │     PDFs)                         │
└─────────────────────────────┘                        └──────────┬───────────────────────┘
                                                                  │ requests
                                                     ┌────────────┼────────────────┐
                                                     │            │                │
                                              ┌──────▼─────┐ ┌───▼──────┐  ┌──────▼──────┐
                                              │ Remote IIIF│ │ Local    │  │ Direct file │
                                              │ Endpoints  │ │ IIIF Srv │  │ (images +   │
                                              │            │ │ + PDF    │  │  PDFs)      │
                                              │            │ │ rasterize│  │             │
                                              └────────────┘ └──────────┘  └─────────────┘
```

### Component Responsibilities

| Component | Role |
|---|---|
| **Iced app** | Owns all application state. Sends commands to viewer (load image/PDF, add overlay, navigate). Receives events (user clicks, region selections, text selections). |
| **Viewer window** | Pure display surface. Renders images and PDFs with overlays. Forwards user interactions to Iced app. Holds no authoritative state. Switches between OpenSeadragon and PDF.js renderers based on content type. |
| **Local IIIF server** | Lightweight HTTP server serving tiles from local image files in IIIF Image API format. Also handles PDF rasterization (converting PDF pages to tile pyramids on demand). Serves bundled JS/CSS assets. Runs on localhost, random port. |
| **Remote IIIF endpoints** | Third-party institutional servers (BnF, British Library, etc). OpenSeadragon talks to them directly via standard IIIF Image API. |

---

## Content Sources

### 1. Remote IIIF Images

The viewer accepts any IIIF Image API endpoint URL. OpenSeadragon handles all tile fetching, zoom levels, and caching natively.

**Input:** A IIIF Image API `info.json` URL, e.g.:
```
https://gallica.bnf.fr/iiif/ark:/12148/btv1b84259980/f1/info.json
```

OpenSeadragon is initialized with:
```javascript
viewer.open({
  type: 'image',
  url: infoJsonUrl  // OpenSeadragon auto-detects IIIF
});
```

### 2. Local Images via Local IIIF Server

For images on the scholar's disk (TIFF, JPEG, PNG), the Iced app runs a minimal IIIF-compliant HTTP server on `127.0.0.1` at a random available port.

**Tile serving flow:**
1. Scholar adds a local folder of images to their project.
2. Iced app generates `info.json` descriptors for each image (dimensions, tile sizes, scale factors).
3. Local server handles IIIF Image API requests: `/{identifier}/{region}/{size}/{rotation}/{quality}.{format}`
4. OpenSeadragon requests tiles from `http://127.0.0.1:{port}/...` identically to how it would from a remote server.

**Supported input formats:** TIFF, JPEG, PNG, JPEG2000 (via the `image` crate, with `image2000` or delegating to a decoder).

**Tile generation strategy:**
- On first access, generate a multi-resolution image pyramid (DZI or IIIF layout) and cache tiles to disk in a `.cache/` directory alongside the source images.
- Subsequent requests serve pre-generated tiles directly.
- Use `libvips` (via Rust bindings) for pyramid generation — it handles 100+ megapixel images in streaming mode without loading the entire image into memory.

### 3. Direct Local Files (Simple Mode)

For quick viewing of single images without IIIF overhead, OpenSeadragon can open a plain image URL:

```javascript
viewer.open({
  type: 'image',
  url: 'http://127.0.0.1:{port}/raw/{filename}'
});
```

The local server serves the file directly. This works for images up to ~20 megapixels. Beyond that, performance degrades and the IIIF tiled path should be used.

### 4. PDF — Interactive Mode (PDF.js)

For PDFs where the scholar needs text interaction — selecting text, searching, navigating by page, viewing embedded metadata, filling forms — the viewer switches from OpenSeadragon to PDF.js.

**When to use:** Born-digital PDFs, PDFs with OCR text layers, any PDF where text access matters.

**Input:** A local file path or URL. The local server serves the PDF file directly, and PDF.js renders it client-side in the webview.

```javascript
// JS side — viewer switches renderer
function loadPdf(url, options) {
    hideOpenSeadragon();
    showPdfViewer();
    pdfjsLib.getDocument(url).promise.then(doc => {
        // render pages, enable text layer, search
    });
}
```

PDF.js supports:
- Page-by-page rendering with smooth scrolling
- Text layer overlay (selectable, searchable text)
- Thumbnail sidebar for page navigation
- Zoom and fit-to-width/fit-to-page
- Annotation display (PDF annotations, not IIIF annotations)
- Print support via the browser engine

**Overlays in PDF mode:** PDF.js has its own annotation layer. Custom overlays from the Iced app (feature detections, highlights) are rendered as absolutely-positioned DOM elements over the PDF canvas, positioned using PDF page coordinates. The IPC bridge translates between the Iced app's normalized coordinate system and PDF.js page coordinates.

### 5. PDF — Rasterized Mode (OpenSeadragon)

For scanned manuscripts packaged as PDFs — which are just raster images in a PDF container — the Iced app rasterizes each page server-side and serves the resulting images through the same IIIF tile pipeline used for local images.

**When to use:** Scanned documents, manuscript facsimiles, any PDF where the content is primarily images. This mode enables the full overlay system, side-by-side comparison, and synchronized navigation — features that PDF.js doesn't support.

**Rasterization flow:**
1. Iced app receives a PDF file path.
2. Rust backend extracts page count and dimensions using `mupdf` or `pdfium` bindings.
3. Each page is rasterized to a high-resolution image (default 300 DPI, configurable).
4. Rasterized pages are fed into the tile pyramid generator, same as any local image.
5. OpenSeadragon displays the tiles via the local IIIF server, with full overlay support.

```rust
// Pseudocode
pub fn rasterize_pdf(path: &Path, dpi: u32) -> Vec<RasterizedPage> {
    let doc = mupdf::Document::open(path)?;
    (0..doc.page_count())
        .map(|i| {
            let page = doc.load_page(i)?;
            let pixmap = page.to_pixmap(dpi)?;
            RasterizedPage {
                page_number: i,
                image: pixmap.to_image(),
                width_px: pixmap.width(),
                height_px: pixmap.height(),
            }
        })
        .collect()
}
```

**Multi-page handling:** A PDF with N pages produces N separate images, each served as its own IIIF endpoint. The viewer can display them individually or as a sequence. The Iced app tracks the mapping between PDF page numbers and IIIF identifiers.

**Caching:** Rasterized pages and their tile pyramids are cached alongside the PDF:

```
project_dir/
  .tile_cache/
    {pdf_hash}/
      page_001/
        info.json
        0/
          0_0.jpg
          ...
      page_002/
        ...
```

### Mode Selection Logic

The Iced app decides which mode to use based on content type and can be overridden by the scholar:

| Content | Default Mode | Alternative |
|---|---|---|
| IIIF endpoint | Image (OSD) | — |
| Local TIFF/JPEG/PNG | Image (OSD) | — |
| PDF (born-digital, has text) | PDF interactive (PDF.js) | PDF rasterized (OSD) |
| PDF (scanned/image-only) | PDF rasterized (OSD) | PDF interactive (PDF.js) |
| PDF (unknown) | PDF interactive (PDF.js) | Scholar can switch to rasterized |

**Auto-detection heuristic for PDF type:** Open the PDF, check the first few pages for extractable text. If text content is substantial (above a character-count threshold), default to interactive mode. If pages are primarily images with little or no text, default to rasterized mode. The scholar can always switch via a toggle in the viewer.

---

## Local IIIF Image & PDF Server

### Specification

A minimal Rust HTTP server implementing a subset of the [IIIF Image API 3.0](https://iiif.io/api/image/3.0/).

**Endpoints:**

| Route | Purpose |
|---|---|
| `GET /{identifier}/info.json` | Image information descriptor |
| `GET /{identifier}/{region}/{size}/{rotation}/{quality}.{format}` | Tile/region request |
| `GET /raw/{filename}` | Direct file serving (images and PDFs) |
| `GET /pdf/{pdf_id}/page/{n}/info.json` | Info descriptor for a rasterized PDF page |
| `GET /pdf/{pdf_id}/page/{n}/{region}/{size}/{rotation}/{quality}.{format}` | Tile request for rasterized PDF page |
| `GET /pdf/{pdf_id}/metadata` | PDF metadata (page count, dimensions, has-text flags) |
| `GET /assets/{filename}` | Bundled JS/CSS assets (OpenSeadragon, PDF.js, etc.) |
| `GET /health` | Health check |

**IIIF Parameters (supported subset):**

| Parameter | Supported Values |
|---|---|
| `region` | `full`, `square`, `x,y,w,h`, `pct:x,y,w,h` |
| `size` | `max`, `w,`, `,h`, `w,h`, `pct:n` |
| `rotation` | `0` (others optional) |
| `quality` | `default`, `color`, `gray` |
| `format` | `jpg`, `png` |

This subset covers everything OpenSeadragon needs for tiled rendering and everything the feature extraction pipeline needs for region-based analysis.

**Implementation:**

- Use `axum` for the HTTP framework (lightweight, async, well-maintained).
- Use the `image` crate for on-the-fly region extraction and resizing.
- Use `libvips` (via `libvips` crate) for pre-generating tile pyramids of large images.
- Use `mupdf` (via `mupdf-rs` crate) for PDF rasterization. MuPDF is fast, handles complex PDFs well, and produces high-quality output. Alternative: `pdfium` (via `pdfium-render` crate) which is Chrome's PDF engine.
- Bind to `127.0.0.1:0` to get a random available port. Pass the port to the viewer window at launch.
- Single-threaded async is sufficient — this serves one user on localhost.

**Caching:**

```
project_dir/
  .tile_cache/
    {image_hash}/           # local image tile cache
      info.json
      0/                    # scale level 0 (full res)
        0_0.jpg             # tile at column 0, row 0
        1_0.jpg
        ...
      1/                    # scale level 1 (half res)
        ...
    {pdf_hash}/             # PDF rasterized page cache
      metadata.json         # page count, dimensions, has-text flags
      page_001/
        info.json
        0/
          0_0.jpg
          ...
      page_002/
        ...
```

Tiles are generated lazily on first request, then cached to disk. A full pyramid can also be pre-generated during project import as a background task. PDF pages are rasterized on first access or pre-rasterized during import; the rasterized images then follow the same tile pipeline as local images.

**PDF Server-Side Capabilities:**

Beyond rasterization and tile serving, `vitrine-server` exposes PDF utilities that the host Iced app can use directly (not via HTTP, but as Rust library calls):

- **Text extraction:** Extract text content per page via MuPDF. Used by the auto-detection heuristic (is this a scanned or born-digital PDF?) and available to the host app for text-based analysis (e.g., catchword matching, HTR comparison).
- **Page metadata:** Physical dimensions (from the PDF media box), page count, embedded fonts, color profile.
- **Image extraction:** Extract embedded raster images from PDF pages without rasterizing the whole page. Useful when scanned manuscripts are stored as JPEG images inside a PDF wrapper — you can extract the original scan at full quality rather than re-rasterizing.
- **Embedded annotation extraction:** Read PDF annotations (notes, highlights, bookmarks) and convert them to Vitrine's overlay format for display.

---

## Viewer Window

### Technology

- **wry** (MIT license): Creates a native webview window using the platform's built-in web engine (WebKit on macOS/Linux, WebView2 on Windows).
- **OpenSeadragon** (BSD license): JavaScript library for deep-zoom tiled image viewing. The standard in digital humanities and medical imaging. Used for images, IIIF content, and rasterized PDF pages.
- **PDF.js** (Apache 2.0 license): Mozilla's JavaScript PDF renderer. Full-featured PDF viewing with text selection, search, and annotation display. Used for interactive PDF viewing. (~400KB minified for the core library plus a web worker.)
- **Annotorious** (BSD license, optional): OpenSeadragon plugin for interactive annotations. Useful for scholar review workflows.

### Window Creation

The Iced app spawns the viewer window:

```rust
// Pseudocode — actual API depends on wry version
pub struct ViewerWindow {
    webview: WebView,
    cmd_tx: Sender<ViewerCommand>,
    evt_rx: Receiver<ViewerEvent>,
}

impl ViewerWindow {
    pub fn spawn(config: ViewerConfig) -> Self {
        // 1. Create wry window
        // 2. Load bundled HTML (OpenSeadragon + PDF.js + IPC bridge)
        // 3. Set up IPC handler to forward JS messages to evt_rx
        // 4. Return handle
    }
}

pub struct ViewerConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub local_server_port: u16,
    pub dev_tools: bool,           // enable in debug builds
    pub pdf_rasterize_dpi: u32,    // DPI for PDF rasterization (default 300)
    pub pdf_auto_detect_mode: bool, // auto-detect interactive vs rasterized
}
```

### Bundled HTML

A single self-contained HTML file is embedded in the Rust binary (via `include_str!` or similar). It contains:

- OpenSeadragon JS (vendored, ~300KB minified)
- PDF.js core + worker (vendored, ~400KB minified)
- Annotorious JS + CSS (vendored, optional)
- Custom overlay rendering logic
- Renderer switching logic (OSD ↔ PDF.js)
- IPC bridge JavaScript

The HTML page has two top-level containers — one for OpenSeadragon, one for PDF.js — and shows/hides them based on the active rendering mode. Both share the same IPC bridge for communicating with the Iced app.

```
assets/
  viewer.html          # Main viewer page with IPC bridge + renderer switching
  viewer.css           # Viewer styles (both modes)
  openseadragon/
    openseadragon.min.js
    images/             # OSD button images
  pdfjs/
    pdf.min.js          # PDF.js core library
    pdf.worker.min.js   # PDF.js web worker (runs parsing off main thread)
    pdf_viewer.min.css  # PDF.js default viewer styles
  plugins/
    osd-canvas-overlay.min.js
    annotorious.min.js  # optional
    annotorious.min.css # optional
```

---

## IPC Protocol

### Rust → JavaScript (Commands)

The Iced app sends commands to the viewer via `webview.evaluate_script()`. All commands go through a single dispatch function:

```javascript
// JS side
window.handleCommand = function(command) {
    const cmd = JSON.parse(command);
    switch (cmd.type) {
        case 'load_image': ...
        case 'load_pdf': ...
        case 'pdf_goto_page': ...
        case 'pdf_search': ...
        case 'pdf_switch_mode': ...
        case 'add_overlay': ...
        case 'clear_overlays': ...
        case 'navigate_to': ...
        case 'set_side_by_side': ...
        case 'highlight_region': ...
    }
};
```

**Command types:**

| Command | Payload | Description |
|---|---|---|
| `load_image` | `{ source: "iiif" \| "local", url: string, metadata?: object }` | Load a new image. URL is either a IIIF `info.json` URL or a local server URL. Activates OpenSeadragon mode. |
| `load_pdf` | `{ url: string, mode: "interactive" \| "rasterized", page?: number }` | Load a PDF. In interactive mode, uses PDF.js. In rasterized mode, loads pre-rasterized pages via OpenSeadragon. |
| `pdf_goto_page` | `{ page: number }` | Navigate to a specific PDF page (interactive mode). |
| `pdf_search` | `{ query: string, highlight_all: bool }` | Search within a PDF (interactive mode). |
| `pdf_switch_mode` | `{ mode: "interactive" \| "rasterized" }` | Switch between PDF rendering modes without reloading. |
| `add_overlay` | `{ id: string, type: "rect" \| "circle" \| "polygon", coords: [...], style: object, label?: string, data?: object }` | Draw a feature overlay (wormhole, writing block, stain region, etc). Works in both image and rasterized PDF modes. |
| `clear_overlays` | `{ group?: string }` | Remove overlays, optionally filtered by group. |
| `remove_overlay` | `{ id: string }` | Remove a specific overlay. |
| `navigate_to` | `{ region: { x, y, w, h }, zoom?: number }` | Pan/zoom to a specific page region. |
| `set_side_by_side` | `{ images: [{ url, overlays }], sync_navigation: bool }` | Show multiple images side by side with optional synchronized pan/zoom. |
| `highlight_region` | `{ region: { x, y, w, h }, color: string, duration_ms?: number }` | Temporarily highlight a region (e.g., a matched feature). |
| `export_view` | `{ format: "png" \| "jpg" }` | Capture the current viewport as an image. |
| `set_theme` | `{ background: string, controls: string }` | Match viewer appearance to Iced app theme. |

### JavaScript → Rust (Events)

JavaScript sends events to Rust via wry's IPC mechanism:

```javascript
// JS side
function sendEvent(event) {
    window.ipc.postMessage(JSON.stringify(event));
}
```

**Event types:**

| Event | Payload | Description |
|---|---|---|
| `ready` | `{}` | Viewer has loaded and is ready for commands. |
| `overlay_clicked` | `{ id: string, data: object }` | Scholar clicked an overlay. |
| `region_selected` | `{ region: { x, y, w, h } }` | Scholar drew a selection rectangle. |
| `viewport_changed` | `{ bounds: { x, y, w, h }, zoom: number }` | Viewport moved (for synchronizing multiple viewers). |
| `annotation_created` | `{ annotation: object }` | Scholar created an annotation via Annotorious. |
| `pdf_page_changed` | `{ page: number, total_pages: number }` | Scholar navigated to a different PDF page (interactive mode). |
| `pdf_text_selected` | `{ text: string, page: number, bounds: object }` | Scholar selected text in a PDF (interactive mode). |
| `pdf_search_result` | `{ matches: number, current: number }` | Result of a PDF text search. |
| `pdf_loaded` | `{ page_count: number, has_text: bool, metadata: object }` | PDF finished loading with document info. |
| `mode_switched` | `{ mode: "image" \| "pdf_interactive" \| "pdf_rasterized" }` | Viewer switched rendering mode. |
| `error` | `{ message: string, code: string }` | Something went wrong (tile load failure, PDF parse error, etc). |
| `image_loaded` | `{ width, height, source }` | Image finished loading. |

### Rust-Side Handling

```rust
pub enum ViewerCommand {
    LoadImage { source: ImageSource, metadata: Option<Metadata> },
    LoadPdf { path: PathBuf, mode: PdfMode, initial_page: Option<u32> },
    PdfGotoPage { page: u32 },
    PdfSearch { query: String, highlight_all: bool },
    PdfSwitchMode { mode: PdfMode },
    AddOverlay(Overlay),
    ClearOverlays { group: Option<String> },
    NavigateTo { region: Region, zoom: Option<f64> },
    SetSideBySide { images: Vec<ImageWithOverlays>, sync: bool },
    HighlightRegion { region: Region, color: String, duration_ms: Option<u64> },
    SetTheme(ViewerTheme),
}

pub enum ViewerEvent {
    Ready,
    OverlayClicked { id: String, data: serde_json::Value },
    RegionSelected { region: Region },
    ViewportChanged { bounds: Region, zoom: f64 },
    AnnotationCreated { annotation: serde_json::Value },
    PdfPageChanged { page: u32, total_pages: u32 },
    PdfTextSelected { text: String, page: u32, bounds: Region },
    PdfSearchResult { matches: u32, current: u32 },
    PdfLoaded { page_count: u32, has_text: bool },
    ModeSwitched { mode: ViewerMode },
    Error { message: String },
    ImageLoaded { width: u32, height: u32 },
}

pub enum ImageSource {
    Iiif { info_json_url: String },
    Local { file_path: PathBuf },
    DirectUrl { url: String },
}

pub enum PdfMode {
    Interactive,  // PDF.js — text selection, search, forms
    Rasterized,   // OpenSeadragon — overlays, comparison, analysis
}

pub enum ViewerMode {
    Image,
    PdfInteractive,
    PdfRasterized,
}
```

---

## Overlay System

Overlays are the primary way the Iced app communicates analysis results to the scholar visually. Each overlay has:

- **id**: Unique identifier for later removal or interaction.
- **group**: Category string for batch operations (e.g., `"wormholes"`, `"writing_block"`, `"stain"`).
- **geometry**: Rectangle, circle, polygon, or polyline in image coordinates (normalized 0.0–1.0 or absolute pixels, configurable).
- **style**: Stroke color, fill color (with alpha), stroke width, dash pattern.
- **label**: Optional text label displayed on hover or always.
- **data**: Arbitrary JSON payload returned when the overlay is clicked.
- **interactive**: Whether the overlay responds to hover/click.

### Overlay Coordinate System

All overlay coordinates are in **normalized image coordinates** (0.0 to 1.0 for both axes, origin top-left). This makes overlays resolution-independent — the same overlay definition works whether the viewer is showing a thumbnail or the full-resolution image.

OpenSeadragon uses a viewport coordinate system where the image width is 1.0 and the height is `imageHeight / imageWidth`. The IPC bridge handles the conversion.

### Overlay Rendering

OpenSeadragon supports two overlay mechanisms:

1. **HTML overlays**: DOM elements positioned over the image. Good for labels and clickable regions. Performance degrades beyond ~100 overlays.
2. **Canvas overlay** (via `openseadragon-canvas-overlay` plugin): A `<canvas>` element drawn on top of the image that transforms with the viewport. Good for hundreds of geometric primitives (wormhole markers, ruling lines, region boundaries).

**Strategy:** Use canvas overlay for geometric features (fast, handles many items) and HTML overlays for interactive labels and clickable regions (limited count but richer interaction).

### Overlays and Rendering Modes

| Mode | Overlay Support | Notes |
|---|---|---|
| Image (OSD) | Full — canvas + HTML overlays via OpenSeadragon | Primary use case. All overlay types supported. |
| PDF rasterized (OSD) | Full — identical to image mode | Rasterized pages are just images; overlays work identically. Coordinates are per-page (each page is a separate OSD view). |
| PDF interactive (PDF.js) | Limited — DOM overlays only | Custom overlays are rendered as absolutely-positioned `<div>` elements over the PDF.js canvas. The IPC bridge translates normalized coordinates to PDF page coordinates. No canvas overlay plugin available. Suitable for highlights and region markers but not for dense feature visualization. For heavy overlay use, switch to rasterized mode. |

---

## Multiple Viewer Windows

The Iced app can spawn multiple viewer windows simultaneously. Each window has a unique `ViewerId` and its own command/event channels.

```rust
pub struct ViewerManager {
    viewers: HashMap<ViewerId, ViewerWindow>,
    local_server_port: u16,
}

impl ViewerManager {
    pub fn open(&mut self, config: ViewerConfig) -> ViewerId { ... }
    pub fn close(&mut self, id: ViewerId) { ... }
    pub fn send(&self, id: ViewerId, cmd: ViewerCommand) { ... }
    pub fn poll_events(&self) -> Vec<(ViewerId, ViewerEvent)> { ... }

    /// Pre-rasterize all pages of a PDF for fast viewing later.
    /// Runs in background, returns immediately.
    pub fn preload_pdf(&self, path: PathBuf, dpi: u32) { ... }

    /// Query whether a PDF has been rasterized and cached.
    pub fn is_pdf_cached(&self, path: &Path) -> bool { ... }
}
```

### Synchronized Navigation

When two viewer windows show candidate matching pages, synchronized navigation lets the scholar pan/zoom one viewer and have the other follow. This is implemented by:

1. Viewer A emits `ViewportChanged` events.
2. Iced app receives the event and sends a corresponding `NavigateTo` command to Viewer B.
3. Viewer B updates its viewport without emitting its own `ViewportChanged` (to avoid feedback loops — use a `suppress_events` flag on programmatic navigation).

---

## Side-by-Side Comparison Mode

For comparing two candidate pages within a single window, OpenSeadragon supports multiple tile sources displayed in a row. The `set_side_by_side` command creates two (or more) OSD viewer instances inside the same HTML page with a synchronized viewport.

This is implemented using OpenSeadragon's built-in multi-image support or by creating multiple OSD instances in a CSS flexbox layout with navigation synchronization via JavaScript event handlers.

Side-by-side works with any combination of image sources: two IIIF images from different repositories, a local image alongside a remote IIIF image, or two rasterized PDF pages. Mixed comparisons (e.g., a rasterized PDF page from one institution beside a IIIF image from another) are fully supported since all sources are normalized to OpenSeadragon tile sources.

**Note:** Side-by-side comparison is only available in OpenSeadragon modes (image and PDF rasterized). PDF interactive mode (PDF.js) does not support side-by-side. If a scholar wants to compare two PDF pages, they should use rasterized mode or open two separate viewer windows.

---

## Multi-Page PDF Navigation (Rasterized Mode)

When a PDF is loaded in rasterized mode, each page becomes a separate IIIF tile source. The viewer needs a way for the scholar to navigate between pages. Two approaches:

**Page strip:** A horizontal thumbnail strip at the top or bottom of the viewer showing small previews of all rasterized pages. Clicking a thumbnail loads that page into the main OSD viewer. This is a standard pattern in document viewers and is implemented as HTML elements in the webview, outside the OSD viewport.

**Page commands:** The Iced app can send `pdf_goto_page` commands to jump to a specific page, allowing navigation to be driven from the Iced UI (e.g., a page list in the cluster browser panel). The viewer emits `pdf_page_changed` events when the scholar navigates via the page strip, keeping the Iced app in sync.

---

## Integration with Iced

### Startup Sequence

1. Iced app starts.
2. Iced app starts the local IIIF image server on a background thread. Server binds to `127.0.0.1:0` and reports its port back.
3. App state stores the `ViewerManager` and `local_server_port`.
4. When the scholar requests a view (clicks a page in the cluster browser, opens a PDF, selects "compare" on two candidates, etc.), the Iced app calls `viewer_manager.open(config)`.
5. The viewer window opens, loads the HTML (both OpenSeadragon and PDF.js are initialized), and emits `Ready`.
6. The Iced app sends `LoadImage` or `LoadPdf` and `AddOverlay` commands as appropriate.

### Iced Message Integration

Viewer events are polled in Iced's subscription system:

```rust
fn subscription(&self) -> Subscription<Message> {
    // Poll viewer events and convert to Iced messages
    iced::time::every(Duration::from_millis(50))
        .map(|_| Message::PollViewerEvents)
}

fn update(&mut self, message: Message) -> Command<Message> {
    match message {
        Message::PollViewerEvents => {
            for (viewer_id, event) in self.viewer_manager.poll_events() {
                match event {
                    ViewerEvent::OverlayClicked { id, data } => {
                        // Handle feature click — e.g., show match details
                    }
                    ViewerEvent::RegionSelected { region } => {
                        // Scholar selected a region — run analysis on it
                    }
                    ViewerEvent::PdfPageChanged { page, total_pages } => {
                        // Update page indicator in Iced UI
                    }
                    ViewerEvent::PdfTextSelected { text, page, bounds } => {
                        // Scholar selected text — offer copy, search, etc.
                    }
                    ViewerEvent::PdfLoaded { page_count, has_text } => {
                        // PDF loaded — update UI with page count,
                        // suggest rasterized mode if !has_text
                    }
                    ViewerEvent::ModeSwitched { mode } => {
                        // Scholar toggled between PDF modes
                    }
                    // ...
                }
            }
        }
        Message::OpenViewer(page_id) => {
            let viewer_id = self.viewer_manager.open(ViewerConfig { ... });
            let page = self.get_page(page_id);
            self.viewer_manager.send(viewer_id, ViewerCommand::LoadImage {
                source: page.image_source(),
                metadata: Some(page.metadata()),
            });
            for overlay in page.feature_overlays() {
                self.viewer_manager.send(viewer_id, ViewerCommand::AddOverlay(overlay));
            }
        }
        Message::OpenPdfViewer(pdf_path) => {
            let viewer_id = self.viewer_manager.open(ViewerConfig { ... });
            self.viewer_manager.send(viewer_id, ViewerCommand::LoadPdf {
                path: pdf_path,
                mode: PdfMode::Interactive,  // or auto-detect
                initial_page: None,
            });
        }
        Message::OpenPdfPageRasterized(pdf_path, page_num) => {
            // For manuscript analysis: open a specific PDF page in
            // rasterized mode with overlays
            let viewer_id = self.viewer_manager.open(ViewerConfig { ... });
            self.viewer_manager.send(viewer_id, ViewerCommand::LoadPdf {
                path: pdf_path,
                mode: PdfMode::Rasterized,
                initial_page: Some(page_num),
            });
            // Add detected feature overlays for this page
            for overlay in self.get_pdf_page_overlays(&pdf_path, page_num) {
                self.viewer_manager.send(viewer_id, ViewerCommand::AddOverlay(overlay));
            }
        }
        // ...
    }
}
```

---

## Build and Packaging

### Dependencies

**Rust crates:**
- `wry` — webview window creation
- `axum` — local IIIF image server
- `image` — image decoding, resizing, region extraction
- `serde` / `serde_json` — IPC serialization
- `tokio` — async runtime for the HTTP server

**Optional Rust crates:**
- `libvips` — high-performance tile pyramid generation for large images
- `mupdf` (via `mupdf-rs`) — PDF rasterization and text extraction. Alternative: `pdfium-render`

**Vendored JavaScript (bundled in binary):**
- OpenSeadragon (~300KB minified)
- PDF.js core + worker (~400KB minified)
- openseadragon-canvas-overlay plugin (~10KB)
- Annotorious OpenSeadragon plugin (~50KB, optional)

### Asset Bundling

All HTML, JS, and CSS assets are embedded in the Rust binary at compile time using `include_str!` / `include_bytes!`. No external file dependencies at runtime.

```rust
const VIEWER_HTML: &str = include_str!("../assets/viewer.html");
const OSD_JS: &str = include_str!("../assets/openseadragon/openseadragon.min.js");
const PDFJS_CORE: &str = include_str!("../assets/pdfjs/pdf.min.js");
const PDFJS_WORKER: &[u8] = include_bytes!("../assets/pdfjs/pdf.worker.min.js");
// etc.
```

The local server serves these assets at known paths so the viewer HTML can reference them:
```
GET /assets/openseadragon.min.js
GET /assets/pdf.min.js
GET /assets/pdf.worker.min.js
GET /assets/pdf_viewer.min.css
GET /assets/viewer.css
```

Note: PDF.js requires its web worker file to be loadable via URL (it cannot be inlined). The worker script is served by the local HTTP server and PDF.js is configured to load it from `http://127.0.0.1:{port}/assets/pdf.worker.min.js`.

### Platform Notes

| Platform | Web Engine | Notes |
|---|---|---|
| macOS | WebKit (WKWebView) | Ships with OS. No additional dependencies. |
| Windows | WebView2 (Edge/Chromium) | Requires WebView2 Runtime. Pre-installed on Windows 10+ (recent builds) and Windows 11. Bootstrapper available for older systems. |
| Linux | WebKitGTK | Requires `libwebkit2gtk-4.1` package. Available on all major distributions. |

### File Structure

See the **Workspace Structure** section above for the full crate and file layout. The key points for build and packaging:

- All four crates (`vitrine`, `vitrine-types`, `vitrine-window`, `vitrine-server`) live in a single Cargo workspace.
- Assets are embedded from the workspace-level `assets/` directory into `vitrine-window` at compile time.
- The facade `vitrine` crate is the only public dependency for consuming applications.

---

## Future Possibilities

These are not in scope for the initial build but Vitrine's architecture supports them:

- **IIIF Presentation API manifest parsing**: Load entire codices from manifests, extracting canvas sequences and metadata. Display manifest structure in the Iced app alongside the viewer.
- **IIIF Annotation export**: Export detected features and proposed reconstructions as IIIF Annotation Lists, making them interoperable with Mirador, Universal Viewer, and other IIIF tools.
- **Mirador integration**: Replace OpenSeadragon with Mirador (which uses OSD internally) for a richer out-of-box experience including multi-panel comparison, annotation editing, and manifest browsing. Mirador is heavier (~2MB) but is the gold standard workspace for manuscript scholars.
- **IIIF Authentication API**: Support login-gated IIIF resources for restricted collections.
- **Offline cache**: Download and cache tile pyramids from remote IIIF servers for offline work in archives with poor connectivity.
- **General-purpose HTML rendering**: Since Vitrine is a managed wry webview, it could be extended to display arbitrary HTML content (dashboards, D3 visualizations, reports) via a `LoadHtml` command, making it a universal rich-content window for Iced applications.

---

## Test App

A minimal Iced application lives inside the Vitrine workspace at `examples/basic_viewer.rs`. It serves as build validation, integration test, demo, and regression test.

The test app provides:
- A text input for an image or PDF path
- Buttons for: Open Viewer, Add Test Overlays, Clear Overlays, Navigate to Region, Close Viewer
- A scrollable event log displaying all `ViewerEvent` values received from the viewer window

It exercises every IPC command and event without requiring a real application. As new features are added in later phases, the test app grows to cover them (IIIF tile loading, PDF modes, side-by-side comparison, remote IIIF URLs).

Updated workspace structure with the test app:

```
vitrine/
├── Cargo.toml
├── LICENSE
├── README.md
├── VIEWER_SPEC.md
├── BUILD_GUIDE.md
│
├── vitrine/
├── vitrine-types/
├── vitrine-window/
├── vitrine-server/
├── assets/
│
└── examples/
    └── basic_viewer.rs     # Minimal Iced test app (~100 lines)
```

---

## Build Roadmap

See `BUILD_GUIDE.md` for the complete session-by-session roadmap. Summary:

**Phase 1 — Functional Prototype (4 sessions):** Workspace scaffold, basic server, wry window with OpenSeadragon, overlays and events, Iced integration via the test app. Validates all architectural risks.

**Phase 2 — Core Features (4 sessions):** IIIF tile serving, tile pyramid caching, PDF rasterized mode, PDF interactive mode.

**Phase 3 — Polish + Advanced (4+ sessions):** Side-by-side comparison, Annotorious, remote IIIF endpoints, multi-platform hardening.
