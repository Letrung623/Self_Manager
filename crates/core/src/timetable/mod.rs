use chrono::Datelike;
use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use crate::db::{device_id, make_stamp, next_local_seq, stamp_map, update_stamp_map};
use crate::error::{AppError, AppResult};
use crate::platform::Platform;
use crate::roadmap::{self, Placement};
use crate::settings;
use crate::util::{clean_optional_text, clean_required_text, clock_to_event_min, format_hhmm};

pub const MORNING_START: i64 = 7 * 60; // 420
pub const MORNING_END: i64 = 11 * 60 + 35; // 695
pub const AFTERNOON_START: i64 = 13 * 60; // 780
pub const AFTERNOON_END: i64 = 17 * 60 + 30; // 1050
pub const EVENING_START: i64 = 18 * 60 + 30; // 1110
pub const EVENING_END: i64 = 21 * 60; // 1260
pub const NIGHT_START: i64 = 21 * 60 + 11; // 1271
pub const NIGHT_END: i64 = 24 * 60 + 6 * 60; // 1800

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EventSource {
    Manual,
    Import,
    Roadmap,
}

impl EventSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Import => "import",
            Self::Roadmap => "roadmap",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "import" => Self::Import,
            "roadmap" => Self::Roadmap,
            _ => Self::Manual,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EventIssue {
    Incomplete,
    OutsideDayPart,
    Overlap,
    TooShort,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DayPartKey {
    Morning,
    Afternoon,
    Evening,
    Night,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DayPart {
    pub key: DayPartKey,
    pub start: String,
    pub end: String,
    pub enabled: bool,
    pub has_events: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Timetable {
    pub id: String,
    pub name: String,
    pub created_at: i64,
    pub event_count: i64,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub color: i64,
    pub in_use: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Event {
    pub id: String,
    pub timetable_id: String,
    pub category_id: Option<String>,
    pub weekday: Option<i64>,
    pub start: Option<String>,
    pub end: Option<String>,
    pub note: Option<String>,
    pub source: EventSource,
    pub roadmap_item_id: Option<String>,
    pub needs_review: bool,
    pub issues: Vec<EventIssue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TimetableGetResponse {
    pub timetable: Timetable,
    pub events: Vec<Event>,
    pub can_activate: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TimetableActivateResponse {
    pub timetable: Timetable,
    pub placements: Vec<Placement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EventSaveInput {
    pub id: Option<String>,
    pub timetable_id: String,
    pub category_id: String,
    pub weekday: i64,
    pub start: String,
    pub end: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EventSaveResponse {
    pub event: Event,
    pub moved: Vec<Placement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WeekViewResponse {
    pub timetable: Timetable,
    pub week_start: String,
    pub today: String,
    pub day_parts: Vec<DayPart>,
    pub events: Vec<Event>,
    pub categories: Vec<Category>,
}

pub fn day_part_ranges(night_enabled: bool) -> Vec<(DayPartKey, i64, i64, bool)> {
    vec![
        (DayPartKey::Morning, MORNING_START, MORNING_END, true),
        (DayPartKey::Afternoon, AFTERNOON_START, AFTERNOON_END, true),
        (DayPartKey::Evening, EVENING_START, EVENING_END, true),
        (DayPartKey::Night, NIGHT_START, NIGHT_END, night_enabled),
    ]
}

pub fn fits_in_enabled_day_part(start_min: i64, end_min: i64, night_enabled: bool) -> bool {
    for (_, ps, pe, enabled) in day_part_ranges(night_enabled) {
        if enabled && start_min >= ps && end_min <= pe {
            return true;
        }
    }
    false
}

pub fn belongs_to_night(start_min: i64, end_min: i64) -> bool {
    start_min >= NIGHT_START && end_min <= NIGHT_END
}

pub type EventDbRow = (
    String,
    String,
    Option<String>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<String>,
    String,
    Option<String>,
    i64,
    String,
);

pub fn compute_event_issues(
    row: &EventDbRow,
    all_rows: &[EventDbRow],
    night_enabled: bool,
) -> Vec<EventIssue> {
    let mut issues = Vec::new();
    let (Some(wd), Some(s), Some(e), Some(_cat)) = (row.3, row.4, row.5, row.2.as_ref()) else {
        issues.push(EventIssue::Incomplete);
        return issues;
    };

    if e <= s || (e - s) < 15 {
        issues.push(EventIssue::TooShort);
    }

    if !fits_in_enabled_day_part(s, e, night_enabled) {
        issues.push(EventIssue::OutsideDayPart);
    }

    let has_overlap = all_rows.iter().any(|other| {
        if other.0 == row.0 {
            return false;
        }
        if let (Some(owd), Some(os), Some(oe)) = (other.3, other.4, other.5) {
            owd == wd && s < oe && os < e
        } else {
            false
        }
    });
    if has_overlap {
        issues.push(EventIssue::Overlap);
    }

    issues
}

pub fn row_to_event(
    row: &EventDbRow,
    all_rows: &[EventDbRow],
    night_enabled: bool,
) -> Event {
    let issues = compute_event_issues(row, all_rows, night_enabled);
    Event {
        id: row.0.clone(),
        timetable_id: row.1.clone(),
        category_id: row.2.clone(),
        weekday: row.3,
        start: row.4.map(format_hhmm),
        end: row.5.map(format_hhmm),
        note: row.6.clone(),
        source: EventSource::from_str(&row.7),
        roadmap_item_id: row.8.clone(),
        needs_review: row.9 != 0,
        issues,
    }
}

pub async fn fetch_events_for_timetable(
    tx: &mut Transaction<'_, Sqlite>,
    timetable_id: &str,
) -> AppResult<Vec<EventDbRow>> {
    let rows: Vec<EventDbRow> = sqlx::query_as(
        "SELECT id, timetable_id, category_id, weekday, start_min, end_min, note, source, roadmap_item_id, needs_review, versions
         FROM event
         WHERE timetable_id = ? AND deleted_at IS NULL
         ORDER BY COALESCE(weekday, 99) ASC, COALESCE(start_min, 9999) ASC, id ASC",
    )
    .bind(timetable_id)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows)
}

async fn build_timetable_dto(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    name: &str,
    created_at: i64,
    active_id: Option<&str>,
) -> AppResult<Timetable> {
    let (cnt,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM event WHERE timetable_id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    Ok(Timetable {
        id: id.to_string(),
        name: name.to_string(),
        created_at,
        event_count: cnt,
        is_active: active_id == Some(id),
    })
}

pub async fn list_categories(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Vec<Category>> {
    let rows: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT id, name, color FROM category WHERE deleted_at IS NULL ORDER BY created_at ASC, id ASC",
    )
    .fetch_all(&mut **tx)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for (id, name, color) in rows {
        let (ev_cnt,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM event WHERE category_id = ? AND deleted_at IS NULL",
        )
        .bind(&id)
        .fetch_one(&mut **tx)
        .await?;
        let (rm_cnt,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM roadmap_item WHERE category_id = ? AND deleted_at IS NULL",
        )
        .bind(&id)
        .fetch_one(&mut **tx)
        .await?;
        out.push(Category {
            id,
            name,
            color,
            in_use: ev_cnt + rm_cnt > 0,
        });
    }
    Ok(out)
}

pub async fn save_category(
    tx: &mut Transaction<'_, Sqlite>,
    id_opt: Option<&str>,
    name: &str,
    color: i64,
    plat: &Platform,
) -> AppResult<Category> {
    let cleaned = clean_required_text(name, 100, "name")?;
    if !(1..=9).contains(&color) {
        return Err(
            AppError::validation("Màu đầu việc không hợp lệ", "invalid_color").with_field("color"),
        );
    }

    let existing_all: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, name FROM category WHERE deleted_at IS NULL",
    )
    .fetch_all(&mut **tx)
    .await?;

    let lower_new = cleaned.to_lowercase();
    for (eid, ename) in &existing_all {
        if id_opt != Some(eid.as_str()) && ename.to_lowercase() == lower_new {
            return Err(AppError::conflict(
                format!("Đã có đầu việc tên “{ename}” rồi"),
                "duplicate_category_name",
            )
            .with_field("name"));
        }
    }

    let now_ms = plat.clock.now_ms();
    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;

    let id = match id_opt {
        Some(eid) => {
            let row: Option<(String,)> = sqlx::query_as(
                "SELECT versions FROM category WHERE id = ? AND deleted_at IS NULL",
            )
            .bind(eid)
            .fetch_optional(&mut **tx)
            .await?;
            let (versions,) = row.ok_or_else(|| {
                AppError::not_found("Không tìm thấy đầu việc này", "category_not_found")
            })?;
            let new_versions = update_stamp_map(&versions, &["name", "color"], &stamp);
            sqlx::query(
                "UPDATE category SET name = ?, color = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
            )
            .bind(&cleaned)
            .bind(color)
            .bind(now_ms)
            .bind(&dev_id)
            .bind(&new_versions)
            .bind(seq)
            .bind(eid)
            .execute(&mut **tx)
            .await?;
            eid.to_string()
        }
        None => {
            let new_id = plat.random.new_uuid_v7(now_ms);
            let versions = stamp_map(&["name", "color"], &stamp);
            sqlx::query(
                "INSERT INTO category (id, created_at, updated_at, updated_by, deleted_at, versions, local_seq, name, color)
                 VALUES (?, ?, ?, ?, NULL, ?, ?, ?, ?)",
            )
            .bind(&new_id)
            .bind(now_ms)
            .bind(now_ms)
            .bind(&dev_id)
            .bind(&versions)
            .bind(seq)
            .bind(&cleaned)
            .bind(color)
            .execute(&mut **tx)
            .await?;
            new_id
        }
    };

    let (ev_cnt,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM event WHERE category_id = ? AND deleted_at IS NULL",
    )
    .bind(&id)
    .fetch_one(&mut **tx)
    .await?;
    let (rm_cnt,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM roadmap_item WHERE category_id = ? AND deleted_at IS NULL",
    )
    .bind(&id)
    .fetch_one(&mut **tx)
    .await?;

    Ok(Category {
        id,
        name: cleaned,
        color,
        in_use: ev_cnt + rm_cnt > 0,
    })
}

pub async fn delete_category(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<()> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT versions FROM category WHERE id = ? AND deleted_at IS NULL")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?;
    let (versions,) = row.ok_or_else(|| {
        AppError::not_found("Không tìm thấy đầu việc này", "category_not_found")
    })?;

    let (ev_cnt,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM event WHERE category_id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    let (rm_cnt,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM roadmap_item WHERE category_id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;

    if ev_cnt + rm_cnt > 0 {
        return Err(AppError::conflict(
            "Đầu việc này đang được dùng trong lịch, không xóa được",
            "category_in_use",
        ));
    }

    let now_ms = plat.clock.now_ms();
    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let new_versions = update_stamp_map(&versions, &["deleted_at"], &stamp);

    sqlx::query(
        "UPDATE category SET deleted_at = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
    )
    .bind(now_ms)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&new_versions)
    .bind(seq)
    .bind(id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn create_timetable(
    tx: &mut Transaction<'_, Sqlite>,
    name_opt: Option<&str>,
    plat: &Platform,
) -> AppResult<Timetable> {
    let default_name = format!(
        "Lịch tạo ngày {}",
        plat.clock.today().format("%d/%m/%Y")
    );
    let name = match name_opt {
        Some(n) => clean_required_text(n, 100, "name")?,
        None => default_name,
    };

    let now_ms = plat.clock.now_ms();
    let id = plat.random.new_uuid_v7(now_ms);
    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let versions = stamp_map(&["name"], &stamp);

    sqlx::query(
        "INSERT INTO timetable (id, created_at, updated_at, updated_by, deleted_at, versions, local_seq, name)
         VALUES (?, ?, ?, ?, NULL, ?, ?, ?)",
    )
    .bind(&id)
    .bind(now_ms)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&versions)
    .bind(seq)
    .bind(&name)
    .execute(&mut **tx)
    .await?;

    Ok(Timetable {
        id,
        name,
        created_at: now_ms,
        event_count: 0,
        is_active: false,
    })
}

pub async fn list_timetables(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Vec<Timetable>> {
    let active_id = settings::get_active_timetable_id(tx).await?;
    let rows: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT id, name, created_at FROM timetable WHERE deleted_at IS NULL ORDER BY created_at DESC, id DESC",
    )
    .fetch_all(&mut **tx)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for (id, name, created_at) in rows {
        out.push(
            build_timetable_dto(tx, &id, &name, created_at, active_id.as_deref()).await?,
        );
    }
    Ok(out)
}

pub async fn get_timetable(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> AppResult<TimetableGetResponse> {
    let row: Option<(String, String, i64)> = sqlx::query_as(
        "SELECT id, name, created_at FROM timetable WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    let (tid, name, created_at) = row.ok_or_else(|| {
        AppError::not_found("Không tìm thấy thời khóa biểu này", "timetable_not_found")
    })?;

    let active_id = settings::get_active_timetable_id(tx).await?;
    let s = settings::load_settings(tx).await?;
    let raw_events = fetch_events_for_timetable(tx, &tid).await?;
    let events: Vec<Event> = raw_events
        .iter()
        .map(|r| row_to_event(r, &raw_events, s.night_enabled))
        .collect();
    let can_activate = events.iter().all(|e| e.issues.is_empty());

    Ok(TimetableGetResponse {
        timetable: build_timetable_dto(tx, &tid, &name, created_at, active_id.as_deref()).await?,
        events,
        can_activate,
    })
}

pub async fn rename_timetable(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    name: &str,
    plat: &Platform,
) -> AppResult<Timetable> {
    let cleaned = clean_required_text(name, 100, "name")?;
    let row: Option<(String, i64, String)> = sqlx::query_as(
        "SELECT id, created_at, versions FROM timetable WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    let (tid, created_at, versions) = row.ok_or_else(|| {
        AppError::not_found("Không tìm thấy thời khóa biểu này", "timetable_not_found")
    })?;

    let now_ms = plat.clock.now_ms();
    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let new_versions = update_stamp_map(&versions, &["name"], &stamp);

    sqlx::query(
        "UPDATE timetable SET name = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
    )
    .bind(&cleaned)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&new_versions)
    .bind(seq)
    .bind(&tid)
    .execute(&mut **tx)
    .await?;

    let active_id = settings::get_active_timetable_id(tx).await?;
    build_timetable_dto(tx, &tid, &cleaned, created_at, active_id.as_deref()).await
}

pub async fn delete_timetable(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<()> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT versions FROM timetable WHERE id = ? AND deleted_at IS NULL")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?;
    let (versions,) = row.ok_or_else(|| {
        AppError::not_found("Không tìm thấy thời khóa biểu này", "timetable_not_found")
    })?;

    let active_id = settings::get_active_timetable_id(tx).await?;
    if active_id.as_deref() == Some(id) {
        return Err(AppError::conflict(
            "Không thể xóa thời khóa biểu đang dùng",
            "cannot_delete_active_timetable",
        ));
    }

    let now_ms = plat.clock.now_ms();
    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let new_versions = update_stamp_map(&versions, &["deleted_at"], &stamp);

    sqlx::query(
        "UPDATE timetable SET deleted_at = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
    )
    .bind(now_ms)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&new_versions)
    .bind(seq)
    .bind(id)
    .execute(&mut **tx)
    .await?;

    // Cascade tombstones to events
    let ev_rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, versions FROM event WHERE timetable_id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;

    for (eid, evers) in ev_rows {
        let eseq = next_local_seq(tx).await?;
        let estamp = make_stamp(tx, now_ms, eseq, &dev_id).await?;
        let enew = update_stamp_map(&evers, &["deleted_at"], &estamp);
        sqlx::query(
            "UPDATE event SET deleted_at = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
        )
        .bind(now_ms)
        .bind(now_ms)
        .bind(&dev_id)
        .bind(&enew)
        .bind(eseq)
        .bind(&eid)
        .execute(&mut **tx)
        .await?;
    }

    Ok(())
}

pub async fn activate_timetable(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<TimetableActivateResponse> {
    let row: Option<(String, String, i64)> = sqlx::query_as(
        "SELECT id, name, created_at FROM timetable WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    let (tid, name, created_at) = row.ok_or_else(|| {
        AppError::not_found("Không tìm thấy thời khóa biểu này", "timetable_not_found")
    })?;

    let s = settings::load_settings(tx).await?;
    let raw_events = fetch_events_for_timetable(tx, &tid).await?;
    let mut conflict_ids = Vec::new();
    for r in &raw_events {
        if !compute_event_issues(r, &raw_events, s.night_enabled).is_empty() {
            conflict_ids.push(r.0.clone());
        }
    }
    if !conflict_ids.is_empty() {
        return Err(AppError::conflict(
            "Vẫn còn sự kiện chưa hợp lệ hoặc bị trùng giờ, hãy sửa trước khi xong",
            "timetable_has_issues",
        )
        .with_conflicts(conflict_ids));
    }

    let now_ms = plat.clock.now_ms();
    let dev_id = device_id(tx).await?;
    // Clear needs_review
    for r in &raw_events {
        if r.9 != 0 {
            let seq = next_local_seq(tx).await?;
            let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
            let new_vers = update_stamp_map(&r.10, &["needs_review"], &stamp);
            sqlx::query(
                "UPDATE event SET needs_review = 0, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
            )
            .bind(now_ms)
            .bind(&dev_id)
            .bind(&new_vers)
            .bind(seq)
            .bind(&r.0)
            .execute(&mut **tx)
            .await?;
        }
    }

    settings::set_active_timetable_id(tx, Some(&tid), now_ms).await?;

    // Place missing roadmap sessions into the newly activated timetable (BR-12, AC-35)
    let placements = roadmap::place_all_missing_in_timetable(tx, &tid, plat).await?;
    let tt = build_timetable_dto(tx, &tid, &name, created_at, Some(&tid)).await?;

    Ok(TimetableActivateResponse {
        timetable: tt,
        placements,
    })
}

pub async fn save_event(
    tx: &mut Transaction<'_, Sqlite>,
    input: EventSaveInput,
    plat: &Platform,
) -> AppResult<EventSaveResponse> {
    let tt_exists: Option<(String,)> = sqlx::query_as(
        "SELECT id FROM timetable WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(&input.timetable_id)
    .fetch_optional(&mut **tx)
    .await?;
    if tt_exists.is_none() {
        return Err(AppError::not_found(
            "Không tìm thấy thời khóa biểu này",
            "timetable_not_found",
        ));
    }

    let cat_exists: Option<(String,)> = sqlx::query_as(
        "SELECT id FROM category WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(&input.category_id)
    .fetch_optional(&mut **tx)
    .await?;
    if cat_exists.is_none() {
        return Err(AppError::not_found(
            "Không tìm thấy đầu việc này",
            "category_not_found",
        ));
    }

    if !(1..=7).contains(&input.weekday) {
        return Err(
            AppError::validation("Thứ không hợp lệ", "invalid_weekday").with_field("weekday"),
        );
    }

    let start_min = clock_to_event_min(&input.start).ok_or_else(|| {
        AppError::validation("Giờ bắt đầu không hợp lệ", "invalid_start").with_field("start")
    })?;
    let end_min = clock_to_event_min(&input.end).ok_or_else(|| {
        AppError::validation("Giờ kết thúc không hợp lệ", "invalid_end").with_field("end")
    })?;
    if end_min <= start_min || (end_min - start_min) < 15 {
        return Err(AppError::validation(
            "Sự kiện phải kéo dài ít nhất 15 phút",
            "event_too_short",
        )
        .with_field("end"));
    }

    let s = settings::load_settings(tx).await?;
    if !fits_in_enabled_day_part(start_min, end_min, s.night_enabled) {
        return Err(AppError::validation(
            "Giờ phải nằm trọn trong một buổi",
            "outside_day_part",
        )
        .with_field("start"));
    }

    let note = clean_optional_text(input.note, 200, "note")?;

    let existing_row = if let Some(ref eid) = input.id {
        let r: Option<EventDbRow> = sqlx::query_as(
            "SELECT id, timetable_id, category_id, weekday, start_min, end_min, note, source, roadmap_item_id, needs_review, versions
             FROM event WHERE id = ? AND deleted_at IS NULL",
        )
        .bind(eid)
        .fetch_optional(&mut **tx)
        .await?;
        Some(r.ok_or_else(|| {
            AppError::not_found("Không tìm thấy sự kiện này", "event_not_found")
        })?)
    } else {
        None
    };

    let self_source = existing_row
        .as_ref()
        .map(|r| EventSource::from_str(&r.7))
        .unwrap_or(EventSource::Manual);
    let self_roadmap_item_id = existing_row.as_ref().and_then(|r| r.8.clone());
    let new_source = match self_source {
        EventSource::Roadmap => EventSource::Roadmap,
        EventSource::Import | EventSource::Manual => EventSource::Manual,
    };

    // Check overlaps on same timetable & weekday
    let same_day_events = fetch_events_for_timetable(tx, &input.timetable_id).await?;
    let mut fixed_conflicts = Vec::new();
    let mut displaced_roadmap: Vec<(String, String, String)> = Vec::new(); // (ev_id, rm_item_id, versions)

    for ev in &same_day_events {
        if input.id.as_deref() == Some(ev.0.as_str()) {
            continue;
        }
        if ev.3 != Some(input.weekday) {
            continue;
        }
        let (Some(os), Some(oe)) = (ev.4, ev.5) else {
            continue;
        };
        if start_min < oe && os < end_min {
            if ev.7 == "roadmap" && new_source != EventSource::Roadmap {
                if let Some(ref rm_id) = ev.8 {
                    displaced_roadmap.push((ev.0.clone(), rm_id.clone(), ev.10.clone()));
                }
            } else {
                let cat_name: String = if let Some(ref cid) = ev.2 {
                    sqlx::query_scalar("SELECT name FROM category WHERE id = ?")
                        .bind(cid)
                        .fetch_optional(&mut **tx)
                        .await?
                        .unwrap_or_else(|| "Sự kiện".to_string())
                } else {
                    "Sự kiện".to_string()
                };
                fixed_conflicts.push((ev.0.clone(), cat_name, format_hhmm(os), format_hhmm(oe)));
            }
        }
    }

    if !fixed_conflicts.is_empty() {
        let msg = {
            let (_, ref cname, ref cs, ref ce) = fixed_conflicts[0];
            format!("Trùng giờ với {cname} {cs}–{ce}")
        };
        let ids: Vec<String> = fixed_conflicts.into_iter().map(|c| c.0).collect();
        return Err(AppError::conflict(msg, "event_overlap").with_conflicts(ids));
    }

    let now_ms = plat.clock.now_ms();
    let dev_id = device_id(tx).await?;

    // Displace overlapped roadmap events (BR-13)
    let mut affected_rm_items: Vec<String> = Vec::new();
    for (ev_id, rm_id, ev_vers) in displaced_roadmap {
        let seq = next_local_seq(tx).await?;
        let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
        let new_vers = update_stamp_map(&ev_vers, &["deleted_at"], &stamp);
        sqlx::query(
            "UPDATE event SET deleted_at = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
        )
        .bind(now_ms)
        .bind(now_ms)
        .bind(&dev_id)
        .bind(&new_vers)
        .bind(seq)
        .bind(&ev_id)
        .execute(&mut **tx)
        .await?;
        if !affected_rm_items.contains(&rm_id) {
            affected_rm_items.push(rm_id);
        }
    }

    let saved_id = match existing_row {
        Some(ref er) => {
            let seq = next_local_seq(tx).await?;
            let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
            let new_vers = update_stamp_map(
                &er.10,
                &[
                    "category_id",
                    "weekday",
                    "start_min",
                    "end_min",
                    "note",
                    "source",
                    "needs_review",
                ],
                &stamp,
            );
            sqlx::query(
                "UPDATE event SET category_id = ?, weekday = ?, start_min = ?, end_min = ?, note = ?, source = ?, needs_review = 0, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
            )
            .bind(&input.category_id)
            .bind(input.weekday)
            .bind(start_min)
            .bind(end_min)
            .bind(&note)
            .bind(new_source.as_str())
            .bind(now_ms)
            .bind(&dev_id)
            .bind(&new_vers)
            .bind(seq)
            .bind(&er.0)
            .execute(&mut **tx)
            .await?;
            er.0.clone()
        }
        None => {
            let new_id = plat.random.new_uuid_v7(now_ms);
            let seq = next_local_seq(tx).await?;
            let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
            let versions = stamp_map(
                &[
                    "timetable_id",
                    "category_id",
                    "weekday",
                    "start_min",
                    "end_min",
                    "note",
                    "source",
                    "roadmap_item_id",
                    "needs_review",
                ],
                &stamp,
            );
            sqlx::query(
                "INSERT INTO event (id, created_at, updated_at, updated_by, deleted_at, versions, local_seq, timetable_id, category_id, weekday, start_min, end_min, note, source, roadmap_item_id, needs_review)
                 VALUES (?, ?, ?, ?, NULL, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0)",
            )
            .bind(&new_id)
            .bind(now_ms)
            .bind(now_ms)
            .bind(&dev_id)
            .bind(&versions)
            .bind(seq)
            .bind(&input.timetable_id)
            .bind(&input.category_id)
            .bind(input.weekday)
            .bind(start_min)
            .bind(end_min)
            .bind(&note)
            .bind(new_source.as_str())
            .bind(&self_roadmap_item_id)
            .execute(&mut **tx)
            .await?;
            new_id
        }
    };

    // Re-place displaced roadmap items in this timetable (BR-13)
    let mut moved = Vec::new();
    for rm_id in affected_rm_items {
        let p = roadmap::place_item_in_timetable(tx, &rm_id, &input.timetable_id, plat).await?;
        moved.push(p);
    }

    let all_rows = fetch_events_for_timetable(tx, &input.timetable_id).await?;
    let saved_row = all_rows.iter().find(|r| r.0 == saved_id).unwrap();
    let event = row_to_event(saved_row, &all_rows, s.night_enabled);

    Ok(EventSaveResponse { event, moved })
}

pub async fn delete_event(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<()> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT versions FROM event WHERE id = ? AND deleted_at IS NULL")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?;
    let (versions,) = row.ok_or_else(|| {
        AppError::not_found("Không tìm thấy sự kiện này", "event_not_found")
    })?;

    let now_ms = plat.clock.now_ms();
    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let new_vers = update_stamp_map(&versions, &["deleted_at"], &stamp);

    sqlx::query(
        "UPDATE event SET deleted_at = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
    )
    .bind(now_ms)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&new_vers)
    .bind(seq)
    .bind(id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn week_view(
    tx: &mut Transaction<'_, Sqlite>,
    plat: &Platform,
) -> AppResult<WeekViewResponse> {
    let active_id = settings::get_active_timetable_id(tx)
        .await?
        .ok_or_else(|| {
            AppError::not_found(
                "Chưa có thời khóa biểu nào đang dùng",
                "no_active_timetable",
            )
        })?;

    let tt_row: Option<(String, String, i64)> = sqlx::query_as(
        "SELECT id, name, created_at FROM timetable WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(&active_id)
    .fetch_optional(&mut **tx)
    .await?;

    let (tid, name, created_at) = tt_row.ok_or_else(|| {
        AppError::not_found(
            "Chưa có thời khóa biểu nào đang dùng",
            "no_active_timetable",
        )
    })?;

    let s = settings::load_settings(tx).await?;
    let raw_events = fetch_events_for_timetable(tx, &tid).await?;
    let events: Vec<Event> = raw_events
        .iter()
        .map(|r| row_to_event(r, &raw_events, s.night_enabled))
        .collect();

    let has_in_range = |ps: i64, pe: i64| -> bool {
        raw_events.iter().any(|r| {
            if let (Some(es), Some(ee)) = (r.4, r.5) {
                es >= ps && ee <= pe
            } else {
                false
            }
        })
    };

    let morning_has = has_in_range(MORNING_START, MORNING_END);
    let afternoon_has = has_in_range(AFTERNOON_START, AFTERNOON_END);
    let evening_has = has_in_range(EVENING_START, EVENING_END);
    let night_has = has_in_range(NIGHT_START, NIGHT_END);

    let mut day_parts = vec![
        DayPart {
            key: DayPartKey::Morning,
            start: "07:00".to_string(),
            end: "11:35".to_string(),
            enabled: true,
            has_events: morning_has,
        },
        DayPart {
            key: DayPartKey::Afternoon,
            start: "13:00".to_string(),
            end: "17:30".to_string(),
            enabled: true,
            has_events: afternoon_has,
        },
        DayPart {
            key: DayPartKey::Evening,
            start: "18:30".to_string(),
            end: "21:00".to_string(),
            enabled: true,
            has_events: evening_has,
        },
    ];
    if s.night_enabled || night_has {
        day_parts.push(DayPart {
            key: DayPartKey::Night,
            start: "21:11".to_string(),
            end: "06:00".to_string(),
            enabled: s.night_enabled,
            has_events: night_has,
        });
    }

    let today = plat.clock.today();
    let offset_from_mon = today.weekday().num_days_from_monday() as i64;
    let week_start = today - chrono::Duration::days(offset_from_mon);
    let categories = list_categories(tx).await?;
    let timetable = build_timetable_dto(tx, &tid, &name, created_at, Some(&tid)).await?;

    Ok(WeekViewResponse {
        timetable,
        week_start: week_start.format("%Y-%m-%d").to_string(),
        today: today.format("%Y-%m-%d").to_string(),
        day_parts,
        events,
        categories,
    })
}
