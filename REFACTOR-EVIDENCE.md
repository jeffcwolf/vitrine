# REFACTOR-EVIDENCE.md — Session 1

## Pass 1 — Ousterhout (structure)

**Examined:** All 11 types in `crates/vitrine-types/src/lib.rs`.

**Findings:**
- `vitrine-types` is a vocabulary crate — shallow by design, justified by the
  dependency graph (ARCHITECTURE.md ADR-001). No deeper module structure needed.
- No functions exist beyond `Default for ViewerConfig`, which is infallible and
  does one thing (provides sensible defaults). No split needed.
- No pass-through methods, no temporal decomposition, no information leakage.
- `ViewerId` newtype is justified: `Copy + Eq + Hash` derives enable use as
  HashMap key, and the newtype prevents confusion with raw `u64` at call sites.
- Checked Part III Design Process Checklist: all items pass. Every pub item has
  at least two future callers (`vitrine-window` and `vitrine-server`).

**Changes:** None required.

## Pass 2 — ARC names (surface)

**Examined:** Every public name introduced in this session.

**Misunderstanding test results:**
- `ViewerId` — could this mean "viewer identity" (auth)? No, in context of
  window routing it is unambiguous. Matches ARCHITECTURE.md.
- `Region` — could mean geographic region. With `x/y/w/h: f64` fields and the
  doc comment specifying "normalized coordinates (0.0–1.0)", no misreading is
  plausible within this crate.
- `OverlayGeometry` — "geometry" is precise: shape + position. Not vague.
- `interactive` (bool on Overlay) — reads as "is this overlay interactive?"
  Clear true/false assertion.
- `dev_tools` (bool on ViewerConfig) — reads as "are dev tools enabled?"
  Clear true/false assertion.
- `stroke_color`, `fill_color`, `stroke_width` — concrete, specific names
  matching CSS property semantics.

**Banned-words check:** No use of `get`, `process`, `handle`, `data` (as type
name), `info` (as type name), `item`, `flag`, `check`, `manager`, `helper`,
`utils`. The `data` field on `Overlay` is an arbitrary JSON payload field name,
not a type name — acceptable.

**Changes:** None required.

## Pass 3 — ARC expression (surface)

**Examined:** All doc comments, inline comments, and control flow.

**Findings:**
- No inline comments restate code (there is almost no logic code).
- All doc comments describe contracts: what a type represents, what coordinate
  system it uses, what values are valid — not how serialization works internally.
- The proptest comment about JSON float idempotence explains a non-obvious
  decision (why we test second-trip stability instead of first-trip equality).
- No control flow to simplify (no functions with logic beyond Default impl).
- No nested conditions. No guard clauses needed.

**Changes:** None required.

---

# REFACTOR-EVIDENCE.md — Session 2

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-server/src/lib.rs` — all types, handlers, and
the `start()` function.

**Red Flags checked (all 13):**
- RF1 Shallow Module: No. The module hides axum server setup, TCP listener
  binding, route wiring, embedded asset lookup (40+ files), MIME type inference,
  path traversal validation, and graceful shutdown behind a 3-function public
  interface (`start`, `port`, `shutdown`). A caller needs to know nothing about
  axum, routing, or asset embedding.
- RF2 Information Leakage: No. Internal types (axum Router, TcpListener,
  oneshot channel) are not exposed. `ServerHandle` fields are private.
- RF3 Temporal Decomposition: No. Server setup is a single `start()` call,
  not a sequence of init/configure/bind/listen steps.
- RF4 Overexposure: No. `ServerConfig` has one field (the minimum needed).
  `ServerError` has one variant (the only failure mode so far).
- RF5 Pass-Through Method: No. `port()` returns a stored value. `shutdown()`
  orchestrates signal + await — not a forwarding method.
- RF6–RF13: Not applicable (no conjoined methods, no hard-to-describe modules,
  no special-purpose types, no missing error context).

**Design Process Checklist:**
- Can I state in one sentence what this module hides? Yes: "Axum HTTP server
  lifecycle, route wiring, embedded asset storage, and graceful shutdown."
- Does any public function leak internal types? No.
- Does every function do one thing? Yes. `start` sets up and spawns.
  `serve_raw_file` reads and serves one file. `serve_embedded_asset` looks up
  and serves one embedded asset. `lookup_embedded_asset` maps a path to bytes.

**Changes:** None required.

## Pass 2 — ARC names (surface)

**Examined:** All names introduced in Session 2.

**Misunderstanding test results:**
- `ServerConfig` — clear, cannot be misread as client config.
- `ServerHandle` — "handle" is precise here: it's a handle to a running
  resource with lifecycle methods. Not the vague "handle" from the banned list.
- `ServerError::Bind` — clear: the bind syscall failed.
- `start()` — in the context of `vitrine_server::start()`, unambiguous.
  Not vague "start what?" — the module name provides context.
- `image_directory` — clear, specific. Not `dir` or `path`.
- `shutdown_signal` — clear, names what it is.
- `has_traversal` — boolean reads as assertion: "does this filename have
  traversal characters?" Clear.
- `mime_for_extension` — reads as "what MIME type for this extension?" Clear.
- `lookup_embedded_asset` — "lookup" is precise (dictionary-style retrieval
  from a static set). Not "get" or "find" (which imply search).
- `serve_raw_file` — "raw" distinguishes from IIIF-tiled serving (future).
  "serve" is the HTTP action. Clear.
- `serve_embedded_asset` — "embedded" distinguishes from filesystem. Clear.

**Banned-words check:** No use of `get`, `process`, `data`, `info`, `item`,
`flag`, `check`, `helper`, `utils`. "handle" in `ServerHandle` is justified
(it IS a handle to a resource, matching Rust stdlib convention like
`JoinHandle`).

**Changes:** None required.

## Pass 3 — ARC expression (surface)

**Examined:** All comments and control flow in `crates/vitrine-server/src/lib.rs`.

**Findings:**
- The comment on `shutdown_signal.send()` explains WHY we ignore the error
  (receiver may be dropped), not WHAT the code does. Decision comment — keep.
- The `// SAFETY:` comment on `expect("server error")` explains why the panic
  is acceptable (fatal OS error). Decision comment — keep.
