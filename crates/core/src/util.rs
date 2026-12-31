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

const POSITION_DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";

pub fn position_after(prev: Option<&str>) -> String {
    match prev {
        None => "m00000".to_string(),
        Some(p) => position_from(p.as_bytes(), None),
    }
}

pub fn position_between(prev: Option<&str>, next: Option<&str>) -> Option<String> {
    let pos = position_from(prev.unwrap_or("").as_bytes(), next.map(str::as_bytes));
    let fits = prev.is_none_or(|p| p < pos.as_str()) && next.is_none_or(|n| pos.as_str() < n);
    fits.then_some(pos)
}

fn position_from(lo: &[u8], mut hi: Option<&[u8]>) -> String {
    let base = POSITION_DIGITS.len();
    let digit = |s: &[u8], i: usize| {
        s.get(i).and_then(|b| POSITION_DIGITS.iter().position(|d| d == b)).unwrap_or(0)
    };
    let longest = lo.len().max(hi.map_or(0, <[u8]>::len)) + 1;
    let mut out = String::new();
    for i in 0..=longest {
        let a = digit(lo, i);
        let b = hi.map_or(base, |h| digit(h, i));
        if b > a + 1 {
            out.push(POSITION_DIGITS[(a + b) / 2] as char);
            return out;
        }
        out.push(POSITION_DIGITS[a] as char);
        if b == a + 1 {
            hi = None;
        }
    }
    out
}

pub fn positions_for_insert(others: &[&str], at: usize) -> Vec<(usize, String)> {
    let prev = at.checked_sub(1).map(|i| others[i]);
    let next = others.get(at).copied();
    let single = match (prev, next) {
        (None, None) => Some(position_after(None)),
        _ => position_between(prev, next),
    };
    if let Some(pos) = single {
        return vec![(at, pos)];
    }
    let mut last = position_after(None);
    (0..=others.len())
        .map(|i| {
            if i > 0 {
                last = position_after(Some(&last));
            }
            (i, last.clone())
        })
        .collect()
}

pub fn is_valid_date_str(s: &str) -> bool {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

pub const DAY_MIN: i64 = 1440;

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

/// Minutes from midnight of the event's weekday. An end before the start is on the next day.
pub fn event_end_min(start_min: i64, end_min: i64) -> i64 {
    if end_min < start_min { end_min + DAY_MIN } else { end_min }
}

#[cfg(test)]
mod position_tests {
    use super::*;

    #[test]
    fn a_position_always_lands_between_its_neighbours() {
        for (lo, hi) in [("m", "n"), ("y", "z"), ("m00000", "t"), ("a", "az"), ("mz", "n"), ("m", "m1")] {
            let mid = position_between(Some(lo), Some(hi)).unwrap();
            assert!(lo < mid.as_str() && mid.as_str() < hi, "{lo} < {mid} < {hi}");
        }
        assert_eq!(position_between(Some("m"), Some("m")), None);
        assert_eq!(position_between(Some("m"), Some("m0")), None);
    }

    #[test]
    fn many_moves_to_the_same_place_keep_the_order() {
        let mut first = position_after(None);
        let mut low = "m".to_string();
        let mut last = position_after(None);
        for _ in 0..200 {
            let before = position_between(None, Some(&first)).unwrap();
            assert!(before < first);
            first = before;
            let after_low = position_between(Some(&low), Some("n")).unwrap();
            assert!(low < after_low && after_low.as_str() < "n");
            low = after_low;
            let after = position_after(Some(&last));
            assert!(last < after);
            last = after;
        }
    }

    #[test]
    fn equal_neighbours_are_spread_out() {
        assert_eq!(positions_for_insert(&["b", "d"], 1), [(1, "c".to_string())]);
        let spread = positions_for_insert(&["t", "t", "t"], 1);
        assert_eq!(spread.iter().map(|p| p.0).collect::<Vec<_>>(), [0, 1, 2, 3]);
        assert!(spread.windows(2).all(|w| w[0].1 < w[1].1));
    }
}
