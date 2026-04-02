READ  livery/CLAUDE-base.md
READ  CLAUDE.md
READ  SPEC.md
READ  ARCHITECTURE.md
READ  SESSIONS.md (Sessions 18–19)
READ  assets/bridge.js — controls panel, overlay system, drawing mode, interaction handlers
READ  assets/viewer.html — controls panel HTML structure
READ  assets/viewer.css — controls panel styling
READ  crates/vitrine-types/src/lib.rs — ViewerCommand, ViewerEvent enums, existing tests
READ  crates/vitrine/examples/basic_viewer.rs — example app
DECISION  New event types: AutoSegmentRequested (unit), ExtractFeaturesRequested (unit),
          AllRegionsCleared (unit) — all fieldless to keep viewer ignorant of algorithms
DECISION  New command type: ExtractionComplete { success: bool, message: String } —
          viewer shows result, host controls the logic
DECISION  Region list shows only overlays with group "segmentation" or "auto-segment" —
          other overlays (test, comparison) excluded from list
DECISION  AllRegionsCleared as single batch event — simpler than N individual OverlayDeleted events
DECISION  Region list placed between crop/revert section and new segmentation action buttons
RED   event_auto_segment_requested_round_trip — expected: compile error (variant missing)
RED   event_auto_segment_requested_has_type_tag — expected: compile error (variant missing)
RED   event_extract_features_requested_round_trip — expected: compile error (variant missing)
RED   event_extract_features_requested_has_type_tag — expected: compile error (variant missing)
RED   event_all_regions_cleared_round_trip — expected: compile error (variant missing)
RED   event_all_regions_cleared_has_type_tag — expected: compile error (variant missing)
RED   command_extraction_complete_round_trip — expected: compile error (variant missing)
RED   command_extraction_complete_has_type_tag — expected: compile error (variant missing)
GREEN all 8 new tests pass (125 total) — AutoSegmentRequested, ExtractFeaturesRequested,
      AllRegionsCleared (events), ExtractionComplete (command)
DECISION  rebuildRegionList() called from every overlay mutation point: addOverlay, addOverlays,
          removeOverlay, clearOverlays, deleteOverlayById, finishDrawing, resize release,
          move release, click select, click deselect
DECISION  selectAndNavigateToOverlay: 20% padding on fitBounds + brief highlight flash (400ms)
DECISION  Auto-segment button loading state reset when AddOverlays arrives with auto-segment group
DECISION  Extract result auto-hides after 5 seconds
REFACTOR  Pass 1 (Ousterhout): checked all 13 Red Flags on new functions —
          no violations. selectAndNavigateToOverlay "and" is intentional
          coordination, not multiple responsibilities.
REFACTOR  Pass 2 (ARC names): misunderstanding test on 20 new names — all pass.
          No banned words.
REFACTOR  Pass 3 (ARC expression): no restating comments, guard clauses used,
          max nesting 2, decision comments present.
GATE  cargo test -p vitrine-types — PASS (125 tests)
GATE  cargo test -p vitrine-server — PASS (68 tests)
GATE  cargo fmt --check — PASS
GATE  cargo clippy -p vitrine-types -p vitrine-server -- -D warnings — PASS
GATE  RUSTDOCFLAGS="-D missing_docs" cargo doc -p vitrine-types -p vitrine-server --no-deps — PASS
GATE  livery/bin/refactor-check — PASS
GATE  livery/bin/lint-rules — FAIL (doc check runs workspace-wide, blocked by
      missing webkit2gtk; vitrine-types and vitrine-server pass individually)
GATE  livery/bin/commit-check — WARN (30% of commits have issues, all from
      prior sessions, this session's commits are clean)
DEFER  scripts/validate.sh full run — requires webkit2gtk (user runs on macOS)
