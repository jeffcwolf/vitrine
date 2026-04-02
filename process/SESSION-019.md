READ  livery/CLAUDE-base.md
READ  SPEC.md
READ  ARCHITECTURE.md
READ  SESSIONS.md (Sessions 17-18)
READ  assets/bridge.js — overlay rendering, drawing mode, hit-test logic, interaction handlers
READ  crates/vitrine-types/src/lib.rs — ViewerEvent enum, OverlayGeometry, Region
RED   event_overlay_resized_round_trip — expected: compile error, no OverlayResized variant
RED   event_overlay_resized_has_type_tag — expected: compile error, no OverlayResized variant
GREEN event_overlay_resized_round_trip, event_overlay_resized_has_type_tag, event_overlay_resized_from_handcrafted_json
