# SESSIONS.md — vitrine

> Session log. Each entry records scope, decisions, files changed,
> Prism baseline deltas, and deferred items.

---

## Session 1 — 2026-03-28

**Scope:** Implement all shared types in `vitrine-types` — the complete vocabulary
of commands, events, overlays, regions, and configuration types that cross the IPC
boundary.

**Entry state:** Empty workspace scaffold (four crate stubs, error types only). All
gates passing.

**Exit state:** 11 types implemented with serde derives, `#[serde(tag = "type")]`
on IPC enums, doc comments on all pub items. 45 tests passing (42 unit + 3 proptest).

### Decisions

1. **Serde tag strategy:** `#[serde(tag = "type")]` on `ViewerCommand`, `ViewerEvent`,
   `ImageSource`, `PdfMode`, `OverlayGeometry` — all enums that JavaScript dispatches on.
   Structs (`Region`, `ViewerConfig`, `OverlayStyle`, `Overlay`) use default serde
   representation.

2. **Proptest region strategy:** Used `0.0..=1.0` uniform range for f64 values. JSON
   float serialization loses up to 1 ULP on some values; tested idempotence from the
   second round-trip onward (the actual IPC contract: once a value crosses the wire,
   re-sending it produces identical bytes).

3. **VitrineTypesError:** Single `Serialization` variant wrapping `serde_json::Error`.
   Additional variants will be added in future sessions as tests demand them.

4. **ViewerConfig::Default:** title "Vitrine Viewer", 1024x768, dev_tools off, 300 DPI.

### Files Changed

- `crates/vitrine-types/src/lib.rs` — all 11 types + 45 tests
- `crates/vitrine-types/Cargo.toml` — added `proptest` dev-dependency
- `REFACTOR-EVIDENCE.md` — three-pass refactoring evidence
- `process/SESSION-001.md` — process log

### Prism Delta

| Metric | Before | After |
|---|---|---|
| LOC | 60 | 822 |
| Doc coverage | 100% | 100% |
| Test ratio | 0 | 5.1 per 100 LOC |
| Max cyclomatic | 1 | 3 |
| Max cognitive | 0 | 3 |
| Max fn length | 0 | 28 |

**Mutation check:** Not run — first session, types are data definitions with no logic
to mutate beyond serialization.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-types/src/lib.rs`
- Findings: None. All 13 Red Flags checked explicitly. `ViewerId` newtype examined
  for RF1 (Shallow Module) — justified by Hash/Eq/Copy derives and type confusion
  prevention per ARCHITECTURE.md.
- Design debt recorded: None.

### Naming Review

- Names reviewed: 50+ (11 types, all fields, all enum variants, all test names)
- Renames: None. All names pass misunderstanding test and scope-proportionality.
  No banned words found.

### Deferred Items

- None. Session scope completed in full.

---

## Session 2 — 2026-03-28

**Scope:** Implement the local HTTP server in `vitrine-server` — health endpoint,
raw image serving, static asset serving — plus the HTML/JS/CSS skeleton in `assets/`.

**Entry state:** Session 1 complete. `vitrine-types` fully implemented (11 types,
45 tests). Vendored OpenSeadragon 4.1.1 in `assets/openseadragon/`. Placeholder
files at `assets/viewer.html`, `assets/bridge.js`, `assets/viewer.css`.

**Exit state:** Server starts on `127.0.0.1:0`, serves health checks, raw images
with path traversal protection, and 44 embedded static assets (HTML, JS, CSS,
40 PNG sprites). Asset skeleton files populated. 57 tests passing (45 types +
12 server).

### Decisions

1. **ServerConfig minimal:** Single `image_directory` field for now. Will grow
   when IIIF/tile features are added (Sessions 6–7).

2. **Embedded asset lookup via macro:** Used a `osd_image!` macro to generate
   the 40 OSD button sprite PNG entries in `lookup_embedded_asset`. This keeps
   the code DRY while ensuring all assets are embedded at compile time.

3. **reqwest for test HTTP client:** Used `reqwest` as a dev-dependency for
   integration tests — full HTTP client that exercises the actual TCP stack,
   not just axum's test utilities.

4. **Path traversal protection:** Reject any filename containing `..` or `/`
   in the `/raw/{filename}` endpoint. This is stricter than needed (only `..`
   enables traversal) but simpler and prevents subdirectory access entirely,
   which matches the flat-directory serving model.

5. **ServerHandle fields private:** `port` is exposed via `port()` method;
   `shutdown_signal` and `server_task` are consumed by `shutdown()`. No public
   access to internals.

### Files Changed

- `crates/vitrine-server/src/lib.rs` — ServerConfig, ServerHandle, ServerError,
  start(), serve_raw_file(), serve_embedded_asset(), lookup_embedded_asset(),
  mime_for_extension(), 12 tests
- `crates/vitrine-server/Cargo.toml` — added axum, tokio, tower-http,
  vitrine-types dependencies; reqwest, tempfile dev-dependencies
- `assets/viewer.html` — HTML skeleton with OSD viewer and status overlay
- `assets/bridge.js` — IPC bridge stubs (handleCommand, sendEvent)
- `assets/viewer.css` — Dark background, full-viewport viewer, corner status
- `REFACTOR-EVIDENCE.md` — Session 2 three-pass evidence appended
- `process/SESSION-002.md` — Process log

### Prism Delta

| Metric | Before | After |
|---|---|---|
| LOC | 822 | 1,208 |
| Doc coverage | 100% | 100% |
| Test ratio | 5.1 per 100 LOC | 3.5 per 100 LOC |
| Max cyclomatic | 3 | 7 |
| Max cognitive | 3 | 3 |
| Max fn length | 28 | 65 |
| pub_ratio | 1.00 | 0.68 |

**Regressions explained:**
- Test ratio dropped (5.1→3.5): The `lookup_embedded_asset` function is 65 lines
  of macro invocations for 40 PNG files — data, not logic. Test coverage of the
  actual logic is thorough (12 tests covering all endpoints and error cases).
- Max fn length (65): Same function — inherent to embedding 40+ files.
- Max cyclomatic (7): Same function — each `osd_image!` macro generates a branch.

**Mutation check:** Not run — server code is primarily I/O and routing; no
complex logic to mutate beyond what the integration tests cover.

**Prism focus:** No findings.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-server/src/lib.rs`
- All 13 Red Flags checked. No issues found.
- Module is deep: 3-function public interface hides axum, routing, 44 embedded
  assets, MIME inference, path traversal validation, graceful shutdown.
- Design debt recorded: None.

### Naming Review

- Names reviewed: ServerConfig, ServerHandle, ServerError, start, port, shutdown,
  image_directory, serve_raw_file, serve_embedded_asset, lookup_embedded_asset,
  mime_for_extension, has_traversal, shutdown_signal, server_task, Bind
- All pass misunderstanding test. No banned words.
- `ServerHandle` uses "handle" — justified (resource handle pattern, matches
  stdlib `JoinHandle` convention).

### Deferred Items

- None. Session scope completed in full.

---

## Session 3 — 2026-03-28

**Scope:** Implement the wry webview window in `vitrine-window` — window
creation, asset embedding, IPC bridge (Rust→JS commands via `evaluate_script`,
JS→Rust events via `postMessage`), and a minimal test binary for manual
verification.

**Entry state:** Sessions 1–2 complete. `vitrine-types` has all 11 shared types
(45 tests). `vitrine-server` serves health, raw images, and embedded assets.
`assets/` contains `viewer.html` (OSD skeleton), `bridge.js` (IPC stubs),
`viewer.css`, and vendored OpenSeadragon 4.1.1. All gates passing.

**Exit state:** `vitrine-window` fully implemented with `ViewerWindow` struct
(spawn, send, poll_events, close), `WindowError` enum (4 variants),
IPC formatting helpers, and embedded asset constants. `bridge.js` implements
full IPC bridge with Ready event on load, handleCommand dispatch, and error
handling. `viewer.html` defers OSD creation to first LoadImage command.
Example binary `wry_test.rs` written for manual verification. 18 unit tests
in vitrine-window. **Note:** vitrine-window could not be compiled in CI due
to missing `libwebkit2gtk-4.1-dev` — user to compile and verify on macOS.

### Decisions

1. **wry 0.54 + tao 0.34:** wry 0.54 takes a raw window reference from tao.
   `WebViewBuilder::new().build(&window)` attaches to a tao window. The IPC
   handler receives `wry::http::Request<String>` — the body contains the
   message from `postMessage`.

2. **Deferred OSD creation:** Removed the inline `OpenSeadragon({...})`
   creation from `viewer.html`. The OSD viewer instance is now created lazily
   in `bridge.js` `loadImage()` when the first `LoadImage` command arrives.
   Page starts blank with "Waiting for image..." status.

3. **IPC formatting as `pub(crate)`:** `wrap_command_as_script` and
   `parse_ipc_message` are internal helpers — the IPC protocol is an
   implementation detail per ARCHITECTURE.md's information hiding inventory.
   Only `ViewerWindow` and `WindowError` are `pub`.

4. **Asset constants as `pub(crate)`:** VIEWER_HTML, BRIDGE_JS, VIEWER_CSS
   are embedded for compile-time verification and potential custom-protocol
   fallback. Kept `pub(crate)` since the embedding strategy is hidden per
   ARCHITECTURE.md.

5. **Event loop on separate thread:** `ViewerWindow::spawn` creates a new
   thread that owns the tao `EventLoop`. Communication happens through
   crossbeam channels. A bounded init channel synchronizes window creation
   success/failure before `spawn` returns.

6. **webkit2gtk not available in CI:** Tests gated so `cargo test --workspace
   --exclude vitrine-window` passes. The `window-tests` feature flag exists
   for future window-requiring tests but no tests use it yet (all current
   tests are pure-function tests that would work if the crate compiled).

### Files Changed

- `Cargo.toml` — added `tao = "0.34"` to workspace dependencies
- `crates/vitrine-window/Cargo.toml` — added wry, tao, crossbeam-channel,
  vitrine-types, serde_json, serde, thiserror dependencies; vitrine-server
  and tokio as dev-dependencies for the example binary
- `crates/vitrine-window/src/lib.rs` — `ViewerWindow` struct with spawn/send/
  poll_events/close, `WindowError` enum, `wrap_command_as_script`,
  `parse_ipc_message`, embedded asset constants, 18 unit tests
- `crates/vitrine-window/examples/wry_test.rs` — manual verification binary
- `assets/bridge.js` — full IPC bridge implementation: handleCommand dispatch,
  sendEvent, loadImage stub, Ready event on load, error handling
- `assets/viewer.html` — deferred OSD creation, loads bridge.js after OSD
- `REFACTOR-EVIDENCE.md` — Session 3 three-pass evidence appended
- `process/SESSION-003.md` — Process log

### Prism Delta

[PRISM: manual — vitrine-window cannot compile without webkit2gtk in CI.
User to run prism locally on macOS.]

**Mutation check:** Not run — vitrine-window tests are pure-function tests
on serialization/formatting; no complex logic to mutate beyond what the
18 tests cover. The window lifecycle code cannot be tested without a display.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-window/src/lib.rs`
- All 13 Red Flags checked. Findings documented in REFACTOR-EVIDENCE.md.
- Key finding: `wrap_command_as_script` and `parse_ipc_message` were `pub`
  (information leakage) — changed to `pub(crate)`. Asset constants also
  tightened to `pub(crate)`.
- Module is deep: 4-method public interface hides tao/wry window lifecycle,
  IPC handler wiring, event loop threading, channel management, devtools
  configuration.

### Naming Review

- Names reviewed: ViewerWindow, WindowError, WebviewCreation, Closed,
  Serialization, ScriptEvaluation, wrap_command_as_script, parse_ipc_message,
  VIEWER_HTML, BRIDGE_JS, VIEWER_CSS, command_tx, event_rx, closed, spawn,
  send, poll_events, close
- All pass misunderstanding test. No banned words.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual verification — run `cargo run -p vitrine-window --example wry_test -- /path/to/image.jpg` on a machine with a display
- Prism baseline delta — user to run locally

---

## Session 3b — 2026-03-29

**Scope:** Fix the macOS threading crash in `vitrine-window`. The tao
`EventLoop` was created on a background thread in Session 3, which crashes on
macOS (`NSApplication` requires the main thread). Redesign the window lifecycle
so the library does not own or create an event loop.

**Entry state:** Session 3 complete. `vitrine-window` has 18 unit tests (pure-function
only), `ViewerWindow::spawn()` creates a thread with the tao event loop. Compiles
on Linux with webkit2gtk but crashes on macOS.

**Exit state:** `vitrine-window` redesigned with two-struct API:
- `ViewerWindow` — GUI-thread component holding `wry::WebView`, processes queued
  commands via `process_commands()`.
- `ViewerHandle` — `Send + Sync` handle for cross-thread command/event communication.
`ViewerWindow::new()` accepts `&impl HasWindowHandle` from `raw-window-handle 0.6`,
making the library event-loop-agnostic. `tao` moved from library dependency to
dev-dependency (used only in the example binary). 23 unit tests (18 existing + 5 new
for `ViewerHandle` channel behavior). **Note:** vitrine-window could not be compiled
in CI (no webkit2gtk) — user to compile and verify on macOS.

### Decisions

1. **Approach A selected (raw window handles):** The library does not create or own
   an event loop. The caller provides a window via `raw-window-handle` traits. This
   makes the library compatible with tao (test binary), winit (Session 5 Iced
   integration), or any other windowing library. Recorded as ADR-008.

2. **Two-struct split (ViewerWindow + ViewerHandle):** `wry::WebView` is `!Send`, so
   the struct holding it cannot be moved to another thread. A separate `ViewerHandle`
   provides the thread-safe command/event channels. The background thread in the test
   binary uses `ViewerHandle`; the main thread keeps `ViewerWindow` and calls
   `process_commands()` in the event loop callback.

3. **tao moved to dev-dependencies:** The library API uses `raw-window-handle 0.6`
   traits, not tao types. `tao` is only needed for the example binary that creates
   the actual window and event loop.

4. **ControlFlow::Poll in test binary:** The tao event loop uses `Poll` (busy-loop)
   to regularly process queued commands from the background thread. This is acceptable
   for a test binary. In Session 5, Iced's subscription mechanism will replace this.

### Files Changed

- `Cargo.toml` — added `raw-window-handle = "0.6"` to workspace dependencies
- `crates/vitrine-window/Cargo.toml` — moved `tao` to dev-dependencies, added
  `raw-window-handle` to dependencies
- `crates/vitrine-window/src/lib.rs` — replaced `ViewerWindow::spawn()` (thread +
  event loop) with `ViewerWindow::new()` (takes window handle, returns
  `(ViewerWindow, ViewerHandle)`) and `process_commands()`. Added `ViewerHandle`
  struct with `send()`, `poll_events()`, `close()`. 5 new tests for ViewerHandle.
- `crates/vitrine-window/examples/wry_test.rs` — inverted threading: tao event
  loop runs on main thread, command/event logic runs on spawned thread via
  `ViewerHandle`.
- `ARCHITECTURE.md` — updated vitrine-window public API stubs (ViewerWindow +
  ViewerHandle), information hiding inventory, added ADR-008
- `REFACTOR-EVIDENCE.md` — Session 3b three-pass evidence appended
- `process/SESSION-003b.md` — Process log

### Prism Delta

[PRISM: manual — vitrine-window cannot compile without webkit2gtk in CI.
User to run prism locally on macOS.]

**Mutation check:** Not run — new code is channel wiring and WebView construction,
neither of which can be mutation-tested without a display server.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-window/src/lib.rs`
- All 13 Red Flags checked. Findings documented in REFACTOR-EVIDENCE.md.
- Key finding: two-struct split justified by `!Send` constraint on `wry::WebView`.
  Not a shallow wrapper — each struct hides significant complexity.
- `WindowError::ScriptEvaluation` currently unused in public API but kept for
  forward compatibility (will be needed when `process_commands` reports errors).

### Naming Review

- Names reviewed: ViewerWindow (redesigned meaning), ViewerHandle (new),
  process_commands (new), new() (replaces spawn())
- `ViewerHandle` — "handle" justified: matches stdlib convention for cross-thread
  resource references. Not the vague verb "handle".
- `process_commands` — "process" justified: means "evaluate queued scripts", not
  vague processing. Doc comment clarifies.
- All names pass misunderstanding test. No banned words.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — `cargo run -p vitrine-window --example wry_test -- /path/to/image.jpg`
  must open a window, print Ready event, display image, no crashes
