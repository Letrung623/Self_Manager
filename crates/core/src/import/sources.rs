//! File types: recognised by content, then read into table cells or events.

use std::io::Cursor;

use calamine::{Data, Reader, Xlsx};
use chrono::{DateTime, Datelike, Duration, FixedOffset, NaiveDate, NaiveDateTime, Timelike};
use icalendar::parser::{read_calendar, unfold};

use super::cells::{self, Cell};
use super::{layout, Draft, Parsed, SkipReason, SkippedRow};
use crate::error::{AppError, AppResult};
use crate::platform::{GrayImage, Ocr, Pdf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Xlsx,
    Csv,
    Ics,
    Pdf,
    Image,
}

const MAX_PIXELS: u64 = 60_000_000;

fn unsupported(message: &str, reason: &str) -> AppError {
    AppError::unsupported(message, reason).with_field("source")
}

fn damaged() -> AppError {
    unsupported("File bị hỏng hoặc không đúng định dạng", "file_damaged")
}

/// The extension and the content must agree (P-06).
pub fn detect(path: &str, bytes: &[u8]) -> AppResult<Kind> {
    let extension = std::path::Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let is_text = || decode_text(bytes).is_some();
    let (kind, matches) = match extension.as_str() {
        "xlsx" => (Kind::Xlsx, bytes.starts_with(b"PK\x03\x04")),
        "pdf" => (Kind::Pdf, bytes.starts_with(b"%PDF-")),
        "png" => (Kind::Image, bytes.starts_with(b"\x89PNG\r\n\x1a\n")),
        "jpg" | "jpeg" => (Kind::Image, bytes.starts_with(b"\xff\xd8\xff")),
        "ics" => (
            Kind::Ics,
            decode_text(bytes).is_some_and(|t| t.to_uppercase().contains("BEGIN:VCALENDAR")),
        ),
        "csv" => (Kind::Csv, is_text()),
        _ => {
            return Err(unsupported(
                "Chỉ nhận file .xlsx, .csv, .ics, .pdf, .png, .jpg",
                "unsupported_type",
            ));
        }
    };
    if matches { Ok(kind) } else { Err(damaged()) }
}

/// UTF-8 or the UTF-16 that Excel writes as "Unicode text".
fn decode_text(bytes: &[u8]) -> Option<String> {
    let utf16 = |swap: bool| {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| if swap { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) })
            .collect();
        String::from_utf16(&units).ok()
    };
    if bytes.starts_with(&[0xff, 0xfe]) {
        return utf16(false);
    }
    if bytes.starts_with(&[0xfe, 0xff]) {
        return utf16(true);
    }
    let text = std::str::from_utf8(bytes).ok()?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    (!text.contains('\0') && !text.trim().is_empty()).then(|| text.to_string())
}

pub fn parse(
    kind: Kind,
    bytes: &[u8],
    ocr: &dyn Ocr,
    pdf: &dyn Pdf,
    offset_secs: i32,
) -> AppResult<Parsed> {
    match kind {
        Kind::Xlsx => from_xlsx(bytes),
        Kind::Csv => Ok(layout::parse(&from_csv(bytes)?)),
        Kind::Ics => from_ics(bytes, offset_secs),
        Kind::Pdf => Ok(layout::parse(&cells::read_pdf(&pdf.pages(bytes)?, ocr)?)),
        Kind::Image => Ok(layout::parse(&cells::read_image(&decode_image(bytes)?, ocr)?)),
    }
}

fn decode_image(bytes: &[u8]) -> AppResult<GrayImage> {
    let reader =
        image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|_| damaged())?;
    let (w, h) = reader.into_dimensions().map_err(|_| damaged())?;
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(unsupported("Ảnh quá lớn", "image_too_large"));
    }
    let img = image::load_from_memory(bytes).map_err(|_| damaged())?;
    // Transparent screenshots are read on white.
    let mut rgba = img.to_rgba8();
    for p in rgba.pixels_mut() {
        let a = u32::from(p[3]);
        for i in 0..3 {
            p[i] = ((u32::from(p[i]) * a + 255 * (255 - a)) / 255) as u8;
        }
    }
    let gray = image::DynamicImage::ImageRgba8(rgba).to_luma8();
    Ok(GrayImage { width: w as usize, height: h as usize, pixels: gray.into_raw() })
}

fn sheet_cell(row: usize, col: usize, rows: usize, cols: usize, text: String) -> Cell {
    Cell {
        x0: col as f32,
        y0: row as f32,
        x1: (col + cols) as f32,
        y1: (row + rows) as f32,
        text: text.trim().to_string(),
    }
}

fn from_csv(bytes: &[u8]) -> AppResult<Vec<Cell>> {
    let text = decode_text(bytes).ok_or_else(damaged)?;
    let head: String = text.lines().take(5).collect();
    let delimiter = *b",;\t"
        .iter()
        .max_by_key(|d| head.bytes().filter(|b| b == *d).count())
        .unwrap_or(&b',');
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter)
        .from_reader(text.as_bytes());
    let mut out = Vec::new();
    for (row, record) in reader.records().enumerate() {
        let record = record.map_err(|_| damaged())?;
        for (c, text) in record.iter().enumerate() {
            out.push(sheet_cell(row, c, 1, 1, text.to_string()));
        }
    }
    Ok(out)
}

fn data_text(d: &Data) -> String {
    let clock = |t: f64| {
        let minutes = ((t.fract() * 1440.0).round() as i64).rem_euclid(1440);
        format!("{:02}:{:02}", minutes / 60, minutes % 60)
    };
    match d {
        Data::DateTime(t) => clock(t.as_f64()),
        Data::DateTimeIso(s) => s.split('T').next_back().unwrap_or(s).to_string(),
        // A time stored without a time format.
        Data::Float(f) if *f > 0.0 && *f < 1.0 => clock(*f),
        other => other.to_string(),
    }
}

