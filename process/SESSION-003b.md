READ livery/CLAUDE-base.md
READ SPEC.md
READ ARCHITECTURE.md
READ SESSIONS.md (Sessions 1–3)
READ crates/vitrine-window/src/lib.rs
READ crates/vitrine-window/examples/wry_test.rs
READ crates/vitrine-window/Cargo.toml
READ assets/bridge.js
READ livery/standards/rust-specifics.md (Part I)
DECISION  Approach A selected: ViewerWindow receives window handle, does not
          create or own an event loop. Library becomes event-loop-agnostic.
DECISION  Two-struct split: ViewerWindow (GUI-thread, holds WebView + command_rx)
          and ViewerHandle (Send, holds command_tx + event_rx). ViewerWindow::new()
          returns both. Reason: wry::WebView is !Send, but callers need cross-thread
          command/event access (test binary background thread, future Iced subscription).
DECISION  Remove tao from lib dependencies, keep as dev-dependency for examples.
          Library API uses raw-window-handle 0.6 traits (HasWindowHandle).
DECISION  ViewerWindow::process_commands() method for GUI thread to drain command
          queue and call evaluate_script. Called by caller's event loop.
DECISION  No standalone feature flag — helper kept in example binary only.
          Simpler, matches "examples or behind a feature flag" guidance.
RED   viewer_handle_send_queues_command_for_processing
      — expected: command arrives on command_rx after handle.send()
RED   viewer_handle_poll_events_drains_channel
      — expected: events pushed to event_tx appear in poll_events()
RED   viewer_handle_send_after_close_returns_closed_error
      — expected: WindowError::Closed
RED   viewer_handle_poll_events_returns_empty_when_no_events
      — expected: empty Vec
RED   viewer_handle_send_returns_closed_when_receiver_dropped
      — expected: WindowError::Closed
GREEN viewer_handle_send_queues_command_for_processing
GREEN viewer_handle_poll_events_drains_channel
GREEN viewer_handle_send_after_close_returns_closed_error
GREEN viewer_handle_poll_events_returns_empty_when_no_events
GREEN viewer_handle_send_returns_closed_when_receiver_dropped
REFACTOR  Pass 1 (Ousterhout): reviewed ViewerWindow + ViewerHandle split against
          all 13 Red Flags. Two-struct design justified by !Send constraint on
          WebView. No changes needed.
REFACTOR  Pass 2 (ARC names): misunderstanding test on ViewerHandle ("handle"
          justified — matches stdlib convention), process_commands ("process"
          justified — means execute, not vague). No changes needed.
REFACTOR  Pass 3 (ARC expression): removed redundant `let ipc_event_tx = event_tx`
          rename in ViewerWindow::new(). No restating comments found.
GATE  cargo fmt --check — PASS
GATE  cargo clippy --workspace --exclude vitrine-window -- -D warnings — PASS
GATE  cargo test --workspace --exclude vitrine-window — PASS (45 tests)
GATE  RUSTDOCFLAGS="-D missing_docs" cargo doc --no-deps -p vitrine-types -p vitrine-server -p vitrine — PASS
GATE  vitrine-window compilation — DEFERRED (no webkit2gtk in CI; user verifies on macOS)