- The comment block "Text assets embedded as &str, binary assets as &[u8]"
  explains the embedding strategy. Decision comment — keep.
- The "macro to avoid 40 lines of boilerplate" comment explains the design
  choice. Decision comment — keep.
- Guard clause pattern already used in `serve_raw_file`: path traversal check
  returns early before the happy path.
- No nested conditions deeper than 1 level.
- Every function does one thing at one level of abstraction.

**Changes:**
- Removed unnecessary `SocketAddr` type annotation on `addr` — the type is
  inferred and adding it doesn't improve readability.

---

# REFACTOR-EVIDENCE.md — Session 3

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-window/src/lib.rs`, `assets/bridge.js`,
`assets/viewer.html`.

**Red Flags checked (all 13):**
- RF1 Shallow Module: No. `ViewerWindow` hides: tao event loop on a separate
  thread, wry webview creation and platform detection, IPC handler
  deserialization, crossbeam channel wiring, devtools toggling, command
  serialization and `evaluate_script` dispatch. The public interface is 4
  methods (spawn, send, poll_events, close) and 1 error type.
- RF2 Information Leakage: Tightened. `wrap_command_as_script` and
  `parse_ipc_message` changed from `pub` to `pub(crate)` — these are
  internal IPC formatting details. Asset constants also changed to
  `pub(crate)` — the embedding strategy is hidden per ARCHITECTURE.md.
- RF3 Temporal Decomposition: No. Window creation is a single `spawn()` call,
  not a multi-step sequence.
- RF4 Overexposure: No. `WindowError` has exactly the variants needed for
  the three failure modes (creation, closed-window, serialization, eval).
  `ScriptEvaluation` is included because wry can fail on evaluate_script.
- RF5 Pass-Through Method: No. `send()` does serialization + wrapping +
  channel dispatch. `poll_events()` drains a channel.
- RF6-RF13: Not applicable.

**Design Process Checklist:**
- One-sentence hiding description: "Tao/wry window lifecycle, IPC handler
  wiring, and event loop threading."
- No internal types leak. No `tao::Window` or `wry::WebView` in public API.
- Every function does one thing. `spawn` creates. `send` dispatches. `poll_events`
  drains. `close` tears down.

**Changes:**
- `wrap_command_as_script`: `pub` → `pub(crate)` (internal detail)
- `parse_ipc_message`: `pub` → `pub(crate)` (internal detail)
- `VIEWER_HTML`, `BRIDGE_JS`, `VIEWER_CSS`: `pub` → `pub(crate)` (asset
  embedding is hidden per ARCHITECTURE.md)
- `match event { _ => {} }` → `if let` (cleaner control flow)

## Pass 2 — ARC names (surface)

**Examined:** All names introduced in Session 3.

**Misunderstanding test results:**
- `WindowError` — clear, cannot be misread as OS window error because it's
  in the `vitrine_window` namespace.
- `WebviewCreation` — clear: the webview creation step failed.
- `ScriptEvaluation` — clear: JavaScript evaluation failed.
- `wrap_command_as_script` — "wrap" and "as_script" together make the
  transformation clear: command → JS script string.
- `parse_ipc_message` — "parse" is precise (string → structured type).
  "ipc_message" names the input domain.
- `command_tx`, `event_rx` — standard Rust channel naming convention.
  Direction (tx/rx) prevents confusion about which end is which.
- `closed` — boolean reads as assertion: "is this window closed?" Clear.
- `ViewerWindow` — matches ARCHITECTURE.md naming exactly.

**Banned-words check:** No use of `get`, `process`, `handle` (as verb),
`data`, `info`, `item`, `flag`, `check`, `helper`, `utils`.

**Changes:** None required.

## Pass 3 — ARC expression (surface)

**Examined:** All comments and control flow in the session's changes.

**Findings:**
- Comment on `init_tx`/`init_rx` explains WHY a oneshot is needed (event loop
  blocks, need to report success before that). Decision comment — keep.
- Comment on `ipc_event_tx` clone is absent because the intent is clear from
  the closure context.
- Comment on `drop(self.command_tx)` explains the cleanup strategy (channel
  disconnect signals the event loop). Decision comment — keep.
- Guard clause in `send()`: closed check returns early before serialization.
  Already optimal.
- bridge.js: try/catch in handleCommand sends Error event. No thrown exceptions
  escape. The contract is documented in the file header comment.
- viewer.html: No inline OSD creation — deferred to loadImage(). Clean
  separation of concerns.
- No restating comments found. No nested conditions deeper than 1 level.

**Changes:**
- Replaced `match event { Event::WindowEvent { CloseRequested } => Exit, _ => {} }`
  with `if let` — cleaner, avoids the wildcard arm.

---

# REFACTOR-EVIDENCE.md — Session 3b

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-window/src/lib.rs` (redesigned API),
`crates/vitrine-window/examples/wry_test.rs`.

**Red Flags checked (all 13):**
- RF1 Shallow Module: No. The two-struct split (`ViewerWindow` + `ViewerHandle`)
  is justified by a real constraint: `wry::WebView` is `!Send`, but callers need
  cross-thread communication. Each struct hides significant complexity.
  `ViewerWindow` (2-method interface) hides: wry WebView creation, IPC handler
  wiring, command queue draining, evaluate_script dispatch. `ViewerHandle`
  (3-method interface) hides: command serialization + wrapping, channel management,
  closed-state tracking.
