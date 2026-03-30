READ livery/CLAUDE-base.md
READ CLAUDE.md
READ ARCHITECTURE.md
READ SPEC.md
READ SESSIONS.md (Sessions 12 and 13)
READ crates/vitrine-types/src/lib.rs — ViewerCommand, ViewerEvent
READ assets/bridge.js — handleCommand, loadImage, loadImageSet, loadIiifManifest
READ assets/viewer.html — current layout
READ assets/viewer.css — thumbnail sidebar styles
READ crates/vitrine/examples/basic_viewer.rs
READ crates/vitrine/src/lib.rs — re-exports
DECISION MetadataSection and MetadataEntry as separate structs (not nested) — mirrors existing pattern of ImageSetEntry
DECISION Intrinsic metadata in "Viewer" section — auto-populated by bridge.js, not overwritten by SetMetadata
RED metadata_section_round_trip — expected: compile error (type does not exist)
RED metadata_entry_round_trip — expected: compile error (type does not exist)
RED set_metadata_command_round_trip — expected: compile error (variant does not exist)
RED set_metadata_visible_command_round_trip — expected: compile error (variant does not exist)
RED metadata_panel_toggled_event_round_trip — expected: compile error (variant does not exist)
GREEN implementing MetadataSection, MetadataEntry, SetMetadata, SetMetadataVisible, MetadataPanelToggled — 95 tests pass
REFACTOR Pass 1 (Ousterhout): MetadataSection/MetadataEntry are data types, no deep module needed. Checked for RF1 (shallow) — justified as vocabulary types per ADR-001.
REFACTOR Pass 2 (ARC names): MetadataSection.heading, MetadataEntry.key/value — all pass misunderstanding test. No banned words.
REFACTOR Pass 3 (ARC expression): No comments needed on data-only types beyond doc comments. No control flow to simplify.
DECISION Metadata panel as right sidebar at 280px — mirrors thumb-sidebar pattern but on opposite side
DECISION Intrinsic metadata in "Viewer" section — auto-populated by bridge.js, not overwritten by SetMetadata
DECISION clearMetadata on loadImageSetEntry — panel stays open, content clears
DECISION populateImageIntrinsicMetadata called from OSD "open" handler — dimensions and source type
DECISION populateManifestIntrinsicMetadata called after ManifestLoaded event — label and canvas count
DECISION populatePdfIntrinsicMetadata called after PdfLoaded in both modes — page count and has_text
GREEN viewer.html metadata panel div, toggle button, CSS styles, bridge.js command handlers + rendering + intrinsic metadata
REFACTOR Pass 1 (Ousterhout): Design checklist on all new functions. No RF violations found. Metadata functions are deep — hide DOM rendering, resize coordination, intrinsic/app separation.
REFACTOR Pass 2 (ARC names): 28 new names reviewed. All pass misunderstanding test. No banned words.
REFACTOR Pass 3 (ARC expression): setTimeout delay comment explains why. Guard clauses in renderMetadataPanel and populateImageIntrinsicMetadata. No restating comments.
GATE RUSTDOCFLAGS="-D missing_docs" cargo doc --no-deps -p vitrine-types — PASS
GATE cargo test -p vitrine-types — PASS (95 tests)
GATE cargo test -p vitrine-server — PASS (68 tests)
GATE cargo fmt --check — PASS
GATE cargo clippy -p vitrine-types -p vitrine-server -- -D warnings — PASS
