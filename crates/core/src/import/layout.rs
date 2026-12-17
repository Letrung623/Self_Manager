//! Turns table cells into weekly events. Knows the two school layouts and a plain list (BR-14).

use std::collections::BTreeMap;

use unicode_normalization::UnicodeNormalization;

use super::cells::Cell;
use super::{Draft, Parsed, SkipReason, SkippedRow};
use crate::util::clock_to_event_min;

/// Estimated start and end of school periods 1 to 10, in minutes.
const PERIODS: [(i64, i64); 10] = [
    (420, 470),
    (475, 525),
    (530, 580),
    (590, 640),
    (645, 695),
    (780, 830),
    (835, 885),
    (890, 940),
    (945, 995),
    (1000, 1050),
];

/// Lower case, no diacritics, single spaces, no punctuation around words.
pub(super) fn plain(s: &str) -> String {
    let stripped: String = s
        .to_lowercase()
        .nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .map(|c| if c == 'đ' { 'd' } else { c })
        .collect();
    stripped
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// "Thứ 2", "T2", "2", "Thứ Hai", "CN", "Chủ nhật" → 1..=7.
pub fn parse_weekday(s: &str) -> Option<i64> {
    let p = plain(s);
    if matches!(p.as_str(), "cn" | "chu nhat" | "c nhat" | "8" | "t8") {
        return Some(7);
    }
    let rest = p.strip_prefix("thu").or_else(|| p.strip_prefix('t')).unwrap_or(&p).trim();
    match rest {
        "2" | "hai" => Some(1),
        "3" | "ba" => Some(2),
        "4" | "tu" => Some(3),
        "5" | "nam" => Some(4),
        "6" | "sau" => Some(5),
        "7" | "bay" => Some(6),
        _ => None,
    }
}

/// "7:00", "07:00", "7h30", "7 giờ", "07:00:00" → "07:00".
pub fn parse_clock(s: &str) -> Option<String> {
    let p = s.trim().to_lowercase().replace("giờ", ":").replace(['h', 'g'], ":").replace(' ', "");
    let mut parts = p.split(':');
    let h: u32 = parts.next()?.parse().ok()?;
    let m: u32 = match parts.next() {
        None => return None,
        Some("") => 0,
        Some(m) => m.parse().ok()?,
    };
    (h <= 23 && m <= 59).then(|| format!("{h:02}:{m:02}"))
}

/// Separators lost by OCR: "67" can only be 6 and 7, and "910" 9 and 10.
fn split_joined(digits: &str) -> Option<Vec<i64>> {
    let mut out: Vec<i64> = Vec::new();
    let mut rest = digits;
    while !rest.is_empty() {
        let (n, len) = if rest.starts_with("10") { (10, 2) } else { (rest[..1].parse().ok()?, 1) };
        if n == 0 || out.last().is_some_and(|last| n != last + 1) {
            return None;
        }
        out.push(n);
        rest = &rest[len..];
    }
    Some(out)
}

/// "3;4;5;" → [3, 4, 5]. `None` when the text holds something else.
fn parse_periods(s: &str) -> Option<Vec<i64>> {
    if s.chars().any(char::is_alphabetic) {
        return None;
    }
    let mut out: Vec<i64> = Vec::new();
    for part in s.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()) {
        match part.parse::<i64>() {
            Ok(n) if (1..=10).contains(&n) => out.push(n),
            _ => out.extend(split_joined(part)?),
        }
    }
    out.sort_unstable();
    out.dedup();
    (!out.is_empty()).then_some(out)
}

/// Consecutive periods become one event each.
fn period_runs(periods: &[i64]) -> Vec<(i64, i64)> {
    let mut runs: Vec<(i64, i64)> = Vec::new();
    for &p in periods {
        match runs.last_mut() {
            // Periods 5 and 6 are separated by the lunch break.
            Some(r) if p == r.1 + 1 && p != 6 => r.1 = p,
            _ => runs.push((p, p)),
        }
    }
    runs
}

