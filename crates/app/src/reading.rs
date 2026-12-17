//! Offline PDF and OCR readers on top of the bundled PDFium and Tesseract libraries.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use image::imageops::FilterType;
use libloading::os::windows::{Library, LOAD_WITH_ALTERED_SEARCH_PATH};
use pdfium_render::prelude::*;
use self_manager_core::error::{AppError, AppResult};
use self_manager_core::platform::{GrayImage, Ocr, Pdf, PdfChar, PdfPage};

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

type Handle = *mut c_void;

/// The few functions of Tesseract's C interface that are needed.
struct TesseractApi {
    init: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    set_variable: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    set_psm: unsafe extern "C" fn(Handle, c_int),
    set_image: unsafe extern "C" fn(Handle, *const u8, c_int, c_int, c_int, c_int),
    set_resolution: unsafe extern "C" fn(Handle, c_int),
    get_text: unsafe extern "C" fn(Handle) -> *mut c_char,
    confidence: unsafe extern "C" fn(Handle) -> c_int,
    free_text: unsafe extern "C" fn(*const c_char),
    delete: unsafe extern "C" fn(Handle),
    handle: Handle,
    // Unloaded last, after everything that points into them.
    _libraries: Vec<Library>,
}

// SAFETY: the handle has no thread affinity and is only used behind a mutex.
unsafe impl Send for TesseractApi {}

impl Drop for TesseractApi {
    fn drop(&mut self) {
        // SAFETY: `handle` came from `TessBaseAPICreate` and is deleted once.
        unsafe { (self.delete)(self.handle) }
    }
}

impl TesseractApi {
    fn load(dir: &Path) -> Option<Self> {
        let open = |name: &str| {
            // SAFETY: our own bundled libraries, whose initialisers have no side effects.
            unsafe { Library::load_with_flags(dir.join(name), LOAD_WITH_ALTERED_SEARCH_PATH) }.ok()
        };
        let leptonica = open("leptonica-1.82.0.dll")?;
        let lib = open("tesseract50.dll")?;
        // SAFETY: signatures follow Tesseract 5 `capi.h`, and the library outlives the pointers.
        let mut api = unsafe {
            let create: unsafe extern "C" fn() -> Handle = *lib.get(b"TessBaseAPICreate\0").ok()?;
            Self {
                init: *lib.get(b"TessBaseAPIInit3\0").ok()?,
                set_variable: *lib.get(b"TessBaseAPISetVariable\0").ok()?,
                set_psm: *lib.get(b"TessBaseAPISetPageSegMode\0").ok()?,
                set_image: *lib.get(b"TessBaseAPISetImage\0").ok()?,
                set_resolution: *lib.get(b"TessBaseAPISetSourceResolution\0").ok()?,
                get_text: *lib.get(b"TessBaseAPIGetUTF8Text\0").ok()?,
                confidence: *lib.get(b"TessBaseAPIMeanTextConf\0").ok()?,
                free_text: *lib.get(b"TessDeleteText\0").ok()?,
                delete: *lib.get(b"TessBaseAPIDelete\0").ok()?,
                handle: create(),
                _libraries: Vec::new(),
            }
        };
        api._libraries = vec![lib, leptonica];
        // The process uses the UTF-8 code page (see `app.manifest`), so any path works.
        let data = CString::new(dir.join("tessdata").to_string_lossy().as_bytes()).ok()?;
        // SAFETY: valid handle and NUL-terminated strings.
        let ok = unsafe {
            let ok = (api.init)(api.handle, data.as_ptr(), c"vie".as_ptr()) == 0;
            (api.set_variable)(api.handle, c"debug_file".as_ptr(), c"NUL".as_ptr());
            (api.set_variable)(
                api.handle,
                c"tessedit_char_blacklist".as_ptr(),
                c"§|\\{}[]<>~^`€£¥©®°«»“”‘’_=*#@$%!?".as_ptr(),
            );
            ok
        };
        ok.then_some(api)
    }

    fn read(&mut self, img: &GrayImage, psm: c_int) -> Option<(String, c_int)> {
        let (w, h) = (c_int::try_from(img.width).ok()?, c_int::try_from(img.height).ok()?);
        // SAFETY: the buffer holds `w * h` bytes and lives until the text has been produced.
        unsafe {
            (self.set_psm)(self.handle, psm);
            (self.set_image)(self.handle, img.pixels.as_ptr(), w, h, 1, w);
            (self.set_resolution)(self.handle, 300);
            let text = (self.get_text)(self.handle);
            if text.is_null() {
                return None;
            }
            let out = CStr::from_ptr(text).to_string_lossy().into_owned();
            (self.free_text)(text);
            let sure = (self.confidence)(self.handle);
            (!out.trim().is_empty()).then(|| (out.trim().to_string(), sure))
        }
    }

