pub mod folder;
mod folder_text;
pub mod images;
pub mod looks;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use crate::crypto;
use crate::db::{device_id, make_stamp, next_local_seq, stamp_wall};
use crate::error::{AppError, AppResult};
use crate::platform::Platform;
use crate::sync::merge::{self, Row, NOTE_UNIT};

/// The colour has its own stamp, so choosing one never competes with an edit of the text.
const COLOR: &str = "color";

const TITLE_MAX: usize = 200;
const BODY_MAX: usize = 500_000;
const SNIPPET_MAX: usize = 120;
const COPY_SUFFIX: &str = " (bản khác)";
const UNTITLED: &str = "Ghi chú";
const UNTITLED_FILE: &str = "Chưa có tên";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NoteItem {
    pub id: String,
    pub title: String,
    pub snippet: String,
    #[ts(type = "number")]
    pub updated_at: i64,
    /// An id of `notes/looks.rs`, or one that only a newer app knows.
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Note {
    pub id: String,
    pub title: String,
    pub body: String,
    pub version: String,
    #[ts(type = "number")]
    pub updated_at: i64,
    /// An id of `notes/looks.rs`, or one that only a newer app knows. Not part of `version`.
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NoteSaved {
    pub note: Note,
    pub kept_other_copy: bool,
}

type Seen = BTreeMap<String, String>;

fn not_found() -> AppError {
    AppError::not_found("Không tìm thấy ghi chú này", "note_not_found")
}

fn bad_row() -> AppError {
    AppError::validation("Dữ liệu nhận được không hợp lệ", "invalid_note")
}

fn text<'a>(row: &'a Row, name: &str) -> &'a str {
    row.get(name).and_then(Value::as_str).unwrap_or("")
}

pub(crate) fn deleted(row: &Row) -> bool {
    row.get("deleted_at").is_some_and(|v| !v.is_null())
}

fn stamp_of(row: &Row) -> AppResult<String> {
    row.get("versions")
        .and_then(|v| v.get(NOTE_UNIT))
        .and_then(Value::as_str)
        .filter(|s| stamp_wall(s).is_some())
        .map(str::to_string)
        .ok_or_else(bad_row)
}

fn seen_of(row: &Row) -> AppResult<Seen> {
    let seen: Seen = serde_json::from_str(text(row, "seen")).map_err(|_| bad_row())?;
    if seen.values().any(|s| stamp_wall(s).is_none()) {
        return Err(bad_row());
    }
    Ok(seen)
}

fn writer(stamp: &str) -> &str {
    stamp.splitn(3, ':').nth(2).unwrap_or_default()
}

fn covers(seen: &Seen, stamp: &str) -> bool {
    seen.get(writer(stamp)).is_some_and(|s| s.as_str() >= stamp)
}

fn blank(row: &Row) -> bool {
    text(row, "title").is_empty() && text(row, "body").trim().is_empty()
}

fn same_text(a: &Row, b: &Row) -> bool {
    text(a, "title") == text(b, "title") && text(a, "body") == text(b, "body")
}

fn row(id: &str, created_at: i64, title: &str, body: &str, stamp: &str, seen: &Seen) -> Row {
    let Value::Object(row) = json!({
        "id": id,
        "created_at": created_at,
        "updated_at": stamp_wall(stamp),
        "updated_by": writer(stamp),
        "deleted_at": null,
        "versions": { NOTE_UNIT: stamp },
        "title": title,
        "body": body,
        "seen": json!(seen).to_string(),
        COLOR: null,
    }) else {
        unreachable!()
    };
    row
}

fn color_stamp(row: &Row) -> &str {
    row.get("versions").and_then(|v| v.get(COLOR)).and_then(Value::as_str).unwrap_or("")
}

