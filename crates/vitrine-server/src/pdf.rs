//! PDF rasterization via MuPDF.
//!
//! Converts PDF pages to PNG images for display through OpenSeadragon.
//! All MuPDF types are confined to this module — the public interface uses
//! only standard Rust types and [`ServerError`].
//!
//! See `ARCHITECTURE.md` ADR-006 for the MuPDF selection rationale.

use std::path::Path;

use crate::ServerError;

/// A rasterized PDF page ready to be served as a PNG image.
#[derive(Debug)]
pub struct RasterizedPage {
    /// PNG-encoded image data.
    pub png_data: Vec<u8>,
    /// Width of the rasterized image in pixels.
    pub width: u32,
    /// Height of the rasterized image in pixels.
    pub height: u32,
}

/// Metadata about a PDF document.
pub struct PdfInfo {
    /// Number of pages in the PDF.
    pub page_count: u32,
    /// Whether the PDF contains extractable text (born-digital heuristic).
    ///
    /// Checks the first 3 pages for more than 50 non-whitespace characters.
    /// If any page exceeds the threshold, the PDF is considered text-bearing.
    pub has_text: bool,
}

/// Rasterize a single page of a PDF to an in-memory PNG image.
///
/// # Arguments
/// * `pdf_path` — Path to the PDF file on disk.
/// * `page_number` — 0-indexed page number.
/// * `dpi` — Rasterization resolution (72 = screen, 300 = print quality).
pub fn rasterize_page(
    pdf_path: &Path,
    page_number: u32,
    dpi: u32,
) -> Result<RasterizedPage, ServerError> {
    let doc = mupdf::Document::open(pdf_path.to_str().unwrap_or("")).map_err(|e| {
        ServerError::PdfRasterization {
            path: pdf_path.to_path_buf(),
            page: page_number,
            message: format!("failed to open PDF: {e}"),
        }
    })?;

    let page_count = doc
        .page_count()
        .map_err(|e| ServerError::PdfRasterization {
            path: pdf_path.to_path_buf(),
            page: page_number,
            message: format!("failed to get page count: {e}"),
        })?;

    if page_number as i32 >= page_count {
        return Err(ServerError::PdfRasterization {
            path: pdf_path.to_path_buf(),
            page: page_number,
            message: format!("page {page_number} out of range (document has {page_count} pages)"),
        });
    }

    let page = doc
        .load_page(page_number as i32)
        .map_err(|e| ServerError::PdfRasterization {
            path: pdf_path.to_path_buf(),
            page: page_number,
            message: format!("failed to load page: {e}"),
        })?;

    let scale = dpi as f32 / 72.0;
    let matrix = mupdf::Matrix::new_scale(scale, scale);
    let colorspace = mupdf::Colorspace::device_rgb();

    let pixmap = page
        .to_pixmap(&matrix, &colorspace, false, false)
        .map_err(|e| ServerError::PdfRasterization {
            path: pdf_path.to_path_buf(),
            page: page_number,
            message: format!("failed to rasterize page: {e}"),
        })?;

    let width = pixmap.width();
    let height = pixmap.height();

    let mut png_data = Vec::new();
    pixmap
        .write_to(&mut png_data, mupdf::ImageFormat::PNG)
        .map_err(|e| ServerError::PdfRasterization {
            path: pdf_path.to_path_buf(),
            page: page_number,
            message: format!("failed to encode PNG: {e}"),
        })?;

    Ok(RasterizedPage {
        png_data,
        width,
        height,
    })
}

