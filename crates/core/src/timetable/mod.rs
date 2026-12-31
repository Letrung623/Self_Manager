use chrono::Datelike;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{AssertSqlSafe, Sqlite, Transaction};
use ts_rs::TS;

use crate::db::{delete_row, insert_row, is_live, update_row};
use crate::error::{AppError, AppResult};
use crate::platform::Platform;
use crate::roadmap::{self, Placement};
use crate::settings;
use crate::util::{clean_optional_text, clean_required_text, event_end_min, format_hhmm, parse_hhmm, DAY_MIN};

pub const MORNING_START: i64 = 7 * 60;
pub const MORNING_END: i64 = 11 * 60 + 35;
pub const AFTERNOON_START: i64 = 13 * 60;
pub const AFTERNOON_END: i64 = 17 * 60 + 30;
pub const EVENING_START: i64 = 18 * 60 + 30;
pub const EVENING_END: i64 = 21 * 60;
pub const NIGHT_START: i64 = 21 * 60 + 11;
pub const NIGHT_END: i64 = 24 * 60 + 6 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
#[ts(export)]
pub enum EventSource {
    Manual,
    Import,
    Roadmap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EventIssue {
    Incomplete,
    Overlap,
    TooShort,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::FromRow)]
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
    pub events: Vec<Event>,
    pub categories: Vec<Category>,
}

pub fn day_part_ranges(night_enabled: bool) -> Vec<(i64, i64)> {
    let mut parts = vec![
        (MORNING_START, MORNING_END),
        (AFTERNOON_START, AFTERNOON_END),
        (EVENING_START, EVENING_END),
    ];
    if night_enabled {
        parts.push((NIGHT_START, NIGHT_END));
    }
    parts
}

pub type WeekSpan = (i64, i64, i64);

pub fn on_calendar_day((weekday, start, end): WeekSpan) -> WeekSpan {
    let days = start.div_euclid(DAY_MIN);
    ((weekday - 1 + days).rem_euclid(7) + 1, start - days * DAY_MIN, end - days * DAY_MIN)
}

pub fn shared_minutes(a: WeekSpan, b: WeekSpan) -> i64 {
    const WEEK_MIN: i64 = 7 * DAY_MIN;
    let absolute = |(wd, s, e): WeekSpan| ((wd - 1) * DAY_MIN + s, (wd - 1) * DAY_MIN + e);
    let ((a0, a1), (b0, b1)) = (absolute(a), absolute(b));
    [-WEEK_MIN, 0, WEEK_MIN]
        .iter()
        .map(|shift| (a1.min(b1 + shift) - a0.max(b0 + shift)).max(0))
        .sum()
}

#[derive(sqlx::FromRow)]
pub struct EventRow {
    pub id: String,
    pub timetable_id: String,
    pub category_id: Option<String>,
    pub weekday: Option<i64>,
    pub start_min: Option<i64>,
    pub end_min: Option<i64>,
    pub note: Option<String>,
    pub source: EventSource,
    pub roadmap_item_id: Option<String>,
    pub needs_review: bool,
}

impl EventRow {
    pub fn span(&self) -> Option<WeekSpan> {
        Some((self.weekday?, self.start_min?, self.end_min?))
    }
}

fn compute_event_issues(row: &EventRow, all_rows: &[EventRow]) -> Vec<EventIssue> {
    let (Some(span), Some(_)) = (row.span(), &row.category_id) else {
        return vec![EventIssue::Incomplete];
    };
    let mut issues = Vec::new();
    if span.2 - span.1 < 15 {
        issues.push(EventIssue::TooShort);
    }
    let overlaps = |other: &EventRow| {
        other.id != row.id && other.span().is_some_and(|taken| shared_minutes(span, taken) > 0)
    };
    if all_rows.iter().any(overlaps) {
        issues.push(EventIssue::Overlap);
    }
    issues
}

fn row_to_event(row: &EventRow, all_rows: &[EventRow]) -> Event {
    Event {
        id: row.id.clone(),
        timetable_id: row.timetable_id.clone(),
        category_id: row.category_id.clone(),
        weekday: row.weekday,
        start: row.start_min.map(format_hhmm),
        end: row.end_min.map(format_hhmm),
        note: row.note.clone(),
        source: row.source,
        roadmap_item_id: row.roadmap_item_id.clone(),
        needs_review: row.needs_review,
        issues: compute_event_issues(row, all_rows),
    }
}