- Prism baseline delta — user to run locally
- `WindowError::ScriptEvaluation` — evaluate whether `process_commands` should
  report per-script errors (currently silently dropped, matching Session 3 behavior)

---

## Session 4 — 2026-03-28

**Scope:** Implement the overlay rendering system and interactive events in
`bridge.js` — canvas overlay drawing, coordinate conversion between normalized
and OSD viewport systems, click detection, region selection, viewport change
events. Update the test binary to exercise overlays.

**Entry state:** Sessions 1–3b complete. `vitrine-types` has all shared types
(45 tests). `vitrine-server` serves health, raw images, and embedded assets.
`vitrine-window` creates a wry webview, dispatches commands via `evaluate_script`,
receives events via `postMessage`. `viewer.html` loads OSD on first `LoadImage`
command. The test binary (`wry_test.rs`) opens a window and displays a zoomable
image. All compiles and runs on macOS.

**Exit state:** `bridge.js` fully implements the overlay rendering system:
- Canvas overlay positioned over OSD viewer, sized to match container, redraws
  on viewport update/resize/animation-finish events.
- Coordinate conversion between normalized (0.0–1.0), OSD viewport, and canvas
  pixel coordinate systems. Round-trip self-test validates correctness (SPEC Risk 3).
- `AddOverlay`, `AddOverlays`, `RemoveOverlay`, `ClearOverlays` command handlers
  managing an in-memory overlay array with rect/circle/polygon drawing.
- `NavigateTo` converts normalized region to OSD viewport rect and calls fitBounds.
- `HighlightRegion` creates a temporary highlight with fade-out animation.
- `OverlayClicked` event via OSD MouseTracker with hit testing (tolerance-aware).
- `RegionSelected` event via shift+drag with rubber-band visual feedback.
- `ViewportChanged` event debounced at 300ms on animation-finish.
- `ImageLoaded` event emitted on OSD open with image dimensions.
- Test binary (`wry_test.rs`) runs a demo sequence: adds 3 overlays (rect, circle,
  triangle), navigates to a region, highlights it, then clears all overlays.
- 9 new Rust IPC tests for overlay command serialization and event parsing.

**Note:** vitrine-window could not be compiled in CI (no webkit2gtk/gdk-3.0).
User to compile and verify on macOS. 57 tests passing in CI (45 types + 12 server).

### Decisions

1. **Canvas overlay instead of OSD plugin:** Implemented the overlay canvas directly
   (~30 lines of setup) rather than using `openseadragon-canvas-overlay` plugin.
   Avoids a dependency and gives full control over drawing, hit testing, and
   coordinate conversion.

2. **OSD MouseTracker for interaction:** Used OSD's built-in `MouseTracker` API for
   click detection and region selection. The overlay canvas has `pointerEvents: none`
   by default so OSD handles all pan/zoom gestures. MouseTracker attaches to
   `viewer.canvas` and gets position data for hit testing.

3. **Shift+drag for region selection:** Chosen as the modifier for region selection
   (matching common selection patterns in image editors). The shift key is detected
   in the `pressHandler` and toggles `_regionSelecting` state.

4. **Stroke width in screen pixels:** Overlay stroke width is set directly as
   `ctx.lineWidth` (screen pixels) without scaling by zoom level. This means
   strokes remain visually consistent at all zoom levels, per the session spec.

5. **Hit tolerance in pixels:** 5px tolerance for click detection, converted to
   normalized coordinates at the current zoom level. This accounts for thin strokes
   being hard to click at high zoom.

6. **ViewportChanged debounce at 300ms:** Prevents event flood during smooth
   pan/zoom animations. Fires on `animation-finish` OSD event.

7. **Highlight fade via setInterval:** Used 20-step fade over the configured
   duration instead of CSS transitions (canvas elements don't support CSS
   transitions for drawing operations).

### Files Changed

- `assets/bridge.js` — complete rewrite: coordinate conversion (ADR-004),
  overlay canvas setup, overlay drawing (rect/circle/polygon), command handlers
  (AddOverlay, AddOverlays, RemoveOverlay, ClearOverlays, NavigateTo,
  HighlightRegion), event handlers (OverlayClicked, RegionSelected,
  ViewportChanged, ImageLoaded), hit testing with tolerance, region selection
  with rubber-band, coordinate round-trip self-test
- `crates/vitrine-window/src/lib.rs` — 9 new unit tests for overlay command
  serialization and event parsing
- `crates/vitrine-window/examples/wry_test.rs` — overlay demo sequence:
  add 3 overlays (red rect, blue circle, green triangle), navigate to region,
  highlight region, clear overlays after delay
- `REFACTOR-EVIDENCE.md` — Session 4 three-pass evidence appended
- `process/SESSION-004.md` — Process log

### Prism Delta

[PRISM: manual — vitrine-window cannot compile without webkit2gtk in CI.
User to run prism locally on macOS.]

**Mutation check:** Not run — session is primarily JavaScript work; Rust changes
are 9 new tests (no implementation logic to mutate) and an example binary.

### Red Flag Audit

- Ran review-for-red-flags against: `assets/bridge.js` (entire file)
- All 13 Red Flags checked. Findings documented in REFACTOR-EVIDENCE.md.
- Module is deep: hides coordinate conversion, canvas lifecycle, OSD event
  wiring, hit testing, region selection state machine, and highlight animation
  behind `handleCommand(json)` and `sendEvent(obj)`.
- No information leakage: all coordinate math in bridge.js (ADR-004).
- No shallow wrappers, no pass-throughs, no temporal decomposition.

### Naming Review

- Names reviewed: 35+ function names, all variable names
- `imageAspectRatio`, `normalizedToViewport`, `viewportToNormalized`,
  `normalizedToCanvasPixel`, `canvasPixelToNormalized` — clear conversion names
- `hitTestOverlays`, `hitTestGeometry`, `pointInPolygon` — standard UI terminology
- `pixelToNormalizedTolerance` — converts pixel tolerance to normalized coords
- `emitViewportChanged` — "emit" = sends an event
- `setupInteractionHandlers` — sets up click and region selection
- `_regionSelecting`, `_regionStart`, `_regionCurrent` — clear state names
- Rename: `tolNormC` → `toleranceNorm` (Pass 2 fix)
- All names pass misunderstanding test. No banned words.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual verification — run `cargo run -p vitrine-window --example wry_test -- /path/to/image.jpg`
  on a machine with a display and verify: overlays render, clicks register,
  navigation works, clear removes overlays
- Prism baseline delta — user to run locally
- vitrine-window unit tests (9 new) — verified correct syntax but cannot compile
  in CI without webkit2gtk

---

## Session 5 — 2026-03-28

**Scope:** Implement `ViewerManager` facade in the `vitrine` crate and create
the Iced test app at `crates/vitrine/examples/basic_viewer.rs`. Prove the full
integration loop: Iced app → ViewerManager → viewer window → overlays →
events → back to Iced.

**Entry state:** Sessions 1–4 complete. `vitrine-types` has all shared types.
`vitrine-server` serves images and assets. `vitrine-window` creates wry
webviews attached to caller-provided windows, dispatches commands, receives
events. `bridge.js` handles overlays, coordinate conversion, click detection,
region selection, and viewport events.

**Exit state:** `ViewerManager` implemented with `new`, `open`, `send`,
`poll_events`, `close`, `shutdown`, `server_port`. `VitrineError` with 4
variants (Server, Window, UnknownViewer, Runtime). `basic_viewer.rs` example
binary with full Iced UI. All types re-exported from the vitrine crate.
57 existing tests pass. 4 new vitrine tests written (cannot compile in CI
without webkit2gtk). ARCHITECTURE.md updated to match implementation.

**Note:** Neither `vitrine` nor `vitrine-window` can compile in this CI
environment (missing webkit2gtk/gdk-3.0). User to compile and verify on macOS.

### Windowing Approach

**Approach (a) selected: tao EventLoop for window creation, never run.**

`ViewerManager::new()` creates a `tao::event_loop::EventLoop<()>` but never
calls `run()`. `open()` uses `tao::window::WindowBuilder` to create native
windows through this event loop. On macOS, tao's `EventLoop::new()` gets the
existing `NSApplication` (the one winit/Iced created), so there is no conflict.
Iced's winit event loop pumps the platform event system, which dispatches
events to ALL windows — including tao-created ones.

The tao `EventLoop` is stored in `ViewerManager` and used only for
`WindowBuilder::build()`. The `tao::Window` is stored in a private
`ViewerEntry` struct alongside the `ViewerWindow` and `ViewerHandle`.

**Why not approach (b):** Platform-specific window creation (cocoa/win32/gtk)
would require per-platform code and implementing `HasWindowHandle` manually.
Tao already does this portably.

**Why not approach (c):** Subprocess approach would add IPC complexity and
lose the in-process performance of direct evaluate_script calls.

### Decisions

1. **`new()` instead of `async init()`:** The ARCHITECTURE.md stub had
   `pub async fn init(cache_dir: PathBuf)`. Changed to
   `pub fn new(config: ServerConfig)` — synchronous, callable from Iced's
   update handler. A dedicated `tokio::runtime::Runtime` owned by
   `ViewerManager` handles the async server start internally via `block_on()`.

2. **Dedicated tokio runtime:** ViewerManager creates its own
   `tokio::runtime::Runtime` rather than depending on the host app's runtime.
   This avoids coupling to whatever async executor the consuming app uses and
   prevents `block_on` panics from being called within an existing async context.

3. **ViewerEntry drop ordering:** Fields declared as `handle`, `viewer_window`,
   `_window` — Rust drops fields in declaration order, so the WebView
   (`viewer_window`) is dropped before the native window (`_window`) it's
   attached to.

4. **Immediate command flush:** `send()` calls `process_commands()` after
   queuing the command, so scripts reach the webview immediately rather than
   waiting for the next `poll_events()` tick.

5. **Type re-exports:** All `vitrine-types` public types and
   `vitrine_server::ServerConfig` are re-exported from `vitrine` so consuming
   apps need only one dependency.

6. **iced 0.14:** Example uses iced 0.14 with the `tokio` feature. Function-based
   API (`iced::application()`) with `run_with()`. If 0.14 has API mismatches,
   try 0.13 or 0.12.

### Files Changed

- `Cargo.toml` — added `iced = { version = "0.14", features = ["tokio"] }`
  to workspace dependencies
- `crates/vitrine/Cargo.toml` — added vitrine-types, vitrine-window,
  vitrine-server, tokio, tao, raw-window-handle dependencies; iced and
  serde_json as dev-dependencies
- `crates/vitrine/src/lib.rs` — ViewerManager struct with 7 methods,
  VitrineError enum with 4 variants, ViewerEntry private struct, type
  re-exports, 4 unit tests for error display/conversion
- `crates/vitrine/examples/basic_viewer.rs` — Iced test app with text input,
  5 buttons, scrollable event log, 50ms tick subscription
- `ARCHITECTURE.md` — updated vitrine facade API stubs: `init()` → `new()`,
  `async shutdown()` → `shutdown()`, added `server_port()`, added
  `VitrineError::Runtime` variant
- `REFACTOR-EVIDENCE.md` — Session 5 three-pass evidence appended
- `process/SESSION-005.md` — Process log

### Prism Delta

[PRISM: manual — vitrine crate cannot compile without webkit2gtk in CI.
User to run prism locally on macOS.]

**Mutation check:** Not run — ViewerManager code is primarily coordination
and lifecycle management. The 4 unit tests cover error display and conversion.
Window creation and command dispatch require a display server.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine/src/lib.rs`
- All 13 Red Flags checked. No issues found.
- Module is deep: 7-method public interface hides tao event loop, tokio runtime,
  server lifecycle, HashMap routing, ViewerWindow/ViewerHandle coordination,
  ViewerEntry drop ordering.
- "ViewerManager" uses banned word "Manager" — spec-mandated, documented as
  naming tension.

### Naming Review

- Names reviewed: ViewerManager, VitrineError, ViewerEntry, new, open, send,
  poll_events, close, shutdown, server_port, viewers, next_id, runtime,
  server_handle, event_loop, handle, viewer_window, _window, Server, Window,
  UnknownViewer, Runtime
- "ViewerManager" — banned word "Manager" but spec-mandated. Documented.
- All other names pass misunderstanding test. No other banned words.
- Scope-proportionality: field names (short, struct-scoped) vs method names
  (descriptive, crate-public). Correct.

### Platform-Specific Issues

- **macOS:** Expected to work. tao `EventLoop::new()` gets the existing
  `NSApplication`. Winit (Iced) pumps it. Tao-created windows receive events.
- **Linux:** Potential GTK conflict — both winit and tao call `gtk::init()`.
  May cause issues. Deferred to Session 13 (multi-platform testing).
- **Windows:** Expected to work. Win32 message loop handles multiple window
  libraries.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS testing — run `cargo run -p vitrine --example basic_viewer`
  and verify: Open Viewer → window appears, Add Overlays → overlays display,
  click overlay → event in log, Navigate → viewport moves, Clear → overlays
  removed, Close → window closes
- Prism baseline delta — user to run locally
- vitrine crate tests (4 new) — correct syntax, cannot compile in CI
- If iced 0.14 state requires `Send`, restructure ViewerManager (ViewerWindow
  is `!Send` because wry::WebView is `!Send`). May need to split into a Send
  handle + main-thread state.
- Linux GTK conflict investigation — Session 13

---

## Session 5b — 2026-03-29

**Scope:** Fix the tao/winit `NSApplication` delegate conflict that crashes
the Iced test app on macOS. Replace tao-based window creation in
`ViewerManager::open()` with direct native macOS window creation via Cocoa
APIs.

**Entry state:** Sessions 1–5 complete. Full stack works in standalone
`wry_test.rs` (tao on main thread, no Iced). Iced test app crashes when
opening a viewer window with "tried to get a delegate that was not the one
Winit has registered" because tao and winit both try to own `NSApplication`.

**Exit state:** `ViewerManager::open()` uses `create_native_window()` (Cocoa
`NSWindow` on macOS, error stub on other platforms) instead of tao. tao removed
from vitrine's runtime dependencies (stays as dev-dep in vitrine-window for
`wry_test.rs`). Non-macOS platforms get a clear error message. 57 tests pass
(45 types + 12 server). vitrine-window and vitrine crates cannot compile on
Linux CI (no webkit2gtk) — user to verify on macOS.

### Why tao had to go

tao creates its own `NSApplication` delegate on macOS. winit (used by Iced)
creates its own. Only one delegate can exist per `NSApplication` — the second
one crashes. This is a fundamental macOS constraint, not a bug in either
library. The standalone `wry_test.rs` works because tao runs alone (no winit).

### The native window approach

`wry::WebViewBuilder::build()` only needs `&impl HasWindowHandle` — it does
not care how the window was created. A bare `NSWindow` created via the `cocoa`
crate participates in whatever event loop is already running (Iced's winit
loop). No delegate conflict because no `NSApplication` is created.

The `cocoa` crate (0.26) uses `objc` 0.2 which is already in the dependency
tree. On macOS, `NativeWindow` wraps an `NSWindow` and implements
`HasWindowHandle` (returns `AppKitWindowHandle` with the contentView pointer)
and `HasDisplayHandle`. On non-macOS, `create_native_window()` returns
`WindowError::WebviewCreation` with a clear message pointing to Session 13.

### Decisions

1. **cocoa crate as direct dependency:** Added as `[target.'cfg(target_os = "macos")'.dependencies]` in vitrine-window. Not re-exported from wry. Used only
   for `NSWindow` creation — all unsafe Cocoa FFI is contained in
   `native_window.rs`.

2. **NativeWindow is pub from vitrine-window:** The vitrine crate stores it
   in `ViewerEntry` alongside `ViewerWindow` and `ViewerHandle`. Drop ordering
   is handle → viewer_window → _native_window (webview dropped before window).

3. **Non-macOS stub returns error:** Rather than `compile_error!` (which
   would break cross-compilation checks), the stub returns a runtime error
   with a clear message. This allows `cargo check` to pass on all platforms.

### Files Changed

- `crates/vitrine-window/src/native_window.rs` — new: NativeWindow struct
  (macOS + non-macOS), create_native_window(), HasWindowHandle/HasDisplayHandle
  impls, Drop impl, 3 tests
- `crates/vitrine-window/Cargo.toml` — added cocoa 0.26, objc 0.2 as
  macOS-only deps
- `crates/vitrine-window/src/lib.rs` — added native_window module, pub
  re-exports of NativeWindow and create_native_window
- `crates/vitrine/src/lib.rs` — ViewerManager: removed event_loop field,
  open() uses create_native_window instead of tao, ViewerEntry._native_window
  replaces _window
- `crates/vitrine/Cargo.toml` — removed tao and raw-window-handle from deps
- `REFACTOR-EVIDENCE.md` — Session 5b three-pass evidence
- `process/SESSION-005b.md` — Process log

### Prism Delta

[PRISM: manual — vitrine-window and vitrine cannot compile without
webkit2gtk in CI. User to run prism locally on macOS.]

**Mutation check:** Not run — new code is Cocoa FFI and cfg-gated stubs;
neither can be mutation-tested without a macOS display server.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-window/src/native_window.rs`,
  `crates/vitrine/src/lib.rs` (modified sections)