fn push_periods(out: &mut Parsed, weekday: i64, periods: &[i64], subject: &str, room: &str) {
    for (a, b) in period_runs(periods) {
        out.drafts.push(Draft {
            subject: subject.to_string(),
            weekday: Some(weekday),
            start_min: Some(PERIODS[a as usize - 1].0),
            end_min: Some(PERIODS[b as usize - 1].1),
            room: (!room.is_empty()).then(|| room.to_string()),
            needs_review: true,
        });
    }
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "NEC329 - 2 / Mạng máy tính / Phòng: G8.104" → subject and room.
fn parse_class_cell(text: &str) -> (String, String) {
    let words: Vec<&str> = text.split_whitespace().collect();
    let room_at = words.iter().position(|w| plain(w).starts_with("phong")).unwrap_or(words.len());
    let mut subject = &words[..room_at];
    // "NEC329", also glued to its group: "NEC329-2".
    let is_code = |w: &str| {
        let head = w.split(['-', '–', '—', '.']).next().unwrap_or("");
        head.len() >= 4
            && head.chars().any(|c| c.is_ascii_digit())
            && head.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            && w[head.len()..].chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | '–' | '—' | '.'))
    };
    if subject.first().is_some_and(|w| is_code(w)) {
        subject = &subject[1..];
        // The group: "- 2", "-2" or "– 2".
        while subject.first().is_some_and(|w| {
            w.chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | '–' | '—' | '~' | '.'))
        }) {
            subject = &subject[1..];
        }
    }
    let mut room = words.get(room_at..).unwrap_or_default().join(" ");
    if let Some((label, rest)) = room.split_once(':') {
        if plain(label) == "phong" {
            room = rest.trim().to_string();
        }
    } else if let Some((_, rest)) = room.split_once(' ') {
        room = rest.to_string();
    }
    (subject.join(" "), room)
}

/// Cells whose middle lies in the row of `c`.
fn row_of<'a>(cells: &'a [Cell], c: &Cell) -> Vec<&'a Cell> {
    let mut row: Vec<&Cell> =
        cells.iter().filter(|o| o.cy() > c.y0 && o.cy() < c.y1 && o.y1 - o.y0 < (c.y1 - c.y0) * 1.5).collect();
    row.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    row
}

struct DayHeader<'a> {
    /// Column of weekday 1..=7.
    days: BTreeMap<i64, &'a Cell>,
    row: Vec<&'a Cell>,
}

/// Finds rows that name at least four weekdays in order. A misread name is filled in by place.
fn day_headers(cells: &[Cell]) -> Vec<DayHeader<'_>> {
    let mut out: Vec<DayHeader> = Vec::new();
    for c in cells {
        let named = |c: &Cell| {
            let p = plain(&c.text);
            // A bare number is a cell value, not a name.
            (!p.chars().all(|c| c.is_ascii_digit())).then(|| parse_weekday(&c.text)).flatten()
        };
        if named(c).is_none() || out.iter().any(|h| h.row.contains(&c)) {
            continue;
        }
        let row = row_of(cells, c);
        // Offset between position and weekday shared by most cells.
        let mut votes: BTreeMap<i64, usize> = BTreeMap::new();
        for (i, r) in row.iter().enumerate() {
            if let Some(d) = named(r) {
                *votes.entry(i as i64 - d).or_default() += 1;
            }
        }
        let Some((offset, n)) = votes.into_iter().max_by_key(|v| v.1) else { continue };
        if n < 4 {
            continue;
        }
        let days = (1..=7)
            .filter_map(|d| {
                let cell = *row.get(usize::try_from(d + offset).ok()?)?;
                Some((d, cell))
            })
            // The Sunday column may be missing; never take a neighbour for it.
            .filter(|(d, cell)| *d < 7 || named(cell) == Some(7))
            .collect();
        out.push(DayHeader { days, row });
    }
    out
}

fn same_column(a: &Cell, header: &Cell) -> bool {
    let tolerance = ((header.x1 - header.x0) * 0.12).max(0.01);
    (a.x0 - header.x0).abs() <= tolerance && (a.x1 - header.x1).abs() <= tolerance
}

