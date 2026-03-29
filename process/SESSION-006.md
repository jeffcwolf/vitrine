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
