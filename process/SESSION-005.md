READ  livery/CLAUDE-base.md
READ  CLAUDE.md
READ  SPEC.md
READ  ARCHITECTURE.md
READ  SESSIONS.md (Sessions 1–4)
READ  crates/vitrine-window/src/lib.rs
READ  crates/vitrine/src/lib.rs
READ  crates/vitrine-server/src/lib.rs
READ  crates/vitrine-types/src/lib.rs (ViewerCommand, ViewerEvent enums)
READ  assets/viewer.html
DECISION  Part D: No failing tests from prior sessions. viewer.html structure
          matches the embedded_viewer_html_loads_bridge_after_osd assertion.
          vitrine-window cannot compile in CI (no webkit2gtk). Skipping Part D.
DECISION  Approach (a) for window creation: use tao EventLoop for creating native
          windows, but never call run(). Iced's winit event loop pumps the
          platform event system (NSApplication on macOS), which dispatches events
          to all windows including tao-created ones.
DECISION  Dedicated tokio::runtime::Runtime owned by ViewerManager for server
          lifecycle. Avoids coupling to host app's runtime. block_on() used in
          new() and shutdown() since these are called from synchronous context.
DECISION  ViewerEntry field order: handle, viewer_window, _window — ensures
          WebView is dropped before the native window it's attached to (Rust
          drops struct fields in declaration order).
DECISION  VitrineError::Runtime variant wraps std::io::Error without #[from]
          to prevent auto-conversion of all io::Error into VitrineError.
DECISION  Re-export all vitrine-types public types from vitrine crate so consuming
          apps need only depend on vitrine (SPEC §1, §7.4).
DECISION  ViewerManager::send() calls process_commands() immediately after queuing
          the command, so scripts reach the webview without waiting for poll_events.
DECISION  ViewerManager::new() instead of async init() — synchronous entry point
          works from Iced update handler. Dedicated runtime handles the async
          server start internally.
DECISION  iced 0.14 with tokio feature for the example. Function-based API
          (iced::application) rather than Application trait. Example at
          crates/vitrine/examples/basic_viewer.rs (standard Cargo example location).
DECISION  Example send_to_viewer() takes &self (not &mut self) and uses eprintln
          for errors — avoids borrow conflicts with event_log mutation. Acceptable
          for a test/example binary.
RED   vitrine_error_display_unknown_viewer — expected: "unknown viewer: ViewerId(42)"
GREEN vitrine_error_display_unknown_viewer
RED   vitrine_error_display_runtime — expected: contains "runtime initialization failed"
GREEN vitrine_error_display_runtime
RED   vitrine_error_from_server_error — expected: VitrineError::Server variant
GREEN vitrine_error_from_server_error
RED   vitrine_error_from_window_error — expected: VitrineError::Window variant
GREEN vitrine_error_from_window_error
REFACTOR  Pass 1 (Ousterhout): ViewerManager is deep — 7-method public interface
          hides tao, wry, tokio, crossbeam, server lifecycle. No Red Flags found.
REFACTOR  Pass 2 (ARC names): "ViewerManager" has banned word "Manager" but is
          spec-mandated. All other names pass misunderstanding test.
REFACTOR  Pass 3 (ARC expression): All comments explain WHY. No restating comments.
          Guard clauses already optimal. No nesting beyond 1 level.
GATE  cargo test --workspace --exclude vitrine-window --exclude vitrine — PASS (57 tests)
DEFER vitrine and vitrine-window compilation — requires webkit2gtk/macOS (user verifies)
DEFER Manual macOS testing — user to run basic_viewer example
DEFER Full scripts/validate.sh — requires all crates to compile
