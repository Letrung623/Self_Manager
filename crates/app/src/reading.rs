//! Offline PDF reader on top of the bundled PDFium library. Pictures are read by AI
//! (`self_manager_core::ai`), so no OCR engine ships with the app.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use pdfium_render::prelude::*;
use self_manager_core::error::{AppError, AppResult};
use self_manager_core::platform::{GrayImage, Pdf, PdfChar, PdfPage};

/// Pixels per PDF point: enough to keep hairline rulings visible.
const SCALE: f32 = 2.0;
const MAX_PAGES: i32 = 20;

fn library_missing(what: &str) -> AppError {
    AppError::unsupported(
        format!("Không mở được bộ đọc {what} đi kèm app. Hãy cài lại app rồi thử lại."),
        "reading_library_missing",
    )
}

pub struct PdfiumReader {
    dir: PathBuf,
    pdfium: Mutex<Option<Pdfium>>,
}

impl PdfiumReader {
    pub fn new(dir: &Path) -> Self {
        Self { dir: dir.to_path_buf(), pdfium: Mutex::new(None) }
    }
}

fn read_page(page: &PdfPage_<'_>) -> Result<PdfPage, PdfiumError> {
    let (w, h) = (page.width().value * SCALE, page.height().value * SCALE);
    let config = PdfRenderConfig::new().set_target_width(w.round() as i32);
    let gray = page.render_with_config(&config)?.as_image()?.to_luma8();
    let (width, height) = (gray.width() as usize, gray.height() as usize);
    let image = GrayImage { width, height, pixels: gray.into_raw() };
    let (sx, sy) = (width as f32 / (w / SCALE), height as f32 / (h / SCALE));
    let mut chars = Vec::new();
    for c in page.text()?.chars().iter() {
        let Some(ch) = c.unicode_char() else { continue };
        // PDF coordinates start at the bottom left.
        let Ok(b) = c.loose_bounds() else {
            chars.push(PdfChar { ch: ' ', x0: -1.0, y0: -1.0, x1: -1.0, y1: -1.0 });
            continue;
        };
        chars.push(PdfChar {
            ch,
            x0: b.left().value * sx,
            x1: b.right().value * sx,
            y0: height as f32 - b.top().value * sy,
            y1: height as f32 - b.bottom().value * sy,
        });
    }
    if chars.iter().all(|c| c.ch.is_whitespace()) {
        chars.clear();
    }
    Ok(PdfPage { image, chars })
}

type PdfPage_<'a> = pdfium_render::prelude::PdfPage<'a>;

impl Pdf for PdfiumReader {
    fn pages(&self, bytes: &[u8]) -> AppResult<Vec<PdfPage>> {
        let mut slot = self.pdfium.lock().unwrap_or_else(|e| e.into_inner());
        if slot.is_none() {
            let bindings = Pdfium::bind_to_library(self.dir.join("pdfium.dll"))
                .map_err(|_| library_missing("PDF"))?;
            *slot = Some(Pdfium::new(bindings));
        }
        let Some(pdfium) = slot.as_ref() else { return Err(library_missing("PDF")) };
        let document = pdfium.load_pdf_from_byte_slice(bytes, None).map_err(|_| {
            AppError::unsupported("File PDF bị hỏng hoặc có mật khẩu", "pdf_damaged")
        })?;
        document
            .pages()
            .iter()
            .take(MAX_PAGES as usize)
            .map(|p| read_page(&p))
            .collect::<Result<_, _>>()
            .map_err(|_| AppError::unsupported("Không đọc được file PDF này", "pdf_damaged"))
    }
}