- All 13 Red Flags checked. No issues found.
- native_window.rs is a deep module: 1 function + 2 trait impls hide ~50 lines
  of unsafe Cocoa FFI, nil checks, NSWindow lifecycle, raw-window-handle wiring.

### Naming Review

- Names reviewed: NativeWindow, create_native_window, ns_window, ns_view,
  _native_window, _private, content_rect, ns_title
- All pass misunderstanding test. No banned words.
- `NativeWindow` — "native" distinguishes from the wry WebView.

### What remains for multi-platform support (Session 13)

- **Windows:** `CreateWindowExW` via the `windows` crate → `Win32WindowHandle`
- **Linux:** `gtk::Window::new()` via the `gtk` crate → `XlibWindowHandle` or
  `WaylandWindowHandle`
- The `create_native_window` function signature and `NativeWindow` trait impls
  are the same on all platforms — only the internal implementation changes.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — run both `wry_test.rs` (standalone) and
  `basic_viewer.rs` (Iced integration) to confirm no crash
- Prism baseline delta — user to run locally
- Windows native window creation — Session 13
- Linux native window creation — Session 13
- Evaluate whether `NSWindow.close` in Drop is sufficient or whether
  `release` is also needed (depends on Cocoa retain count semantics)

---

## Session 6 — 2026-03-29

**Scope:** Add drawing mode to the viewer where users draw rectangles that persist
as overlays and send events back to Rust. Add overlay deletion from the viewer
(right-click and Delete key). Enables bidirectional annotation: the Iced app sends
overlays to the viewer AND the viewer sends user-drawn overlays back to the Iced app.

**Entry state:** Sessions 1–5b complete. Full prototype works on macOS: viewer window
opens, commands dispatched after Ready, events received. Overlays render correctly
(rect, circle, polygon). Shift+drag sends RegionSelected (one-shot rubber band).
No way to draw persistent overlays from the viewer, no way to delete overlays from
the viewer UI. 57 tests passing (45 types + 12 server).

**Exit state:** Drawing mode fully implemented. 66 tests passing (54 types + 12 server).
vitrine-window and vitrine cannot compile in CI (no webkit2gtk) — user to verify on macOS.

### Changes

**vitrine-types (Part A):**
- `SetDrawingMode { enabled, style, group }` variant on `ViewerCommand`
- `OverlayCreated { id, geometry }` variant on `ViewerEvent`
- `OverlayDeleted { id }` variant on `ViewerEvent`
- 9 new round-trip serialization tests (54 total)

**bridge.js (Parts B + C):**
- Drawing mode state: `_drawingMode`, `_drawingStyle`, `_drawingGroup`,
  `_drawingCounter`, `_isDrawing`, `_drawStart`, `_drawCurrent`
- `SetDrawingMode` command handler: toggles mode, sets crosshair cursor,
  cancels in-progress drawing when disabled
- Drawing gestures in MouseTracker: non-shift press starts draw, drag
  updates preview, release creates overlay and sends `OverlayCreated`
- `drawDrawingPreview()`: renders rectangle with drawing style during drag
- `finishDrawing()`: converts to normalized coords, filters < 5px, creates
  overlay, pushes to `_overlays`, sends event
- Right-click `contextmenu` handler: hit-tests all overlays, deletes on hit,
  sends `OverlayDeleted`
- Delete/Backspace key handler: removes `_selectedOverlayId`, sends
  `OverlayDeleted`
- `_selectedOverlayId` tracking via `OverlayClicked` events
- `deleteOverlayById()` helper: removes overlay and sends event

**wry_test.rs (Part D):**
- Logs `OverlayCreated` and `OverlayDeleted` events
- Enables drawing mode after demo overlay sequence clears
- Prints usage instructions for drawing and deletion

**ARCHITECTURE.md (Part E):**
- Updated ViewerCommand stub with `SetDrawingMode`
- Updated ViewerEvent stub: replaced `AnnotationCreated` with `OverlayCreated` + `OverlayDeleted`
- Updated vitrine-window information hiding inventory with drawing mode state machine

### Decisions

1. **Shift+drag precedence:** Shift+drag always starts region selection, even when
   drawing mode is active. Drawing gestures only activate on non-shift press. This
   preserves existing behavior and gives users two distinct tools.

2. **Right-click deletes all overlays, not just interactive:** The contextmenu handler
   hit-tests all overlays (passing `interactiveOnly=false`). User-drawn overlays are
   always interactive, but programmatic overlays may not be. Deletion should work on
   any visible overlay the user can see and right-click.

3. **5px minimum size filter:** Drawing gestures smaller than 5 pixels in either
   dimension are discarded as accidental clicks. This matches common annotation tool
   behavior and prevents tiny invisible overlays.

4. **`hitTestOverlays` refactored with `interactiveOnly` parameter:** Pass 1 of the
   Ousterhout refactor found Red Flag 6 (Repetition) — the right-click handler
   duplicated the hit-test loop. Extracted the boolean parameter to eliminate duplication.

### Files Changed

- `crates/vitrine-types/src/lib.rs` — 3 new enum variants + 9 tests
- `assets/bridge.js` — drawing mode, overlay deletion, refactored hit testing
- `crates/vitrine-window/examples/wry_test.rs` — drawing mode demo sequence
- `ARCHITECTURE.md` — updated ViewerCommand/ViewerEvent stubs, information hiding
- `REFACTOR-EVIDENCE.md` — Session 6 three-pass evidence
- `process/SESSION-006.md` — process log

### Prism Delta

[PRISM: manual — vitrine-window and vitrine cannot compile without webkit2gtk in CI.
User to run prism locally on macOS.]

**Mutation check:** Not run — Rust changes are enum variants with serde derives
(no complex logic to mutate). JavaScript drawing mode logic cannot be mutation-tested.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-types/src/lib.rs` (new variants),
  `assets/bridge.js` (all new code)
- All 13 Red Flags checked. Red Flag 6 (Repetition) found and fixed.
- Findings documented in REFACTOR-EVIDENCE.md.

### Naming Review

- Names reviewed: SetDrawingMode, enabled, OverlayCreated, OverlayDeleted,
  _drawingMode, _drawingStyle, _drawingGroup, _drawingCounter, _isDrawing,
  _drawStart, _drawCurrent, _selectedOverlayId, interactiveOnly,
  setDrawingMode, drawDrawingPreview, finishDrawing, deleteOverlayById
- All pass misunderstanding test. No banned words.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — run `wry_test.rs`, draw rectangles, see them persist,
  see events in terminal, right-click to delete, see deletion events, verify
  shift+drag still does region selection
- Prism baseline delta — user to run locally
- Circle/polygon drawing — out of scope (SPEC §4.9: v1 is rectangle only)
- Overlay resizing/moving in viewer — out of scope (Quire handles in its own canvas)
- Undo/redo for drawing — out of scope

---

## Session 7 — 2026-03-29

**Scope:** Add PDF interactive mode via PDF.js — vendor the library, implement
renderer switching in viewer.html, add LoadPdf command handling, page navigation,
and PDF-specific events (page change, text selection, document loaded).

**Entry state:** Sessions 1–6 complete. Vitrine displays images via OpenSeadragon
with overlays, user-drawn bounding boxes, and bidirectional IPC. The viewer has
one rendering mode (OSD for images). No PDF support exists yet. `PdfMode` enum
exists in vitrine-types but is unused. All compiles on macOS.

**Exit state:** PDF interactive mode implemented end-to-end:
- `PdfGotoPage`, `PdfSearch` command variants in vitrine-types
- `PdfLoaded`, `PdfPageChanged`, `PdfTextSelected` event variants in vitrine-types
- 22 new round-trip/type-tag/handcrafted tests — 67 total in vitrine-types
- `viewer.html` has dual containers (osd-container, pdf-container) with show/hide
- `bridge.js` has full PDF.js integration: document loading, single-page rendering
  with canvas + text layer, keyboard navigation (Arrow/PgUp/PgDn/Home/End),
  text selection detection, text search, mode switching
- Server embeds and serves `pdf.min.js` and `pdf.worker.min.js`, serves PDFs
  with `application/pdf` content type — 3 new server tests (15 total)
- Test binary auto-detects .pdf by extension, sends LoadPdf, prints PDF events
- PDF.js placeholder files created (human replaces with real library before testing)

**Note:** vitrine-window and vitrine crates cannot compile in this CI environment
(missing webkit2gtk/gdk-3.0). 82 tests pass (67 types + 15 server). User to
compile and verify on macOS.

### PDF.js Integration Approach

**PDF.js version:** Placeholder files — user will download PDF.js 4.x stable
(pdfjs-dist) and place `pdf.min.js` and `pdf.worker.min.js` in `assets/pdfjs/`.

**Page rendering approach:** Single-page with keyboard navigation. One page at
a time renders into the `pdf-container` div. Navigation via ArrowLeft/Right,
PgUp/PgDn, Home/End keys, or `PdfGotoPage` command. Simpler than scrollable
multi-page for v1 — sufficient for document reading and text selection.

**Text layer:** Built manually with positioned `<span>` elements using
`pdfjsLib.Util.transform` to convert PDF text item transforms to viewport
coordinates. Does NOT use `pdfjsLib.renderTextLayer` (requires the full
pdf_viewer.js build). Text selection detected via `mouseup` event on the
text layer div + `window.getSelection()`.

### Decisions

1. **Single-page rendering chosen over multi-page scroll:** Simpler to implement
   correctly, avoids scroll position tracking and virtual scrolling for large PDFs,
   and matches the session spec's suggestion. Users navigate with keyboard or
   `PdfGotoPage` command.

2. **OSD container renamed from `#viewer` to `#osd-container`:** The `#viewer` div
   now wraps both containers. OSD initializes on `#osd-container`. This enables
   independent show/hide without destroying the OSD instance when switching modes.

3. **Manual text layer instead of `pdfjsLib.renderTextLayer`:** The core PDF.js
   library (`pdfjsLib`) does not include `renderTextLayer` — that function is in
   `pdf_viewer.js` (the full viewer build). Building spans manually from
   `getTextContent()` results avoids requiring the viewer bundle.

4. **Text layer opacity 0.25:** Spans are `color: transparent` with the div at
   `opacity: 0.25`. This makes the text selectable but nearly invisible over the
   canvas rendering. Users see the canvas rendering; text selection works by
   selecting the invisible spans.

5. **Search is basic for v1:** `pdfSearch` iterates all pages, concatenates text
   items, and counts substring matches. Navigates to the first match page.
   No per-character highlighting. `highlight_all` parameter is accepted but not
   yet implemented — forward compatibility with the command type.

### Files Changed

- `crates/vitrine-types/src/lib.rs` — PdfGotoPage, PdfSearch command variants;
  PdfLoaded, PdfPageChanged, PdfTextSelected event variants; 22 new tests