- RF2 Information Leakage: No. `wry::WebView` does not appear in the public API.
  `raw-window-handle` is a trait bound, not a leaked type. The IPC protocol
  (JSON format, handleCommand function name) is fully hidden.
- RF3 Temporal Decomposition: No. `ViewerWindow::new()` returns a ready-to-use
  pair. No multi-step initialization sequence. `process_commands()` is a tick
  method, not a phase in a sequence.
- RF4 Overexposure: `WindowError::ScriptEvaluation` currently unused in the
  public API (evaluate_script errors are silently dropped in `process_commands`).
  Kept because it will be needed when we add error reporting from process_commands.
  Alternatively could remove — but the variant was in Session 3's code and removing
  it would change the public error API. Kept for stability.
- RF5 Pass-Through Method: No. `ViewerHandle::send()` does serialization +
  wrapping + channel dispatch. `poll_events()` drains a channel into a Vec.
  Neither is a simple forwarding call.
- RF6-RF13: Not applicable.

**Design Process Checklist:**
- One-sentence hiding description: "wry WebView lifecycle, IPC bridge wiring,
  and command queue management — the caller only provides a window handle."
- No internal types leak through the public API.
- Every function does one thing: `new` creates, `process_commands` flushes,
  `send` queues, `poll_events` drains, `close` tears down.

**Changes:** None — design is clean after implementation.

## Pass 2 — ARC names (surface)

**Examined:** All new names introduced in Session 3b.

**Misunderstanding test results:**
- `ViewerWindow` — now means "the GUI-thread webview component" instead of
  "a handle to a running window." Name still fits: it IS the viewer window
  from the GUI thread's perspective.
- `ViewerHandle` — "handle" is on the banned word list, BUT it's justified here:
  this is literally a handle (a lightweight reference for cross-thread access to
  a resource on another thread). Matches Rust stdlib convention (`JoinHandle`,
  `WeakHandle`). The "handle" ban targets vague uses like "handleEvent" (verb).
- `process_commands` — could "process" be vague? In this context it means
  "evaluate queued scripts on the webview." The alternative `flush_commands`
  was considered but "flush" implies discarding; "process" correctly implies
  executing. The doc comment clarifies the mechanics. Acceptable.
- `command_rx`, `command_tx`, `event_rx`, `event_tx` — standard Rust
  channel naming. Direction suffix prevents confusion.
- `closed` — boolean reads as assertion. Clear.

**Banned-words check:** "handle" in `ViewerHandle` — justified (see above).
"process" in `process_commands` — justified (see above). No other banned words.

**Changes:** None required.

## Pass 3 — ARC expression (surface)

**Examined:** All comments and control flow in the redesigned code.

**Findings:**
- The `let ipc_event_tx = event_tx;` rename before the closure move was
  unnecessary — `event_tx` would work since it's moved into the closure
  directly. Simplified: removed the rename, moved `event_tx` directly.
- Guard clause in `ViewerHandle::send()`: closed check returns early before
  serialization. Already optimal.
- No comments restate code. The doc comments describe contracts (what each
  method guarantees), not mechanics.
- The `// Use Poll so we regularly process queued commands` comment in the
  example explains a non-obvious decision (why Poll instead of Wait). Keep.
- No nested conditions beyond 1 level in any function.
- Every function does one thing at one level of abstraction.

**Changes:**
- Removed `let ipc_event_tx = event_tx;` redundant rename in
  `ViewerWindow::new()` — moved `event_tx` directly into closure.

---

# REFACTOR-EVIDENCE.md — Session 4

## Files examined

- `assets/bridge.js` — full overlay rendering system, coordinate conversion,
  command handlers, event handlers, hit testing, region selection
- `crates/vitrine-window/src/lib.rs` — 9 new IPC tests for overlay commands/events
- `crates/vitrine-window/examples/wry_test.rs` — overlay demo binary

## Pass 1 — Ousterhout (structure)

**Examined:** `assets/bridge.js` (entire file, ~940 lines).

**Findings:**
- `bridge.js` is a deep module: hides coordinate conversion (ADR-004), canvas
  lifecycle, OSD event wiring, hit testing with tolerance, region selection
  state machine, and highlight fade animation behind two entry points
  (`handleCommand` and `sendEvent`). The consumer (Rust `evaluate_script`)
  sees only `handleCommand(json)`.
- Each function does one thing: `drawRect` draws rectangles, `hitTestGeometry`
  tests geometry, `normalizedToViewport` converts coordinates. No "and" in any
  description.
- No shallow wrappers: every function adds real logic beyond forwarding.
- No pass-through methods.
- No temporal decomposition: the overlay lifecycle (add → draw → hit-test →
  remove) is driven by commands, not by sequential stages.
- No repeated logic: the draw functions share a fill-then-stroke pattern but
  each operates on different canvas API calls (fillRect vs arc vs moveTo/lineTo).
  Not worth extracting.

**Red Flags checked:**
- RF1 (Shallow Module): No. The module hides significant complexity.
- RF2 (Information Leakage): Coordinate math is entirely in bridge.js (ADR-004).
  No coordinate conversion exists in Rust code.
- RF3 (Temporal Decomposition): No. Functions are organized by responsibility.
- RF4 (Overexposure): Only `handleCommand` and `sendEvent` are on `window`.
  All other functions are file-scoped.
- RF5 (Pass-Through): None.
- RF6 (Repetition): Minor fill-then-stroke pattern in draw functions — acceptable.
- RF7 (Special-General Mixture): No. All functions are general-purpose overlay
  operations.
- RF8 (Conjoined Methods): `setupOverlayCanvas` must be called before
  `redrawOverlays`, but this is enforced by `loadImage` calling setup exactly once.
- RF9-13: No issues.

**Changes:**
- None structural. Module is well-organized.

## Pass 2 — ARC names (surface)

**Names reviewed:** 35+ function names, all variable names in each function.

