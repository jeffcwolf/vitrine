READ  livery/CLAUDE-base.md
READ  CLAUDE.md
READ  ARCHITECTURE.md — full, including ADR-006 (MuPDF vs pdfium)
READ  SPEC.md — §PDF Rasterized Mode, §Mode Selection Logic, §Risk 4
READ  SESSIONS.md — Sessions 6, 7 (last 2 entries)
READ  crates/vitrine-server/src/lib.rs — current server structure
READ  assets/bridge.js — current PDF handling, renderer switching
READ  crates/vitrine-types/src/lib.rs — current types
READ  crates/vitrine-window/examples/wry_test.rs — current test binary
DECISION  Try mupdf crate first per ADR-006; fall back to pdfium-render if build fails
DECISION  mupdf 0.6.0 builds successfully — using mupdf as PDF backend
DECISION  ServerError: added PdfRasterization and PdfNotFound variants with context fields
RED   rasterize_page_returns_png_for_valid_pdf — expected: Ok(RasterizedPage) with PNG header
RED   rasterize_page_returns_error_for_invalid_page — expected: Err(PdfRasterization)
RED   rasterize_page_returns_error_for_nonexistent_file — expected: Err(PdfRasterization)
RED   pdf_info_returns_page_count — expected: page_count == 1
RED   pdf_info_detects_text_in_born_digital — expected: has_text == true
RED   pdf_info_detects_no_text_in_blank — expected: has_text == false
RED   pdf_info_returns_page_count_for_multipage — expected: page_count == 3
RED   rasterize_page_respects_dpi — expected: higher DPI produces larger image
GREEN rasterize_page_returns_png_for_valid_pdf
GREEN rasterize_page_returns_error_for_invalid_page
GREEN rasterize_page_returns_error_for_nonexistent_file
GREEN pdf_info_returns_page_count
GREEN pdf_info_detects_text_in_born_digital
GREEN pdf_info_detects_no_text_in_blank
GREEN pdf_info_returns_page_count_for_multipage
GREEN rasterize_page_respects_dpi
RED   pdf_info_endpoint_returns_json — expected: 200 with page_count and has_text JSON
RED   pdf_page_endpoint_returns_png — expected: 200 with image/png content-type and PNG data
RED   pdf_page_endpoint_returns_404_for_missing_file — expected: 404
RED   pdf_page_endpoint_rejects_path_traversal — expected: 400
RED   pdf_info_endpoint_rejects_path_traversal — expected: 400
GREEN pdf_info_endpoint_returns_json
GREEN pdf_page_endpoint_returns_png
GREEN pdf_page_endpoint_returns_404_for_missing_file
GREEN pdf_page_endpoint_rejects_path_traversal
GREEN pdf_info_endpoint_rejects_path_traversal
REFACTOR Pass 1: Extracted contains_path_traversal() from 3 duplicated inline checks (Red Flag 6)
REFACTOR Pass 2: All names pass misunderstanding test, no banned words
REFACTOR Pass 3: Guard clauses in place, no restating comments, decision comments preserved
GATE  cargo fmt --check — PASS
GATE  cargo clippy --workspace --exclude vitrine-window --exclude vitrine -- -D warnings — PASS
GATE  cargo test --workspace --exclude vitrine-window --exclude vitrine — PASS (95 tests: 28 server + 67 types)
GATE  RUSTDOCFLAGS="-D missing_docs" cargo doc --no-deps — PASS