fn from_xlsx(bytes: &[u8]) -> AppResult<Parsed> {
    let mut book: Xlsx<_> = Xlsx::new(Cursor::new(bytes)).map_err(|_| damaged())?;
    let mut best = Parsed::default();
    for name in book.sheet_names() {
        let Ok(range) = book.worksheet_range(&name) else { continue };
        let merged = book.merge_cells_by_sheet_name(&name).unwrap_or_default();
        let (top, left) = range.start().unwrap_or((0, 0));
        let mut cells = Vec::new();
        for (r, c, d) in range.cells() {
            let at = (top + r as u32, left + c as u32);
            let area = merged.iter().find(|m| m.contains(at.0, at.1));
            let (rows, cols) = match area {
                Some(m) if m.start == at => (m.end.0 - m.start.0 + 1, m.end.1 - m.start.1 + 1),
                Some(_) => continue,
                None => (1, 1),
            };
            cells.push(sheet_cell(at.0 as usize, at.1 as usize, rows as usize, cols as usize, data_text(d)));
        }
        let parsed = layout::parse(&cells);
        if parsed.drafts.len() > best.drafts.len()
            || (best.drafts.is_empty() && best.skipped.is_empty())
        {
            best = parsed;
        }
    }
    Ok(best)
}

/// Local wall time of an iCalendar value. UTC values are shifted to this device's zone.
fn ics_time(value: &str, offset_secs: i32) -> Option<NaiveDateTime> {
    let v = value.trim();
    if let Some(utc) = v.strip_suffix('Z') {
        let t = NaiveDateTime::parse_from_str(utc, "%Y%m%dT%H%M%S").ok()?;
        let zone = FixedOffset::east_opt(offset_secs)?;
        return Some(DateTime::<chrono::Utc>::from_naive_utc_and_offset(t, chrono::Utc).with_timezone(&zone).naive_local());
    }
    NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").ok()
}

/// "PT1H30M" → minutes.
fn ics_duration(value: &str) -> Option<i64> {
    let (mut total, mut number) = (0, String::new());
    for c in value.trim().trim_start_matches(['+', 'P']).chars() {
        match c {
            '0'..='9' => number.push(c),
            'T' => {}
            'W' | 'D' | 'H' | 'M' | 'S' => {
                let n: i64 = std::mem::take(&mut number).parse().ok()?;
                total += n * match c {
                    'W' => 10_080,
                    'D' => 1_440,
                    'H' => 60,
                    'M' => 1,
                    _ => 0,
                };
            }
            _ => return None,
        }
    }
    Some(total)
}

fn from_ics(bytes: &[u8], offset_secs: i32) -> AppResult<Parsed> {
    let text = unfold(&decode_text(bytes).ok_or_else(damaged)?);
    let calendar = read_calendar(&text).map_err(|_| damaged())?;
    let mut out = Parsed::default();
    let events = calendar.components.iter().filter(|c| c.name.as_str().eq_ignore_ascii_case("VEVENT"));
    for (i, e) in events.enumerate() {
        let get = |name: &str| {
            e.find_prop(name)
                .map(|p| p.val.clone().unescape_text().as_str().trim().to_string())
                .filter(|s| !s.is_empty())
        };
        let subject = get("SUMMARY").unwrap_or_default();
        let mut skip = |reason| {
            out.skipped.push(SkippedRow { row: i as i64 + 1, text: subject.clone(), reason });
        };
        if subject.is_empty() {
            skip(SkipReason::Unreadable);
            continue;
        }
        let Some(raw_start) = get("DTSTART") else {
            skip(SkipReason::NoTime);
            continue;
        };
        if NaiveDate::parse_from_str(&raw_start, "%Y%m%d").is_ok() {
            skip(SkipReason::NoTime); // whole-day event
            continue;
        }
        let start = ics_time(&raw_start, offset_secs);
        let end = match (get("DTEND"), get("DURATION")) {
            (Some(v), _) => ics_time(&v, offset_secs),
            (None, Some(d)) => start.zip(ics_duration(&d)).map(|(s, m)| s + Duration::minutes(m)),
            _ => None,
        };
        let (Some(start), Some(end)) = (start, end) else {
            skip(SkipReason::Unreadable);
            continue;
        };
        // Times from 00:00 to 07:00 belong to the night of the day before.
        let minute = i64::from(start.hour() * 60 + start.minute());
        let (minute, day) = if minute < 420 {
            (minute + 1440, start.date() - Duration::days(1))
        } else {
            (minute, start.date())
        };
        let shift = i64::from(day.weekday().number_from_monday())
            - i64::from(start.weekday().number_from_monday());
        let byday = get("RRULE")
            .and_then(|r| {
                r.split(';').find_map(|p| p.strip_prefix("BYDAY=").map(str::to_string))
            })
            .map(|list| {
                list.split(',')
                    .filter_map(|d| {
                        ["MO", "TU", "WE", "TH", "FR", "SA", "SU"]
                            .iter()
                            .position(|n| d.trim().ends_with(n))
                            .map(|p| (p as i64 + shift).rem_euclid(7) + 1)
                    })
                    .collect::<Vec<_>>()
            })
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| vec![i64::from(day.weekday().number_from_monday())]);
        for weekday in byday {
            let d = Draft {
                subject: subject.clone(),
                weekday: Some(weekday),
                start_min: Some(minute),
                end_min: Some(minute + (end - start).num_minutes()),
                room: get("LOCATION"),
                needs_review: false,
            };
            // The same class in another week is expected, not worth reporting.
            if !out.drafts.contains(&d) {
                out.drafts.push(d);
            }
        }
    }
    Ok(out)
}