**Misunderstanding test applied to:**
- `imageAspectRatio` — returns height/width. Could be confused with width/height?
  No: documented in JSDoc and the only caller is coordinate conversion which
  uses it correctly. The convention (h/w) matches OSD's native system.
- `normalizedToViewport` / `viewportToNormalized` — direction is clear from name.
- `normalizedToCanvasPixel` / `canvasPixelToNormalized` — clear.
- `hitTestOverlays` — "hit test" is standard UI terminology. Clear.
- `pixelToNormalizedTolerance` — converts a pixel tolerance value to normalized
  coordinate tolerance. Clear.
- `pointInPolygon` — standard algorithm name. Clear.
- `emitViewportChanged` — "emit" = sends an event. Clear.
- `setupInteractionHandlers` — sets up click and region selection. "Interaction"
  is a slight umbrella term but acceptable since the function's scope is narrow
  (one MouseTracker with four handlers).
- `_regionSelecting`, `_regionStart`, `_regionCurrent` — state names for the
  region selection state machine. Clear.
- `_highlights` — active highlight animations. Clear.

**Banned words check:**
- No `get`, `process`, `handle`, `data`, `info`, `item`, `flag`, `check`,
  `manager`, `helper`, `utils` used as standalone names.
- `handleCommand` — "handle" is the established name from Session 3; it's the
  IPC dispatch entry point. Renaming would break the contract with
  `wrap_command_as_script` in Rust. Keeping.

**Changes:**
- Renamed `tolNormC` → `toleranceNorm` in hitTestGeometry Circle case.
  The `C` suffix was a workaround for `var` scoping, not a meaningful name.

## Pass 3 — ARC expression (surface)

**Comments reviewed:**
- File header: explains coordinate convention (ADR-004), contract, IPC direction.
  This is a "why" comment. Keep.
- Section headers (`// Overlay storage`, `// Coordinate conversion`, etc.):
  Director comments for navigation. Keep.
- `// Iterate in reverse so topmost overlays are tested first`: explains a
  non-obvious decision. Keep.
- `// Only emit if the selection has meaningful area`: explains the 0.001
  threshold. Keep.
- `// Shift+drag starts region selection`: decision comment. Keep.
- `// Fade out over the duration using steps`: explains the setInterval approach
  vs CSS transition. Keep.
- No restating comments found.

**Guard clauses:**
- `sendEvent`: guard on `window.ipc` existence. Already optimal.
- `loadImage`: guard on missing source, returns early. Already optimal.
- `navigateTo`: guard on missing viewer and missing region. Already optimal.
- `normalizedToCanvasPixel`/`canvasPixelToNormalized`: guard on missing viewport.
  Already optimal.

**Control flow:**
- No nesting beyond 2 levels anywhere.
- All boolean conditions are positive.
- `pointInPolygon` uses the standard ray-casting algorithm — intentionally dense
  but well-documented with JSDoc.

**Changes:**
- Moved `var statusEl = document.getElementById("status")` from `handleCommand`
  top-level into the `default` case block where it's actually used. Reduces
  unnecessary DOM lookups for handled commands.

---

# REFACTOR-EVIDENCE.md — Session 5

## Files examined

- `crates/vitrine/src/lib.rs` — ViewerManager facade, VitrineError, ViewerEntry
- `crates/vitrine/examples/basic_viewer.rs` — Iced test app

## Pass 1 — Ousterhout (structure)

**Examined:** `ViewerManager`, `ViewerEntry`, `VitrineError` in
`crates/vitrine/src/lib.rs`.

**Red Flags checked (all 13):**
- RF1 (Shallow Module): No. `ViewerManager` hides: tao event loop for window
  creation, tokio runtime for the server, server lifecycle, ViewerId allocation,
  HashMap-based viewer routing, ViewerWindow/ViewerHandle coordination, drop
  ordering. Public interface: 7 methods. A caller needs zero knowledge of tao,
  wry, tokio, crossbeam channels, or the two-struct split in vitrine-window.
- RF2 (Information Leakage): No. No tao or wry types in the public API. The
  `event_loop` and `_window` fields are private. `tao` is a dependency but not
  exposed in any public signature.
- RF3 (Temporal Decomposition): No. `new()` does all initialization in one call.
  There is no separate init/configure/bind sequence.
- RF4 (Overexposure): `server_port()` is the only accessor beyond the core 5
  operations. Justified for debugging and URL construction.
- RF5 (Pass-Through Method): No. `send()` adds ID validation + process_commands
  flush. `poll_events()` aggregates across all viewers and flushes commands.
  `close()` adds ID validation and drop ordering.
- RF6 (Repetition): `send()` and `poll_events()` both call
  `entry.viewer_window.process_commands()`. This is intentional — send flushes
  the specific viewer for immediate execution; poll_events flushes all viewers
  during the tick. Extracting a shared method would add no value.
- RF7 (Special-General Mixture): No. All methods are general-purpose.
- RF8 (Conjoined Methods): `new()` must precede all other methods — enforced by
  ownership (new returns Self, other methods take &self/&mut self).
- RF9 (Hard to Describe): Every method describable without "and": new starts the
  server, open creates a window, send dispatches a command, poll_events collects
  events, close removes a window, shutdown stops everything.
- RF10-RF13: Not applicable.

**Design Process Checklist:**
- One-sentence hiding description: "Server lifecycle, tao window creation,
  wry webview coordination, ViewerId routing, and drop ordering."
- Two alternatives considered: (a) tao EventLoop for window creation (chosen),
  (b) platform-specific window creation via cocoa/win32/gtk.
- Every pub item has at least two callers: the example binary and future
  consuming Iced apps.
- ViewerId allocation uses a counter — could use AtomicU64 for thread safety,
  but open() takes &mut self so the counter is already single-threaded. No change.

**Changes:** None structural.

## Pass 2 — ARC names (surface)

