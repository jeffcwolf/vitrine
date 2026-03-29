READ  livery/CLAUDE-base.md
READ  CLAUDE.md
READ  SPEC.md
READ  ARCHITECTURE.md
READ  SESSIONS.md (Sessions 4, 5, 5b)
READ  crates/vitrine-types/src/lib.rs
READ  assets/bridge.js
READ  crates/vitrine-window/examples/wry_test.rs
DECISION  New ViewerCommand variant: SetDrawingMode { enabled, style, group }
          New ViewerEvent variants: OverlayCreated { id, geometry }, OverlayDeleted { id }
          — matches session spec and Quire integration needs
RED   command_set_drawing_mode_round_trip — expected: compile error (variant doesn't exist)
RED   command_set_drawing_mode_has_type_tag — expected: compile error
RED   event_overlay_created_round_trip — expected: compile error
RED   event_overlay_created_has_type_tag — expected: compile error
RED   event_overlay_deleted_round_trip — expected: compile error
RED   event_overlay_deleted_from_handcrafted_json — expected: compile error
GREEN All 9 new tests pass (54 total) — SetDrawingMode, OverlayCreated, OverlayDeleted variants added
DECISION  Drawing mode state: _drawingMode, _drawingStyle, _drawingGroup, _drawingCounter,
          _isDrawing, _drawStart, _drawCurrent — module-level vars matching region selection pattern
DECISION  Drawing gestures: non-shift press in drawing mode starts draw; shift+drag always does
          region selection regardless of drawing mode — preserves existing behavior
DECISION  Right-click deletion: hit-tests all overlays (not just interactive ones) since
          user-drawn overlays are always interactive but existing programmatic overlays may not be.
          Changed to hit-test all for deletion — users should be able to delete any visible overlay.
DECISION  Delete key: tracks _selectedOverlayId via OverlayClicked, Delete/Backspace removes it.
          _selectedOverlayId reset on click-miss and after deletion.
DECISION  wry_test.rs: enable drawing mode after overlay demo clears (6s mark).
          OverlayCreated/OverlayDeleted events printed to console for manual verification.
REFACTOR  Pass 1 (Ousterhout): Red Flag 6 (Repetition) found — right-click handler
          duplicated hit-test loop. Refactored hitTestOverlays to accept interactiveOnly param.
REFACTOR  Pass 2 (ARC names): all new names pass misunderstanding test. No banned words.
REFACTOR  Pass 3 (ARC expression): guard clauses present, no restating comments,
          max nesting 2 levels, no double negatives.
GATE  cargo fmt --check — PASS
GATE  cargo clippy -p vitrine-types -p vitrine-server -- -D warnings — PASS
GATE  cargo test -p vitrine-types -p vitrine-server — PASS (66 tests: 54 types + 12 server)
GATE  RUSTDOCFLAGS="-D missing_docs" cargo doc -p vitrine-types -p vitrine-server — PASS
GATE  livery/bin/refactor-check — PASS
GATE  livery/bin/commit-check — WARN (5 pre-session commits lack format, all 5 session commits pass)
GATE  scripts/validate.sh — BLOCKED (webkit2gtk not available in CI, known from Sessions 3–5b)
GATE  livery/bin/prism check . --strict — FAIL (pre-existing: overlay_demo complexity,
      shallow module vitrine-types per ADR-001, no integration tests)
GATE  livery/bin/prism check . --config graduated — 1 FAIL (shallow module, pre-existing ADR-001)
      No regressions from Session 6 changes.
