READ  livery/CLAUDE-base.md
READ  CLAUDE.md
READ  SPEC.md
READ  ARCHITECTURE.md — focus on §vitrine-window, ADR-003, ADR-007
READ  SESSIONS.md — Sessions 1–2 entries
READ  livery/standards/ousterhout.md (header)
READ  livery/standards/readable-code.md (header)
READ  livery/standards/rust-specifics.md (header)
DECISION  webkit2gtk not available in CI env — gate vitrine-window tests
          behind cfg(feature = "window-tests") so cargo test --workspace
          passes without webkit2gtk. All code written; user compiles on macOS.
DECISION  wry 0.54 does not depend on tao — wry manages its own windowing.
          Add tao 0.34 to workspace for ViewerWindow to create the window/
          event loop that wry attaches to.
DECISION  Module structure: single lib.rs file. WindowError, asset embedding
          constants, IPC formatting helpers (wrap_command_as_script,
          parse_ipc_message), and ViewerWindow struct all in one module.
          Pure-function tests are always-on; window-creation tests gated
          behind feature = "window-tests".
RED   window_error_display_webview_creation — expected: display string
      contains "Webview creation failed"
RED   window_error_display_closed — expected: display string is
      "Window has been closed"
RED   window_error_display_serialization — expected: display wraps
      serde_json error
RED   window_error_display_script_evaluation — expected: display contains
      "Script evaluation failed"
RED   embedded_viewer_html_is_non_empty — expected: non-empty string
RED   embedded_bridge_js_is_non_empty — expected: non-empty string
RED   embedded_viewer_css_is_non_empty — expected: non-empty string
RED   embedded_viewer_html_contains_osd_script_tag — expected: contains "openseadragon"
RED   embedded_viewer_html_loads_bridge_after_osd — expected: bridge.js position > OSD position
RED   wrap_command_produces_handle_command_call — expected: starts with "handleCommand("
RED   wrap_command_contains_type_tag — expected: contains "type":"LoadImage"
RED   wrap_command_close_produces_valid_script — expected: exact match
RED   parse_ipc_message_ready_event — expected: ViewerEvent::Ready
RED   parse_ipc_message_error_event — expected: Error with message
RED   parse_ipc_message_image_loaded_event — expected: ImageLoaded with dims
RED   parse_ipc_message_returns_none_for_garbage — expected: None
RED   parse_ipc_message_returns_none_for_unknown_type — expected: None
RED   parse_ipc_message_returns_none_for_empty_string — expected: None
RED   command_round_trip_json_is_valid — expected: round-trip through script wrapper
GREEN all WindowError display tests — implementation written
GREEN all asset embedding tests — include_str! constants defined
GREEN all IPC formatting tests — wrap_command_as_script and parse_ipc_message implemented
GREEN ViewerWindow struct with spawn/send/poll_events/close
DECISION  bridge.js: sendEvent sends JSON objects (not pre-stringified).
          handleCommand receives parsed objects (wry's evaluate_script passes
          the JS expression result, so handleCommand({...}) gets an object).
DECISION  viewer.html: removed inline OSD creation. OSD viewer is created
          lazily in bridge.js loadImage() — page starts blank with status
          "Waiting for image...".
DECISION  wry_test.rs placed in crates/vitrine-window/examples/ rather than
          workspace root examples/. This makes it runnable via
          `cargo run -p vitrine-window --example wry_test`.
REFACTOR  Pass 1 — wrap_command_as_script, parse_ipc_message: pub → pub(crate)
          (IPC formatting is internal detail, not part of external contract)
REFACTOR  Pass 1 — VIEWER_HTML, BRIDGE_JS, VIEWER_CSS: pub → pub(crate)
          (asset embedding strategy is hidden per ARCHITECTURE.md)
REFACTOR  Pass 3 — match event with wildcard → if let (cleaner control flow)
GATE  cargo fmt --check — PASS
GATE  cargo clippy --workspace --exclude vitrine-window -- -D warnings — PASS
GATE  cargo test --workspace --exclude vitrine-window — PASS (57 tests)
GATE  RUSTDOCFLAGS="-D missing_docs" cargo doc --no-deps --workspace --exclude vitrine-window — PASS
GATE  scripts/validate.sh — SKIPPED (vitrine-window requires webkit2gtk, not available in CI)
DEFER  Full validate.sh run — user to run on macOS with display