**Names reviewed:**
- `ViewerManager` — "Manager" is on the banned word list. However, this name is
  specified in ARCHITECTURE.md and SPEC.md as the primary API name. The name
  accurately describes coordination (routing commands, managing lifecycle). Accepted
  as a spec-mandated name. Documented as naming tension.
- `VitrineError` — clear, scoped to this crate.
- `ViewerEntry` — private struct. "Entry" matches HashMap entry semantics. Clear.
- `server_port` — specific: it's the port, not a generic handle or config.
- `next_id` — clear counter name within the struct.
- `runtime` — could be ambiguous (which runtime?). Doc comment clarifies "tokio
  runtime for the server." The field is private. Acceptable.
- `event_loop` — field-level comment explains "used solely for creating native
  windows — never run." Clear with context.
- `server_handle` — "handle" justified (same as ServerHandle in vitrine-server,
  which is a resource handle).
- `new`, `open`, `send`, `poll_events`, `close`, `shutdown` — specific verbs,
  each does one thing.
- `server_port()` accessor — matches the field name. Clear.

**Banned-words check:**
- "Manager" in `ViewerManager` — see above (spec-mandated).
- "handle" in `server_handle` — justified (resource handle pattern).
- No other banned words found.

**Changes:** None required.

## Pass 3 — ARC expression (surface)

**Comments reviewed:**
- Field comment on `event_loop`: "Used solely for creating native windows — never
  run." Explains a non-obvious decision (why a tao EventLoop that is never run).
  Keep.
- Comment on `ViewerEntry`: "Field declaration order determines drop order..."
  Explains a non-obvious design constraint. Keep.
- Comment in `send()`: "Flush immediately so the command reaches the webview
  without waiting for the next poll_events() call." Explains WHY, not WHAT. Keep.
- Re-export comment: "The Iced app should only depend on `vitrine`" explains
  the motivation for re-exports. Keep.
- No restating comments found. All comments explain decisions.

**Guard clauses:**
- `send()`: `ok_or(UnknownViewer)` returns early on bad ID. Optimal.
- `close()`: same pattern. Optimal.
- `shutdown()`: `if let Some(handle)` guards the server shutdown. Optimal.

**Control flow:**
- No nesting beyond 1 level in any function.
- No complex boolean conditions.
- `poll_events()`: simple for loop with nested for — both at one level of
  abstraction (outer iterates viewers, inner iterates events). Clear.

**Changes:** None required.

---

# REFACTOR-EVIDENCE.md — Session 5b

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-window/src/native_window.rs` (new),
`crates/vitrine/src/lib.rs` (modified).

**native_window.rs:**
- Deep module: 1 public function + 2 trait impls hide ~50 lines of unsafe
  Cocoa FFI, nil checks, proper NSWindow lifecycle, and raw-window-handle
  plumbing. Caller sees `create_native_window(title, w, h) → NativeWindow`.
- No information leakage: all Cocoa types (`id`, `NSWindow`, `NSView`,
  `NSString`) are internal. Public surface is `NativeWindow` + `HasWindowHandle`
  + `HasDisplayHandle`.
- No temporal decomposition: creation, handle extraction, and cleanup are
  all in one module.
- No pass-through methods: `create_native_window` delegates to
  `NativeWindow::new` — this is a cfg-gated API surface, not a forwarding
  wrapper. On non-macOS, it returns an error (different behavior).
- No repeated logic.
- No conjoined methods — `new()` is the only callable.

**vitrine/src/lib.rs:**
- Removed `event_loop: tao::event_loop::EventLoop<()>` field — ViewerManager
  no longer knows about any windowing library.
- `ViewerEntry._native_window` replaces `_window: tao::window::Window` — same
  ownership pattern, cleaner abstraction.
- Drop ordering preserved: handle → viewer_window → _native_window.

**Red Flags checked:** All 13. None found.

## Pass 2 — ARC names (surface)

**Examined:** All new names in `native_window.rs` and changes in `lib.rs`.

- `NativeWindow` — clear, concrete. "Native" distinguishes from the webview
  window. Misunderstanding test: could mean "native to the OS" (correct) or
  "a window built with native Rust" (incorrect but unlikely given context).
  Acceptable.
- `create_native_window` — imperative, clear. Parameters self-documenting.
- `ns_window`, `ns_view` — standard Cocoa naming convention, private fields.
  Scope-proportional (short, struct-scoped).
- `_native_window` in `ViewerEntry` — underscore prefix signals "kept alive
  for side effects." Standard Rust pattern for RAII ownership.
- `_private` in non-macOS stub — standard empty-struct pattern.
- `content_rect` — concrete, describes what it is.
- `ns_title` — matches field naming convention.

**Banned words check:** No use of `Manager` (existing, spec-mandated),
`Handler`, `Processor`, `Utils`, `data`, `info`, `flag`, `check`.

**Changes:** None required.

## Pass 3 — ARC expression (surface)

**Comments:**
- SAFETY comments on every unsafe block — explain *why* each FFI call is safe.
- Drop impl has a SAFETY comment explaining the close semantics.
- "NativeWindow holds Objective-C object pointers..." comment explains why
  Send/Sync are NOT implemented — a decision comment, not a restatement.
- No restating comments found.

**Control flow:**
- `new()`: sequential FFI calls with early-return guard clauses for nil checks.
  Nesting depth = 1 (single `unsafe` block). Clear.
- `window_handle()` and `display_handle()`: single-expression functions.
- Non-macOS stub: trivially simple.

**Functions:**
- `new()` does one thing: create an NSWindow and return it.
- `window_handle()` does one thing: return the raw handle.
- `drop()` does one thing: close the window.
- All at one level of abstraction.

**Changes:** Removed unused `use objc::runtime::Object` import (was not needed
since `msg_send!` macro brings it into scope implicitly). Removed unused
`use cocoa::appkit::NSView` import (contentView() is on NSWindow trait).

---

# REFACTOR-EVIDENCE.md — Session 6

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-types/src/lib.rs` (new variants), `assets/bridge.js`
(drawing mode, overlay deletion, interaction handlers).