/// Period numbers on the left, weekdays on top.
fn parse_grid(cells: &[Cell], h: &DayHeader, period_col: &Cell) -> Parsed {
    let mut labels: Vec<(&Cell, Option<i64>)> = Vec::new();
    let mut below: Vec<&Cell> =
        cells.iter().filter(|c| c.y0 >= period_col.cy() && same_column(c, period_col)).collect();
    below.sort_by(|a, b| a.y0.total_cmp(&b.y0));
    for c in below {
        if c.text.is_empty() {
            continue; // the separator between morning and afternoon
        }
        let n = plain(&c.text).parse::<i64>().ok().filter(|n| (1..=10).contains(n));
        if n.is_none() && c.text.chars().count() > 3 {
            break; // another table
        }
        labels.push((c, n));
    }
    // Numbers lost by OCR follow from their place.
    let mut votes: BTreeMap<i64, usize> = BTreeMap::new();
    for (i, (_, n)) in labels.iter().enumerate() {
        if let Some(n) = n {
            *votes.entry(n - i as i64).or_default() += 1;
        }
    }
    let first = votes.into_iter().max_by_key(|v| v.1).map_or(1, |v| v.0);

    let mut blocks: Vec<(i64, i64, String, String)> = Vec::new(); // weekday, period, subject, room
    for (&day, col) in &h.days {
        for c in cells.iter().filter(|c| c.cx() > col.x0 && c.cx() < col.x1 && !c.text.is_empty()) {
            let (subject, room) = parse_class_cell(&c.text);
            for (i, (label, _)) in labels.iter().enumerate() {
                if label.cy() > c.y0 && label.cy() < c.y1 && !subject.is_empty() {
                    blocks.push((day, first + i as i64, subject.clone(), room.clone()));
                }
            }
        }
    }
    blocks.sort();
    let mut grouped: BTreeMap<(i64, String, String), Vec<i64>> = BTreeMap::new();
    for (day, period, subject, room) in blocks {
        if (1..=10).contains(&period) {
            grouped.entry((day, subject, room)).or_default().push(period);
        }
    }
    let mut out = Parsed::default();
    for ((day, subject, room), mut periods) in grouped {
        periods.dedup();
        push_periods(&mut out, day, &periods, &subject, &room);
    }
    out
}

/// One or two rows per class, with the periods written under each weekday.
fn parse_list(cells: &[Cell], h: &DayHeader, name_col: &Cell, room_col: Option<&Cell>) -> Parsed {
    let mut out = Parsed::default();
    let bottom = h.row.iter().map(|c| c.y1).fold(0.0, f32::max);
    let is_name = |c: &&Cell| {
        c.y0 >= name_col.y0
            && c.cy() > bottom
            && (c.x0 - name_col.x0).abs() <= ((name_col.x1 - name_col.x0) * 0.12).max(0.01)
            && c.text.chars().filter(|c| c.is_alphabetic()).count() >= 2
    };
    let mut names: Vec<&Cell> = cells.iter().filter(is_name).collect();
    names.sort_by(|a, b| a.y0.total_cmp(&b.y0));
    for (i, name) in names.iter().enumerate() {
        let end = names.get(i + 1).map_or(f32::MAX, |n| n.y0);
        let subject = one_line(&name.text);
        let mut found = false;
        for (&day, col) in &h.days {
            let in_column = cells.iter().filter(|c| {
                c.cx() > col.x0 && c.cx() < col.x1 && c.cy() > name.y0 && c.cy() < end
            });
            for c in in_column {
                if c.text.is_empty() || std::ptr::eq(c, *name) {
                    continue;
                }
                let Some(periods) = parse_periods(&c.text) else {
                    // Teacher, credits: cells of the first row that cross this column.
                    if c.cy() > name.y1 {
                        found = true;
                        out.skipped.push(skip(i + 1, &format!("{subject}: {}", c.text), SkipReason::Unreadable));
                    }
                    continue;
                };
                // In the two-row form the first row holds codes and credits, not periods.
                let two_rows = (name_col.cy() - col.cy()).abs() > (col.y1 - col.y0) / 2.0;
                if two_rows && c.cy() < name.y1 {
                    continue;
                }
                let room = room_col
                    .and_then(|r| {
                        row_of(cells, c).into_iter().find(|o| o.cx() > r.x0 && o.cx() < r.x1)
                    })
                    .map(|r| one_line(&r.text))
                    .unwrap_or_default();
                found = true;
                push_periods(&mut out, day, &periods, &subject, &room);
            }
        }
        if !found {
            out.skipped.push(skip(i + 1, &subject, SkipReason::NoTime));
        }
    }
    out
}

fn skip(row: usize, text: &str, reason: SkipReason) -> SkippedRow {
    SkippedRow { row: row as i64, text: one_line(text).chars().take(300).collect(), reason }
}

