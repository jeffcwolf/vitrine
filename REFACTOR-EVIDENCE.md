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
