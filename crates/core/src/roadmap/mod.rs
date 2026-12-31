use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use crate::db::{delete_row, insert_row, is_live, update_row};
use crate::error::{AppError, AppResult};
use crate::platform::Platform;
use crate::settings;
use crate::timetable::{
    self, day_part_ranges, fetch_events_for_timetable, on_calendar_day, shared_minutes, EventSource, WeekSpan,
};
use crate::util::{clean_required_text, format_hhmm};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Slot {
    pub event_id: String,
    pub weekday: i64,
    pub start: String,
    pub end: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Placement {
    pub roadmap_item_id: String,
    pub title: String,
    pub placed: Vec<Slot>,
    pub missing: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoadmapItem {
    pub id: String,
    pub title: String,
    pub priority: i64,
    pub session_minutes: i64,
    pub category_id: String,
    pub slots: Vec<Slot>,
    pub missing: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TimeFigures {
    pub total_min: i64,
    pub fixed_min: i64,
    pub roadmap_min: i64,
    pub free_min: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoadmapListResponse {
    pub items: Vec<RoadmapItem>,
    pub figures: TimeFigures,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoadmapSaveResponse {
    pub item: RoadmapItem,
    pub placement: Placement,
}

#[derive(sqlx::FromRow)]
struct ItemRow {
    id: String,
    title: String,
    priority: i64,
    session_minutes: i64,
    category_id: String,
}

fn item_not_found() -> AppError {
    AppError::not_found("Không tìm thấy việc dài hạn này", "roadmap_item_not_found")
}

async fn fetch_items(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Vec<ItemRow>> {
    let rows = sqlx::query_as(
        "SELECT * FROM roadmap_item WHERE deleted_at IS NULL ORDER BY priority DESC, created_at ASC, id ASC",
    )
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows)
}

async fn fetch_item(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<ItemRow> {
    sqlx::query_as("SELECT * FROM roadmap_item WHERE id = ? AND deleted_at IS NULL")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(item_not_found)
}

fn slot(event_id: String, (weekday, start, end): WeekSpan) -> Slot {
    Slot { event_id, weekday, start: format_hhmm(start), end: format_hhmm(end) }
}

fn missing_slots(priority: i64, slots: &[Slot]) -> i64 {
    (priority - slots.len() as i64).max(0)
}

pub async fn find_or_create_category_for_item(
    tx: &mut Transaction<'_, Sqlite>,
    title: &str,
    plat: &Platform,
) -> AppResult<String> {
    let cats = timetable::list_categories(tx).await?;
    let lower = title.to_lowercase();
    if let Some(c) = cats.iter().find(|c| c.name.to_lowercase() == lower) {
        return Ok(c.id.clone());
    }

    let best_color =
        (1..=9).min_by_key(|color| cats.iter().filter(|c| c.color == *color).count()).unwrap_or(1);
    let cat_name: String = title.chars().take(100).collect();
    let created = timetable::save_category(tx, None, &cat_name, best_color, plat).await?;
    Ok(created.id)
}

pub async fn compute_figures(
    tx: &mut Transaction<'_, Sqlite>,
    timetable_id: Option<&str>,
    night_enabled: bool,
) -> AppResult<TimeFigures> {
    let parts = day_part_ranges(night_enabled);
    let total_min = parts.iter().map(|(ps, pe)| pe - ps).sum::<i64>() * 7;

    let mut fixed_min = 0_i64;
    let mut roadmap_min = 0_i64;

    if let Some(tid) = timetable_id {
        for r in fetch_events_for_timetable(tx, tid).await? {
            let Some(span) = r.span() else { continue };
            let dur: i64 = (1..=7)
                .flat_map(|day| parts.iter().map(move |&(ps, pe)| (day, ps, pe)))
                .map(|part| shared_minutes(span, part))
                .sum();
            if r.source == EventSource::Roadmap {
                roadmap_min += dur;
            } else {
                fixed_min += dur;
            }
        }
    }

    let free_min = (total_min - fixed_min - roadmap_min).max(0);
    Ok(TimeFigures {
        total_min,
        fixed_min,
        roadmap_min,
        free_min,
    })
}

async fn slots_for_item_in_timetable(
    tx: &mut Transaction<'_, Sqlite>,
    item_id: &str,
    timetable_id: &str,
) -> AppResult<Vec<Slot>> {
    let rows: Vec<(String, Option<i64>, Option<i64>, Option<i64>)> = sqlx::query_as(
        "SELECT id, weekday, start_min, end_min FROM event
         WHERE timetable_id = ? AND roadmap_item_id = ? AND deleted_at IS NULL
         ORDER BY weekday ASC, start_min ASC, id ASC",
    )
    .bind(timetable_id)
    .bind(item_id)
    .fetch_all(&mut **tx)
    .await?;

    Ok(rows
        .into_iter()
        .filter_map(|(id, wd, s, e)| Some(slot(id, on_calendar_day((wd?, s?, e?)))))
        .collect())
}

pub async fn place_item_in_timetable(
    tx: &mut Transaction<'_, Sqlite>,
    item_id: &str,
    timetable_id: &str,
    plat: &Platform,
) -> AppResult<Placement> {
    let ItemRow { id, title, priority, session_minutes, category_id } = fetch_item(tx, item_id).await?;

    let s = settings::load_settings(tx).await?;
    let existing_slots = slots_for_item_in_timetable(tx, &id, timetable_id).await?;
    let mut needed = missing_slots(priority, &existing_slots);
    let mut used_weekdays: HashSet<i64> = existing_slots.iter().map(|sl| sl.weekday).collect();
    let mut occupied: Vec<WeekSpan> =
        fetch_events_for_timetable(tx, timetable_id).await?.iter().filter_map(|r| r.span()).collect();

    let enabled_parts = day_part_ranges(s.night_enabled);
    let mut newly_placed = Vec::new();
    let now_ms = plat.clock.now_ms();

    while needed > 0 {
        let mut all_candidates: Vec<WeekSpan> = Vec::new();
        for wd in 1..=7_i64 {
            for &(ps, pe) in &enabled_parts {
                let mut start = ps;
                while start + session_minutes <= pe {
                    let span = on_calendar_day((wd, start, start + session_minutes));
                    if occupied.iter().all(|&taken| shared_minutes(span, taken) == 0) {
                        all_candidates.push(span);
                    }
                    start += 15;
                }
            }
        }

        if all_candidates.is_empty() {
            break;
        }

        let preferred: Vec<WeekSpan> = all_candidates
            .iter()
            .copied()
            .filter(|(wd, _, _)| !used_weekdays.contains(wd))
            .collect();

        let pool = if preferred.is_empty() {
            &all_candidates
        } else {
            &preferred
        };

        let span = pool[plat.random.gen_range_usize(pool.len())];
        let (wd, start_min, end_min) = span;

        let ev_id = plat.random.new_uuid_v7(now_ms);
        let cells = [
            ("timetable_id", json!(timetable_id)),
            ("category_id", json!(category_id)),
            ("weekday", json!(wd)),
            ("start_min", json!(start_min)),
            ("end_min", json!(end_min)),
            ("note", json!(null)),
            ("source", json!(EventSource::Roadmap)),
            ("roadmap_item_id", json!(id)),
            ("needs_review", json!(false)),
        ];
        insert_row(tx, "event", &ev_id, now_ms, &cells).await?;

        occupied.push(span);
        used_weekdays.insert(wd);
        newly_placed.push(slot(ev_id, span));
        needed -= 1;
    }

    Ok(Placement {
        roadmap_item_id: id,
        title,
        placed: newly_placed,
        missing: needed,
    })
}

pub async fn place_all_missing_in_timetable(
    tx: &mut Transaction<'_, Sqlite>,
    timetable_id: &str,
    plat: &Platform,
) -> AppResult<Vec<Placement>> {
    let mut placements = Vec::new();
    for item in fetch_items(tx).await? {
        let p = place_item_in_timetable(tx, &item.id, timetable_id, plat).await?;
        if !p.placed.is_empty() || p.missing > 0 {
            placements.push(p);
        }
    }
    Ok(placements)
}

pub async fn list_roadmap(tx: &mut Transaction<'_, Sqlite>) -> AppResult<RoadmapListResponse> {
    let active_id = settings::get_active_timetable_id(tx).await?;
    let s = settings::load_settings(tx).await?;
    let mut items = Vec::new();
    for ItemRow { id, title, priority, session_minutes, category_id } in fetch_items(tx).await? {
        let slots = match active_id.as_deref() {
            Some(tid) => slots_for_item_in_timetable(tx, &id, tid).await?,
            None => Vec::new(),
        };
        let missing = missing_slots(priority, &slots);
        items.push(RoadmapItem { id, title, priority, session_minutes, category_id, slots, missing });
    }

    let figures = compute_figures(tx, active_id.as_deref(), s.night_enabled).await?;
    Ok(RoadmapListResponse { items, figures })
}

pub async fn save_roadmap(
    tx: &mut Transaction<'_, Sqlite>,
    id_opt: Option<&str>,
    title: &str,
    priority: i64,
    session_minutes: i64,
    plat: &Platform,
) -> AppResult<RoadmapSaveResponse> {
    let cleaned = clean_required_text(title, 200, "title")?;
    if !(1..=3).contains(&priority) {
        return Err(
            AppError::validation("Mức ưu tiên phải từ 1 đến 3", "invalid_priority")
                .with_field("priority"),
        );
    }
    if !(30..=240).contains(&session_minutes) || session_minutes % 15 != 0 {
        return Err(AppError::validation(
            "Thời lượng mỗi buổi phải từ 30 đến 240 phút và chia hết cho 15",
            "invalid_session_minutes",
        )
        .with_field("session_minutes"));
    }

    let now_ms = plat.clock.now_ms();
    let active_id = match settings::get_active_timetable_id(tx).await? {
        Some(tid) if is_live(tx, "timetable", &tid).await? => tid,
        _ => {
            let tt = timetable::create_timetable(tx, None, plat).await?;
            settings::set_active_timetable_id(tx, Some(&tt.id), now_ms).await?;
            tt.id
        }
    };

    let mut cells = vec![
        ("title", json!(cleaned)),
        ("priority", json!(priority)),
        ("session_minutes", json!(session_minutes)),
    ];
    let (item_id, category_id, needs_re_place) = match id_opt {
        Some(eid) => {
            let old = fetch_item(tx, eid).await?;
            update_row(tx, "roadmap_item", eid, now_ms, &cells).await?;

            let schedule_changed = old.priority != priority || old.session_minutes != session_minutes;
            if schedule_changed {
                for ev in fetch_events_for_timetable(tx, &active_id).await? {
                    if ev.roadmap_item_id.as_deref() == Some(eid) {
                        delete_row(tx, "event", &ev.id, now_ms).await?;
                    }
                }
            }
            (old.id, old.category_id, schedule_changed)
        }
        None => {
            let new_id = plat.random.new_uuid_v7(now_ms);
            let cat_id = find_or_create_category_for_item(tx, &cleaned, plat).await?;
            cells.push(("category_id", json!(cat_id)));
            insert_row(tx, "roadmap_item", &new_id, now_ms, &cells).await?;
            (new_id, cat_id, true)
        }
    };

    let placed = if needs_re_place {
        Some(place_item_in_timetable(tx, &item_id, &active_id, plat).await?)
    } else {
        None
    };
    let slots = slots_for_item_in_timetable(tx, &item_id, &active_id).await?;
    let missing = missing_slots(priority, &slots);
    let placement = placed.unwrap_or_else(|| Placement {
        roadmap_item_id: item_id.clone(),
        title: cleaned.clone(),
        placed: Vec::new(),
        missing,
    });

    Ok(RoadmapSaveResponse {
        item: RoadmapItem {
            id: item_id,
            title: cleaned,
            priority,
            session_minutes,
            category_id,
            slots,
            missing,
        },
        placement,
    })
}

pub async fn place_roadmap(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<Placement> {
    if !is_live(tx, "roadmap_item", id).await? {
        return Err(item_not_found());
    }

    let active_id = settings::get_active_timetable_id(tx)
        .await?
        .ok_or_else(|| {
            AppError::conflict(
                "Chưa có thời khóa biểu đang dùng để xếp lịch",
                "no_active_timetable",
            )
        })?;

    place_item_in_timetable(tx, id, &active_id, plat).await
}

pub async fn delete_roadmap(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<()> {
    if !is_live(tx, "roadmap_item", id).await? {
        return Err(item_not_found());
    }
    let now_ms = plat.clock.now_ms();
    delete_row(tx, "roadmap_item", id, now_ms).await?;
    timetable::delete_events_of(tx, "roadmap_item_id", id, now_ms).await
}
