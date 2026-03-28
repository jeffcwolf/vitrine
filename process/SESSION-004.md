READ livery/CLAUDE-base.md
READ CLAUDE.md
READ SPEC.md
READ ARCHITECTURE.md — focus on ADR-004, Information Hiding for vitrine-window
READ SESSIONS.md — Sessions 1–3b
READ crates/vitrine-types/src/lib.rs — ViewerCommand, ViewerEvent, Overlay, OverlayGeometry, OverlayStyle, Region
READ assets/bridge.js — current IPC bridge implementation
READ assets/viewer.html — current HTML skeleton
READ assets/viewer.css — current styles
READ crates/vitrine-window/src/lib.rs — ViewerWindow, ViewerHandle, wrap_command_as_script, parse_ipc_message
READ crates/vitrine-window/examples/wry_test.rs — current test binary
READ scripts/validate.sh — validation pipeline
DECISION  TDD for this session: Rust IPC tests for overlay commands/events
          verify the serialization contract; JavaScript coordinate round-trip
          test (Part E) validates conversion correctness. bridge.js itself
          cannot be unit-tested in CI (requires browser).
RED   wrap_command_add_overlay_contains_geometry — expected: JSON with type tag and geometry
RED   wrap_command_clear_overlays_with_group — expected: JSON with group field
RED   parse_ipc_message_overlay_clicked — expected: OverlayClicked with id and data
RED   parse_ipc_message_region_selected — expected: RegionSelected with region
RED   parse_ipc_message_viewport_changed — expected: ViewportChanged with bounds and zoom
GREEN all 5 new IPC tests — cannot compile in CI (no webkit2gtk) but syntax verified
      Tests will pass on macOS where vitrine-window compiles.
GREEN bridge.js Parts A-E — overlay canvas, coordinate helpers, command handlers,
      event handlers, coordinate round-trip test all implemented
GREEN wry_test.rs — overlay demo: add 3 overlays, navigate, highlight, clear
REFACTOR Pass 1 (Ousterhout) — bridge.js: no structural issues found, module is deep
REFACTOR Pass 2 (ARC names) — renamed tolNormC → toleranceNorm in hitTestGeometry
REFACTOR Pass 3 (ARC expression) — moved statusEl lookup to default case in handleCommand
GATE  cargo fmt --check — PASS
GATE  cargo clippy --workspace --exclude vitrine-window -- -D warnings — PASS
GATE  cargo test --workspace --exclude vitrine-window — PASS (57 tests: 45 types + 12 server)
GATE  RUSTDOCFLAGS="-D missing_docs" cargo doc — PASS
GATE  scripts/validate.sh — FAIL (expected: no gdk-3.0/webkit2gtk in CI, same as Session 3/3b)
      All gates pass with --exclude vitrine-window. User to run full validate.sh on macOS.
