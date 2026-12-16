use unicode_normalization::UnicodeNormalization;

use crate::error::{AppError, AppResult};

pub fn clean_required_text(input: &str, max_chars: usize, field: &str) -> AppResult<String> {
    let trimmed: String = input.nfc().collect::<String>().trim().to_string();
    let len = trimmed.chars().count();
    if len == 0 {
        return Err(
            AppError::validation("Nội dung không được để trống", "empty_text").with_field(field),
        );
    }
    if len > max_chars {
        return Err(AppError::validation(
            format!("Nội dung không được vượt quá {max_chars} ký tự"),
            "text_too_long",
        )
        .with_field(field));
    }
    Ok(trimmed)
}

pub fn clean_optional_text(
    input: Option<String>,
    max_chars: usize,
    field: &str,
) -> AppResult<Option<String>> {
    match input {
        None => Ok(None),
        Some(raw) => {
            let trimmed: String = raw.nfc().collect::<String>().trim().to_string();
            if trimmed.is_empty() {
                return Ok(None);
            }
            if trimmed.chars().count() > max_chars {
                return Err(AppError::validation(
                    format!("Nội dung không được vượt quá {max_chars} ký tự"),
                    "text_too_long",
                )
                .with_field(field));
            }
            Ok(Some(trimmed))
        }
    }
}

/// Simple lexicographic position string generator.
/// Uses base-36 midpoints between `prev` and `next` (using digits '0'..'9', 'a'..'z').
pub fn position_after(prev: Option<&str>) -> String {
    match prev {
        None => "m00000".to_string(),
        Some(p) => position_between(Some(p), None),
    }
}

pub fn position_between(prev: Option<&str>, next: Option<&str>) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let lo_bytes = prev.unwrap_or("").as_bytes();
    let hi_bytes = next.unwrap_or("").as_bytes();

    let val = |b: u8| -> usize {
        match b {
            b'0'..=b'9' => (b - b'0') as usize,
            b'a'..=b'z' => (b - b'a' + 10) as usize,
            _ => 0,
        }
    };

    let mut out = Vec::new();
    let max_len = lo_bytes.len().max(hi_bytes.len()) + 2;
    let mut prefix_equal = true;

    for i in 0..max_len {
        let a = if i < lo_bytes.len() {
            val(lo_bytes[i])
        } else {
            0
        };
        let b = if !hi_bytes.is_empty() && i < hi_bytes.len() {
            val(hi_bytes[i])
        } else if hi_bytes.is_empty() {
            DIGITS.len()
        } else {
            0
        };

        if prefix_equal && a + 1 < b {
            let mid = (a + b) / 2;
            out.push(DIGITS[mid]);
            return String::from_utf8(out).unwrap();
        }
        if prefix_equal && a == b {
            out.push(DIGITS[a]);
            continue;
        }
        prefix_equal = false;
        // a + 1 == b or a > b (only when lo ended or hi > lo earlier): pick midpoint in [a, 36)
        if a + 1 < DIGITS.len() {
            let mid = (a + DIGITS.len()) / 2;
            out.push(DIGITS[mid]);
            return String::from_utf8(out).unwrap();
        }
        out.push(DIGITS[a]);
    }
    out.push(b'm');
    String::from_utf8(out).unwrap()
}

pub fn is_valid_date_str(s: &str) -> bool {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

pub fn format_hhmm(min: i64) -> String {
    let wrapped = ((min % 1440) + 1440) % 1440;
    format!("{:02}:{:02}", wrapped / 60, wrapped % 60)
}

pub fn parse_hhmm(s: &str) -> Option<i64> {
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 2 {
        return None;
    }
    if parts[0].len() != 2 || parts[1].len() != 2 {
        return None;
    }
    let h: i64 = parts[0].parse().ok()?;
    let m: i64 = parts[1].parse().ok()?;
    if (0..=23).contains(&h) && (0..=59).contains(&m) {
        Some(h * 60 + m)
    } else {
        None
    }
}

/// Convert HH:MM into internal minute offset where 00:00..06:59 is 1440..1859 (night part)
pub fn clock_to_event_min(hhmm: &str) -> Option<i64> {
    let m = parse_hhmm(hhmm)?;
    if m < 7 * 60 {
        Some(m + 1440)
    } else {
        Some(m)
    }
}
