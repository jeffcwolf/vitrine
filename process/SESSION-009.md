READ livery/CLAUDE-base.md
READ CLAUDE.md
READ SPEC.md
READ ARCHITECTURE.md
READ SESSIONS.md (Sessions 7-8)
READ crates/vitrine-server/src/lib.rs
READ crates/vitrine-server/src/pdf.rs
READ crates/vitrine-server/Cargo.toml
READ assets/bridge.js
DECISION  New module: iiif.rs — contains TileSource, TileRegistry, scale_factors(),
          info_json generation, tile generation with disk cache, and in-memory
          source image cache. Single deep module hides all IIIF complexity.
DECISION  Identifier = first 16 hex chars of SHA-256(canonical input string).
          For images: hash of canonical path. For PDF pages: hash of
          "path:page:dpi". Short, URL-safe, collision-unlikely for desktop use.
DECISION  Registration endpoint: POST /iiif/register with JSON body rather than
          implicit registration. Cleaner separation — client registers, gets ID,
          then uses ID for info.json. Bridge.js calls register before opening OSD.
DECISION  In-memory source cache: std::sync::Mutex<HashMap<String, Arc<DynamicImage>>>
          with capacity limit of 5. Simple LRU-by-insertion (clear oldest on overflow).
          No external LRU crate dependency.
RED   identifier_from_image_path_is_16_hex_chars — expected: 16-char hex string
GREEN identifier_from_image_path_is_16_hex_chars
GREEN identifier_is_deterministic
GREEN identifier_differs_for_different_paths
GREEN pdf_page_identifier_includes_page_and_dpi
GREEN scale_factors_for_small_image
GREEN scale_factors_for_medium_image
GREEN scale_factors_for_large_image
GREEN scale_factors_for_512x512_image
GREEN scale_factors_for_513x513_image
GREEN info_json_has_required_iiif_fields
GREEN info_json_tiles_field_has_correct_structure
GREEN parse_region_full
GREEN parse_region_pixels
GREEN parse_region_rejects_invalid
GREEN parse_size_max
GREEN parse_size_width
GREEN parse_size_rejects_invalid
GREEN generate_tile_full_max_returns_jpeg
GREEN generate_tile_crops_and_resizes
GREEN generate_tile_clamps_region_to_image_bounds
GREEN tile_cache_path_has_expected_structure
GREEN info_cache_path_has_expected_structure
GREEN registry_register_image_returns_consistent_id
GREEN registry_register_pdf_page_returns_consistent_id
GREEN registry_get_source_returns_none_for_unknown
GREEN registry_get_source_returns_registered_image
GREEN read_image_dimensions_for_valid_png
GREEN read_image_dimensions_returns_error_for_missing_file
RED   iiif_info_endpoint_returns_valid_json — expected: 200 with IIIF fields
RED   iiif_tile_endpoint_returns_jpeg — expected: 200 with JPEG content
RED   iiif_register_endpoint_returns_identifier — expected: 200 with identifier
RED   iiif_info_returns_404_for_unknown_identifier — expected: 404
RED   iiif_tile_returns_cached_on_second_request — expected: cache file exists after first request
GREEN iiif_register_endpoint_returns_identifier
GREEN iiif_info_endpoint_returns_valid_json
GREEN iiif_info_returns_404_for_unknown_identifier
GREEN iiif_tile_endpoint_returns_jpeg
GREEN iiif_tile_cached_on_second_request
GREEN iiif_tile_returns_404_for_unknown_identifier
GREEN iiif_tile_rejects_unsupported_rotation
GREEN iiif_register_returns_404_for_missing_file
DECISION  bridge.js: _serverPort extracted from window.location.port.
          registerTileSource() POSTs to /iiif/register and returns identifier.
          LocalTiled: register → open info.json URL in OSD.
          loadRasterizedPage: register pdf_page → open info.json URL in OSD.
          DPI default restored to 300 (tile serving makes this fast).
REFACTOR Pass 1 (Ousterhout): iiif.rs is a deep module — hides 7+ concerns.
         No Red Flags found. No pass-through methods. No repeated logic.
REFACTOR Pass 2 (ARC names): All new names pass misunderstanding test.
         No banned words. TileRegistry justified as domain pattern name.
REFACTOR Pass 3 (ARC expression): Guard clauses throughout. No restating
         comments. Max nesting 2. Each function does one thing.
GATE  cargo fmt --check — PASS
GATE  cargo clippy -p vitrine-server -p vitrine-types -- -D warnings — PASS
GATE  cargo test -p vitrine-server -p vitrine-types — PASS (131 tests: 64 server + 67 types)
GATE  RUSTDOCFLAGS cargo doc -p vitrine-server -p vitrine-types — PASS
GATE  livery/bin/lint-rules — Check 4 (doc) pre-existing fail (webkit2gtk). All others PASS.
GATE  livery/bin/refactor-check — PASS
GATE  livery/bin/prism check — 5 FAIL (all pre-existing: overlay_demo complexity, shallow module, no integration tests)
GATE  livery/bin/prism diff — +28 tests, +970 LOC, test ratio 3.1, doc coverage 93.3%