    fn allow_only(&mut self, chars: &CStr) {
        // SAFETY: valid handle and NUL-terminated strings.
        unsafe {
            (self.set_variable)(
                self.handle,
                c"tessedit_char_whitelist".as_ptr(),
                chars.as_ptr(),
            );
        }
    }

    /// Reads one line at several sizes until two agree, else takes the weighted vote.
    fn read_line(&mut self, line: &GrayImage) -> Option<(String, c_int)> {
        const LINE: c_int = 7;
        const SINGLE_CHAR: c_int = 10;
        let mut reads: Vec<(String, c_int)> = Vec::new();
        for (zoom, filter) in [
            (3, FilterType::CatmullRom),
            (4, FilterType::Triangle),
            (2, FilterType::CatmullRom),
            (3, FilterType::Triangle),
            (4, FilterType::CatmullRom),
        ] {
            let big = prepare(line, zoom, filter);
            // A lone digit is often taken for noise in line mode.
            let Some(r) = self.read(&big, LINE).or_else(|| self.read(&big, SINGLE_CHAR)) else {
                continue;
            };
            if r.1 >= SURE && reads.iter().any(|o| o.0 == r.0) {
                return Some(r);
            }
            reads.push(r);
        }
        let votes = |t: &str| reads.iter().filter(|r| r.0 == t).map(|r| r.1).sum::<c_int>();
        reads.iter().max_by_key(|r| votes(&r.0)).cloned()
    }

    /// "3;4;5;": the small separators confuse Tesseract, so they are erased first.
    fn read_numbers(&mut self, line: &GrayImage) -> Option<String> {
        self.allow_only(c"0123456789");
        let read = self.read_line(&erase_small_marks(line));
        self.allow_only(c"");
        read.map(|r| r.0)
    }
}

const SURE: c_int = 90;

pub struct TesseractReader {
    dir: PathBuf,
    api: Mutex<Option<TesseractApi>>,
}

impl TesseractReader {
    pub fn new(dir: &Path) -> Self {
        Self { dir: dir.to_path_buf(), api: Mutex::new(None) }
    }
}

/// Screenshots have letters about 12 pixels high; Tesseract wants about 30. A white margin
/// keeps letters away from the edge.
fn prepare(img: &GrayImage, zoom: u32, filter: FilterType) -> GrayImage {
    const MARGIN: usize = 24;
    let Some(src) =
        image::GrayImage::from_raw(img.width as u32, img.height as u32, img.pixels.clone())
    else {
        return img.clone();
    };
    let big = image::imageops::resize(
        &src,
        src.width() * zoom,
        src.height() * zoom,
        filter,
    );
    let (bw, bh) = (big.width() as usize, big.height() as usize);
    let mut sorted = big.as_raw().clone();
    let (_, background, _) = sorted.select_nth_unstable(bw * bh / 2);
    let background = *background;
    let light_on_dark = background < 110;
    let (w, h) = (bw + 2 * MARGIN, bh + 2 * MARGIN);
    let mut pixels = vec![255u8; w * h];
    for y in 0..bh {
        for x in 0..bw {
            let p = big.as_raw()[y * bw + x];
            // Stretch so that the background becomes white.
            let v = if light_on_dark {
                255 - p.saturating_sub(background)
            } else {
                (u32::from(p) * 255 / u32::from(background.max(1))).min(255) as u8
            };
            // Darker strokes keep thin accents alive.
            let v = (f32::from(v) / 255.0).powf(1.7) * 255.0;
            pixels[(y + MARGIN) * w + x + MARGIN] = v as u8;
        }
    }
    GrayImage { width: w, height: h, pixels }
}

fn background_of(img: &GrayImage) -> u8 {
    let mut sorted = img.pixels.clone();
    *sorted.select_nth_unstable(img.pixels.len() / 2).1
}

/// Paints over every connected mark less than half as high as the highest one.
fn erase_small_marks(img: &GrayImage) -> GrayImage {
    let background = background_of(img);
    let ink = |p: u8| (i16::from(background) - i16::from(p)).abs() > 40;
    let (w, h) = (img.width, img.height);
    let mut seen = vec![false; w * h];
    let mut marks: Vec<(usize, Vec<usize>)> = Vec::new();
    for start in 0..w * h {
        if seen[start] || !ink(img.pixels[start]) {
            continue;
        }
        seen[start] = true;
        let (mut stack, mut members) = (vec![start], Vec::new());
        while let Some(p) = stack.pop() {
            members.push(p);
            let (x, y) = (p % w, p / w);
            for yy in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for xx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let q = yy * w + xx;
                    if !seen[q] && ink(img.pixels[q]) {
                        seen[q] = true;
                        stack.push(q);
                    }
                }
            }
        }
        let rows = members.iter().map(|p| p / w);
        let height = rows.clone().max().unwrap_or(0) + 1 - rows.min().unwrap_or(0);
        marks.push((height, members));
    }
    let highest = marks.iter().map(|m| m.0).max().unwrap_or(0);
    let mut out = img.clone();
    for (_, members) in marks.iter().filter(|m| m.0 * 2 < highest + 1) {
        for &p in members {
            // The faint rim of the mark goes too.
            let (x, y) = (p % w, p / w);
            for yy in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for xx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    out.pixels[yy * w + xx] = background;
                }
            }
        }
    }
    out
}

