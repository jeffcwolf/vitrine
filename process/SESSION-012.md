READ  livery/CLAUDE-base.md
READ  CLAUDE.md
READ  SPEC.md
READ  ARCHITECTURE.md
READ  SESSIONS.md (Sessions 9 and 13)
READ  crates/vitrine-types/src/lib.rs — ImageSource, ImageSetEntry, ViewerCommand, ViewerEvent
READ  assets/bridge.js — loadImageSet, selectImage, loadImage, handleCommand
READ  crates/vitrine/src/lib.rs — facade re-exports
READ  crates/vitrine/examples/basic_viewer.rs — example app
DECISION  Manifest parsing in JS (bridge.js), not Rust — webview has fetch,
          OSD loads info.json natively, IIIF servers serve CORS headers
DECISION  LoadIiifManifest command fields: manifest_url (String),
          initial_canvas_id (Option<String>)
DECISION  ManifestLoaded event fields: label (String), canvas_count (u32),
          manifest_url (String)
RED   command_load_iiif_manifest_round_trip
      — expected: deserialization failure (variant does not exist)
RED   command_load_iiif_manifest_has_type_tag
      — expected: deserialization failure (variant does not exist)
RED   event_manifest_loaded_round_trip
      — expected: deserialization failure (variant does not exist)
RED   event_manifest_loaded_has_type_tag
      — expected: deserialization failure (variant does not exist)
RED   CONFIRMED — all 7 tests fail with "no variant named" compile errors
GREEN command_load_iiif_manifest_round_trip — PASS
GREEN command_load_iiif_manifest_has_type_tag — PASS
GREEN command_load_iiif_manifest_without_initial_canvas — PASS
GREEN event_manifest_loaded_round_trip — PASS
GREEN event_manifest_loaded_has_type_tag — PASS
GREEN event_manifest_loaded_from_handcrafted_json — PASS
GATE  cargo test -p vitrine-types -p vitrine-server — PASS (84 tests)
REFACTOR Pass 1 (Ousterhout) — no new modules, two data variants in
         existing shallow crate. No Red Flags.
REFACTOR Pass 2 (ARC names) — LoadIiifManifest, ManifestLoaded,
         manifest_url, initial_canvas_id, canvas_count, label all pass
         misunderstanding test. Follow existing naming patterns.
REFACTOR Pass 3 (ARC expression) — doc comments explain contracts,
         no restating comments. Clean.
DECISION  bridge.js loadIiifManifest implementation:
          1. fetch manifest_url, detect v2.1 vs v3.0 via @context
          2. Extract canvases from items (v3) or sequences[0].canvases (v2.1)
          3. For each canvas: extract id, label, image service URL, thumbnail
          4. Build ImageSetEntry array, emit ManifestLoaded, then feed into
             existing loadImageSet path
GREEN bridge.js: loadIiifManifest, parseIiifManifest, detectIiifVersion,
      extractIiifLabel, canvasToImageSetEntry, extractServiceUrlV3,
      extractServiceUrlV2, extractThumbnailUrl — all implemented
GREEN handleCommand: "LoadIiifManifest" case dispatches to loadIiifManifest
REFACTOR Pass 1 (Ousterhout) — loadIiifManifest is deep: hides all
         manifest parsing behind single entry point. Helpers each do
         one thing. No Red Flags.
REFACTOR Pass 2 (ARC names) — extractServiceUrlV3/V2 clearly version-
         specific. canvasToImageSetEntry describes conversion. detectIiifVersion
         not getVersion. All pass misunderstanding test.
REFACTOR Pass 3 (ARC expression) — JSDoc contracts, guard clauses,
         no restating comments. Clean.
REFACTOR Post-review fixes:
         - Renamed initialId → initialCanvasId (naming review finding)
         - Removed JSON path descriptions from extractServiceUrlV3/V2/
           extractThumbnailUrl JSDoc (docs review finding)
         - Improved loadIiifManifest/parseIiifManifest JSDoc to describe
           contracts not implementation (docs review finding)
GATE  cargo test -p vitrine-types -p vitrine-server — PASS (152 tests)
GATE  cargo fmt --check — PASS
GATE  cargo clippy -p vitrine-types -p vitrine-server -- -D warnings — PASS
GATE  RUSTDOCFLAGS="-D missing_docs" cargo doc --no-deps — PASS
GATE  livery/bin/refactor-check — PASS
GATE  livery/bin/commit-check — PASS (21/28, pre-existing 7 issues)
GATE  livery/bin/lint-rules — Check 4 fails (pre-existing, GTK deps)
GATE  prism diff — no regressions, +6 tests, +146 LOC