fn take_color(row: &mut Row, from: &Row) {
    row.insert(COLOR.into(), from.get(COLOR).cloned().unwrap_or(Value::Null));
    let stamp = color_stamp(from);
    if let Some(versions) = row.get_mut("versions").and_then(Value::as_object_mut) {
        if stamp.is_empty() {
            versions.remove(COLOR);
        } else {
            versions.insert(COLOR.into(), stamp.into());
        }
    }
}

fn other_copy(lost: &Row) -> AppResult<Row> {
    let stamp = stamp_of(lost)?;
    let digest = Sha256::digest(format!("{}|{stamp}", text(lost, "id")));
    let id = crypto::hex(&digest[..16]);
    let title = match text(lost, "title") {
        "" => UNTITLED,
        t => t,
    };
    let room = TITLE_MAX - COPY_SUFFIX.chars().count();
    let title: String = title.chars().take(room).chain(COPY_SUFFIX.chars()).collect();
    let seen = Seen::from([(writer(&stamp).to_string(), stamp.clone())]);
    let mut copy = row(&id, stamp_wall(&stamp).unwrap_or(0), &title, text(lost, "body"), &stamp, &seen);
    take_color(&mut copy, lost);
    Ok(copy)
}

/// A received row in the form this version stores. An app from before colours passes on the stamp
/// of a colour without the colour, and counts that stamp as an edit of the note.
pub fn accept(row: &Row) -> AppResult<Row> {
    let stamp = stamp_of(row)?;
    if !covers(&seen_of(row)?, &stamp) {
        return Err(bad_row());
    }
    let mut row = row.clone();
    if !row.contains_key(COLOR) {
        take_color(&mut row, &Row::new());
    }
    row.insert("updated_at".into(), stamp_wall(&stamp).into());
    row.insert("updated_by".into(), writer(&stamp).into());
    Ok(row)
}

pub fn merge(local: &Row, remote: &Row) -> AppResult<(Row, Option<Row>)> {
    let (local_stamp, remote_stamp) = (stamp_of(local)?, stamp_of(remote)?);
    let (local_seen, remote_seen) = (seen_of(local)?, seen_of(remote)?);

    let mut copy = None;
    let remote_wins = if local_stamp == remote_stamp || covers(&local_seen, &remote_stamp) {
        false
    } else if covers(&remote_seen, &local_stamp) {
        true
    } else {
        let wins = match (deleted(local), deleted(remote)) {
            (true, false) => true,
            (false, true) => false,
            _ => remote_stamp > local_stamp,
        };
        let lost = if wins { local } else { remote };
        if !deleted(local) && !deleted(remote) && !blank(lost) && !same_text(local, remote) {
            copy = Some(other_copy(lost)?);
        }
        wins
    };

    let mut seen = local_seen;
    for (device, stamp) in remote_seen {
        let known = seen.entry(device).or_default();
        if stamp > *known {
            *known = stamp;
        }
    }
    let mut merged = if remote_wins { remote.clone() } else { local.clone() };
    let created = local["created_at"].as_i64().min(remote["created_at"].as_i64());
    merged.insert("created_at".into(), created.into());
    merged.insert("seen".into(), json!(seen).to_string().into());
    let colored = if color_stamp(remote) > color_stamp(local) { remote } else { local };
    take_color(&mut merged, colored);
    if let Some(copy) = &mut copy {
        take_color(copy, colored);
    }
    Ok((merged, copy))
}

fn clean_title(raw: &str) -> AppResult<String> {
    let title = raw.replace(['\r', '\n', '\0'], " ").trim().to_string();
    if title.chars().count() > TITLE_MAX {
        return Err(AppError::validation(
            format!("Tên ghi chú dài tối đa {TITLE_MAX} ký tự"),
            "note_title_too_long",
        )
        .with_field("title"));
    }
    Ok(title)
}

fn clean_body(raw: &str) -> AppResult<String> {
    let body = raw.replace("\r\n", "\n").replace('\0', "");
    if body.chars().count() > BODY_MAX {
        return Err(AppError::validation(
            "Ghi chú này dài quá, hãy tách thành nhiều ghi chú",
            "note_too_long",
        )
        .with_field("body"));
    }
    Ok(body)
}

