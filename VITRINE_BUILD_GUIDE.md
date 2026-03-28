# Vitrine: Build Guide

*A step-by-step roadmap from empty workspace to working prototype, then to full spec.*

This document is the companion to `VIEWER_SPEC.md`. The spec defines *what* Vitrine is. This guide defines *how to build it*, in what order, and how to validate each step.

---

## Phase 1: Functional Prototype (4 Sessions)

The goal of the prototype is to answer every architectural risk question before investing in features. At the end of Phase 1 you have a working image viewer with overlays, launched from an Iced app, communicating over IPC.

### Session 1: Workspace + Types + Basic Server

**Goal:** Scaffold the workspace, define all core types, get a local HTTP server serving images and static assets.

**Steps:**

1. Create the Cargo workspace with all four crates:
   - `vitrine/` (facade — empty re-exports for now)
   - `vitrine-types/` (all shared types)
   - `vitrine-window/` (stub)
   - `vitrine-server/` (axum server)

2. In `vitrine-types`, define:
   - `ViewerCommand` enum (start with `LoadImage`, `AddOverlay`, `ClearOverlays`, `RemoveOverlay`, `NavigateTo`, `HighlightRegion`, `SetTheme`)
   - `ViewerEvent` enum (start with `Ready`, `OverlayClicked`, `RegionSelected`, `ViewportChanged`, `Error`, `ImageLoaded`)
   - `ImageSource` enum (`Iiif`, `Local`, `DirectUrl`)
   - `Overlay` struct (id, group, geometry, style, label, data, interactive)
   - `Region` struct (x, y, w, h as f64)
   - `ViewerConfig` struct
   - `ViewerId` newtype
   - Derive `Serialize`, `Deserialize`, `Debug`, `Clone` for everything

3. In `vitrine-server`, set up:
   - axum server binding to `127.0.0.1:0`
   - `GET /raw/{filename}` — serve a local image file from a configured directory
   - `GET /assets/{filename}` — serve bundled static assets (OpenSeadragon JS, CSS)
   - `GET /health` — returns 200
   - A `ServerHandle` struct that holds the port and a shutdown signal

4. Create the `assets/` directory at workspace root:
   - Download OpenSeadragon minified JS + button images
   - Create a minimal `viewer.html` that loads OSD and shows a placeholder
   - Create `bridge.js` with the IPC bridge skeleton (just `window.handleCommand` and `sendEvent` stubs)

**Validation:** Run the server, `curl http://127.0.0.1:{port}/health` returns 200, `curl http://127.0.0.1:{port}/raw/test.jpg` returns an image, opening `http://127.0.0.1:{port}/assets/viewer.html` in a browser shows the OSD placeholder.

---

### Session 2: wry Window + OpenSeadragon + IPC

**Goal:** Open a native viewer window from Rust, display a pannable/zoomable image, send commands and receive events.

**Steps:**

1. In `vitrine-window`, implement:
   - `ViewerWindow::spawn(config: ViewerConfig)` — creates a wry window, loads `viewer.html` from the local server
   - IPC handler: wry's `ipc_handler` callback parses incoming JSON and pushes `ViewerEvent` values onto a channel
   - `send_command(cmd: ViewerCommand)` — serializes to JSON and calls `webview.evaluate_script()`
   - Command/event channels (use `crossbeam-channel` or `std::sync::mpsc`)

2. In `assets/viewer.html`:
   - Initialize OpenSeadragon in a full-window container
   - Implement `window.handleCommand` to dispatch:
     - `load_image`: call `viewer.open()` with the provided URL
   - Implement `sendEvent` via `window.ipc.postMessage()`
   - Send `ready` event on page load

3. In `assets/bridge.js`:
   - The full IPC bridge: `handleCommand` dispatcher, `sendEvent` wrapper
   - Error handling (try/catch around command dispatch, send error events back)

4. Write a tiny standalone Rust binary (not Iced yet) that:
   - Starts the server
   - Spawns a viewer window
   - Sends a `LoadImage` command pointing to a local image
   - Logs received events to stdout

**Validation:** Run the binary. A native window opens showing a zoomable image. Pan and zoom work. Console shows `Ready` event logged. This is the critical risk validation — if wry and the IPC bridge work, everything else follows.