/// Cuts a cell into its text lines. Tesseract loses Vietnamese accents when it has to find the
/// lines of a small block by itself.
fn split_lines(img: &GrayImage) -> Vec<GrayImage> {
    let background = i16::from(background_of(img));
    let ink: Vec<usize> = img
        .pixels
        .chunks(img.width)
        .map(|row| row.iter().filter(|p| (background - i16::from(**p)).abs() > 60).count())
        .collect();
    let peak = ink.iter().copied().max().unwrap_or(0);
    let is_text = |n: usize| n * 7 > peak;

    // Runs of inked rows; thin ones are accents or descenders of a neighbour.
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (y, &n) in ink.iter().enumerate() {
        if !is_text(n) {
            continue;
        }
        match runs.last_mut() {
            Some(r) if y - r.1 <= 1 => r.1 = y,
            _ => runs.push((y, y)),
        }
    }
    let tallest = runs.iter().map(|r| r.1 - r.0 + 1).max().unwrap_or(0);
    runs.retain(|r| (r.1 - r.0 + 1) * 2 > tallest);

    // A short last word ("Web") has too little ink to pass, but leaves a line-high hole.
    let mut edges = vec![0];
    edges.extend(runs.iter().flat_map(|r| [r.0, r.1 + 1]));
    edges.push(img.height);
    for hole in edges.chunks(2).map(|e| (e[0], e[1])) {
        let inked: Vec<usize> =
            (hole.0..hole.1).filter(|&y| ink[y] * 25 > peak && ink[y] > 2).collect();
        if let (Some(&a), Some(&b)) = (inked.first(), inked.last()) {
            // Leave out the descenders of the line above.
            let body = (a..=b).rev().take_while(|&y| ink[y] > 2).count();
            if (b + 1 - a) * 10 > tallest * 9 && body * 2 > tallest {
                runs.push((b + 1 - body, b));
            }
        }
    }
    runs.sort_unstable();

    // Descenders and accents share the gap: cut at its emptiest row near the middle.
    let cut = |a: usize, b: usize| {
        let mid = (a + b) / 2;
        (a + 1..b).min_by_key(|&y| ink[y] * 2 + y.abs_diff(mid) * 3).unwrap_or(b)
    };
    (0..runs.len())
        .map(|i| {
            let top = if i == 0 { 0 } else { cut(runs[i - 1].1, runs[i].0) };
            let bottom = runs.get(i + 1).map_or(img.height - 1, |n| cut(runs[i].1, n.0));
            trim(img, top, bottom, background)
        })
        .collect()
}

/// Cuts rows `top..=bottom` down to what is written, plus a pixel around it.
fn trim(img: &GrayImage, top: usize, bottom: usize, background: i16) -> GrayImage {
    let inked = |x: usize, y: usize| {
        (background - i16::from(img.pixels[y * img.width + x])).abs() > 25
    };
    let rows = || (top..=bottom).filter(|&y| (0..img.width).any(|x| inked(x, y)));
    let cols = || (0..img.width).filter(|&x| (top..=bottom).any(|y| inked(x, y)));
    let y0 = rows().next().unwrap_or(top).saturating_sub(1).max(top);
    let y1 = (rows().next_back().unwrap_or(bottom) + 1).min(bottom);
    let x0 = cols().next().unwrap_or(0).saturating_sub(1);
    let x1 = (cols().next_back().unwrap_or(img.width - 1) + 1).min(img.width - 1);
    let mut pixels = Vec::with_capacity((y1 + 1 - y0) * (x1 + 1 - x0));
    for y in y0..=y1 {
        pixels.extend_from_slice(&img.pixels[y * img.width + x0..=y * img.width + x1]);
    }
    GrayImage { width: x1 + 1 - x0, height: y1 + 1 - y0, pixels }
}

impl Ocr for TesseractReader {
    fn read_text(&self, image: &GrayImage) -> AppResult<String> {
        let mut slot = self.api.lock().unwrap_or_else(|e| e.into_inner());
        if slot.is_none() {
            *slot = TesseractApi::load(&self.dir);
        }
        let Some(api) = slot.as_mut() else { return Err(library_missing("ảnh")) };
        let parts = split_lines(image);
        let mut lines = Vec::new();
        for part in &parts {
            let Some((text, _)) = api.read_line(part) else { continue };
            let numeric = parts.len() == 1
                && (2..=20).contains(&text.len())
                && text.chars().any(|c| c.is_ascii_digit())
                && !text.chars().any(char::is_alphabetic);
            let numbers = if numeric { api.read_numbers(part) } else { None };
            lines.push(numbers.unwrap_or(text));
        }
        Ok(lines.join("\n"))
    }
}
