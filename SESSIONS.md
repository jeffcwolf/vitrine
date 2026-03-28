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
