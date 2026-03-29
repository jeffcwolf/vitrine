READ  livery/CLAUDE-base.md
READ  CLAUDE.md
READ  SPEC.md
READ  ARCHITECTURE.md
READ  SESSIONS.md (last 3 entries: Sessions 5, 5b, 6)
READ  crates/vitrine-types/src/lib.rs
READ  assets/bridge.js
READ  assets/viewer.html
READ  crates/vitrine-server/src/lib.rs
DECISION  PDF.js files not yet placed — write all integration code assuming files exist,
          human will place files before testing on macOS
DECISION  Single-page navigation approach (simpler for v1) — render one page at a time,
          arrow key / PgUp/PgDn navigation, PdfGotoPage command for programmatic control
RED   command_pdf_goto_page_round_trip — expected: PdfGotoPage variant exists
RED   command_pdf_search_round_trip — expected: PdfSearch variant exists
RED   event_pdf_loaded_round_trip — expected: PdfLoaded variant exists
RED   event_pdf_page_changed_round_trip — expected: PdfPageChanged variant exists
RED   event_pdf_text_selected_round_trip — expected: PdfTextSelected variant exists
GREEN command_pdf_goto_page_round_trip
GREEN command_pdf_search_round_trip
GREEN event_pdf_loaded_round_trip
GREEN event_pdf_page_changed_round_trip
GREEN event_pdf_text_selected_round_trip
DECISION  OSD container changed from #viewer to #osd-container — enables independent
          show/hide for dual rendering modes without destroying the OSD instance
DECISION  Single-page rendering with keyboard navigation (ArrowLeft/Right, PgUp/PgDn,
          Home/End) — simpler than scrollable multi-page for v1
DECISION  Text layer uses transparent colored spans positioned via PDF.js transform data —
          enables native text selection without pdfjsLib.renderTextLayer (which requires
          the full viewer build)
RED   raw_endpoint_serves_pdf_with_correct_content_type — expected: application/pdf
RED   assets_endpoint_serves_pdfjs_core — expected: 200 with javascript content-type
RED   assets_endpoint_serves_pdfjs_worker — expected: 200 with javascript content-type
GREEN raw_endpoint_serves_pdf_with_correct_content_type
GREEN assets_endpoint_serves_pdfjs_core
GREEN assets_endpoint_serves_pdfjs_worker
REFACTOR  Pass 1 — Ousterhout: all 13 Red Flags checked, no issues
REFACTOR  Pass 2 — ARC names: 16+ names reviewed, all pass misunderstanding test
REFACTOR  Pass 3 — ARC expression: added cssLeft/cssTop explaining variables in renderTextLayer
GATE  cargo fmt --check — PASS
GATE  cargo clippy -p vitrine-types -p vitrine-server -- -D warnings — PASS
GATE  cargo test -p vitrine-types -p vitrine-server — PASS (82 tests)
GATE  RUSTDOCFLAGS="-D missing_docs" cargo doc — PASS
DEFER  scripts/validate.sh — requires webkit2gtk (user runs on macOS)
DEFER  prism check — requires webkit2gtk (user runs on macOS)
DEFER  highlight_all in PdfSearch — parameter accepted, not yet used
DEFER  PDF rasterized mode — Session 8