/// Plain list with the headers Thứ, Bắt đầu, Kết thúc, Đầu việc, Ghi chú.
fn parse_plain_list(cells: &[Cell]) -> Option<Parsed> {
    let is = |c: &Cell, names: &[&str]| names.contains(&plain(&c.text).as_str());
    let day = cells.iter().find(|c| is(c, &["thu", "ngay", "thu trong tuan"]))?;
    let row = row_of(cells, day);
    let col = |names: &[&str]| row.iter().copied().find(|c| is(c, names));
    let start = col(&["bat dau", "gio bat dau", "tu"])?;
    let end = col(&["ket thuc", "gio ket thuc", "den"])?;
    let name = col(&["dau viec", "mon", "mon hoc", "ten mon", "su kien", "ten"])?;
    let note = col(&["ghi chu", "phong", "phong hoc"]);

    let mut lines: BTreeMap<i64, [String; 5]> = BTreeMap::new();
    for c in cells.iter().filter(|c| c.y0 >= day.y1 - 0.01 && !c.text.is_empty()) {
        let columns = [Some(day), Some(start), Some(end), Some(name), note];
        if let Some(i) =
            columns.iter().position(|h| h.is_some_and(|h| c.cx() > h.x0 && c.cx() < h.x1))
        {
            lines.entry(c.cy() as i64).or_default()[i] = c.text.clone();
        }
    }
    let mut out = Parsed::default();
    for (y, [d, s, e, n, room]) in lines {
        let number = y as usize + 1;
        let text = one_line(&[&d, &s, &e, &n, &room].map(String::as_str).join(" "));
        if n.is_empty() {
            out.skipped.push(skip(number, &text, SkipReason::Unreadable));
            continue;
        }
        if d.is_empty() || s.is_empty() || e.is_empty() {
            out.skipped.push(skip(number, &text, SkipReason::NoTime));
            continue;
        }
        let time = |t: &str| parse_clock(t).and_then(|t| clock_to_event_min(&t));
        let (Some(weekday), Some(from), Some(to)) = (parse_weekday(&d), time(&s), time(&e)) else {
            out.skipped.push(skip(number, &text, SkipReason::Unreadable));
            continue;
        };
        out.drafts.push(Draft {
            subject: one_line(&n),
            weekday: Some(weekday),
            start_min: Some(from),
            end_min: Some(to),
            room: (!room.is_empty()).then(|| one_line(&room)),
            needs_review: false,
        });
    }
    Some(out)
}

pub fn parse(cells: &[Cell]) -> Parsed {
    let mut best = Parsed::default();
    for h in day_headers(cells) {
        let Some(monday) = h.days.get(&1).copied() else { continue };
        let left = h.row.iter().rev().copied().find(|c| c.x1 <= monday.x0 + 2.0 && c.cx() < monday.x0);
        let found = |names: &[&str]| {
            cells
                .iter()
                .filter(|c| c.cy() < h.row[0].y1 && c.y1 > h.row[0].y0 - 3.0 * (h.row[0].y1 - h.row[0].y0))
                .find(|c| names.contains(&plain(&c.text).as_str()))
        };
        let name = found(&["ten nh", "ten mh", "ten hoc phan", "ten mon", "ten mon hoc", "mon hoc"]);
        let room = h.row.iter().copied().find(|c| plain(&c.text).starts_with("phong"));
        let parsed = match (name, left) {
            (Some(name), _) => parse_list(cells, &h, name, room),
            (None, Some(left)) => parse_grid(cells, &h, left),
            (None, None) => continue,
        };
        if parsed.drafts.len() > best.drafts.len() {
            best = parsed;
        }
    }
    if best.drafts.is_empty() {
        if let Some(p) = parse_plain_list(cells) {
            return p;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_weekdays_times_and_periods() {
        for (s, d) in [("Thứ 2", 1), ("T7", 6), ("CN", 7), ("Chủ nhật", 7), ("Thứ Tư", 3), ("5", 4)] {
            assert_eq!(parse_weekday(s), Some(d), "{s}");
        }
        assert_eq!(parse_weekday("Toán"), None);
        assert_eq!(parse_clock("7h30").as_deref(), Some("07:30"));
        assert_eq!(parse_clock("13:05:00").as_deref(), Some("13:05"));
        assert_eq!(parse_clock("25:00"), None);
        assert_eq!(parse_clock("7"), None);
        assert_eq!(parse_periods("3;4;5;"), Some(vec![3, 4, 5]));
        assert_eq!(parse_periods("67"), Some(vec![6, 7]));
        assert_eq!(parse_periods("8910"), Some(vec![8, 9, 10]));
        assert_eq!(parse_periods("42"), None);
        assert_eq!(parse_periods("G8"), None);
        assert_eq!(period_runs(&[4, 5, 6, 7, 9]), vec![(4, 5), (6, 7), (9, 9)]);
    }

    #[test]
    fn splits_a_class_cell() {
        assert_eq!(
            parse_class_cell("INS330 - 1\nPhân tích thiết kế hệ\nthống thông tin\nPhòng: G8.104"),
            ("Phân tích thiết kế hệ thống thông tin".into(), "G8.104".into())
        );
        assert_eq!(
            parse_class_cell("INS339-2\nHọc máy\nPhòng: G3.103"),
            ("Học máy".into(), "G3.103".into())
        );
        assert_eq!(parse_class_cell("Học máy"), ("Học máy".into(), String::new()));
    }
}
