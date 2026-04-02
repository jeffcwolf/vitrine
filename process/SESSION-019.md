READ  livery/CLAUDE-base.md
READ  SPEC.md
READ  ARCHITECTURE.md
READ  SESSIONS.md (Sessions 17-18)
READ  assets/bridge.js — overlay rendering, drawing mode, hit-test logic, interaction handlers
READ  crates/vitrine-types/src/lib.rs — ViewerEvent enum, OverlayGeometry, Region
RED   event_overlay_resized_round_trip — expected: compile error, no OverlayResized variant
RED   event_overlay_resized_has_type_tag — expected: compile error, no OverlayResized variant
GREEN event_overlay_resized_round_trip, event_overlay_resized_has_type_tag, event_overlay_resized_from_handcrafted_json
DECISION  Resize handles are 8x8 CSS pixel squares with white fill and #333 border.
          Hit area padded by 3px for easier grabbing.
DECISION  Resize state stored in module-level vars (_isResizing, _resizeHandle,
          _resizeOriginalRegion) matching existing drawing/selection pattern.
DECISION  Minimum overlay size is 10x10 canvas pixels, converted to normalized
          coords at current zoom level via minimumOverlaySize().
DECISION  Move clamping uses clampRegionToBounds() to prevent overlay going
          outside 0.0-1.0 range. Pins overlay to edge when dragged past bounds.
DECISION  Non-Rect overlays (Circle/Polygon) show dashed selection border
          when selected but no resize handles, matching task Part 7.
DECISION  Cursor feedback: resize handles show directional cursors,
          inside selected overlay shows "move", drawing mode shows "crosshair",
          default shows "default". Updated on every mousemove.
REFACTOR  Pass 1 — Ousterhout: checked all 13 Red Flags against new code.
          No violations. findOverlayById extracts real pattern across 6 sites.
REFACTOR  Pass 2 — ARC names: misunderstanding test on 19 new names. All pass.
          No banned words. Scope-proportionality verified.
REFACTOR  Pass 3 — ARC expression: no restating comments. Guard clauses via
          early returns in all handlers. Each function does one thing.
GATE  cargo test -p vitrine-types — PASS (117 tests)
GATE  cargo test -p vitrine-server — PASS (68 tests)
GATE  cargo fmt --check — PASS
GATE  cargo clippy -p vitrine-types -p vitrine-server — PASS (vitrine-window
      requires webkit2gtk, known limitation)
