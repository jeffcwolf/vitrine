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