pub async fn fetch_events_for_timetable(
    tx: &mut Transaction<'_, Sqlite>,
    timetable_id: &str,
) -> AppResult<Vec<EventRow>> {
    let mut rows: Vec<EventRow> =
        sqlx::query_as("SELECT * FROM event WHERE timetable_id = ? AND deleted_at IS NULL")
            .bind(timetable_id)
            .fetch_all(&mut **tx)
            .await?;
    // Up to 0.6.6 an event before 07:00 was stored as the night of the weekday before.
    for r in &mut rows {
        if let Some(span) = r.span() {
            let (wd, s, e) = on_calendar_day(span);
            (r.weekday, r.start_min, r.end_min) = (Some(wd), Some(s), Some(e));
        }
    }
    rows.sort_by(|a, b| {
        let key = |r: &EventRow| (r.weekday.unwrap_or(i64::MAX), r.start_min.unwrap_or(i64::MAX));
        key(a).cmp(&key(b)).then_with(|| a.id.cmp(&b.id))
    });
    Ok(rows)
}

async fn load_events(tx: &mut Transaction<'_, Sqlite>, timetable_id: &str) -> AppResult<Vec<Event>> {
    let rows = fetch_events_for_timetable(tx, timetable_id).await?;
    Ok(rows.iter().map(|r| row_to_event(r, &rows)).collect())
}

/// `owner_column` is `timetable_id` or `roadmap_item_id`.
pub async fn delete_events_of(
    tx: &mut Transaction<'_, Sqlite>,
    owner_column: &str,
    owner_id: &str,
    now_ms: i64,
) -> AppResult<()> {
    let sql = format!("SELECT id FROM event WHERE {owner_column} = ? AND deleted_at IS NULL");
    let ids: Vec<String> =
        sqlx::query_scalar(AssertSqlSafe(sql)).bind(owner_id).fetch_all(&mut **tx).await?;
    for id in ids {
        delete_row(tx, "event", &id, now_ms).await?;
    }
    Ok(())
}

fn timetable_not_found() -> AppError {
    AppError::not_found("Không tìm thấy thời khóa biểu này", "timetable_not_found")
}

fn category_not_found() -> AppError {
    AppError::not_found("Không tìm thấy đầu việc này", "category_not_found")
}

fn event_not_found() -> AppError {
    AppError::not_found("Không tìm thấy sự kiện này", "event_not_found")
}

async fn category_in_use(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM event WHERE category_id = ?1 AND deleted_at IS NULL)
             OR EXISTS (SELECT 1 FROM roadmap_item WHERE category_id = ?1 AND deleted_at IS NULL)",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?)
}