**Risk mitigation:** If wry's event loop conflicts with the test binary's main thread, try running wry on the main thread and the server on a spawned thread. On Linux, ensure `gtk::init()` is called before wry. On Windows, WebView2 should just work. Document any platform-specific workarounds found here.

---

### Session 3: Overlays + Events

**Goal:** Draw feature overlays on the image, handle clicks, validate coordinate round-trips.

**Steps:**

1. Add the `openseadragon-canvas-overlay` plugin to assets.

2. In `assets/viewer.html`, implement command handlers:
   - `add_overlay`: draw on the canvas overlay (rectangles, circles, polygons) with the specified style
   - `clear_overlays`: clear all or filtered by group
   - `remove_overlay`: remove by id
   - `highlight_region`: temporary highlight with fade-out
   - `navigate_to`: call `viewer.viewport.fitBounds()`

3. Implement coordinate conversion in JS:
   - Incoming normalized coords (0.0–1.0) → OSD viewport coords
   - OSD viewport coords → normalized coords for outgoing events

4. Implement event handlers in JS:
   - Canvas overlay click detection → `overlay_clicked` event with overlay id and data
   - Mouse drag selection → `region_selected` event with normalized bounds
   - Viewport change → `viewport_changed` event (debounced)

5. Update the standalone test binary to:
   - Load an image
   - Add several test overlays (a rectangle, a circle, a polygon)
   - Log all click events with their coordinates

**Validation:** Image displays with colored overlays drawn on top. Overlays stay correctly positioned when panning/zooming. Clicking an overlay logs its id. Drawing a selection rectangle logs the region bounds. Navigate-to command moves the viewport correctly.

---

### Session 4: Iced Integration + ViewerManager

**Goal:** Wire Vitrine into an Iced application. Prove the full loop works.

**Steps:**

1. In `vitrine/` (facade crate), implement:
   - `ViewerManager` struct: owns a `HashMap<ViewerId, ViewerWindow>` and the server handle
   - `ViewerManager::new()` — starts the local server, returns the manager
   - `ViewerManager::open(config)` — spawns a viewer window, returns `ViewerId`
   - `ViewerManager::close(id)` — closes a viewer window
   - `ViewerManager::send(id, cmd)` — sends a command to a specific viewer
   - `ViewerManager::poll_events()` — drains all pending events from all viewers, returns `Vec<(ViewerId, ViewerEvent)>`

2. Create the test app at `examples/basic_viewer.rs`:

```rust
// Minimal Iced app — roughly this structure:
//
// State:
//   viewer_manager: ViewerManager
//   image_path: String
//   log: Vec<String>         // event log displayed in the Iced window
//
// Messages:
//   OpenViewer
//   CloseViewer
//   AddTestOverlays
//   ClearOverlays
//   NavigateToCenter
//   PollViewerEvents
//   ImagePathChanged(String)
//   ViewerEvent(ViewerId, ViewerEvent)
//
// View:
//   Text input for image path
//   Row of buttons: [Open Viewer] [Add Overlays] [Clear] [Navigate] [Close]
//   Scrollable event log showing received events
//
// Subscription:
//   iced::time::every(50ms) → PollViewerEvents
```

3. Wire it all together:
   - "Open Viewer" button creates a viewer window and sends `LoadImage`
   - "Add Overlays" sends several test overlays (different types, groups, styles)
   - "Clear" sends `ClearOverlays`
   - "Navigate" sends `NavigateTo` for a specific region
   - "Close" closes the viewer window
   - Subscription polls events and appends them to the log
   - Event log scrolls to show latest events in real time

**Validation:** Launch the example app. Click "Open Viewer" — a separate native window appears with the image. Click "Add Overlays" — overlays appear on the image. Click an overlay in the viewer — the Iced app's event log shows the click event with the correct id. Click "Navigate" — the viewer pans to the specified region. Click "Clear" — overlays disappear. Click "Close" — the viewer window closes. Open multiple viewers — they work independently.

**This is the prototype.** Every architectural risk has been validated. The IPC works, the rendering works, overlays work, Iced integration works.

---

## Phase 2: Core Features (Sessions 5–8)

Build on the validated prototype. Each session adds a capability. Order can be adjusted based on which app (Quire, Scribe, manuscript tool) needs what first.

### Session 5: IIIF Tile Serving