pub fn without_images(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find("![") {
        let link = &rest[at..];
        let Some(end) = link.find("](images/").and_then(|i| link[i..].find(')').map(|j| i + j + 1)) else {
            break;
        };
        out.push_str(&rest[..at]);
        out.push_str("[ảnh]");
        rest = &link[end..];
    }
    out + rest
}

/// The lines of a note without its ``` lines, each with whether it is code. A block nobody closed
/// runs to the end; "```x```" on one line is ordinary text.
pub fn lines_and_code(body: &str) -> impl Iterator<Item = (&str, bool)> {
    let mut opened: Option<usize> = None;
    body.lines().filter_map(move |line| {
        let words = line.trim();
        let rest = words.trim_start_matches('`');
        let ticks = words.len() - rest.len();
        let fence = match opened {
            Some(least) => ticks >= least && rest.is_empty(),
            None => ticks >= 3 && !rest.contains('`'),
        };
        if fence {
            opened = if opened.is_some() { None } else { Some(ticks) };
        }
        (!fence).then_some((line, opened.is_some()))
    })
}

fn snippet(body: &str) -> String {
    let mut out = String::new();
    for (line, code) in lines_and_code(body) {
        let line = if code {
            line.to_string()
        } else {
            let line = line.trim_start_matches([' ', '\t', '#', '>', '-', '*', '+']);
            let line = ["[ ]", "[x]", "[X]"].iter().find_map(|m| line.strip_prefix(m)).unwrap_or(line);
            without_images(&line.replace("**", ""))
        };
        if line.trim().is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(line.trim());
    }
    if out.chars().count() > SNIPPET_MAX {
        out = out.chars().take(SNIPPET_MAX).collect();
        out.push('…');
    }
    out
}

fn note_of(row: &Row) -> AppResult<Note> {
    Ok(Note {
        id: text(row, "id").to_string(),
        title: text(row, "title").to_string(),
        body: text(row, "body").to_string(),
        version: stamp_of(row)?,
        updated_at: row.get("updated_at").and_then(Value::as_i64).unwrap_or(0),
        color: row.get(COLOR).and_then(Value::as_str).map(str::to_string),
    })
}

async fn load(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<Row> {
    Ok(merge::row_of(tx, "note", id).await?.ok_or_else(not_found)?.row)
}

async fn next_stamp(tx: &mut Transaction<'_, Sqlite>, plat: &Platform) -> AppResult<String> {
    let device = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    make_stamp(tx, plat.clock.now_ms(), seq, &device).await
}

pub async fn list(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Vec<NoteItem>> {
    let rows: Vec<(String, String, String, i64, Option<String>)> = sqlx::query_as(
        "SELECT id, title, substr(body, 1, 600), updated_at, color FROM note
         WHERE deleted_at IS NULL ORDER BY updated_at DESC, id DESC",
    )
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, title, body, updated_at, color)| NoteItem { id, title, snippet: snippet(&body), updated_at, color })
        .collect())
}