**Red Flag checklist (all 13):**

1. **Shallow Module:** No. `SetDrawingMode`, `OverlayCreated`, `OverlayDeleted`
   are enum variants on existing deep enums — they don't create new modules.
   bridge.js remains a deep module: the drawing state machine (7 state vars,
   gesture handling, minimum-size filtering, id generation, overlay creation)
   is hidden behind `handleCommand("SetDrawingMode")` and `sendEvent("OverlayCreated")`.

2. **Information Leakage:** No. Drawing state (`_drawingMode`, `_isDrawing`, etc.)
   is module-internal to bridge.js. The Rust side knows only about
   `SetDrawingMode` commands and `OverlayCreated`/`OverlayDeleted` events.
   Canvas pixel coordinates never cross the IPC boundary.

3. **Temporal Decomposition:** No. Drawing gesture stages (press → drag → release)
   share state through module-level variables, managed within a single
   MouseTracker setup. Not split into separate modules.

4. **Overexposure:** No. `deleteOverlayById`, `setDrawingMode`, `finishDrawing`,
   `drawDrawingPreview` are all module-internal functions in bridge.js.
   In Rust, the new variants are on existing `pub` enums that are used by
   both `vitrine-window` and consuming apps.

5. **Pass-Through Methods:** No. Every new function adds logic beyond forwarding.

6. **Repetition:** FOUND AND FIXED. The right-click `contextmenu` handler originally
   duplicated the hit-test loop from `hitTestOverlays` without the `interactive`
   filter. Refactored `hitTestOverlays` to accept an `interactiveOnly` parameter.
   Click handler passes `true` (only interactive); right-click passes `false` (all).

7. **Special-General Mixture:** No. `hitTestOverlays` is general-purpose with the
   `interactiveOnly` parameter. Drawing mode functions are specific to drawing
   but don't contaminate general overlay logic.

8. **Conjoined Methods:** No. `setDrawingMode` is self-contained. Drawing gestures
   are managed by the MouseTracker callbacks — no required call sequence for callers.

9. **Comment Repeats Code:** Checked all new comments. No restating comments found.
   Comments explain why (e.g., "Cancel any in-progress drawing if mode is turned off",
   "Discard rectangles smaller than 5px in either dimension (accidental click)").

10. **Implementation Documentation Contaminates Interface:** No. Doc comments on
    Rust types describe contracts ("When enabled, the user can draw rectangles..."),
    not implementation mechanics.

11. **Vague Name:** No banned words in new names. See Pass 2.

12. **Hard to Describe:** All new functions describable without "and":
    - `setDrawingMode`: configure drawing mode state and cursor
    - `finishDrawing`: create an overlay from the completed drawing gesture
    - `drawDrawingPreview`: render the in-progress rectangle during drag
    - `deleteOverlayById`: remove an overlay and send the deletion event

13. **Nonobvious Code:** The shift-key priority in `pressHandler` could be
    non-obvious — added clear comment structure with early return. The
    `interactiveOnly` parameter on `hitTestOverlays` is a boolean, but
    it has only two call sites and both are immediately adjacent to a
    comment explaining the intent.

**Design Process Checklist:**
- [x] Can state in one sentence what complexity each new function hides.
- [x] Every pub item (Rust variants) has at least two callers (vitrine-window + consuming apps).
- [x] No public function leaks internal types.
- [x] Every function does one thing.
- [x] No repeated logic (fixed: hitTestOverlays refactored).
- [x] No temporal decomposition.
- [x] No pass-through methods.
- [x] No conjoined methods.

**Changes:**
- Refactored `hitTestOverlays` to accept `interactiveOnly` parameter, eliminating
  duplicated hit-test loop in the right-click contextmenu handler.

## Pass 2 — ARC names (surface)

**Names reviewed (new in Session 6):**

Rust types:
- `SetDrawingMode` — clear command name, follows Set* pattern. Pass.
- `enabled` — boolean field, reads as true/false assertion. Pass.
- `OverlayCreated` — past-tense event name, matches existing pattern (OverlayClicked). Pass.
- `OverlayDeleted` — past-tense event name, parallel to OverlayCreated. Pass.

JavaScript variables:
- `_drawingMode` — boolean, `is_` prefix not idiomatic in JS var context. Name is
  unambiguous: "is drawing mode active?" Pass.
- `_drawingStyle` — the style for drawing. Pass.
- `_drawingGroup` — the group for drawn overlays. Pass.
- `_drawingCounter` — counter for generating ids. Pass.
- `_isDrawing` — boolean with `is_` prefix. Pass.
- `_drawStart`, `_drawCurrent` — canvas pixel points for drawing gesture. Parallel
  to existing `_regionStart`, `_regionCurrent`. Pass.
- `_selectedOverlayId` — the id of the last-clicked overlay. Pass.
- `interactiveOnly` — boolean parameter, reads as assertion. Pass.

JavaScript functions:
- `setDrawingMode` — set* pattern. Pass.
- `drawDrawingPreview` — "draw" is the canvas action, "drawing preview" is what's drawn.
  Could be confused with "draw a preview of a drawing" vs "draw the preview while
  drawing". Considered `renderDrawingPreview` but `draw*` is the convention in this
  file (drawRect, drawCircle, drawPolygon, drawHighlight, drawSelectionRubberBand).
  Consistent. Pass.
- `finishDrawing` — completes the drawing gesture. Pass.
- `deleteOverlayById` — specific action + target + qualifier. Pass.

**Banned words check:** No `get`, `process`, `handle` (as function names), `data`,
`info`, `item`, `flag`, `check`, `manager`, `helper`, `utils` in new code.
`handleCommand` is pre-existing and spec-mandated.

