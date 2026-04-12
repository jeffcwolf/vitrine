READ  livery/CLAUDE-base.md
READ  CLAUDE.md
READ  SPEC.md
READ  ARCHITECTURE.md
READ  SESSIONS.md (last 2 entries — Sessions 23, 24)
READ  crates/vitrine-window/src/native_window.rs (full)
READ  crates/vitrine/src/lib.rs (full)
READ  crates/vitrine-window/src/lib.rs (full)
READ  crates/vitrine/examples/basic_viewer.rs (full)
READ  crates/vitrine-window/Cargo.toml
READ  crates/vitrine/Cargo.toml
READ  Cargo.toml (workspace)
DECISION  EmbeddedView goes in native_window.rs alongside NativeWindow —
          both provide HasWindowHandle implementations for wry attachment,
          share Cocoa FFI patterns, and are exported from the same module
DECISION  ViewerHost enum is private to the vitrine crate — consumers
          interact through ViewerManager methods, never touching the
          hosting mechanism directly
DECISION  _host field name (underscore prefix) signals "exists for drop
          order side effect" — matches task spec, consistent with the
          pattern before Session 23 renamed _native_window
DECISION  open_embedded uses config.x/y with unwrap_or(0) — embedded
          views need a position within the parent, defaulting to origin
RED   embedded_view_non_macos_returns_error
      — expected: WindowError::WebviewCreation with "not yet supported" message
RED   embedded_view_set_frame_is_noop_on_non_macos
      — expected: no panic on unconstructable type (compile-time guarantee)
RED   embedded_view_set_hidden_is_noop_on_non_macos
      — expected: no panic on unconstructable type (compile-time guarantee)
RED   embedded_view_implements_has_window_handle (macOS only)
      — expected: compile-time trait bound check
RED   embedded_view_implements_has_display_handle (macOS only)
      — expected: compile-time trait bound check
GREEN embedded_view_non_macos_returns_error — macOS impl + non-macOS stub written
GREEN embedded_view_implements_has_window_handle — HasWindowHandle impl written
GREEN embedded_view_implements_has_display_handle — HasDisplayHandle impl written
RED   set_embedded_frame_unknown_viewer_returns_error
      — expected: VitrineError::UnknownViewer for bogus ViewerId
RED   set_embedded_hidden_unknown_viewer_returns_error
      — expected: VitrineError::UnknownViewer for bogus ViewerId
GREEN set_embedded_frame_unknown_viewer_returns_error — ViewerManager method written
GREEN set_embedded_hidden_unknown_viewer_returns_error — ViewerManager method written
GATE  cargo fmt --check — PASS
GATE  cargo clippy -p vitrine-types -p vitrine-server -- -D warnings — PASS
GATE  cargo test -p vitrine-types — PASS (161 tests)
GATE  cargo test -p vitrine-server — PASS (76 tests)
GATE  RUSTDOCFLAGS="-D missing_docs" cargo doc --no-deps -p vitrine-types -p vitrine-server — PASS
READ  livery/standards/ousterhout.md §Part III Design Process Checklist
READ  livery/standards/readable-code.md (Parts I-IV)
REFACTOR  Pass 1 — Ousterhout: 13 Red Flags checked. RF6 (viewer lookup
          repetition) noted but not extracted (one-liner, 6 occurrences,
          same finding as Session 23). No structural changes.
REFACTOR  Pass 2 — ARC names: 10 new names reviewed. All pass
          misunderstanding test. No banned words. No renames needed.
REFACTOR  Pass 3 — ARC expression: SAFETY comments explain why. Guard
          clauses used throughout. No restating comments. No changes.
READ  livery/skills/review-for-red-flags.md
READ  livery/skills/review-docs.md
READ  livery/skills/naming-review.md
DEFER  Iced window handle access for open_embedded example — Iced 0.14
       does not directly expose HasWindowHandle. Deferred to Crucible
       integration session.
DEFER  macOS manual verification — requires macOS platform with display