Add the IIIF Image API endpoints to `vitrine-server`: `info.json` generation, region/size parameter parsing, on-the-fly crop and resize. Test with OpenSeadragon loading tiles from the local server.

### Session 6: Tile Pyramid Generation + Caching

Integrate libvips for generating cached tile pyramids from large images. The `.tile_cache/` directory structure. Lazy generation on first request. Test with a large (50+ megapixel) TIFF.

### Session 7: PDF Rasterized Mode

MuPDF integration in `vitrine-server`. PDF page rasterization, feeding into the tile pipeline, `/pdf/` endpoints, metadata extraction, auto-detection heuristic. Multi-page navigation (page strip in the HTML). Test with a scanned manuscript PDF.

### Session 8: PDF Interactive Mode (PDF.js)

Add PDF.js to assets. Renderer switching logic in `viewer.html`. `load_pdf` command handling, PDF-specific events (page change, text selection, search). The mode toggle. Test with a born-digital PDF.

---

## Phase 3: Polish + Advanced Features (Sessions 9–12+)

### Session 9: Side-by-Side Comparison

Multi-OSD instances in the HTML. Synchronized viewport navigation. The `set_side_by_side` command. Feedback loop suppression.

### Session 10: Annotorious Integration

Add Annotorious plugin. Annotation creation events. Scholar review workflow support.

### Session 11: Remote IIIF

Test with real institutional IIIF endpoints (Gallica, British Library, Bodleian). Handle CORS, slow networks, error states. IIIF Presentation API manifest parsing (optional).

### Session 12: Multi-Platform Testing + Hardening

Test on macOS, Windows, Linux. Handle WebView2 bootstrapping on Windows. Handle WebKitGTK variations on Linux. Error states, graceful degradation, large file handling, memory management.

---

## Test App Reference

The test app lives at `examples/basic_viewer.rs` inside the Vitrine workspace. It serves as:

1. **Build validation** — if the example compiles and runs, all crate dependencies are correct.
2. **Integration test** — exercises every IPC command and event without needing a real application.
3. **Demo** — shows other developers (or your future self) exactly how to integrate Vitrine into an Iced app.
4. **Regression test** — after any change to Vitrine internals, run the example to verify nothing broke.

As new features are added in Phases 2 and 3, the test app grows to exercise them:

| Phase | Test App Additions |
|---|---|
| Phase 1 (prototype) | Open/close viewer, load local image, add/clear overlays, event log |
| Session 5 (IIIF tiles) | Button to load an image via IIIF tile path instead of `/raw/` |
| Session 7 (PDF rasterized) | Button to open a PDF in rasterized mode, page navigation controls |
| Session 8 (PDF interactive) | Button to open a PDF in interactive mode, mode toggle |
| Session 9 (side-by-side) | Button to open two images in comparison mode |
| Session 11 (remote IIIF) | Text input for a remote `info.json` URL |

---

## Integrating Vitrine into Your Apps

Once the prototype is validated via the test app:

### Quire

```toml
# quire/Cargo.toml
[dependencies]
vitrine = { path = "../vitrine/vitrine" }
```

Replace whatever image display Quire currently uses with a Vitrine viewer window. The pattern is identical to the test app: create a `ViewerManager` in your app state, open viewers on demand, poll events via subscription.

### Scribe

Same one-line dependency. Scribe likely needs the PDF support more than the manuscript tool does — wait for Phase 2 sessions 7–8 before integrating.

### Manuscript Matching Tool

This is the app that needs everything: IIIF, overlays, side-by-side comparison, PDF rasterization. Integrate after Phase 2, iterate through Phase 3.

---

## Key Decisions to Make Before Starting

1. **wry version:** Pin to a specific version. The API has changed between releases. Check current stable.
2. **OpenSeadragon version:** Use the latest stable (4.x as of writing). Download and vendor the minified JS.
3. **Channel library:** `crossbeam-channel` (faster, more features) vs `std::sync::mpsc` (no extra dependency). Recommend crossbeam.
4. **MuPDF vs Pdfium:** Both have Rust bindings. MuPDF is faster for rasterization; pdfium has better form support. Decide based on your primary PDF use case. Can defer this decision to Session 7.
5. **libvips availability:** libvips is a C library requiring system installation. If you want fully self-contained builds, consider the `image` crate alone (slower for large images but no system dependency). Can defer to Session 6.