**Changes:** None required. All names pass misunderstanding test.

## Pass 3 — ARC expression (surface)

**Comments:**
- All new comments explain *why* or describe *what happens*, not what the code does.
- "Cancel any in-progress drawing if mode is turned off" — explains why the cleanup.
- "Discard rectangles smaller than 5px in either dimension (accidental click)" — explains the threshold.
- "Shift+drag always starts region selection (even in drawing mode)" — clarifies precedence decision.
- No restating comments found.

**Guard clauses:**
- `finishDrawing`: early return for too-small rectangles (< 5px). Guard clause at top. Pass.
- `setDrawingMode`: `!_drawingMode` cleanup is a conditional block, not deeply nested. Pass.
- `pressHandler`: shift check returns early before drawing mode check. Pass.
- `releaseHandler`: region selection check returns early before drawing check. Pass.

**Control flow:**
- Maximum nesting in new code: 2 levels (within MouseTracker callbacks). Acceptable.
- All boolean conditions positive. No double negatives.
- `interactiveOnly && !overlay.interactive` — the negation is on the data field,
  not a double-negative on the parameter. Reads correctly: "if filtering for
  interactive only, skip non-interactive." Pass.

**Functions:**
- `setDrawingMode`: one thing (configure drawing state). 1 level of abstraction.
- `drawDrawingPreview`: one thing (draw the preview rect). 1 level.
- `finishDrawing`: one thing (complete a drawing gesture). Could be argued it does
  two things (create overlay + send event), but these are atomically coupled —
  the event must be sent when the overlay is created. Not a split point.
- `deleteOverlayById`: one thing (delete + notify). Same atomic coupling as above.
- No function has more than 4 parameters. `hitTestOverlays` went from 2 to 3 — acceptable.

**Changes (Session 6):** None required.

---

# REFACTOR-EVIDENCE.md — Session 7

## Pass 1 — Ousterhout (structure)

**Examined:** New code in `vitrine-types/src/lib.rs` (5 new enum variants),
`vitrine-server/src/lib.rs` (PDF MIME type, PDF.js asset embedding),
`assets/bridge.js` (PDF.js rendering, mode switching, navigation, search,
text selection).

**Design Process Checklist:**

- [x] **Complexity hidden:** bridge.js hides PDF.js document lifecycle, page
  rendering, text layer construction, scale calculations, keyboard navigation,
  and search behind `handleCommand(json)`. No PDF.js types leak to Rust.
- [x] **Two alternative interfaces:** Single-page vs multi-page scrolling were
  evaluated. Single-page chosen for v1 simplicity (documented in SESSIONS.md).
- [x] **Every pub item has 2+ callers:** New ViewerCommand variants are sent by
  Rust (vitrine-window `evaluate_script`) and dispatched by JS (`handleCommand`).
  New ViewerEvent variants are emitted by JS (`sendEvent`) and parsed by Rust.
- [x] **No internal types in public interfaces:** PDF.js objects (`_pdfDoc`,
  viewport, textContent) never appear in IPC messages. Only primitive fields
  (page numbers, strings, booleans) cross the boundary.
- [x] **Every function does one thing:** `loadPdf` loads a document, `renderPdfPage`
  renders a page, `renderTextLayer` builds selectable text spans, `detectTextSelection`
  checks for and reports selections, `pdfSearch` finds matches across pages.
- [x] **No pass-through methods:** `pdfGotoPage` adds mode validation before
  calling `renderPdfPage` — not a forwarding method.
- [x] **No temporal decomposition:** `switchToPdfMode`/`switchToImageMode` are
  mode switches, not stages of a single operation.

**Red Flags checked (all 13):**
1. Shallow Module — No. PDF module hides significant PDF.js complexity.
2. Information Leakage — No. All PDF.js internals stay in bridge.js.
3. Temporal Decomposition — No. See above.
4. Overexposure — No. Only primitive types in IPC events.
5. Pass-Through — No. `pdfGotoPage` adds validation.
6. Repetition — No. Each function has distinct logic.
7. Special-General Mixture — No. All code handles PDF viewing.
8. Conjoined Methods — No. `loadPdf` and `renderPdfPage` are independently callable.
9. Hard to Describe — No. All functions have one-sentence descriptions.
10. Hard to Pick a Name — No. All names chosen without difficulty.
11. Nonobvious Code — Text layer positioning uses explaining variables (`cssLeft`, `cssTop`).
12. Too Many Arguments — Max 4 parameters (`renderTextLayer`). Acceptable.
13. Exceptions for Special Cases — No. Guard clauses handle invalid states cleanly.

**Changes:** Added `cssLeft` and `cssTop` explaining variables in `renderTextLayer`
to clarify the transform math.

## Pass 2 — ARC names (surface)

**Examined:** All new names in this session.

**Misunderstanding test results:**
- `_currentMode` — "current" is necessary; mode can change. Unambiguous.
- `_pdfDoc` — PDF.js convention; `doc` is the PDF.js document object.
- `_pdfCurrentPage` — 0-indexed per contract. Doc comment clarifies.
- `_pdfPageCount` — "count" is standard; not confused with current page.
- `switchToImageMode` / `switchToPdfMode` — imperative, specific action.
- `loadPdf` — matches `loadImage` naming pattern. Unambiguous.
- `renderPdfPage` — "render" is precise (not "process" or "handle").
- `renderTextLayer` — "text layer" is standard PDF.js terminology.
- `detectTextSelection` — "detect" = check for and report. Specific.
- `pdfGotoPage` — matches the `PdfGotoPage` command variant name.
- `pdfSearch` — matches the `PdfSearch` command variant name.
- `setupPdfKeyboardNavigation` — long but scope-appropriate (called once).
- `PdfLoaded`, `PdfPageChanged`, `PdfTextSelected` — event names describe
  what happened, past tense. Consistent with `ImageLoaded`, `OverlayClicked`.