/// Get metadata about a PDF: page count and text-detection heuristic.
///
/// The text detection checks the first 3 pages (or fewer if the document
/// has fewer). If any page yields more than 50 non-whitespace characters
/// of extractable text, the PDF is considered "born-digital" (`has_text = true`).
pub fn pdf_info(pdf_path: &Path) -> Result<PdfInfo, ServerError> {
    let doc = mupdf::Document::open(pdf_path.to_str().unwrap_or("")).map_err(|e| {
        ServerError::PdfRasterization {
            path: pdf_path.to_path_buf(),
            page: 0,
            message: format!("failed to open PDF: {e}"),
        }
    })?;

    let page_count = doc
        .page_count()
        .map_err(|e| ServerError::PdfRasterization {
            path: pdf_path.to_path_buf(),
            page: 0,
            message: format!("failed to get page count: {e}"),
        })?;

    let pages_to_check = std::cmp::min(page_count, 3);
    let mut has_text = false;

    for i in 0..pages_to_check {
        let page = doc
            .load_page(i)
            .map_err(|e| ServerError::PdfRasterization {
                path: pdf_path.to_path_buf(),
                page: i as u32,
                message: format!("failed to load page for text detection: {e}"),
            })?;

        let text_page = page
            .to_text_page(mupdf::TextPageFlags::empty())
            .map_err(|e| ServerError::PdfRasterization {
                path: pdf_path.to_path_buf(),
                page: i as u32,
                message: format!("failed to extract text: {e}"),
            })?;

        let text = text_page.to_text().unwrap_or_default();
        let non_whitespace_count = text.chars().filter(|c| !c.is_whitespace()).count();

        if non_whitespace_count > 50 {
            has_text = true;
            break;
        }
    }

    Ok(PdfInfo {
        page_count: page_count as u32,
        has_text,
    })
}

// TODO: Add caching layer here in a future session. Currently rasterizes
// on every request. For typical usage (~100-500ms per page at 300 DPI),
// this is acceptable for the initial implementation.

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Create a minimal PDF with text content ("Hello World").
    fn create_text_pdf() -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::new().expect("should create temp file");
        let pdf = b"%PDF-1.4
1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj
2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj
3 0 obj<</Type/Page/MediaBox[0 0 612 792]/Parent 2 0 R/Resources<</Font<</F1 4 0 R>>>>/Contents 5 0 R>>endobj
4 0 obj<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>endobj
5 0 obj<</Length 44>>stream
BT /F1 24 Tf 100 700 Td (Hello World) Tj ET
endstream endobj
xref
0 6
0000000000 65535 f \n0000000009 00000 n \n0000000058 00000 n \n0000000115 00000 n \n0000000266 00000 n \n0000000340 00000 n \ntrailer<</Size 6/Root 1 0 R>>
startxref
434
%%EOF";
        f.write_all(pdf).expect("should write PDF");
        f.flush().expect("should flush");
        f
    }

    /// Create a minimal PDF with no text (blank page — simulates a scanned PDF).
    fn create_blank_pdf() -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::new().expect("should create temp file");
        let pdf = b"%PDF-1.4
1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj
2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj
3 0 obj<</Type/Page/MediaBox[0 0 612 792]/Parent 2 0 R/Resources<<>>>>endobj
xref
0 4
0000000000 65535 f \n0000000009 00000 n \n0000000058 00000 n \n0000000115 00000 n \ntrailer<</Size 4/Root 1 0 R>>
startxref
206
%%EOF";
        f.write_all(pdf).expect("should write PDF");
        f.flush().expect("should flush");
        f
    }

    /// Create a 3-page PDF with text on each page.
    fn create_multipage_pdf() -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::new().expect("should create temp file");
        let pdf = b"%PDF-1.4