pub async fn list_categories(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Vec<Category>> {
    let rows: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT id, name, color FROM category WHERE deleted_at IS NULL ORDER BY created_at ASC, id ASC",
    )
    .fetch_all(&mut **tx)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for (id, name, color) in rows {
        let in_use = category_in_use(tx, &id).await?;
        out.push(Category { id, name, color, in_use });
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
    let cells = [("name", json!(cleaned)), ("color", json!(color))];
    let id = match id_opt {
        Some(eid) => {
            if !is_live(tx, "category", eid).await? {
                return Err(category_not_found());
            }
            update_row(tx, "category", eid, now_ms, &cells).await?;
            eid.to_string()
        }
        None => {
            let new_id = plat.random.new_uuid_v7(now_ms);
            insert_row(tx, "category", &new_id, now_ms, &cells).await?;
            new_id
        }
    };
    let in_use = category_in_use(tx, &id).await?;
    Ok(Category { id, name: cleaned, color, in_use })
}

pub async fn delete_category(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<()> {
    if !is_live(tx, "category", id).await? {
        return Err(category_not_found());
    }
    if category_in_use(tx, id).await? {
        return Err(AppError::conflict(
            "Đầu việc này đang được dùng trong lịch, không xóa được",
            "category_in_use",
        ));
    }
    delete_row(tx, "category", id, plat.clock.now_ms()).await
}

pub async fn create_timetable(
    tx: &mut Transaction<'_, Sqlite>,
    name_opt: Option<&str>,
    plat: &Platform,
) -> AppResult<Timetable> {
    let name = match name_opt {
        Some(n) => clean_required_text(n, 100, "name")?,
        None => format!("Lịch tạo ngày {}", plat.clock.today().format("%d/%m/%Y")),
    };

    let now_ms = plat.clock.now_ms();
    let id = plat.random.new_uuid_v7(now_ms);
    insert_row(tx, "timetable", &id, now_ms, &[("name", json!(name))]).await?;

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
    let rows = sqlx::query_as(
        "SELECT id, name, created_at, id IS ? AS is_active,
                (SELECT count(*) FROM event WHERE timetable_id = timetable.id AND deleted_at IS NULL) AS event_count
         FROM timetable WHERE deleted_at IS NULL ORDER BY created_at DESC, id DESC",
    )
    .bind(active_id)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows)
}

async fn find_timetable(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<Timetable> {
    list_timetables(tx).await?.into_iter().find(|t| t.id == id).ok_or_else(timetable_not_found)
}

pub async fn get_timetable(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> AppResult<TimetableGetResponse> {
    let timetable = find_timetable(tx, id).await?;
    let events = load_events(tx, id).await?;
    let can_activate = events.iter().all(|e| e.issues.is_empty());
    Ok(TimetableGetResponse { timetable, events, can_activate })
}

pub async fn rename_timetable(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    name: &str,
    plat: &Platform,
) -> AppResult<Timetable> {
    let name = clean_required_text(name, 100, "name")?;
    let timetable = find_timetable(tx, id).await?;
    update_row(tx, "timetable", id, plat.clock.now_ms(), &[("name", json!(name))]).await?;
    Ok(Timetable { name, ..timetable })
}

pub async fn delete_timetable(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<()> {
    if find_timetable(tx, id).await?.is_active {
        return Err(AppError::conflict(
            "Không thể xóa thời khóa biểu đang dùng",
            "cannot_delete_active_timetable",
        ));
    }
    let now_ms = plat.clock.now_ms();
    delete_row(tx, "timetable", id, now_ms).await?;
    delete_events_of(tx, "timetable_id", id, now_ms).await
}

pub async fn activate_timetable(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<TimetableActivateResponse> {
    let events = get_timetable(tx, id).await?.events;
    let conflict_ids: Vec<String> =
        events.iter().filter(|e| !e.issues.is_empty()).map(|e| e.id.clone()).collect();
    if !conflict_ids.is_empty() {
        return Err(AppError::conflict(
            "Vẫn còn sự kiện chưa hợp lệ hoặc bị trùng giờ, hãy sửa trước khi xong",
            "timetable_has_issues",
        )
        .with_conflicts(conflict_ids));
    }

    let now_ms = plat.clock.now_ms();
    for e in events.iter().filter(|e| e.needs_review) {
        update_row(tx, "event", &e.id, now_ms, &[("needs_review", json!(false))]).await?;
    }
    settings::set_active_timetable_id(tx, Some(id), now_ms).await?;

    let placements = roadmap::place_all_missing_in_timetable(tx, id, plat).await?;
    let timetable = find_timetable(tx, id).await?;
    Ok(TimetableActivateResponse { timetable, placements })
}

pub async fn save_event(
    tx: &mut Transaction<'_, Sqlite>,
    input: EventSaveInput,
    plat: &Platform,
) -> AppResult<EventSaveResponse> {
    if !is_live(tx, "timetable", &input.timetable_id).await? {
        return Err(timetable_not_found());
    }
    if !is_live(tx, "category", &input.category_id).await? {
        return Err(category_not_found());
    }

    if !(1..=7).contains(&input.weekday) {
        return Err(
            AppError::validation("Thứ không hợp lệ", "invalid_weekday").with_field("weekday"),
        );
    }

    let start_min = parse_hhmm(&input.start).ok_or_else(|| {
        AppError::validation("Giờ bắt đầu không hợp lệ", "invalid_start").with_field("start")
    })?;
    let end_min = parse_hhmm(&input.end).ok_or_else(|| {
        AppError::validation("Giờ kết thúc không hợp lệ", "invalid_end").with_field("end")
    })?;
    let end_min = event_end_min(start_min, end_min);
    if end_min - start_min < 15 {
        return Err(AppError::validation(
            "Sự kiện phải kéo dài ít nhất 15 phút",
            "event_too_short",
        )
        .with_field("end"));
    }

    let note = clean_optional_text(input.note, 200, "note")?;

    let old_source: Option<EventSource> = match &input.id {
        Some(eid) => Some(
            sqlx::query_scalar(
                "SELECT source FROM event WHERE id = ? AND timetable_id = ? AND deleted_at IS NULL",
            )
            .bind(eid)
            .bind(&input.timetable_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or_else(event_not_found)?,
        ),
        None => None,
    };
    let source = match old_source {
        Some(EventSource::Roadmap) => EventSource::Roadmap,
        _ => EventSource::Manual,
    };

    let mut fixed_conflicts = Vec::new();
    let mut displaced_roadmap: Vec<(String, String)> = Vec::new();
    for ev in fetch_events_for_timetable(tx, &input.timetable_id).await? {
        let Some(taken) = ev.span().filter(|_| input.id.as_ref() != Some(&ev.id)) else {
            continue;
        };
        if shared_minutes((input.weekday, start_min, end_min), taken) == 0 {
            continue;
        }
        if ev.source == EventSource::Roadmap && source != EventSource::Roadmap {
            displaced_roadmap.extend(ev.roadmap_item_id.map(|item| (ev.id, item)));
        } else {
            fixed_conflicts.push((ev.id, ev.category_id, taken));
        }
    }

    if let Some((_, category_id, (_, start, end))) = fixed_conflicts.first() {
        let name: Option<String> = sqlx::query_scalar("SELECT name FROM category WHERE id = ?")
            .bind(category_id)
            .fetch_optional(&mut **tx)
            .await?;
        let message = format!(
            "Trùng giờ với {} {}–{}",
            name.as_deref().unwrap_or("Sự kiện"),
            format_hhmm(*start),
            format_hhmm(*end)
        );
        let ids = fixed_conflicts.into_iter().map(|c| c.0).collect();
        return Err(AppError::conflict(message, "event_overlap").with_conflicts(ids));
    }

    let now_ms = plat.clock.now_ms();
    let mut affected_rm_items: Vec<String> = Vec::new();
    for (ev_id, rm_id) in displaced_roadmap {
        delete_row(tx, "event", &ev_id, now_ms).await?;
        if !affected_rm_items.contains(&rm_id) {
            affected_rm_items.push(rm_id);
        }
    }

    let mut cells = vec![
        ("category_id", json!(input.category_id)),
        ("weekday", json!(input.weekday)),
        ("start_min", json!(start_min)),
        ("end_min", json!(end_min)),
        ("note", json!(note)),
        ("source", json!(source)),
        ("needs_review", json!(false)),
    ];
    let saved_id = match input.id {
        Some(eid) => {
            update_row(tx, "event", &eid, now_ms, &cells).await?;
            eid
        }
        None => {
            let new_id = plat.random.new_uuid_v7(now_ms);
            cells.push(("timetable_id", json!(input.timetable_id)));
            cells.push(("roadmap_item_id", json!(null)));
            insert_row(tx, "event", &new_id, now_ms, &cells).await?;
            new_id
        }
    };

    let mut moved = Vec::new();
    for rm_id in affected_rm_items {
        moved.push(roadmap::place_item_in_timetable(tx, &rm_id, &input.timetable_id, plat).await?);
    }

    let events = load_events(tx, &input.timetable_id).await?;
    let event = events.into_iter().find(|e| e.id == saved_id).unwrap();
    Ok(EventSaveResponse { event, moved })
}

pub async fn delete_event(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<()> {
    if !is_live(tx, "event", id).await? {
        return Err(event_not_found());
    }
    delete_row(tx, "event", id, plat.clock.now_ms()).await
}

pub async fn week_view(
    tx: &mut Transaction<'_, Sqlite>,
    plat: &Platform,
) -> AppResult<WeekViewResponse> {
    let timetable = list_timetables(tx).await?.into_iter().find(|t| t.is_active).ok_or_else(|| {
        AppError::not_found("Chưa có thời khóa biểu nào đang dùng", "no_active_timetable")
    })?;

    let today = plat.clock.today();
    let week_start = today - chrono::Duration::days(i64::from(today.weekday().num_days_from_monday()));
    Ok(WeekViewResponse {
        week_start: week_start.format("%Y-%m-%d").to_string(),
        today: today.format("%Y-%m-%d").to_string(),
        events: load_events(tx, &timetable.id).await?,
        categories: list_categories(tx).await?,
        timetable,
    })
}