- `PdfGotoPage` — "goto" is standard UI terminology for navigation.
- `PdfSearch` — "search" is unambiguous in PDF context.
- `has_text` — boolean reads as assertion: "PDF has text." Pass.

**Banned words check:** No uses of `get`, `process`, `handle`, `check`, `data`,
`info`, `item`, `flag` in new names. `handleCommand` is pre-existing.

**Changes:** None required.

## Pass 3 — ARC expression (surface)

**Comments:**
- No comments restate code. All new comments explain why or provide context.
- Decision comment in `renderTextLayer`: "tx[4] and tx[5] are the x/y translation
  components" — explains non-obvious array indices. Kept.

**Guard clauses:**
- `loadPdf`: 3 guard clauses (no pdfjsLib, no path, rasterized mode). Happy path
  at lowest indentation. Pass.
- `renderPdfPage`: 2 guard clauses (no doc, out of range). Pass.
- `pdfGotoPage`: 1 guard clause (wrong mode). Pass.
- `pdfSearch`: 1 guard clause (no doc/wrong mode) + empty query check. Pass.
- `detectTextSelection`: 2 guard clauses (no selection, empty text). Pass.

**Control flow:**
- Maximum nesting in new code: 3 levels (in `pdfSearch`'s IIFE + promise chain
  + while loop). Inherent to the async search pattern — cannot be flattened
  without losing the closure over `pageIdx`. Acceptable.
- All boolean conditions positive. No double negatives.

**Functions:**
- All new functions do one thing at one level of abstraction.
- No function has more than 4 parameters.
- `renderTextLayer` has 4 parameters (textContent, container, viewport, scale) —
  all are required and distinct. No grouping needed.

**Changes:** Added explaining variables `cssLeft` and `cssTop` in `renderTextLayer`.

---

# REFACTOR-EVIDENCE.md — Session 8

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-server/src/pdf.rs`, `crates/vitrine-server/src/lib.rs`
(new handlers and routes), `assets/bridge.js` (rasterized PDF mode functions).

**Findings:**
- `pdf.rs` is a deep module: 2-function public API (`rasterize_page`, `pdf_info`)
  hides MuPDF Document, Page, Pixmap, Matrix, Colorspace, TextPage, TextPageFlags
  lifecycle, PNG encoding via write_to, text extraction with character counting
  heuristic, and error mapping. No MuPDF types leak into the public interface.
- **Red Flag 6 (Repetition):** Path traversal check (`contains("..") || contains('/')`)
  was duplicated across `serve_raw_file`, `serve_pdf_info`, and `serve_pdf_page`.
  Extracted to `contains_path_traversal()` function.
- `PdfInfoResponse` is private to `lib.rs` — used only by `serve_pdf_info`. Not
  public, not a shallow wrapper — it maps `PdfInfo` to a JSON-serializable form.
- `serve_pdf_info` and `serve_pdf_page` both use `spawn_blocking` — not duplicated
  logic, each calls a different pdf function with different error handling.
- No temporal decomposition in new code.
- No pass-through methods.

**Changes:** Extracted `contains_path_traversal()` helper from 3 duplicated inline checks.

## Pass 2 — ARC names (surface)

**Examined:** All new names in `pdf.rs`, `lib.rs` handlers, and `bridge.js`.

**Rust names:**
- `rasterize_page` — verb+noun, clear action
- `pdf_info` — module is `pdf`, callers write `pdf::pdf_info()` — redundant but
  unambiguous; renaming to `info` would be too generic outside module context
- `RasterizedPage` — noun describing the product
- `PdfInfo` — clear struct name
- `contains_path_traversal` — boolean function reads as question, returns bool
- `PdfInfoResponse` — private, clear JSON response struct
- `PdfPageQuery` — private, clear query parameters struct
- `serve_pdf_info`, `serve_pdf_page` — match `serve_raw_file` naming convention
- `non_whitespace_count` — descriptive explaining variable
- `pages_to_check` — clear scope-limited name

**JavaScript names:**
- `loadPdfRasterized` — verb+adjective, clear
- `loadPdfInteractive` — matches rasterized naming
- `loadRasterizedPage` — verb+noun, clear action
- `extractFilename` — verb+noun, clear
- `_pdfFilename` — module-level state, underscore convention matches existing code
- `_pdfHasText` — boolean reads as statement

**Banned words check:** No uses of "data", "info" (except `PdfInfo` which is
spec-mandated), "handle", "process", "check", "manager", "helper", "utils".

**Changes:** None needed — all names pass misunderstanding test.

## Pass 3 — ARC expression (surface)

**Examined:** All new code in `pdf.rs`, `lib.rs`, `bridge.js`, `wry_test.rs`.

**Comments:**
- `pdf.rs` module doc explains *what* it hides and points to ADR-006 for *why*
- `// SAFETY:` not needed — no `.unwrap()` in library code; `.unwrap_or("")`
  on `to_str()` is safe (empty string triggers MuPDF error with clear message)
- TODO comment about caching explains *why* it's deferred — decision comment
- `// Rasterization is CPU-bound — run on a blocking thread` explains *why*
  `spawn_blocking` is used instead of running directly on async executor
- No comments restating code

**Control flow:**
- Guard clauses in `rasterize_page`: file open error, page count error,
  page range check — all return early before main logic
- Guard clauses in handlers: path traversal → 400, file not found → 404
- No nesting deeper than 2 levels
- `loadRasterizedPage` in bridge.js has guard clause for range check

**Functions:**
- `rasterize_page` does one thing: open PDF → load page → render → encode PNG
- `pdf_info` does one thing: open PDF → count pages → check text
- `serve_pdf_info` and `serve_pdf_page` each do one thing: validate → delegate → respond
- `loadPdfRasterized` does one thing: fetch info → load first page
- `extractFilename` does one thing: extract filename from path

**Changes:** None needed.