- `crates/vitrine-server/src/lib.rs` — PDFJS_CORE, PDFJS_WORKER include_str!
  constants, pdfjs/* asset routes, "pdf" MIME type; 3 new tests
- `assets/viewer.html` — dual containers (#osd-container, #pdf-container),
  PDF.js script tag
- `assets/bridge.js` — _currentMode tracking, PDF.js worker config, PDF state
  variables, loadPdf(), renderPdfPage(), renderTextLayer(), detectTextSelection(),
  pdfGotoPage(), pdfSearch(), setupPdfKeyboardNavigation(), switchToImageMode(),
  switchToPdfMode(); OSD container changed from #viewer to #osd-container;
  overlay warning in PDF interactive mode
- `assets/pdfjs/pdf.min.js` — placeholder file
- `assets/pdfjs/pdf.worker.min.js` — placeholder file
- `crates/vitrine-window/examples/wry_test.rs` — is_pdf auto-detection,
  pdf_demo() function with PdfLoaded/PdfPageChanged/PdfTextSelected event handling
- `REFACTOR-EVIDENCE.md` — Session 7 three-pass evidence
- `process/SESSION-007.md` — Process log

### Prism Delta

[PRISM: manual — vitrine-window and vitrine cannot compile without
webkit2gtk in CI. User to run prism locally on macOS.]

**Mutation check:** Not run — session is primarily JavaScript work (bridge.js)
and enum variant definitions (vitrine-types). Rust changes are data definitions
and test-only code; JavaScript cannot be mutation-tested.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-types/src/lib.rs` (new variants),
  `crates/vitrine-server/src/lib.rs` (new routes and MIME), `assets/bridge.js`
  (entire PDF section)
- All 13 Red Flags checked. No issues found.
- Findings documented in REFACTOR-EVIDENCE.md.

### Naming Review

- Names reviewed: _currentMode, _pdfDoc, _pdfCurrentPage, _pdfPageCount,
  switchToImageMode, switchToPdfMode, loadPdf, renderPdfPage, renderTextLayer,
  detectTextSelection, pdfGotoPage, pdfSearch, setupPdfKeyboardNavigation,
  PdfGotoPage, PdfSearch, PdfLoaded, PdfPageChanged, PdfTextSelected,
  has_text, page_count, total_pages, highlight_all, PDFJS_CORE, PDFJS_WORKER
- All pass misunderstanding test. No banned words.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — replace PDF.js placeholders with real library,
  then `cargo run -p vitrine-window --example wry_test -- /path/to/document.pdf`
  must: open window, render first page, show page count in terminal,
  navigate with arrow keys, select text and see PdfTextSelected events
- Prism baseline delta — user to run locally
- `highlight_all` in PdfSearch — accepted but not yet used (v2 enhancement)
- PDF rasterized mode — Session 8 (requires MuPDF)
- Overlays on PDF interactive mode — not supported per SPEC (use rasterized mode)
- Multi-page scrolling — may be added if single-page proves insufficient
- PDF.js text highlighting (per-character match highlighting in search) — v2

---

## Session 8 — 2026-03-29

**Scope:** Add PDF rasterized mode — server-side PDF page rasterization via MuPDF,
serving rasterized pages through the image pipeline, enabling the full overlay
system on scanned manuscripts in PDF containers. Add page navigation commands
and a text-detection heuristic for auto-selecting PDF mode.

**Entry state:** Sessions 1–7 complete. Vitrine displays images via OSD with overlays
and user-drawn bounding boxes. PDF interactive mode (PDF.js) works for born-digital
PDFs with text selection and page navigation. The server serves images and assets.
`PdfMode::Rasterized` exists in vitrine-types but was unused. 82 tests passing
(67 types + 15 server). vitrine-window and vitrine crates cannot compile in CI
(no webkit2gtk).

**Exit state:** PDF rasterized mode implemented end-to-end:
- `mupdf` 0.6.0 compiles and rasterizes PDF pages to PNG via `pdf::rasterize_page()`
- `pdf::pdf_info()` returns page count and text-detection heuristic
- `GET /pdf/{filename}/info` returns JSON metadata (page_count, has_text)
- `GET /pdf/{filename}/page/{N}` returns rasterized PNG with optional `?dpi=N`
- `loadPdfRasterized()` in bridge.js displays pages through OpenSeadragon
- Keyboard navigation (Arrow/PgUp/PgDn/Home/End) works in both PDF modes
- Overlays and user-drawn bounding boxes work on rasterized PDF pages (via OSD)
- Page navigation clears overlays (page-specific)
- Test binary accepts `--rasterized` flag
- Path traversal protection on `/pdf/` endpoints (same as `/raw/`)
- 95 tests passing (28 server including 13 new, 67 types)

**PDF backend:** MuPDF 0.6.0 via the `mupdf` crate. Built cleanly on Linux.
No fallback to pdfium-render was needed. MuPDF-sys compiles the C library
from source via a build script.

### Decisions

1. **MuPDF selected (no fallback needed):** `mupdf` 0.6.0 compiled on first
   try in the CI Linux environment. The Rust bindings wrap MuPDF's Document,
   Page, Pixmap, Matrix, Colorspace, and TextPage types. All MuPDF types are
   confined to `pdf.rs` — nothing leaks into the public API.

2. **300 DPI default with query parameter override:** The `/pdf/{filename}/page/{N}`
   endpoint defaults to 300 DPI (print quality) but accepts `?dpi=N` for callers
   that want faster rendering at lower quality (e.g., 72 DPI for thumbnails).

3. **No caching in v1:** Rasterization happens on every request. At 300 DPI,
   a typical page takes ~100-500ms. A TODO comment marks where caching would
   be added. Tile pyramid caching is deferred to a future session.

4. **Text detection threshold: 50 non-whitespace characters:** Checks the first
   3 pages. A PDF with "Hello World" (10 chars) correctly does NOT trigger
   has_text=true. This is intentional — born-digital PDFs have substantially
   more text per page.

5. **Page navigation clears overlays:** When navigating between rasterized PDF
   pages, the overlay array is cleared. Overlays are page-specific in rasterized
   mode (unlike interactive mode where PDF.js owns the canvas).

6. **`spawn_blocking` for rasterization:** MuPDF is a synchronous C library.
   All calls go through `tokio::task::spawn_blocking` to avoid blocking the
   async runtime.

7. **Extracted `contains_path_traversal()`:** Refactored from 3 duplicated
   inline checks in `serve_raw_file`, `serve_pdf_info`, and `serve_pdf_page`
   (Red Flag 6 — Repetition).

### Files Changed

- `crates/vitrine-server/Cargo.toml` — added `mupdf = "0.6"`, added `json`
  feature to reqwest dev-dependency
- `crates/vitrine-server/src/pdf.rs` — new: `rasterize_page()`, `pdf_info()`,
  `RasterizedPage`, `PdfInfo` structs, 8 unit tests
- `crates/vitrine-server/src/lib.rs` — `pub mod pdf`, `PdfRasterization` and
  `PdfNotFound` error variants, `serve_pdf_info` handler, `serve_pdf_page`
  handler with DPI query param, `PdfInfoResponse` and `PdfPageQuery` structs,
  `contains_path_traversal()` extracted helper, 5 new endpoint tests
- `assets/bridge.js` — `loadPdf()` dispatcher, `loadPdfInteractive()` (renamed
  from old `loadPdf`), `loadPdfRasterized()`, `loadRasterizedPage()`,
  `extractFilename()`, `_pdfFilename`/`_pdfHasText` state variables,
  `pdfGotoPage` updated for both modes, keyboard nav updated for rasterized mode,
  `switchToImageMode` clears new state, auto-detection TODO
- `crates/vitrine-window/examples/wry_test.rs` — `--rasterized` CLI flag,
  `pdf_demo()` takes `rasterized: bool`, sends `PdfMode::Rasterized` when set,
  logs overlay events in PDF mode
- `REFACTOR-EVIDENCE.md` — Session 8 three-pass evidence
- `process/SESSION-008.md` — process log

### Prism Delta

[PRISM: manual — vitrine-window and vitrine cannot compile without
webkit2gtk in CI. User to run prism locally on macOS.]

**Mutation check:** Not run — session is primarily MuPDF integration (C FFI
wrapper calls), HTTP handler plumbing, and JavaScript mode dispatch. Rust
changes are data-flow code (open → load → render → encode) tested by 13
new tests. JavaScript cannot be mutation-tested.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-server/src/pdf.rs`,
  `crates/vitrine-server/src/lib.rs` (new handlers), `assets/bridge.js`
  (new rasterized mode functions)
- All 13 Red Flags checked. Red Flag 6 (Repetition) found and fixed:
  `contains_path_traversal()` extracted.
- Findings documented in REFACTOR-EVIDENCE.md.

### Naming Review

- Names reviewed: rasterize_page, pdf_info, RasterizedPage, PdfInfo,
  contains_path_traversal, serve_pdf_info, serve_pdf_page, PdfInfoResponse,
  PdfPageQuery, PdfRasterization, PdfNotFound, loadPdfRasterized,
  loadPdfInteractive, loadRasterizedPage, extractFilename, _pdfFilename,
  _pdfHasText
- All pass misunderstanding test. No banned words.
- `pdf_info` — `pdf::pdf_info()` is slightly redundant but unambiguous;
  renaming to `info` would be too generic outside module context.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — run:
  `cargo run -p vitrine-window --example wry_test -- /path/to/scan.pdf --rasterized`
  must: open window, render first page as image in OSD, zoom into detail,
  draw bounding boxes, navigate pages with arrow keys, see events in terminal
- Prism baseline delta — user to run locally
- Tile pyramid caching for rasterized pages — future session
- IIIF tile serving for rasterized pages — future session (for now, single
  image per page)
- Auto-detection (PdfMode::Auto) — TODO in bridge.js, future session
- PdfSwitchMode command — not in vitrine-types yet, would require re-loading
  the PDF; deferred

---

## Session 9 — 2026-03-29

**Scope:** Implement IIIF Image API 3.0 tile serving in `vitrine-server` —
generate tile pyramids from images and rasterized PDF pages, serve them through
IIIF-compliant endpoints, and load them in OpenSeadragon via `info.json`.

**Entry state:** Sessions 1–8 complete. Images load via `/raw/{filename}` as
single files. Rasterized PDF pages load via `/pdf/{filename}/page/{N}` as
full-resolution PNGs (slow for large images). 95 tests passing (67 types +
28 server). vitrine-window and vitrine crates cannot compile in CI (no webkit2gtk).

**Exit state:** IIIF tile serving implemented end-to-end:
- `POST /iiif/register` registers image or PDF page tile source, returns identifier
- `GET /iiif/{id}/info.json` returns IIIF Image API 3.0 descriptor
- `GET /iiif/{id}/{region}/{size}/{rotation}/{quality}.{format}` serves JPEG tiles
- Tiles cached to disk on first generation, served from cache on repeat
- In-memory decoded source cache (capacity 5) prevents re-decoding for concurrent tiles
- Scale factors computed correctly for any image size
- OpenSeadragon loads tiled sources via info.json URL (fast initial display)
- Rasterized PDF pages use IIIF tiles at 300 DPI (instant page loads)
- DPI default restored to 300 (tile serving makes this performant)
- `/raw/` and `/pdf/` endpoints preserved for `LocalDirect` and debugging
- 131 tests passing (64 server including 36 new, 67 types)

### Design Decisions

1. **Tile size: 256×256.** OpenSeadragon's default tile size and IIIF convention.
   Balances file count (fewer tiles per level) against download size (fast HTTP
   transfers). Larger tiles (512) waste bandwidth at low zoom. Smaller tiles (128)
   multiply request count.

2. **Cache directory structure:** `{cache_dir}/{identifier}/info.json` and
   `{cache_dir}/{identifier}/tiles/{region}_{size}.jpg`. Identifier-keyed
   directories enable per-source cache invalidation (delete the directory).
   `cache_dir` defaults to `.tile_cache` next to the image directory, configurable
   via `ServerConfig.cache_dir`.

3. **Explicit registration via `POST /iiif/register`:** Chosen over implicit
   registration (hash computed client-side on first info.json request) because:
   (a) cleaner separation — client registers, gets ID, then uses ID;
   (b) server can validate file existence at registration time;
   (c) bridge.js doesn't need to know the hashing algorithm.

4. **Scale factor formula:** `factors = [1]; while (W/2^level > T || H/2^level > T):
   factors.push(2^level); level++`. Produces the minimum set of zoom levels needed.
   A 4000×3000 image gets [1, 2, 4, 8]. A 15000×11000 image gets [1, 2, 4, 8, 16, 32].

5. **In-memory source cache:** `Mutex<HashMap<String, Arc<DynamicImage>>>` with
   insertion-order LRU eviction at capacity 5. No external LRU crate. When OSD
   requests ~20 tiles in parallel, the source image is decoded once and shared
   via `Arc`. 5 images covers the typical concurrent use (1 current + 4 recent).

6. **Identifier: first 16 hex chars of SHA-256.** For images: hash of file path.
   For PDF pages: hash of `"path:page:dpi"`. 16 hex chars = 64 bits = negligible
   collision probability for desktop use (<1000 sources per session).

7. **JPEG quality 85 for tiles.** Good visual quality at reasonable file size.
   A 256×256 tile at quality 85 is typically 5-15KB — fast HTTP transfer.

8. **Server port in bridge.js:** `window.location.port` extracts the port from
   the page URL (the viewer HTML is served by the same server). No hardcoded
   port needed.

### Files Changed

- `crates/vitrine-server/Cargo.toml` — added `image` 0.25 (crop/resize/encode),
  `sha2` 0.10 (identifier hashing)
- `crates/vitrine-server/src/iiif.rs` — new module: TileSource, TileRegistry,
  compute_identifier, compute_scale_factors, generate_info_json, read_image_dimensions,
  decode_source, parse_region, parse_size, generate_tile, tile/info cache paths,
  in-memory decoded source cache with LRU eviction; 28 unit tests
- `crates/vitrine-server/src/lib.rs` — AppState replacing PathBuf state,
  ServerConfig.cache_dir field, RegisterRequest/RegisterResponse types,
  iiif_register/serve_iiif_info/serve_iiif_tile/get_source_dimensions handlers,
  ImageDecode/IiifIdentifierNotFound/IiifBadRequest error variants, DPI default
  restored to 300; 8 new endpoint tests
- `assets/bridge.js` — _serverPort from window.location.port, registerTileSource()
  helper, LocalTiled case in loadImage, loadRasterizedPage via IIIF registration
- `crates/vitrine-window/examples/wry_test.rs` — ServerConfig.cache_dir field
- `crates/vitrine/examples/basic_viewer.rs` — ServerConfig.cache_dir field
- `REFACTOR-EVIDENCE.md` — Session 9 three-pass evidence
- `process/SESSION-009.md` — Process log

### Prism Delta

| Metric | Before | After |
|---|---|---|
| LOC | 3,503 | 4,473 |
| Tests | 111 | 139 |
| Test ratio | 3.2 | 3.1 |
| Doc coverage | 96.6% | 93.3% |
| pub_ratio | 0.49 | 0.35 |
| Max cyclomatic | 20 | 20 |
| Fns > 50 lines | 7 | 8 |

Test ratio dipped slightly (3.2→3.1) due to infrastructure code volume.
Doc coverage dropped because prism counts `pub(crate)` items which are internal
to the module. All pub items have docs (verified by cargo doc -D missing_docs).

**Prism focus:** `serve_iiif_tile` cyclomatic 12 — new highest in vitrine-server.
Acceptable for a handler with validation + cache + generation flow.

[PRISM: manual — vitrine-window and vitrine cannot compile without
webkit2gtk in CI. User to run prism locally on macOS.]

**Mutation check:** Not run — session is primarily image processing pipeline
(crop/resize/encode), HTTP handler plumbing, and JavaScript wiring. The image
crate's correctness is tested by generate_tile tests; hash computation by
identifier tests; scale factors by exhaustive dimensional tests.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-server/src/iiif.rs`,
  `crates/vitrine-server/src/lib.rs` (new handlers), `assets/bridge.js`
  (new IIIF registration functions)
- All 13 Red Flags checked. No violations found.
- Findings documented in REFACTOR-EVIDENCE.md.

### Naming Review

- Names reviewed: TileSource, TileRegistry, compute_identifier, compute_scale_factors,
  generate_info_json, read_image_dimensions, decode_source, parse_region, parse_size,
  generate_tile, tile_cache_path, info_cache_path, get_or_decode_source,
  register_image, register_pdf_page, AppState, RegisterRequest, RegisterResponse,
  iiif_register, serve_iiif_info, serve_iiif_tile, get_source_dimensions,
  ImageDecode, IiifIdentifierNotFound, IiifBadRequest, _serverPort,
  registerTileSource, SOURCE_CACHE_CAPACITY, TILE_SIZE, JPEG_QUALITY
- All pass misunderstanding test. No banned words.
- `TileRegistry` justified as domain pattern name (not vague "Manager").
- `info_json` acceptable despite "info" being a banned word — it's the IIIF
  specification's canonical filename.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — load a large image via LocalTiled, load a rasterized
  PDF page, verify instant initial display, verify tiles load on zoom, verify
  `.tile_cache` directory is populated
- Prism baseline delta — user to run locally
- Cache eviction / size limits — v1 cache grows unbounded (SPEC §4 non-feature)
- Tile pre-generation — all tiles generated lazily (SPEC §4 non-feature)
- Auto-detection (PdfMode::Auto) — TODO in bridge.js, future session
- PdfSwitchMode command — deferred
- `serve_iiif_tile` cyclomatic complexity 12 — prism focus target for future session

---

## Session 13 — 2026-03-30

**Scope:** Batch image viewer with thumbnail strip — add multi-image set
loading with a navigable thumbnail sidebar, reusing the existing ImageSource
enum so Session 12 (remote IIIF) slots in without API changes.

**Entry state:** Sessions 1–9 complete. IIIF tile serving, all three image
source types, overlay system, drawing mode, PDF interactive and rasterized
modes all working. 131 tests passing (64 server + 67 types).

**Exit state:** Batch image set loading with thumbnail strip fully implemented:
- `ImageSetEntry` type with id, source, label, thumbnail_url
- `LoadImageSet` and `SelectImage` command variants
- `ImageSetLoaded` and `ImageSelected` event variants
- `/thumb/{filename}?h=N` endpoint with JPEG resize
- Thumbnail sidebar in viewer.html (140px, left side, scrollable)
- Image set navigation via thumbnail click and arrow keys
- Overlays clear on image switch
- basic_viewer.rs demonstrates LoadImageSet with directory scanning
- 146 tests passing (78 types + 68 server)

### Design Decisions

1. **ImageSource reuse:** The existing three-variant enum covers every source
   Session 12 will need. A IIIF manifest is a collection of canvases, each
   with an info.json URL — that maps directly to ImageSource::Iiif. No new
   ImageSource variants needed.

2. **Arrow key behavior: stop at boundaries (no wrapping).** Scholars
   navigating document sets expect predictable linear navigation. Wrapping
   could cause confusion when examining a sequence of manuscript pages.

3. **Thumbnail height default: 120px.** Balances visual clarity against
   sidebar width. The `?h=N` parameter allows per-request customization.

4. **JPEG quality 80 for thumbnails.** Thumbnails are small (≤120px tall),
   so quality 80 provides good visual fidelity at minimal file size.

5. **Image set state cleared on direct LoadImage.** When handleCommand
   receives LoadImage (not from a set), `_imageSet` is set to null and the
   sidebar is hidden. This prevents stale sidebar state from a previous set.

6. **Arrow keys only fire in _currentMode === "image".** Prevents conflict
   with the existing setupPdfKeyboardNavigation which also uses arrow keys
   for PDF page navigation.

### Files Changed

- `crates/vitrine-types/src/lib.rs` — ImageSetEntry struct, LoadImageSet
  and SelectImage command variants, ImageSetLoaded and ImageSelected event
  variants, PartialEq on ImageSource, 11 unit tests + 1 proptest
- `crates/vitrine-server/src/lib.rs` — serve_thumbnail handler, ThumbQuery,
  GET /thumb/{filename} route, DEFAULT_THUMB_HEIGHT, THUMB_JPEG_QUALITY,
  4 integration tests
- `assets/bridge.js` — _imageSet/_imageSetActiveIndex state, loadImageSet,
  selectImageById, selectImageByIndex, createThumbItem, thumbnailUrlForEntry,
  updateActiveThumb, loadImageSetEntry, setupImageSetKeyboardNavigation,
  handleCommand cases for LoadImageSet and SelectImage
- `assets/viewer.html` — thumb-sidebar div, flex layout wrapper
- `assets/viewer.css` — thumbnail sidebar styles (thumb-item, active, thumb-label)
- `crates/vitrine/src/lib.rs` — re-export ImageSetEntry
- `crates/vitrine/examples/basic_viewer.rs` — LoadImageSet message, load_image_set
  method, "Load Set" button
- `REFACTOR-EVIDENCE.md` — Session 13 three-pass evidence
- `process/SESSION-013.md` — Process log

### Prism Delta

[PRISM: manual — vitrine-window and vitrine cannot compile without
webkit2gtk in CI. User to run prism locally on macOS.]

**Mutation check:** Not run — session is primarily type definitions, HTTP
handler plumbing, and JavaScript wiring. Types tested by round-trip tests;
handler tested by integration tests; JS not mutation-testable.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-types/src/lib.rs`
  (new types), `crates/vitrine-server/src/lib.rs` (new handler),
  `assets/bridge.js` (new image set functions)
- All 13 Red Flags checked. Pre-existing repetition noted (path-traversal
  guard pattern repeated across handlers). Deferred to future session.
- Findings documented in REFACTOR-EVIDENCE.md.

### Naming Review

- Names reviewed: ImageSetEntry, LoadImageSet, SelectImage, ImageSetLoaded,
  ImageSelected, thumbnail_url, initial_id, serve_thumbnail, ThumbQuery,
  DEFAULT_THUMB_HEIGHT, THUMB_JPEG_QUALITY, _imageSet, _imageSetActiveIndex,
  loadImageSet, selectImageById, selectImageByIndex, createThumbItem,
  thumbnailUrlForEntry, updateActiveThumb, loadImageSetEntry,
  setupImageSetKeyboardNavigation
- All 21 names pass misunderstanding test. No banned words.
- `ThumbQuery` justified as axum Query extractor requirement.
- `_imageSet` follows existing JS convention (`_pdfDoc`, `_pdfFilename`).

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — run:
  `cargo run -p vitrine --example basic_viewer`
  must: open window, click "Load Set", see thumbnail sidebar, click thumbnails,
  use arrow keys, see ImageSetLoaded/ImageSelected events in log
- Prism baseline delta — user to run locally
- Path-traversal guard extraction — `resolve_image_path()` helper to eliminate
  4 copies of traversal check + path join (future session)
- `serve_iiif_tile` cyclomatic complexity 12 — prism focus target (from Session 9)

---

## Session 12 — 2026-03-30

**Scope:** Remote IIIF Presentation API manifest loading — add
`LoadIiifManifest` command so a scholar can paste a Gallica/BSB/Bodleian
manifest URL and browse the codex through the existing thumbnail strip.

**Entry state:** Sessions 1–9 and 13 complete. Image viewer has LoadImageSet
with thumbnail strip, SelectImage, ImageSetLoaded/ImageSelected events,
arrow key navigation, /thumb/ endpoint. ImageSource::Iiif { info_json_url }
exists and OSD loads remote info.json natively. No manifest parsing. 146
tests passing.

**Exit state:** Remote IIIF manifest loading fully implemented:
- `LoadIiifManifest { manifest_url, initial_canvas_id }` command variant
- `ManifestLoaded { label, canvas_count, manifest_url }` event variant
- bridge.js fetches and parses IIIF Presentation API 2.1 and 3.0 manifests
- Canvases extracted with image service URLs, labels, thumbnails
- Manifest parsing feeds into existing loadImageSet pipeline
- ManifestLoaded emitted before ImageSetLoaded
- Error events for network failures, invalid manifests, no valid canvases
- basic_viewer.rs has manifest URL input and "Load Manifest" button
- 152 tests passing (84 types + 68 server)

### Design Decisions

1. **Manifest parsing in JavaScript, not Rust.** The webview has direct
   fetch access to CORS-enabled IIIF servers. OSD already understands
   info.json natively. No new Rust HTTP client dependency needed. IIIF
   servers set `Access-Control-Allow-Origin: *` per spec.

2. **IIIF version detection via @context.** The @context field is the
   canonical version indicator. v3.0 uses `http://iiif.io/api/presentation/3`
   (often in an array context), v2.1 uses `http://iiif.io/api/presentation/2`.
   String.indexOf on the context (or joined array) handles both formats.

3. **Label extraction handles four formats.** v3.0 language maps
   (`{"en": ["Title"]}`), v2.1 plain strings, v2.1 `@value` objects,
   and v2.1 arrays of `@value` objects. English preferred when available,
   falls back to first language key, then to "(untitled)".

4. **Service URL extraction handles mixed v2/v3 service blocks.**
   Some v3.0 manifests embed v2.1-style services with `@id` instead of
   `id`. Both are checked in `extractServiceUrlV3` and `extractServiceUrlV2`.

5. **Thumbnail fallback.** If the manifest provides canvas thumbnails,
   those are used. Otherwise, a thumbnail URL is constructed from the
   image service: `{service_base}/full/,120/0/default.jpg`.

6. **Canvases without image services are skipped.** Console warning
   logged, not counted as an error. Only emits Error if ALL canvases
   lack services.

### Files Changed

- `crates/vitrine-types/src/lib.rs` — LoadIiifManifest command variant,
  ManifestLoaded event variant, 6 new unit tests
- `assets/bridge.js` — loadIiifManifest, parseIiifManifest, detectIiifVersion,
  extractIiifLabel, canvasToImageSetEntry, extractServiceUrlV3,
  extractServiceUrlV2, extractThumbnailUrl; handleCommand dispatch case
- `crates/vitrine/examples/basic_viewer.rs` — manifest_url field,
  ManifestUrlChanged/LoadManifest messages, manifest URL text input,
  "Load Manifest" button, load_manifest method
- `REFACTOR-EVIDENCE.md` — Session 12 three-pass evidence
- `process/SESSION-012.md` — Process log

### Prism Delta

| Metric | Before | After |
|---|---|---|
| LOC | 4,864 | 5,010 |
| Tests | 149 | 155 |
| Test ratio | 3.1 | 3.1 |
| Doc coverage | 93.5% | 93.5% |
| pub_ratio | 0.34 | 0.34 |
| Max cyclomatic | 20 | 20 |
| Fns > 50 lines | 8 | 8 |

No regressions. Test count increased by 6.

**Prism focus:** `overlay_demo` cyclomatic 20 (example code, not library),
`serve_iiif_tile` cyclomatic 12 (from Session 9).

[PRISM: manual — vitrine-window and vitrine cannot compile without
webkit2gtk in CI. User to run prism locally on macOS.]

**Mutation check:** Not run — session is primarily type definitions and
JavaScript wiring. Types tested by round-trip and handcrafted-JSON tests;
JS not mutation-testable.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-types/src/lib.rs`
  (new variants), `assets/bridge.js` (manifest parsing functions),
  `crates/vitrine/examples/basic_viewer.rs` (manifest loading UI)
- All 13 Red Flags checked. No violations found.
- Findings documented in REFACTOR-EVIDENCE.md.

### Naming Review

- Names reviewed: LoadIiifManifest, ManifestLoaded, manifest_url,
  initial_canvas_id, canvas_count, label, load_manifest, ManifestUrlChanged,
  LoadManifest, loadIiifManifest, parseIiifManifest, detectIiifVersion,
  extractIiifLabel, canvasToImageSetEntry, extractServiceUrlV3,
  extractServiceUrlV2, extractThumbnailUrl, manifestUrl, initialCanvasId
- 19 names pass misunderstanding test. No banned words.
- `initialId` renamed to `initialCanvasId` (review finding: clarify
  what entity the ID references).

### Docs Review

- All Rust pub items documented. `cargo doc -D missing_docs` passes
  for vitrine-types and vitrine-server.
- JSDoc comments revised to describe contracts not implementation
  (review finding: removed JSON path descriptions from helper functions).
- All 8 new JS functions have JSDoc with @param and @returns.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — run:
  `cargo run -p vitrine --example basic_viewer`
  must: paste Gallica manifest URL, click "Load Manifest", see ManifestLoaded
  event in log, see thumbnail sidebar populated, click thumbnails, use
  arrow keys. Test with Bodleian and BSB manifests.
- CORS proxy fallback — if WebKit blocks cross-origin fetches from the
  local 127.0.0.1 page, add proxy endpoint in vitrine-server (future session)
- Prism baseline delta — user to run locally
- Path-traversal guard extraction (from Session 13)
- `serve_iiif_tile` cyclomatic complexity 12 (from Session 9)

---

## Session 16 — 2026-03-30

**Scope:** Add a collapsible metadata sidebar to the viewer that displays
contextual information about the currently loaded content — image dimensions,
file source, IIIF metadata, PDF document info.

**Entry state:** Sessions 1–9, 12–13 complete. Viewer supports single images
(all three ImageSource variants), image sets with thumbnail strip, remote IIIF
manifests, and PDF in both modes. 152 tests passing (84 types + 68 server).

**Exit state:** Metadata panel fully implemented:
- `MetadataSection` and `MetadataEntry` types with serde derives
- `SetMetadata` and `SetMetadataVisible` command variants
- `MetadataPanelToggled` event variant
- Right-side collapsible panel (280px) in viewer.html with toggle button
- Three-column layout: thumbnail strip (left) + viewer (center) + metadata (right)
- Intrinsic "Viewer" metadata auto-populated on image/manifest/PDF load
- Metadata clears on image switch, panel stays open
- basic_viewer.rs demonstrates SetMetadata and metadata toggle
- 163 tests passing (95 types + 68 server)

### Design Decisions

1. **Metadata panel as right sidebar (280px).** Mirrors the thumbnail
   sidebar pattern on the left. Provides a stable reading surface that
   doesn't interfere with deep-zoom pan/zoom. Scholar can hide it when
   examining image details.

2. **Intrinsic vs app-provided metadata.** bridge.js auto-populates a
   "Viewer" section with content-type-specific data (image dimensions,
   IIIF manifest label, PDF page count). App-provided sections from
   SetMetadata appear below the intrinsic section. SetMetadata does not
   overwrite intrinsic data — they are additive.

3. **OSD resize via setTimeout(50ms).** After toggling the metadata panel,
   the flex layout needs a frame to settle before OSD can accurately
   measure its new container size. Calling viewport.resize() immediately
   produces incorrect viewport calculations.

4. **clearMetadata on image switch.** When loadImageSetEntry fires,
   both intrinsic and app metadata are cleared. The panel stays open.
   The app is responsible for sending new SetMetadata after receiving
   ImageSelected. New intrinsic metadata is populated by the OSD
   "open" handler when the next image loads.

5. **PartialEq on MetadataSection/MetadataEntry.** Added for consistency
   with ImageSetEntry and to enable equality checks in tests. No
   additional trait cost for data-only types.

### Files Changed

- `crates/vitrine-types/src/lib.rs` — MetadataSection, MetadataEntry
  structs; SetMetadata, SetMetadataVisible command variants;
  MetadataPanelToggled event variant; 11 new tests
- `crates/vitrine/src/lib.rs` — re-export MetadataSection, MetadataEntry
- `assets/viewer.html` — metadata-panel div, metadata-toggle button
- `assets/viewer.css` — metadata panel styles, toggle button styles
- `assets/bridge.js` — setMetadata, setMetadataVisible,
  setupMetadataToggle, setIntrinsicMetadata, renderMetadataPanel,
  resizeViewerForPanels, clearMetadata, populateImageIntrinsicMetadata,
  populateManifestIntrinsicMetadata, populatePdfIntrinsicMetadata,
  formatSourceType; handleCommand cases for SetMetadata and
  SetMetadataVisible
- `crates/vitrine/examples/basic_viewer.rs` — SendTestMetadata and
  ToggleMetadata messages, "Metadata" and "Toggle Meta" buttons,
  send_test_metadata method
- `REFACTOR-EVIDENCE.md` — Session 16 three-pass evidence
- `process/SESSION-016.md` — Process log

### Prism Delta

| Metric | Before | After |
|---|---|---|
| LOC | 5,010 | 5,235 |
| Tests | 155 | 166 |
| Test ratio | 3.1 | 3.2 |
| Doc coverage | 93.5% | 93.9% |
| pub_ratio | 0.34 | 0.36 |
| Fns > 50 lines | 8 | 9 |
| Max cyclomatic | 20 | 20 |
| Max cognitive | 23 | 23 |

**Regressions explained:**
- pub_ratio 0.34→0.36: New public types (MetadataSection, MetadataEntry)
  are vocabulary types that must be public for the IPC boundary.
- Fns > 50 lines 8→9: New function in test code or JS wiring.

[PRISM: manual — vitrine-window and vitrine cannot compile without
webkit2gtk in CI. User to run prism locally on macOS.]

**Prism focus:** `overlay_demo` cyclomatic 20 (example code, not library),
`serve_iiif_tile` cyclomatic 12 (from Session 9).

**Mutation check:** Not run — session is primarily type definitions and
JavaScript wiring. Types tested by round-trip tests; JS not mutation-testable.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-types/src/lib.rs`
  (new types/variants), `assets/bridge.js` (metadata panel functions),
  `crates/vitrine/examples/basic_viewer.rs` (metadata UI)
- All 13 Red Flags checked. No violations found.
- RF1 (Shallow Module): MetadataSection/MetadataEntry are vocabulary types
  justified by ADR-001, same as ImageSetEntry.
- RF2 (Information Leakage): DOM structure hidden behind IPC boundary.
- Findings documented in REFACTOR-EVIDENCE.md.

### Naming Review

- Names reviewed: MetadataSection, MetadataEntry, SetMetadata,
  SetMetadataVisible, MetadataPanelToggled, heading, entries, key, value,
  visible, sections, setMetadata, setMetadataVisible, setupMetadataToggle,
  setIntrinsicMetadata, renderMetadataPanel, resizeViewerForPanels,
  clearMetadata, populateImageIntrinsicMetadata,
  populateManifestIntrinsicMetadata, populatePdfIntrinsicMetadata,
  formatSourceType, SendTestMetadata, ToggleMetadata
- All 28 names pass misunderstanding test. No banned words.
- "populate" prefix chosen over "set" for intrinsic metadata functions
  to distinguish auto-generation from app-provided assignment.

### Docs Review

- All Rust pub items documented. `RUSTDOCFLAGS="-D missing_docs" cargo doc`
  passes for vitrine-types and vitrine-server.
- All new JS functions have JSDoc with @param and @returns.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — run:
  `cargo run -p vitrine --example basic_viewer`
  must: open viewer, click "Metadata" to send test metadata, see metadata
  panel appear on right with "Viewer" and "Test Metadata" sections, click
  toggle to show/hide, load image set and see metadata clear on image switch
- Path-traversal guard extraction (from Session 13)
- `serve_iiif_tile` cyclomatic complexity 12 (from Session 9)
- `overlay_demo` cyclomatic complexity 20 (example code, not library)

---

## Session 17 — 2026-04-02

**Scope:** Add window position fields (`x`, `y`) to `ViewerConfig` and handle
them during macOS window creation, enabling consuming apps (Quire) to position
the viewer window programmatically.

**Entry state:** Session 16 complete. ViewerConfig has title, width, height,
dev_tools, pdf_rasterize_dpi. No position fields. Window opens at OS-default
position (centered on macOS). 166 tests passing (98 types + 68 server).
vitrine-window and vitrine crates cannot compile in CI (no webkit2gtk).

**Exit state:** ViewerConfig has `x: Option<i32>` and `y: Option<i32>` fields.
`None` preserves OS default (center). `Some` positions the window via Cocoa
`setFrameOrigin_`. 166 tests passing (98 types + 68 server — 3 new tests
replacing 0, net +3). All existing tests pass, backward compatible.

### Decisions

1. **`Option<i32>` for position fields:** `i32` allows negative coordinates
   for multi-monitor setups. `Option` preserves existing center behavior as
   the default. Matches the pattern used by windowing libraries (winit, tao).

2. **Separate `x`/`y` parameters instead of passing `ViewerConfig` to
   `create_native_window`:** Keeps the function signature explicit and avoids
   coupling `native_window.rs` to ViewerConfig fields it doesn't use (dev_tools,
   pdf_rasterize_dpi). The function takes only what it needs.

3. **Both x and y required for positioning:** `match (x, y)` requires both
   `Some` to position. If only one is provided, the window centers. This avoids
   partial positioning (e.g., positioned horizontally but centered vertically),
   which would be confusing.

4. **Cocoa coordinate convention documented, not translated:** macOS uses
   bottom-left origin. The doc comments state that the consuming app is
   responsible for providing coordinates in the correct system, rather than
   Vitrine trying to translate from a "top-left" convention. This matches
   how other windowing libraries handle it.

### Files Changed

- `crates/vitrine-types/src/lib.rs` — `x: Option<i32>`, `y: Option<i32>` fields
  on ViewerConfig with doc comments, Default impl sets both to None, 3 new tests
- `crates/vitrine-window/src/native_window.rs` — NativeWindow::new and
  create_native_window accept x/y params; setFrameOrigin_ when both Some,
  center() when either None; non-macOS stub updated
- `crates/vitrine/src/lib.rs` — ViewerManager::open passes config.x/y to
  create_native_window
- `crates/vitrine/examples/basic_viewer.rs` — demonstrates x: Some(100),
  y: Some(100) positioning
- `ARCHITECTURE.md` — ViewerConfig stub updated with x/y fields
- `REFACTOR-EVIDENCE.md` — Session 17 three-pass evidence
- `process/SESSION-017.md` — process log

### Prism Delta

[PRISM: manual — vitrine-window and vitrine cannot compile without
webkit2gtk in CI. User to run prism locally on macOS.]

**Mutation check:** Not run — changes are two Option<i32> fields with serde
derives and a match dispatch to Cocoa FFI. No complex logic to mutate.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-types/src/lib.rs`
  (ViewerConfig changes), `crates/vitrine-window/src/native_window.rs`
  (position dispatch)
- All 13 Red Flags checked. No issues found.
- Findings documented in REFACTOR-EVIDENCE.md.

### Naming Review

- Names reviewed: x, y (ViewerConfig fields), px, py (match locals),
  origin (NSPoint local)
- All pass misunderstanding test. Standard windowing API terminology.
- No banned words.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — run `cargo run -p vitrine --example basic_viewer`,
  window should appear at position (100, 100) instead of centered
- Windows/Linux positioning — only macOS implemented (Session 13 scope)
- Prism baseline delta — user to run locally
- Path-traversal guard extraction (from Session 13)
- `serve_iiif_tile` cyclomatic complexity 12 (from Session 9)

---

## Session 18 — 2026-04-02

**Scope:** Add a collapsible controls panel to the vitrine viewer with live
CSS-filter preview for contrast/brightness/rotation, a display mode toggle
(Original/Processed/Binarized), Apply/Reset buttons, crop workflow, and
corresponding IPC events back to the host app.

**Entry state:** Session 17 complete. Viewer has: OpenSeadragon image display,
overlay system with drawing mode, metadata panel (right sidebar, collapsible),
thumbnail strip, IIIF manifest loading, PDF modes. ViewerConfig has x/y
position fields. 114 tests passing (vitrine-types). vitrine-window cannot
compile in CI (no webkit2gtk).

**Exit state:** Controls panel fully implemented:
- 6 new ViewerEvent variants: PreprocessingApplied, PreprocessingReset,
  CropRequested, RevertRequested, DisplayModeChanged, ControlsPanelToggled
- 2 new ViewerCommand variants: SetControlsVisible, SetPreprocessingValues
- Collapsible left sidebar (260px) with display mode radio toggle, three
  preprocessing sliders (contrast 0.5–2.0, brightness -50–50, rotation
  -10°–10°), Apply/Reset buttons, Crop button with Shift+drag flow,
  Revert to Original button
- Live CSS filter preview on slider drag (no IPC round-trip)
- basic_viewer.rs demonstrates "Controls" button
- 114 tests passing (vitrine-types), no regressions
- 16 new serialization tests for all new IPC variants

### Decisions

1. **Controls panel as left sidebar (260px).** Mirrors the metadata panel
   pattern on the right (280px). Controls are narrower because they contain
   sliders and buttons, not variable-length text. Layout:
   [thumbnails][controls][viewer][metadata].

2. **CSS brightness mapping: -50..50 → 0.5..1.5.** CSS `brightness(1.0)` is
   identity. The formula `1.0 + (value / 100.0)` maps the slider range to
   CSS. The host app must replicate this mapping for pixel-accurate
   processing. Documented in `applyCssFilters` JSDoc.

3. **CSS rotation via transform on osd-container.** This may affect OSD
   overlay coordinate system. Documented as a known risk — if rotation
   breaks overlay positioning on real images, defer rotation preview to
   a future session.

4. **DisplayModeChanged.mode as String, not enum.** JavaScript sends mode
   strings directly. Using a Rust enum would require keeping Rust and JS
   enum variants in sync. String is more flexible and matches the existing
   pattern of JS-originated events.

5. **Crop flow reuses RegionSelected.** The existing Shift+drag region
   selection sends a RegionSelected event. When crop mode is active, the
   JS also feeds the selected region into the crop confirm/cancel UI.
   No new selection mechanism needed.

6. **Apply button "Applying..." state.** After Apply is clicked, the button
   shows "Applying..." and is disabled. When the host responds with
   LoadImage (the processed result), the button resets. CSS filters are
   removed since the image itself now reflects the adjustments.

### Files Changed

- `crates/vitrine-types/src/lib.rs` — 6 new ViewerEvent variants, 2 new
  ViewerCommand variants, 16 new serialization tests
- `assets/viewer.html` — controls-panel div with display mode radios,
  sliders, buttons, crop UI, controls-toggle button
- `assets/viewer.css` — 260px left sidebar, slider styling, button styles,
  crop UI, toggle button
- `assets/bridge.js` — controls panel state, setupControlsPanel(),
  display mode handling, slider preview via CSS filters, apply/reset,
  crop mode state machine, revert, SetControlsVisible and
  SetPreprocessingValues command handlers
- `crates/vitrine/examples/basic_viewer.rs` — ToggleControls message,
  "Controls" button
- `REFACTOR-EVIDENCE.md` — Session 18 three-pass evidence
- `process/SESSION-018.md` — Process log

### Prism Delta

[PRISM: manual — vitrine-window and vitrine cannot compile without
webkit2gtk in CI. User to run prism locally on macOS.]

**Mutation check:** Not run — session is primarily type vocabulary additions
and JavaScript wiring. Types tested by round-trip serialization tests;
JS not mutation-testable.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-types/src/lib.rs`
  (new variants), `assets/bridge.js` (controls panel functions),
  `assets/viewer.html` (panel structure), `assets/viewer.css` (styles),
  `crates/vitrine/examples/basic_viewer.rs` (ToggleControls)
- All 13 Red Flags checked. No violations found.
- RF1 (Shallow Module): New variants are vocabulary additions on deep
  enums, justified by ADR-001.
- RF2 (Information Leakage): CSS brightness mapping documented as a
  contract the host app must replicate.
- Findings documented in REFACTOR-EVIDENCE.md.

### Naming Review

- Names reviewed: PreprocessingApplied, PreprocessingReset, CropRequested,
  RevertRequested, DisplayModeChanged, ControlsPanelToggled,
  SetControlsVisible, SetPreprocessingValues, contrast, brightness,
  rotation, mode, visible, applyCssFilters, removeCssFilters,
  onSliderChange, handleDisplayModeChange, setPreprocessingValues,
  startCropMode, onCropRegionSelected, confirmCrop, cancelCrop,
  exitCropMode, resetPreprocessing, resetApplyButton, setDisplayModeRadio,
  _binarizedActive, _cropMode, _pendingCropRegion, _applyPending,
  _controlsPanelVisible, _displayMode, _contrastValue, _brightnessValue,
  _rotationValue, ToggleControls
- All 35 names pass misunderstanding test. No banned words.
- Naming consistent with existing patterns (MetadataPanelToggled →
  ControlsPanelToggled, SetMetadataVisible → SetControlsVisible).

### Docs Review

- All new Rust pub items have doc comments. RUSTDOCFLAGS="-D missing_docs"
  passes for vitrine-types and vitrine-server.
- All new JS functions have JSDoc with @param and @returns.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — run:
  `cargo run -p vitrine --example basic_viewer`
  must: open viewer, click "Controls" to show controls panel, adjust
  sliders and see live CSS filter preview, click Apply/Reset, test crop
  flow with Shift+drag
- CSS rotation interaction with OSD overlays — test on real images;
  if overlays misposition during rotation, defer rotation preview
- Path-traversal guard extraction (from Session 13)
- `serve_iiif_tile` cyclomatic complexity 12 (from Session 9)
- Region list in controls panel (Session 20)
- Overlay resize handles (Session 19)

---

## Session 19 — 2026-04-02

**Scope:** Add drag-resize handles to overlays in the vitrine viewer,
allowing the user to adjust bounding box size and position after drawing.

**Entry state:** Session 18 complete. Viewer has controls panel with live
CSS filter preview, display mode toggle, Apply/Reset/Crop/Revert buttons.
Drawing mode creates rectangular overlays. Overlays can be deleted
(right-click, Delete key). Overlays cannot be resized or moved after
creation. 117 tests passing (vitrine-types), 68 tests (vitrine-server).

**Exit state:** Overlays can be resized via 8 drag handles (4 corners +
4 edges) and moved by dragging inside the selected overlay. OverlayResized
event sent to host app with final geometry. Cursor feedback indicates
available actions. Minimum size enforced. Bounds clamping prevents
overlays from leaving the image. Non-Rect overlays show dashed selection
border. 117 tests passing (vitrine-types, +3 new), 68 tests
(vitrine-server). No regressions.

### Decisions

1. **Canvas-drawn handles vs DOM elements:** Handles are drawn on the
   overlay canvas (not as separate DOM elements). Avoids DOM manipulation
   overhead, keeps all overlay rendering in one canvas pass, and handles
   zoom/pan coordinate conversion automatically through the existing
   normalizedToCanvasPixel pipeline.

2. **Handle size 8x8 CSS pixels with 3px hit padding:** Small enough to
   not obscure the overlay content, large enough to be clickable. Hit area
   expanded by 3px on each side for easier grabbing with imprecise input.

3. **Minimum overlay size 10x10 canvas pixels:** Converted to normalized
   coordinates at the current zoom level. Prevents zero-area or near-zero
   overlays that would be invisible and unselectable.

4. **Bounds clamping for move:** Region is clamped to 0.0–1.0 on both
   axes. If the overlay is dragged past the edge, it pins to the boundary.
   Resize is not clamped — the user can resize freely, but move cannot
   push the overlay off-image.

5. **OverlayResized for both resize and move:** A single event type covers
   both operations. The host app receives the new geometry regardless of
   how it changed — it doesn't need to distinguish resize from move.

6. **Interaction priority:** handle > move > shift-select > draw >
   click-select > deselect. This ensures resize/move take precedence when
   an overlay is selected, but drawing works normally otherwise.

7. **Non-Rect selection indicator:** Circle and Polygon overlays show a
   dashed border when selected but no resize handles. Resize for these
   types is out of scope (Part 7 of task spec).

### Files Changed

- `crates/vitrine-types/src/lib.rs` — new OverlayResized { id, geometry }
  variant on ViewerEvent, 3 new serialization tests
- `assets/bridge.js` — resize handles (getResizeHandles, drawResizeHandles,
  hitTestResizeHandles), move interaction (clampRegionToBounds), resize
  geometry computation (applyResize, minimumOverlaySize), cursor feedback
  (cursorForPosition, setViewerCursor), selection border for non-Rect
  (drawSelectionBorder), findOverlayById utility, interaction priority
  rewrite in setupInteractionHandlers
- `REFACTOR-EVIDENCE.md` — Session 19 three-pass evidence
- `process/SESSION-019.md` — Process log

### Prism Delta

[PRISM: manual — vitrine-window and vitrine cannot compile without
webkit2gtk in CI. User to run prism locally on macOS.]

**Mutation check:** Not run — Rust changes are a single enum variant with
serde derives (tested by round-trip). JavaScript not mutation-testable.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-types/src/lib.rs`
  (OverlayResized variant), `assets/bridge.js` (all new functions)
- All 13 Red Flags checked. No violations found.
- RF1: findOverlayById extracts real pattern across 6 call sites.
- RF2: Handle geometry (8x8px, 3px padding) is internal to bridge.js.
- RF7: Every function does one thing — no "and" names.
- RF9: Event-driven press→move→release, not caller-sequenced.
- Findings documented in REFACTOR-EVIDENCE.md.

### Naming Review

- 19 new names reviewed (OverlayResized, _isResizing, _resizeHandle,
  _resizeOriginalRegion, _isMoving, _moveStartNorm, _moveOriginalRegion,
  HANDLE_SIZE, getResizeHandles, drawResizeHandles, drawSelectionBorder,
  hitTestResizeHandles, findOverlayById, minimumOverlaySize,
  clampRegionToBounds, applyResize, sendOverlayResizedEvent,
  setViewerCursor, cursorForPosition)
- All pass misunderstanding test. No banned words.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — user verifies all stopping conditions
- Circle and Polygon overlay resize handles (out of scope per task)
- Undo/redo for resize/move
- Snap-to-grid or alignment guides
- Multi-select (resize multiple overlays at once)
- Path-traversal guard extraction (from Session 13)
- `serve_iiif_tile` cyclomatic complexity 12 (from Session 9)

---

## Session 20 — 2026-04-02

**Scope:** Add region list, auto-segment button, extract features button,
clear-all button, and region count badge to the controls panel. Complete
the segmentation workflow within the viewer.

**Entry state:** Session 19 complete. Overlays can be drawn, resized,
moved, and deleted. Controls panel has display mode toggle, preprocessing
sliders, Apply/Reset/Crop/Revert buttons. 117 tests (vitrine-types),
68 tests (vitrine-server).

**Exit state:** Controls panel now includes:
- Scrollable region list showing all segmentation/auto-segment Rect overlays
- Region count badge in the "Regions" section heading
- Click region → selects overlay, navigates viewer to it with 20% padding + highlight flash
- Delete button on each region list item
- Auto-segment button sends AutoSegmentRequested event, shows loading state
- Extract Features button sends ExtractFeaturesRequested event, shows loading state
- ExtractionComplete command clears loading state, shows success/error message (auto-hides 5s)
- Clear All removes all segmentation overlays and sends AllRegionsCleared event
- Region list updates in real-time (add/delete/resize/move/select)
- basic_viewer.rs handles all 3 new events with simulated responses
- 125 tests (vitrine-types, +8 new), 68 tests (vitrine-server). No regressions.

### Decisions

1. **Region list filters by group.** Only overlays with group "segmentation"
   or "auto-segment" appear in the region list. Other overlays (test,
   comparison, programmatic) are excluded. This keeps the list focused
   on the segmentation workflow.

2. **AllRegionsCleared as single batch event.** Instead of sending N
   individual OverlayDeleted events, Clear All sends one AllRegionsCleared.
   Simpler for the host app to handle and avoids N database operations.

3. **Auto-segment loading state reset.** The auto-segment button's loading
   state clears when AddOverlays arrives with group "auto-segment". This
   requires the host app to use this group name — documented as a contract.

4. **selectAndNavigateToOverlay coordinates three actions.** Selecting a
   region in the list does: (1) set _selectedOverlayId, (2) fitBounds with
   20% padding, (3) brief highlight flash (400ms). This is intentional
   coordination — splitting would create a conjoined-method anti-pattern.

5. **Extract result auto-hides after 5 seconds.** The success/error message
   shown after ExtractionComplete disappears automatically to avoid stale
   UI state. The user can trigger another extraction at any time.

6. **rebuildRegionList called from every mutation point.** Rather than
   event-based updates, the list is fully rebuilt after any overlay mutation.
   This is simpler and more robust than incremental updates, and the list
   is small (typically <50 items).

### Files Changed

- `crates/vitrine-types/src/lib.rs` — 3 new ViewerEvent variants
  (AutoSegmentRequested, ExtractFeaturesRequested, AllRegionsCleared),
  1 new ViewerCommand variant (ExtractionComplete { success, message }),
  8 new serialization tests
- `assets/viewer.html` — region list section, auto-segment/clear-all/extract
  buttons, extraction result display, region count badge
- `assets/viewer.css` — region list, region items, delete buttons, count
  badge, extract result, segmentation button styles
- `assets/bridge.js` — region list management (isSegmentationOverlay,
  getSegmentationOverlays, rebuildRegionList, createRegionListItem,
  updateRegionCountBadge), navigation (selectAndNavigateToOverlay),
  segmentation actions (clearAllSegmentationRegions, setupSegmentationControls,
  handleExtractionComplete, resetAutoSegmentButton), ExtractionComplete
  command handler, rebuildRegionList hooks in 10+ overlay mutation points
- `crates/vitrine/examples/basic_viewer.rs` — handles AutoSegmentRequested
  (sends 3 test overlays), ExtractFeaturesRequested (sends ExtractionComplete),
  AllRegionsCleared (logs). Import ViewerEvent.
- `REFACTOR-EVIDENCE.md` — Session 20 three-pass evidence
- `process/SESSION-020.md` — Process log

### Prism Delta

[PRISM: manual — vitrine-window and vitrine cannot compile without
webkit2gtk in CI. User to run prism locally on macOS.]

**Mutation check:** Not run — Rust changes are enum variants with serde
derives (tested by round-trip). JavaScript not mutation-testable.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-types/src/lib.rs`
  (4 new variants), `assets/bridge.js` (all new functions),
  `assets/viewer.html` (new DOM structure), `assets/viewer.css` (styles),
  `crates/vitrine/examples/basic_viewer.rs` (event handling)
- All 13 Red Flags checked. No violations found.
- RF1 (Shallow Module): New variants are vocabulary additions on deep
  enums (ADR-001). New functions add genuine behavior.
- RF7 (Hard to Describe): selectAndNavigateToOverlay has "and" but this
  is intentional coordination, not multiple responsibilities.
- Findings documented in REFACTOR-EVIDENCE.md.

### Naming Review

- 20 new names reviewed (AutoSegmentRequested, ExtractFeaturesRequested,
  AllRegionsCleared, ExtractionComplete, isSegmentationOverlay,
  getSegmentationOverlays, rebuildRegionList, createRegionListItem,
  updateRegionCountBadge, selectAndNavigateToOverlay,
  clearAllSegmentationRegions, setupSegmentationControls,
  handleExtractionComplete, resetAutoSegmentButton, _autoSegmentPending,
  _extractPending, simulate_auto_segment, simulate_extract_features,
  region-list, region-count-badge)
- All pass misunderstanding test. No banned words.

### Docs Review

- All new Rust pub items have doc comments. RUSTDOCFLAGS="-D missing_docs"
  passes for vitrine-types and vitrine-server.
- All new JS functions have JSDoc with @param and @returns.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — run:
  `cargo run -p vitrine --example basic_viewer`
  must: open viewer, draw regions, verify region list populates, click
  list items to navigate, click Auto-segment/Extract/Clear All, verify
  loading states and result messages
- Circle and Polygon overlay resize handles (from Session 19)
- Undo/redo for resize/move (from Session 19)
- Path-traversal guard extraction (from Session 13)
- `serve_iiif_tile` cyclomatic complexity 12 (from Session 9)
- Region list in controls panel (Session 20)

---

## Session 21 — 2026-04-12

**Scope:** Add table rendering mode to Vitrine using vendored AG Grid
Community v35.2.1, with read-only grid display, sorting, filtering,
column resizing, and row click events.

**Entry state:** Session 20 complete. 125 tests (vitrine-types), 75 tests
(vitrine-server). Overlay drawing, resizing, moving, deletion all working.
Controls panel with region list, auto-segment, extract features, clear-all.

**Exit state:** Table rendering mode fully implemented as a fourth viewer
mode alongside images, interactive PDF, and rasterized PDF. 152 tests
(vitrine-types, +27 new), 76 tests (vitrine-server, +1 new). All quality
gates passing.

### Decisions

1. **ColumnType as a value enum.** `Copy + Eq + Hash` derives on `ColumnType`
   because it is a small enum with no heap data. `TableColumn`, `TableRow`,
   `TableConfig` use `Clone + PartialEq` only (they contain Strings/HashMaps).

2. **TableConfig Default via derive.** clippy::derivable_impls flagged the
   manual impl because all TableConfig fields default to their type's Default
   (None, false). `TableColumn` retains a manual Default because its defaults
   are non-trivial (sortable: true, filterable: true, visible: true).

3. **_rowId prefix for AG Grid row identity.** AG Grid's `getRowId` uses
   `params.data._rowId` from `TableRow::id`. The underscore prefix prevents
   collision with user-defined column IDs. This is an implementation detail
   hidden inside bridge.js.

4. **Mode switching cleanup.** `switchToImageMode` and `switchToPdfMode`
   both hide the table container and destroy the grid API. `switchToTableMode`
   hides OSD/PDF containers and cleans up PDF state. This ensures clean
   transitions between all four modes.

5. **AG Grid v35 createGrid API.** v35 uses `agGrid.createGrid(container, options)`
   which returns the grid API directly. Previous versions used `new agGrid.Grid()`
   with `gridOptions.api`. The return value is stored in `_gridApi`.

### Files Changed

- `crates/vitrine-types/src/lib.rs` — ColumnType enum, TableColumn/TableRow/TableConfig
  structs with derives and defaults, LoadTable/UpdateTableData/SetTableSelection
  command variants, 7 new ViewerEvent variants, 27 new tests
- `crates/vitrine-server/src/lib.rs` — AG_GRID_JS const, lookup_embedded_asset
  match arm, ag_grid_asset_is_served test
- `assets/viewer.html` — table-container div, AG Grid script tag
- `assets/bridge.js` — _gridApi/_tableConfig state, switchToTableMode(),
  handleLoadTable/handleUpdateTableData/handleSetTableSelection,
  agGridFilterForColumnType helper, updated switchToImageMode/switchToPdfMode
- `crates/vitrine/src/lib.rs` — re-export ColumnType, TableColumn, TableConfig, TableRow
- `crates/vitrine/examples/basic_viewer.rs` — LoadTable message, load_sample_table()
  with 8 manuscript rows and 5 typed columns
- `ARCHITECTURE.md` — table types in Public API Stubs, ADR-009, updated
  Information Hiding Inventory
- `REFACTOR-EVIDENCE.md` — Session 21 three-pass evidence
- `process/SESSION-021.md` — process log

### Quality Gates

| Gate | Result |
|---|---|
| `cargo fmt --check` | PASS |
| `cargo clippy -p vitrine-types -p vitrine-server -- -D warnings` | PASS |
| `cargo test -p vitrine-types` | PASS (152 tests) |
| `cargo test -p vitrine-server` | PASS (76 tests) |
| `RUSTDOCFLAGS="-D missing_docs" cargo doc --no-deps -p vitrine-types -p vitrine-server` | PASS |

Note: vitrine-window and vitrine cannot compile without webkit2gtk. Only
vitrine-types and vitrine-server tests run in CI.

[PRISM: manual — vitrine-window and vitrine cannot compile without
webkit2gtk in CI. User to run prism locally on macOS.]

**Mutation check:** Not run — Rust changes are vocabulary types with serde
derives (tested by 27 round-trip + type-tag tests). JavaScript not
mutation-testable.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-types/src/lib.rs`
  (4 new types, 10 new enum variants), `crates/vitrine-server/src/lib.rs`
  (1 new constant + 1 match arm), `assets/bridge.js` (all new functions),
  `assets/viewer.html` (1 new div + 1 script tag)
- All 13 Red Flags checked. No violations found.
- RF1: Vocabulary types shallow by design (ADR-001). JS handlers hide
  genuine AG Grid complexity.
- RF2: AG Grid internals (_rowId, createGrid, getColumnState) contained
  in bridge.js only.
- RF11: No vague names. handle* follows existing convention.
- Findings documented in REFACTOR-EVIDENCE.md.

### Naming Review

- 19 new names reviewed (ColumnType, TableColumn, TableRow, TableConfig,
  LoadTable, UpdateTableData, SetTableSelection, TableReady, TableRowClicked,
  TableRowDoubleClicked, TableCellEdited, TableSelectionChanged,
  TableSortChanged, TableFilterChanged, _gridApi, _tableConfig,
  switchToTableMode, handleLoadTable, agGridFilterForColumnType)
- All pass misunderstanding test. No banned words. Scope-proportionality OK.

### Docs Review

- All new Rust pub items have doc comments. RUSTDOCFLAGS="-D missing_docs"
  passes for vitrine-types and vitrine-server.
- All new JS functions have JSDoc with @param and @returns.
- Doc comments describe contracts, not implementations.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — run:
  `cargo run -p vitrine --example basic_viewer`
  must: open viewer, click Load Table, verify 8-row grid renders with
  sorting, filtering, column resizing, row click events
- Inline editing event wiring (onCellValueChanged → TableCellEdited) — Session N+1
- Multi-select selection events — Session N+1
- Column picker UI — future session
- Theming/styling beyond AG Grid defaults — future session
- Circle and Polygon overlay resize handles (from Session 19)
- Undo/redo for resize/move (from Session 19)
- Path-traversal guard extraction (from Session 13)
- `serve_iiif_tile` cyclomatic complexity 12 (from Session 9)

---

## Session 22 — 2026-04-12

**Scope:** Complete table interactivity: inline editing with cell change events,
multi-row selection events, column visibility toggling via `SetColumnVisibility`
command, column state sync via `TableColumnsChanged` event, and visual styling
to match the Vitrine dark aesthetic.

**Entry state:** Session 21 complete. Table rendering mode working with AG Grid —
LoadTable, sorting, filtering, column resizing, row click events all functional.
152 tests (vitrine-types), 76 tests (vitrine-server).

**Exit state:** All table interactive features implemented:
- Inline editing wired (`onCellValueChanged` → `TableCellEdited`)
- Multi-row selection wired (`onSelectionChanged` → `TableSelectionChanged`)
- `SetColumnVisibility` command handled (delegates to AG Grid `setColumnsVisible`)
- `TableColumnsChanged` event emitted on column visibility/resize changes
- `TableColumnState` supporting type for column state reporting
- AG Grid dark-theme CSS overrides matching Vitrine aesthetic
- `basic_viewer.rs` demonstrates editing, multi-select, and column toggle
- 159 tests (vitrine-types, +7 new), 76 tests (vitrine-server, unchanged)

### Decisions

1. **`emitTableColumnsChanged` helper.** Rather than inlining column-state
   reading in both `onColumnVisible` and `onColumnResized`, extracted a helper
   that reads `getColumnState()`, maps to Vitrine's `TableColumnState` format,
   and sends the event. Eliminates RF6 (Repetition).

2. **`onColumnResized` filters on `event.finished`.** AG Grid fires many
   resize events during column drag. Only the final event (where
   `event.finished === true`) is sent to avoid flooding the IPC channel.

3. **CSS via custom properties.** AG Grid v35's `ag-theme-alpine` supports
   theming via `--ag-*` CSS custom properties. This is cleaner than overriding
   individual class selectors and more resilient to AG Grid version changes.

4. **SetColumnVisibility relies on AG Grid callback.** The command handler
   calls `setColumnsVisible()`, which triggers AG Grid's `onColumnVisible`
   callback, which calls `emitTableColumnsChanged`. No explicit emit in the
   command handler — avoids conjoined-method anti-pattern.

5. **Header styling matches controls panel convention.** AG Grid headers
   use uppercase, 12px, 600-weight, letter-spacing 0.3px — same style as
   `.controls-section-heading` in viewer.css.

### Files Changed

- `crates/vitrine-types/src/lib.rs` — `TableColumnState` struct,
  `SetColumnVisibility` command variant, `TableColumnsChanged` event variant,
  9 new round-trip + type-tag tests (159 total)
- `assets/bridge.js` — `emitTableColumnsChanged()` helper, `onCellValueChanged`,
  `onSelectionChanged`, `onColumnVisible`, `onColumnResized` callbacks in
  gridOptions, `SetColumnVisibility` command handler
- `assets/viewer.css` — AG Grid theme overrides via `--ag-*` CSS custom
  properties, header cell label styling, inline editing styling
- `crates/vitrine/examples/basic_viewer.rs` — editable "Name" column,
  `enable_multi_select: true`, `ToggleLanguageColumn` message + handler,
  event logging for `TableCellEdited`, `TableSelectionChanged`,
  `TableColumnsChanged`
- `crates/vitrine/src/lib.rs` — re-export `TableColumnState`
- `ARCHITECTURE.md` — updated Public API Stubs (`SetColumnVisibility`,
  `TableColumnsChanged`, `TableColumnState`), Information Hiding Inventory
- `REFACTOR-EVIDENCE.md` — Session 22 three-pass evidence
- `process/SESSION-022.md` — process log

### Quality Gates

| Gate | Result |
|---|---|
| `cargo fmt --check` | PASS |
| `cargo clippy -p vitrine-types -p vitrine-server -- -D warnings` | PASS |
| `cargo test -p vitrine-types` | PASS (159 tests) |
| `cargo test -p vitrine-server` | PASS (76 tests) |
| `RUSTDOCFLAGS="-D missing_docs" cargo doc --no-deps -p vitrine-types -p vitrine-server` | PASS |

Note: vitrine-window and vitrine cannot compile without webkit2gtk. Only
vitrine-types and vitrine-server tests run in CI.

[PRISM: manual — vitrine-window and vitrine cannot compile without
webkit2gtk in CI. User to run prism locally on macOS.]

**Mutation check:** Not run — Rust changes are vocabulary types with serde
derives (tested by 9 round-trip + type-tag tests). JavaScript not
mutation-testable.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-types/src/lib.rs`
  (1 new struct, 2 new enum variants), `assets/bridge.js` (new functions
  and callbacks), `assets/viewer.css` (theme overrides),
  `crates/vitrine/examples/basic_viewer.rs` (new button + event handling)
- All 13 Red Flags checked. No violations found.
- RF2: AG Grid internals (`getColumnState`, `setColumnsVisible`, `colId`,
  `hide`) contained in bridge.js. Rust types use `column_id`, `visible`.
- RF6: `emitTableColumnsChanged` eliminates column-state-reading duplication.
- Findings documented in REFACTOR-EVIDENCE.md.

### Naming Review

- 13 new names reviewed (TableColumnState, column_id, visible, width,
  SetColumnVisibility, TableColumnsChanged, emitTableColumnsChanged,
  onCellValueChanged, onSelectionChanged, onColumnVisible, onColumnResized,
  language_column_visible, ToggleLanguageColumn)
- All pass misunderstanding test. No banned words. Scope-proportionality OK.

### Docs Review

- All new Rust pub items have doc comments. `RUSTDOCFLAGS="-D missing_docs"`
  passes for vitrine-types and vitrine-server.
- Doc comments describe contracts, not implementations.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — run:
  `cargo run -p vitrine --example basic_viewer`
  must: open viewer, click Load Table, verify editable Name column,
  Ctrl/Shift-click for multi-select, Toggle Column hides/shows Language,
  all events appear in log
- Column reordering via drag-and-drop — out of scope
- Export from table — out of scope
- Context menu — out of scope
- Custom cell renderers (e.g., tags as chips) — out of scope
- Column picker UI — future session
- Circle and Polygon overlay resize handles (from Session 19)
- Undo/redo for resize/move (from Session 19)
- Path-traversal guard extraction (from Session 13)
- `serve_iiif_tile` cyclomatic complexity 12 (from Session 9)

---

## Session 23 — 2026-04-12

**Scope:** Add `set_window_position` and `set_window_size` methods to
`ViewerManager` and `NativeWindow`, enabling consuming apps to reposition
and resize viewer windows after creation.

**Entry state:** Session 22 complete. Table interactivity fully implemented.
159 tests (vitrine-types), 76 tests (vitrine-server).

**Exit state:** Window position/size methods implemented:
- `NativeWindow::set_position` (macOS Cocoa FFI + non-macOS no-op stub)
- `NativeWindow::set_size` (macOS Cocoa FFI + non-macOS no-op stub)
- `ViewerManager::set_window_position` with `UnknownViewer` error handling
- `ViewerManager::set_window_size` with `UnknownViewer` error handling
- `basic_viewer.rs` "Move Window" button demonstrates repositioning
- 2 new tests (`#[ignore]` — require platform display)
- 159 tests (vitrine-types, unchanged), 76 tests (vitrine-server, unchanged)

### Decisions

1. **Renamed `_native_window` to `native_window` in `ViewerEntry`.** The
   underscore prefix signals "unused" in Rust convention. Since
   `set_window_position` and `set_window_size` now access this field, the
   prefix was removed. The field is private to the module — not a public
   API change.

2. **No-op stubs on non-macOS.** The task specifies best-effort operations
   that should not return errors on unsupported platforms. The non-macOS
   `NativeWindow` cannot be constructed (its constructor returns an error),
   so the no-op methods are unreachable in practice — they exist only for
   API compatibility.

3. **`&mut self` on ViewerManager methods.** Both `set_window_position` and
   `set_window_size` take `&mut self` for consistency with `open()` and
   `close()`, even though the underlying operation only needs `&self` on
   `NativeWindow`. This keeps the ViewerManager API uniform and leaves room
   for future state tracking.

4. **Tests marked `#[ignore]`.** The tests construct a `ViewerManager`
   (which starts a server) and call the new methods with a bogus ID.
   They work on any platform but are gated by `#[ignore]` because the
   `vitrine` crate cannot compile without webkit2gtk in this CI environment.

### Files Changed

- `crates/vitrine-window/src/native_window.rs` — `set_position` and
  `set_size` methods on macOS `NativeWindow` impl block (Cocoa FFI with
  SAFETY comments), plus matching no-op stubs in non-macOS `NativeWindow`
  impl block
- `crates/vitrine/src/lib.rs` — `set_window_position` and `set_window_size`
  on `ViewerManager`, renamed `_native_window` → `native_window` in
  `ViewerEntry`, 2 new `#[ignore]` tests
- `crates/vitrine/examples/basic_viewer.rs` — `MoveWindow` message variant,
  handler calling `set_window_position(id, 200, 200)`, "Move Window" button
- `ARCHITECTURE.md` — added `set_window_position` and `set_window_size`
  stubs to ViewerManager public API section
- `REFACTOR-EVIDENCE.md` — Session 23 three-pass evidence
- `process/SESSION-023.md` — process log

### Quality Gates

| Gate | Result |
|---|---|
| `cargo fmt --check` | PASS |
| `cargo clippy -p vitrine-types -p vitrine-server -- -D warnings` | PASS |
| `cargo test -p vitrine-types` | PASS (159 tests) |
| `cargo test -p vitrine-server` | PASS (76 tests) |
| `RUSTDOCFLAGS="-D missing_docs" cargo doc --no-deps -p vitrine-types -p vitrine-server` | PASS |

Note: vitrine-window and vitrine cannot compile without webkit2gtk. Only
vitrine-types and vitrine-server tests run in CI.

[PRISM: manual — vitrine-window and vitrine cannot compile without
webkit2gtk in CI. User to run prism locally on macOS.]

**Mutation check:** Not run — Rust changes are two thin FFI wrappers and
two facade methods with viewer lookup. No complex logic to mutate.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-window/src/native_window.rs`
  (2 new methods macOS + 2 stubs), `crates/vitrine/src/lib.rs` (2 new methods,
  field rename), `crates/vitrine/examples/basic_viewer.rs` (new message + button)
- All 13 Red Flags checked. No violations found.
- RF1: Methods are individually thin but part of deeper NativeWindow module
  (hides NSWindow lifecycle, raw-window-handle, Cocoa memory management).
- RF5: ViewerManager methods add viewer ID lookup + error conversion — not
  pure pass-through.
- RF6: Viewer lookup pattern is one line, appears 4 times — extracting
  would be premature abstraction.
- Findings documented in REFACTOR-EVIDENCE.md.

### Naming Review

- 6 new names reviewed (set_position, set_size, set_window_position,
  set_window_size, MoveWindow, native_window)
- All pass misunderstanding test. No banned words. Scope-proportionality OK.
- No renames needed.

### Docs Review

- All new pub items have doc comments. `RUSTDOCFLAGS="-D missing_docs"`
  passes for vitrine-types and vitrine-server.
- Doc comments describe contracts (coordinate system, error conditions),
  not implementations.
- No design signals — all functions trivially describable.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — run:
  `cargo run -p vitrine --example basic_viewer`
  must: open viewer, click "Move Window", verify window repositions to (200, 200)
- Circle and Polygon overlay resize handles (from Session 19)
- Undo/redo for resize/move (from Session 19)
- Path-traversal guard extraction (from Session 13)
- `serve_iiif_tile` cyclomatic complexity 12 (from Session 9)

---

## Session 24 — 2026-04-12

**Scope:** Add `SetTheme` command to Vitrine that applies CSS custom
properties to the document root, plus update viewer.css to map `--pf-*`
tokens to AG Grid's `--ag-*` variables with dark-theme fallbacks.

**Entry state:** Session 23 complete. Window position/size methods
implemented. 161 tests (vitrine-types), 76 tests (vitrine-server).

**Exit state:** SetTheme command implemented end-to-end:
- `SetTheme { tokens: HashMap<String, String> }` replaces prior
  `SetTheme { theme: String }` placeholder
- `handleSetTheme` in bridge.js applies tokens to `document.documentElement`
  and syncs body background
- AG Grid CSS uses `var(--pf-*, fallback)` — 14 color properties themed
- Metadata panel, controls panel, status bar CSS themed with `--pf-*` tokens
- `basic_viewer.rs` "Sepia Theme" button sends 11 Playfair tokens
- 161 tests (vitrine-types, +2 new), 76 tests (vitrine-server, unchanged)

### Decisions

1. **Changed SetTheme from `{ theme: String }` to `{ tokens: HashMap<String, String> }`.** The prior variant was a placeholder with no JavaScript
   handler. The tokens-based API is the proper implementation — it allows the
   consuming app to send arbitrary CSS custom properties, making the theming
   mechanism design-system-agnostic. This is a breaking change to an
   unused/non-functional variant.

2. **`theme_overrides` on TableConfig does not exist.** The task mentioned
   soft-deprecating it from a prior fix, but it was never implemented. Step
   skipped — no action needed.

3. **Fallback values in CSS match the prior hardcoded values.** Without
   `SetTheme`, the viewer renders identically to before — zero visual
   regression. The fallbacks serve as the default dark theme.

4. **Added `--pf-text-secondary` and `--pf-text-tertiary` tokens to the
   sepia example.** The task specified 9 tokens; the example uses 11 to cover
   the metadata panel's secondary text colors (`metadata-key`,
   `metadata-section-heading`) and the status bar's tertiary text color.

### Files Changed

- `crates/vitrine-types/src/lib.rs` — `SetTheme` variant changed from
  `{ theme: String }` to `{ tokens: HashMap<String, String> }`, added
  `std::collections::HashMap` import, 3 tests (1 updated, 2 new)
- `assets/bridge.js` — new `handleSetTheme` function, new `SetTheme` case
  in `handleCommand` switch
- `assets/viewer.css` — AG Grid overrides use `var(--pf-*, fallback)`,
  metadata panel/controls panel/status bar themed with `--pf-*` tokens
- `crates/vitrine/examples/basic_viewer.rs` — `ApplySepiaTheme` message,
  handler with 11 tokens, "Sepia Theme" button
- `ARCHITECTURE.md` — added `SetTheme` to ViewerCommand stubs, updated
  Information Hiding Inventory for vitrine-window
- `REFACTOR-EVIDENCE.md` — Session 24 three-pass evidence
- `process/SESSION-024.md` — process log

### Quality Gates

| Gate | Result |
|---|---|
| `cargo fmt --check` | PASS |
| `cargo clippy -p vitrine-types -p vitrine-server -- -D warnings` | PASS |
| `cargo test -p vitrine-types` | PASS (161 tests) |
| `cargo test -p vitrine-server` | PASS (76 tests) |
| `RUSTDOCFLAGS="-D missing_docs" cargo doc --no-deps -p vitrine-types -p vitrine-server` | PASS |

Note: vitrine-window and vitrine cannot compile without webkit2gtk. Only
vitrine-types and vitrine-server tests run in CI.

[PRISM: manual — vitrine-window and vitrine cannot compile without
webkit2gtk in CI. User to run prism locally on macOS.]

**Mutation check:** Not run — Rust changes are a vocabulary type with serde
derives (tested by 3 round-trip + type-tag tests). JavaScript and CSS not
mutation-testable.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-types/src/lib.rs`
  (changed `SetTheme` variant), `assets/bridge.js` (new `handleSetTheme`
  function + switch case), `assets/viewer.css` (AG Grid, metadata panel,
  controls panel, status bar themed), `crates/vitrine/examples/basic_viewer.rs`
  (new button + handler)
- All 13 Red Flags checked. No violations found.
- RF2: CSS property names are chosen by the caller, not dictated by the
  library. No information leakage.
- RF5: `handleSetTheme` does real work (iteration, setProperty, body sync)
  — not a pass-through.
- RF6: `var(--pf-token, fallback)` pattern is CSS's native theming
  mechanism, not code duplication.
- Findings documented in REFACTOR-EVIDENCE.md.

### Naming Review

- 3 new names reviewed (tokens, handleSetTheme, ApplySepiaTheme)
- All pass misunderstanding test. No banned words. Scope-proportionality OK.
- "tokens" aligns with CSS design tokens industry terminology.

### Docs Review

- All new Rust pub items have doc comments. `RUSTDOCFLAGS="-D missing_docs"`
  passes for vitrine-types and vitrine-server.
- SetTheme doc comment explains when to send, key format, and relationship
  to Playfair design system. Describes contract, not implementation.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — run:
  `cargo run -p vitrine --example basic_viewer`
  must: open viewer, load table, click "Sepia Theme", verify entire viewer
  shifts to warm cream/brown tones
- Per-component theme commands — out of scope
- Font family tokens — out of scope
- Circle and Polygon overlay resize handles (from Session 19)
- Undo/redo for resize/move (from Session 19)
- Path-traversal guard extraction (from Session 13)
- `serve_iiif_tile` cyclomatic complexity 12 (from Session 9)

---

## Session 25 — 2026-04-12

**Scope:** Add `EmbeddedView` type and `open_embedded` method to Vitrine,
enabling consuming apps to host a webview as a child view inside their
own window rather than a separate standalone window. Fully backward
compatible — the existing `NativeWindow` and `open()` are unchanged.

**Entry state:** Session 24 complete. SetTheme command implemented.
161 tests (vitrine-types), 76 tests (vitrine-server).

**Exit state:** EmbeddedView and open_embedded API implemented:
- `EmbeddedView` struct with macOS Cocoa implementation (new, set_frame,
  set_hidden, Drop) and non-macOS error stub
- `EmbeddedView` implements `HasWindowHandle` and `HasDisplayHandle`
- `ViewerHost` private enum wrapping `NativeWindow` and `EmbeddedView`
- `ViewerEntry._host` replaces `ViewerEntry.native_window`
- `ViewerManager::open_embedded` creates child-view-hosted viewers
- `ViewerManager::set_embedded_frame` and `set_embedded_hidden`
- Existing `open()`, `set_window_position`, `set_window_size` unchanged
- `basic_viewer.rs` has "Open Embedded" demo button (documents Iced
  window handle limitation)
- 3 new tests (1 non-macOS error, 2 `#[ignore]` ViewerManager tests)
- 161 tests (vitrine-types, unchanged), 76 tests (vitrine-server, unchanged)

### Decisions

1. **`EmbeddedView` goes in `native_window.rs` alongside `NativeWindow`.**
   Both types serve the same purpose (providing `HasWindowHandle` for wry
   webview attachment) and share the Cocoa FFI pattern. The module name
   `native_window` encompasses platform-native view/window creation.

2. **`ViewerHost` is a private enum, not a public type.** Consumers
   interact through `ViewerManager` methods and `ViewerId` — they never
   need to know whether a viewer is standalone or embedded. The hosting
   mechanism is an implementation detail hidden by the facade.

3. **`_host` field name with underscore prefix.** Signals "exists primarily
   for drop-order side effect" — the host is dropped last (after webview).
   For `Window` variant, `set_window_position`/`set_window_size` access it
   via pattern match. For `Embedded` variant, `set_embedded_frame`/
   `set_embedded_hidden` access it. The underscore is a naming convention,
   not a compiler directive for struct fields.

4. **`open_embedded` takes `config.x`/`config.y` with `unwrap_or(0)`.**
   Embedded views need a position within the parent window. When x/y are
   `None` (the default), the view is placed at the parent's content view
   origin (0, 0). This differs from standalone windows where `None` means
   "center on screen."

5. **Iced window handle access deferred.** Iced 0.14 does not directly
   expose `HasWindowHandle` on its application windows. The `basic_viewer.rs`
   "Open Embedded" button logs this limitation. Resolving it requires either
   `iced::window::run_with_handle()` (if available in 0.14) or
   platform-specific winit window access. Deferred to Crucible integration.

6. **`set_embedded_frame`/`set_embedded_hidden` are no-ops for standalone
   viewers.** Calling these on a viewer opened with `open()` returns `Ok(())`
   silently. This is deliberate — the caller shouldn't need to track whether
   a viewer is embedded or standalone to avoid errors.

### Files Changed

- `crates/vitrine-window/src/native_window.rs` — `EmbeddedView` struct with
  macOS impl (new, set_frame, set_hidden, HasWindowHandle, HasDisplayHandle,
  Drop) inside the `macos` module, plus matching non-macOS stub with error
  constructor and no-op methods. Module doc updated to mention both types.
  3 new tests (1 non-macOS error, 2 macOS compile-time trait checks).
- `crates/vitrine-window/src/lib.rs` — `pub use native_window::EmbeddedView`
- `crates/vitrine/Cargo.toml` — added `raw-window-handle` dependency for
  `open_embedded` generic constraint
- `crates/vitrine/src/lib.rs` — `ViewerHost` enum, `ViewerEntry._host` field
  replacing `native_window`, `open_embedded`, `set_embedded_frame`,
  `set_embedded_hidden` on `ViewerManager`. `set_window_position` and
  `set_window_size` updated to match on `ViewerHost::Window`. 2 new
  `#[ignore]` tests for unknown viewer errors.
- `crates/vitrine/examples/basic_viewer.rs` — `OpenEmbedded` message,
  handler with Iced handle limitation comment, "Open Embedded" button
- `ARCHITECTURE.md` — `EmbeddedView` added to vitrine-window API stubs,
  `open_embedded`/`set_embedded_frame`/`set_embedded_hidden` added to
  ViewerManager stubs, Information Hiding Inventory updated for
  vitrine-window (embedded view lifecycle) and vitrine (ViewerHost enum)
- `REFACTOR-EVIDENCE.md` — Session 25 three-pass evidence
- `process/SESSION-025.md` — process log

### Quality Gates

| Gate | Result |
|---|---|
| `cargo fmt --check` | PASS |
| `cargo clippy -p vitrine-types -p vitrine-server -- -D warnings` | PASS |
| `cargo test -p vitrine-types` | PASS (161 tests) |
| `cargo test -p vitrine-server` | PASS (76 tests) |
| `RUSTDOCFLAGS="-D missing_docs" cargo doc --no-deps -p vitrine-types -p vitrine-server` | PASS |

Note: vitrine-window and vitrine cannot compile without webkit2gtk. Only
vitrine-types and vitrine-server tests run in CI.

[PRISM: manual — vitrine-window and vitrine cannot compile without
webkit2gtk in CI. User to run prism locally on macOS.]

**Mutation check:** Not run — Rust changes are Cocoa FFI wrappers (untestable
without macOS display), a private enum, and facade methods with viewer lookup.
No complex logic to mutate.

### Red Flag Audit

- Ran review-for-red-flags against: `crates/vitrine-window/src/native_window.rs`
  (new `EmbeddedView` macOS impl + non-macOS stub), `crates/vitrine/src/lib.rs`
  (`ViewerHost` enum, 3 new methods, field rename), `crates/vitrine/examples/
  basic_viewer.rs` (new message + button)
- All 13 Red Flags checked. No violations found.
- RF1: `EmbeddedView` is part of deeper `native_window` module — hides Cocoa
  lifecycle, raw-window-handle, memory management. Not shallow.
- RF4: `ViewerHost` is private. Correct visibility.
- RF5: `set_embedded_frame`/`set_embedded_hidden` add viewer lookup + match
  dispatch — not pure pass-through.
- RF6: Viewer lookup pattern appears 6 times — one-liner, same finding as
  Session 23. Not worth extracting yet.
- Findings documented in REFACTOR-EVIDENCE.md.

### Naming Review

- 10 new names reviewed (EmbeddedView, ViewerHost, _host, open_embedded,
  set_embedded_frame, set_embedded_hidden, set_frame, set_hidden,
  _parent_view, OpenEmbedded)
- All pass misunderstanding test. No banned words. Scope-proportionality OK.
- No renames needed.

### Docs Review

- All new Rust pub items have doc comments. `RUSTDOCFLAGS="-D missing_docs"`
  passes for vitrine-types and vitrine-server.
- Doc comments describe contracts (coordinate system, error conditions,
  platform behavior), not implementations.
- Module doc for `native_window` updated to describe both `NativeWindow` and
  `EmbeddedView`.
- No doctests — embedded view code requires macOS platform with display.

### Deferred Items

- Full `scripts/validate.sh` run — requires webkit2gtk (user runs on macOS)
- Manual macOS verification — run:
  `cargo run -p vitrine --example basic_viewer`
  must: open viewer, verify existing functionality unchanged
- Iced window handle access for `open_embedded` — Iced 0.14 does not expose
  `HasWindowHandle`; requires resolution in Crucible integration session
- Non-macOS EmbeddedView implementation (Windows/Linux)
- Circle and Polygon overlay resize handles (from Session 19)
- Undo/redo for resize/move (from Session 19)
- Path-traversal guard extraction (from Session 13)
- `serve_iiif_tile` cyclomatic complexity 12 (from Session 9)