pub async fn get(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<Note> {
    let row = load(tx, id).await?;
    if deleted(&row) {
        return Err(not_found());
    }
    note_of(&row)
}

pub async fn create(
    tx: &mut Transaction<'_, Sqlite>,
    title: &str,
    body: &str,
    plat: &Platform,
) -> AppResult<Note> {
    let (title, body) = (clean_title(title)?, clean_body(body)?);
    let now = plat.clock.now_ms();
    let stamp = next_stamp(tx, plat).await?;
    let seen = Seen::from([(writer(&stamp).to_string(), stamp.clone())]);
    let new = row(&plat.random.new_uuid_v7(now), now, &title, &body, &stamp, &seen);
    merge::put_row(tx, "note", &new).await?;
    images::send_new(tx, "", &body).await?;
    note_of(&new)
}

pub async fn save(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    title: &str,
    body: &str,
    version: &str,
    plat: &Platform,
) -> AppResult<NoteSaved> {
    let (title, body) = (clean_title(title)?, clean_body(body)?);
    let current = load(tx, id).await?;
    if !deleted(&current) && text(&current, "title") == title && text(&current, "body") == body {
        return Ok(NoteSaved { note: note_of(&current)?, kept_other_copy: false });
    }

    let mut kept_other_copy = false;
    if stamp_of(&current)? != version && !deleted(&current) && !blank(&current) {
        let copy = other_copy(&current)?;
        if merge::row_of(tx, "note", text(&copy, "id")).await?.is_none() {
            merge::put_row(tx, "note", &copy).await?;
        }
        kept_other_copy = true;
    }

    let stamp = next_stamp(tx, plat).await?;
    let mut seen = seen_of(&current)?;
    seen.insert(writer(&stamp).to_string(), stamp.clone());
    let created = current["created_at"].as_i64().unwrap_or(0);
    let mut new = row(id, created, &title, &body, &stamp, &seen);
    take_color(&mut new, &current);
    merge::put_row(tx, "note", &new).await?;
    images::send_new(tx, text(&current, "body"), &body).await?;
    Ok(NoteSaved { note: note_of(&new)?, kept_other_copy })
}

pub async fn set_color(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    color: Option<&str>,
    plat: &Platform,
) -> AppResult<Note> {
    if color.is_some_and(|c| looks::find(c).is_none()) {
        return Err(AppError::validation("Không có màu ghi chú này", "note_color_unknown").with_field("color"));
    }
    let mut row = load(tx, id).await?;
    if deleted(&row) {
        return Err(not_found());
    }
    if row.get(COLOR).and_then(Value::as_str) != color {
        let stamp = next_stamp(tx, plat).await?;
        row.insert(COLOR.into(), color.into());
        row["versions"][COLOR] = stamp.into();
        merge::put_row(tx, "note", &row).await?;
    }
    note_of(&row)
}

pub async fn delete(tx: &mut Transaction<'_, Sqlite>, id: &str, plat: &Platform) -> AppResult<()> {
    let current = load(tx, id).await?;
    if deleted(&current) {
        return Err(not_found());
    }
    let stamp = next_stamp(tx, plat).await?;
    let mut seen = seen_of(&current)?;
    seen.insert(writer(&stamp).to_string(), stamp.clone());
    let created = current["created_at"].as_i64().unwrap_or(0);
    let mut gone = row(id, created, "", "", &stamp, &seen);
    gone.insert("deleted_at".into(), stamp_wall(&stamp).into());
    take_color(&mut gone, &current);
    merge::put_row(tx, "note", &gone).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamp(wall: i64, device: &str) -> String {
        format!("{wall:016}:0000000001:{device}")
    }

    fn version(wall: i64, device: &str, body: &str, base: &[&Row]) -> Row {
        let s = stamp(wall, device);
        let mut seen = Seen::new();
        for b in base {
            seen.extend(seen_of(b).unwrap());
        }
        seen.insert(device.into(), s.clone());
        row("n", 1, "T", body, &s, &seen)
    }

    fn settle(order: &[&Row]) -> (Row, Vec<Row>) {
        let mut now = order[0].clone();
        let mut copies = Vec::new();
        for r in &order[1..] {
            let (merged, copy) = merge(&now, r).unwrap();
            now = merged;
            copies.extend(copy);
        }
        copies.sort_by(|a, b| text(a, "id").cmp(text(b, "id")));
        copies.dedup();
        (now, copies)
    }

    #[test]
    fn an_edit_made_after_reading_replaces_the_older_text() {
        let old = version(1, "a", "cũ", &[]);
        let new = version(2, "b", "mới", &[&old]);
        for pair in [[&old, &new], [&new, &old]] {
            let (now, copies) = settle(&pair);
            assert_eq!(text(&now, "body"), "mới");
            assert!(copies.is_empty());
        }
    }

    #[test]
    fn separate_edits_are_all_kept_whatever_the_order() {
        let old = version(1, "a", "gốc", &[]);
        let [a, b, c] = [(5, "a"), (6, "b"), (7, "c")].map(|(w, d)| version(w, d, d, &[&old]));
        let expected = settle(&[&a, &b, &c]);
        assert_eq!(text(&expected.0, "body"), "c");
        assert_eq!(expected.1.len(), 2);
        for order in [[&a, &c, &b], [&b, &a, &c], [&b, &c, &a], [&c, &a, &b], [&c, &b, &a]] {
            assert_eq!(settle(&order), expected);
        }
        assert_eq!(merge(&expected.0, &a).unwrap(), (expected.0.clone(), None));
    }

    #[test]
    fn a_colour_and_an_edit_made_apart_are_both_kept() {
        let old = version(1, "a", "gốc", &[]);
        let color = |row: &Row, wall: i64, device: &str, id: &str| {
            let mut row = row.clone();
            row.insert(COLOR.into(), id.into());
            row["versions"][COLOR] = stamp(wall, device).into();
            row
        };
        let edit = version(5, "a", "sửa", &[&old]);
        let (blue, pink) = (color(&old, 6, "b", "blue"), color(&old, 7, "c", "pink"));
        for order in [[&edit, &blue, &pink], [&pink, &blue, &edit], [&blue, &edit, &pink]] {
            let (now, copies) = settle(&order);
            assert_eq!((text(&now, "body"), text(&now, COLOR), copies.len()), ("sửa", "pink", 0));
        }

        let apart = color(&version(8, "b", "khác", &[&old]), 6, "b", "blue");
        for order in [[&edit, &apart], [&apart, &edit]] {
            let (now, copies) = settle(&order);
            assert_eq!((text(&now, "body"), text(&now, COLOR)), ("khác", "blue"));
            assert_eq!((text(&copies[0], "body"), text(&copies[0], COLOR)), ("sửa", "blue"));
        }

        let mut gone = version(9, "b", "", &[&old]);
        gone.insert("deleted_at".into(), 9.into());
        for order in [[&gone, &pink], [&pink, &gone]] {
            assert!(deleted(&settle(&order).0));
        }
    }

    #[test]
    fn an_edit_survives_a_delete_that_did_not_know_about_it() {
        let old = version(1, "a", "gốc", &[]);
        let edit = version(5, "a", "sửa", &[&old]);
        let mut gone = version(9, "b", "", &[&old]);
        gone.insert("deleted_at".into(), 9.into());
        for pair in [[&edit, &gone], [&gone, &edit]] {
            let (now, copies) = settle(&pair);
            assert_eq!((text(&now, "body"), deleted(&now), copies.len()), ("sửa", false, 0));
        }
    }

    #[test]
    fn a_snippet_leaves_the_markdown_out() {
        assert_eq!(snippet("# Mua sắm\n\n- [ ] sữa\n- [x] **trứng**\n> nhớ"), "Mua sắm sữa trứng nhớ");
        assert_eq!(snippet("![](images/ab.jpg)\nxem ![x](images/cd.png) nhé ![]"), "[ảnh] xem [ảnh] nhé ![]");
        assert_eq!(snippet("# Mã\n```python\n# in ra\nprint(2**3)\n\n  ```\n- xong"), "Mã # in ra print(2**3) xong");
        assert_eq!(snippet("````\n```\n- a\n```\n````\n- b"), "``` - a ``` b");
        assert_eq!(snippet("```a```\n- b\n```\n- [ ] c"), "```a``` b - [ ] c");
        assert_eq!(snippet(&"a".repeat(500)).chars().count(), SNIPPET_MAX + 1);
    }
}