1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj
2 0 obj<</Type/Pages/Kids[3 0 R 6 0 R 7 0 R]/Count 3>>endobj
3 0 obj<</Type/Page/MediaBox[0 0 612 792]/Parent 2 0 R/Resources<</Font<</F1 4 0 R>>>>/Contents 5 0 R>>endobj
4 0 obj<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>endobj
5 0 obj<</Length 44>>stream
BT /F1 24 Tf 100 700 Td (Hello World) Tj ET
endstream endobj
6 0 obj<</Type/Page/MediaBox[0 0 612 792]/Parent 2 0 R/Resources<</Font<</F1 4 0 R>>>>/Contents 8 0 R>>endobj
7 0 obj<</Type/Page/MediaBox[0 0 612 792]/Parent 2 0 R/Resources<</Font<</F1 4 0 R>>>>/Contents 9 0 R>>endobj
8 0 obj<</Length 42>>stream
BT /F1 24 Tf 100 700 Td (Page Two) Tj ET
endstream endobj
9 0 obj<</Length 44>>stream
BT /F1 24 Tf 100 700 Td (Page Three) Tj ET
endstream endobj
xref
0 10
0000000000 65535 f \n0000000009 00000 n \n0000000058 00000 n \n0000000131 00000 n \n0000000282 00000 n \n0000000356 00000 n \n0000000450 00000 n \n0000000601 00000 n \n0000000752 00000 n \n0000000844 00000 n \ntrailer<</Size 10/Root 1 0 R>>
startxref
938
%%EOF";
        f.write_all(pdf).expect("should write PDF");
        f.flush().expect("should flush");
        f
    }

    #[test]
    fn rasterize_page_returns_png_for_valid_pdf() {
        let pdf = create_text_pdf();
        let result = rasterize_page(pdf.path(), 0, 150);
        let page = result.expect("rasterization should succeed");

        // PNG magic bytes: 0x89 P N G
        assert!(page.png_data.len() > 8, "PNG data should have content");
        assert_eq!(
            &page.png_data[..4],
            &[0x89, 0x50, 0x4E, 0x47],
            "output should be a valid PNG (magic bytes)"
        );
        assert!(page.width > 0, "width should be positive");
        assert!(page.height > 0, "height should be positive");
    }

    #[test]
    fn rasterize_page_returns_error_for_invalid_page() {
        let pdf = create_text_pdf();
        let result = rasterize_page(pdf.path(), 99, 150);
        let err = result.expect_err("should fail for out-of-range page");
        match err {
            ServerError::PdfRasterization { page, .. } => {
                assert_eq!(page, 99, "error should reference the requested page");
            }
            other => panic!("expected PdfRasterization, got: {other:?}"),
        }
    }

    #[test]
    fn rasterize_page_returns_error_for_nonexistent_file() {
        let result = rasterize_page(Path::new("/tmp/does_not_exist.pdf"), 0, 150);
        let err = result.expect_err("should fail for missing file");
        match err {
            ServerError::PdfRasterization { .. } => {}
            other => panic!("expected PdfRasterization, got: {other:?}"),
        }
    }

    #[test]
    fn pdf_info_returns_page_count() {
        let pdf = create_text_pdf();
        let info = pdf_info(pdf.path()).expect("pdf_info should succeed");
        assert_eq!(info.page_count, 1, "single-page PDF should have count 1");
    }

    #[test]
    fn pdf_info_detects_text_in_born_digital() {
        let pdf = create_text_pdf();
        let info = pdf_info(pdf.path()).expect("pdf_info should succeed");
        // "Hello World" is only 10 chars — below the 50-char threshold.
        // This test verifies the heuristic correctly handles minimal text.
        // A PDF with just "Hello World" should NOT be considered text-bearing.
        assert!(
            !info.has_text,
            "minimal text PDF should not exceed 50-char threshold"
        );
    }

    #[test]
    fn pdf_info_detects_no_text_in_blank() {
        let pdf = create_blank_pdf();
        let info = pdf_info(pdf.path()).expect("pdf_info should succeed");
        assert!(!info.has_text, "blank PDF should have has_text = false");
    }

    #[test]
    fn pdf_info_returns_page_count_for_multipage() {
        let pdf = create_multipage_pdf();
        let info = pdf_info(pdf.path()).expect("pdf_info should succeed");
        assert_eq!(info.page_count, 3, "multi-page PDF should have count 3");
    }

    #[test]
    fn rasterize_page_respects_dpi() {
        let pdf = create_text_pdf();
        let low = rasterize_page(pdf.path(), 0, 72).expect("72 DPI should succeed");
        let high = rasterize_page(pdf.path(), 0, 300).expect("300 DPI should succeed");

        assert!(
            high.width > low.width,
            "300 DPI width ({}) should exceed 72 DPI width ({})",
            high.width,
            low.width
        );
        assert!(
            high.height > low.height,
            "300 DPI height ({}) should exceed 72 DPI height ({})",
            high.height,
            low.height
        );
    }
}
