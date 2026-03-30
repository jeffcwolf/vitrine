READ  livery/CLAUDE-base.md
READ  CLAUDE.md
READ  SPEC.md
READ  ARCHITECTURE.md
READ  SESSIONS.md (last 2 entries — Sessions 8, 9)
READ  crates/vitrine-types/src/lib.rs — current types and tests
READ  assets/bridge.js — handleCommand, loadImage, overlay system
READ  assets/viewer.html — current layout
READ  crates/vitrine/examples/basic_viewer.rs — current example
DECISION  ImageSetEntry fields: id (String), source (ImageSource), label (Option<String>), thumbnail_url (Option<String>) — reuses ImageSource per task spec
DECISION  Arrow keys in image set: stop at boundaries (no wrap) — simpler, more predictable for scholars navigating document sets
DECISION  Thumbnail height default: 120px — matches task spec, reasonable for sidebar thumbnails
RED   image_set_entry_round_trip — expected: ImageSetEntry serializes and deserializes with all fields
RED   image_set_entry_minimal_round_trip — expected: ImageSetEntry with None optionals round-trips
RED   image_set_entry_has_source_type_tag — expected: nested ImageSource type tag preserved
RED   command_load_image_set_round_trip — expected: LoadImageSet with images and initial_id round-trips
RED   command_load_image_set_has_type_tag — expected: type tag "LoadImageSet"
RED   command_select_image_round_trip — expected: SelectImage with id round-trips
RED   event_image_set_loaded_round_trip — expected: ImageSetLoaded with count and active_id round-trips
RED   event_image_set_loaded_has_type_tag — expected: type tag "ImageSetLoaded"
RED   event_image_selected_round_trip — expected: ImageSelected with id and index round-trips
RED   event_image_selected_from_handcrafted_json — expected: deserialize from JS-style JSON
RED   image_set_entry_round_trip_arbitrary (proptest) — expected: arbitrary id/label/thumb round-trip
GREEN image_set_entry_round_trip
GREEN image_set_entry_minimal_round_trip
GREEN image_set_entry_has_source_type_tag
GREEN command_load_image_set_round_trip
GREEN command_load_image_set_has_type_tag
GREEN command_select_image_round_trip
GREEN event_image_set_loaded_round_trip
GREEN event_image_set_loaded_has_type_tag
GREEN event_image_selected_round_trip
GREEN event_image_selected_from_handcrafted_json
GREEN image_set_entry_round_trip_arbitrary (proptest)
RED   thumb_endpoint_returns_resized_jpeg — expected: GET /thumb/photo.png returns JPEG with height ≤ 120
RED   thumb_endpoint_returns_404_for_missing_file — expected: 404 for nonexistent file
RED   thumb_endpoint_rejects_path_traversal — expected: 400 for path traversal
RED   thumb_endpoint_respects_height_param — expected: ?h=80 returns image with height ≤ 80
GREEN thumb_endpoint_returns_resized_jpeg
GREEN thumb_endpoint_returns_404_for_missing_file
GREEN thumb_endpoint_rejects_path_traversal
GREEN thumb_endpoint_respects_height_param
DECISION  Thumbnail sidebar: 140px wide, vertical, left side — matches task spec
DECISION  loadImage called from handleCommand clears _imageSet; called from loadImageSetEntry preserves it
DECISION  Arrow key navigation in image set: ArrowRight/Down = next, ArrowLeft/Up = previous, stops at boundaries
DECISION  Only active in _currentMode === "image" to avoid conflict with PDF arrow key navigation
REFACTOR  Pass 1 (Ousterhout): all 13 Red Flags checked; repetition in path-traversal guard noted as pre-existing, deferred
REFACTOR  Pass 2 (ARC names): misunderstanding test on 21 new names, all pass; no banned words
REFACTOR  Pass 3 (ARC expression): no restating comments; decision comments present; guard clauses correct
GATE  cargo fmt --check — PASS (vitrine-types, vitrine-server)
GATE  cargo clippy -- -D warnings — PASS (vitrine-types, vitrine-server)
GATE  cargo test — PASS (146 tests: 78 types + 68 server)
GATE  RUSTDOCFLAGS="-D missing_docs" cargo doc — PASS (vitrine-types, vitrine-server)
GATE  livery/bin/lint-rules — FAIL (check 4: doc coverage, pre-existing; requires webkit2gtk for full workspace)
GATE  scripts/validate.sh — FAIL (pre-existing; requires webkit2gtk)
DEFER  Full workspace compilation — requires webkit2gtk/gdk-3.0 (user runs on macOS)
DEFER  Prism baseline delta — user to run locally
DEFER  Path-traversal guard extraction — resolve_image_path() helper for future session
