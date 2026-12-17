use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use crate::db::{device_id, make_stamp, next_local_seq, stamp_map, update_stamp_map};
use crate::error::{AppError, AppResult};
use crate::platform::Platform;
use crate::settings;
use crate::timetable::{
    self, belongs_to_night, day_part_ranges, fetch_events_for_timetable,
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

    // Pick least-used color among 1..=9 (BR-12)
    let mut counts = [0usize; 10];
    for c in &cats {
        if (1..=9).contains(&c.color) {
            counts[c.color as usize] += 1;
        }
    }
    let mut best_color = 1_i64;
    let mut best_count = usize::MAX;
    for color in 1..=9 {
        if counts[color] < best_count {
            best_count = counts[color];
            best_color = color as i64;
        }
    }

    // Category name is max 100 chars; truncate cleanly on char boundary if item title > 100
    let cat_name: String = title.chars().take(100).collect();
    let created = timetable::save_category(tx, None, &cat_name, best_color, plat).await?;
    Ok(created.id)
}

pub async fn compute_figures(
    tx: &mut Transaction<'_, Sqlite>,
    timetable_id: Option<&str>,
    night_enabled: bool,
) -> AppResult<TimeFigures> {
    let mut per_day_total = 0_i64;
    for (_, ps, pe, enabled) in day_part_ranges(night_enabled) {
        if enabled {
            per_day_total += pe - ps;
        }
    }
    let total_min = per_day_total * 7;

    let mut fixed_min = 0_i64;
    let mut roadmap_min = 0_i64;

    if let Some(tid) = timetable_id {
        let rows = fetch_events_for_timetable(tx, tid).await?;
        for r in rows {
            let (Some(s), Some(e)) = (r.4, r.5) else {
                continue;
            };
            if e <= s {
                continue;
            }
            if !night_enabled && belongs_to_night(s, e) {
                continue;
            }
            let dur = e - s;
            if r.7 == "roadmap" {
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
        .filter_map(|(eid, wd, s, e)| Some(Slot {
            event_id: eid,
            weekday: wd?,
            start: format_hhmm(s?),
            end: format_hhmm(e?),
        }))
        .collect())
}

pub async fn place_item_in_timetable(
    tx: &mut Transaction<'_, Sqlite>,
    item_id: &str,
    timetable_id: &str,
    plat: &Platform,
) -> AppResult<Placement> {
    let item_row: Option<(String, String, i64, i64, String)> = sqlx::query_as(
        "SELECT id, title, priority, session_minutes, category_id FROM roadmap_item WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(item_id)
    .fetch_optional(&mut **tx)
    .await?;

    let (id, title, priority, session_minutes, category_id) = item_row.ok_or_else(|| {
        AppError::not_found("Không tìm thấy việc dài hạn này", "roadmap_item_not_found")
    })?;

    let s = settings::load_settings(tx).await?;
    let existing_slots = slots_for_item_in_timetable(tx, &id, timetable_id).await?;
    let current_count = existing_slots.len() as i64;
    if current_count >= priority {
        return Ok(Placement {
            roadmap_item_id: id,
            title,
            placed: Vec::new(),
            missing: 0,
        });
    }

    let mut needed = priority - current_count;
    let mut used_weekdays: HashSet<i64> = existing_slots.iter().map(|sl| sl.weekday).collect();
    let mut occupied: Vec<(i64, i64, i64)> = fetch_events_for_timetable(tx, timetable_id)
        .await?
        .into_iter()
        .filter_map(|r| Some((r.3?, r.4?, r.5?)))
        .collect();

    let enabled_parts: Vec<(i64, i64)> = day_part_ranges(s.night_enabled)
        .into_iter()
        .filter(|(_, _, _, en)| *en)
        .map(|(_, ps, pe, _)| (ps, pe))
        .collect();

    let mut newly_placed = Vec::new();
    let now_ms = plat.clock.now_ms();
    let dev_id = device_id(tx).await?;

    while needed > 0 {
        let mut all_candidates: Vec<(i64, i64, i64)> = Vec::new();
        for wd in 1..=7_i64 {
            for &(ps, pe) in &enabled_parts {
                let mut start = ps;
                while start + session_minutes <= pe {
                    let end = start + session_minutes;
                    let overlaps = occupied
                        .iter()
                        .any(|&(owd, os, oe)| owd == wd && start < oe && os < end);
                    if !overlaps {
                        all_candidates.push((wd, start, end));
                    }
                    start += 15;
                }
            }
        }

        if all_candidates.is_empty() {
            break;
        }

        let preferred: Vec<(i64, i64, i64)> = all_candidates
            .iter()
            .copied()
            .filter(|(wd, _, _)| !used_weekdays.contains(wd))
            .collect();

        let pool = if preferred.is_empty() {
            &all_candidates
        } else {
            &preferred
        };

        let pick_idx = plat.random.gen_range_usize(pool.len());
        let (wd, start_min, end_min) = pool[pick_idx];

        let ev_id = plat.random.new_uuid_v7(now_ms);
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
             VALUES (?, ?, ?, ?, NULL, ?, ?, ?, ?, ?, ?, ?, NULL, 'roadmap', ?, 0)",
        )
        .bind(&ev_id)
        .bind(now_ms)
        .bind(now_ms)
        .bind(&dev_id)
        .bind(&versions)
        .bind(seq)
        .bind(timetable_id)
        .bind(&category_id)
        .bind(wd)
        .bind(start_min)
        .bind(end_min)
        .bind(&id)
        .execute(&mut **tx)
        .await?;

        occupied.push((wd, start_min, end_min));
        used_weekdays.insert(wd);
        newly_placed.push(Slot {
            event_id: ev_id,
            weekday: wd,
            start: format_hhmm(start_min),
            end: format_hhmm(end_min),
        });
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
    // Higher priority first, then older created_at first (BR-12)
    let items: Vec<(String,)> = sqlx::query_as(
        "SELECT id FROM roadmap_item WHERE deleted_at IS NULL ORDER BY priority DESC, created_at ASC, id ASC",
    )
    .fetch_all(&mut **tx)
    .await?;

    let mut placements = Vec::new();
    for (id,) in items {
        let p = place_item_in_timetable(tx, &id, timetable_id, plat).await?;
        if !p.placed.is_empty() || p.missing > 0 {
            placements.push(p);
        }
    }
    Ok(placements)
}

pub async fn list_roadmap(tx: &mut Transaction<'_, Sqlite>) -> AppResult<RoadmapListResponse> {
    let active_id = settings::get_active_timetable_id(tx).await?;
    let s = settings::load_settings(tx).await?;
    let rows: Vec<(String, String, i64, i64, String)> = sqlx::query_as(
        "SELECT id, title, priority, session_minutes, category_id
         FROM roadmap_item WHERE deleted_at IS NULL
         ORDER BY priority DESC, created_at ASC, id ASC",
    )
    .fetch_all(&mut **tx)
    .await?;

    let mut items = Vec::with_capacity(rows.len());
    for (id, title, priority, session_minutes, category_id) in rows {
        let slots = match active_id.as_deref() {
            Some(tid) => slots_for_item_in_timetable(tx, &id, tid).await?,
            None => Vec::new(),
        };
        let missing = (priority - slots.len() as i64).max(0);
        items.push(RoadmapItem {
            id,
            title,
            priority,
            session_minutes,
            category_id,
            slots,
            missing,
        });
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
    // Ensure active timetable exists (UC-12 E3)
    let active_id = match settings::get_active_timetable_id(tx).await? {
        Some(tid) => {
            let exists: Option<(String,)> = sqlx::query_as(
                "SELECT id FROM timetable WHERE id = ? AND deleted_at IS NULL",
            )
            .bind(&tid)
            .fetch_optional(&mut **tx)
            .await?;
            if exists.is_some() {
                tid
            } else {
                let tt = timetable::create_timetable(tx, None, plat).await?;
                settings::set_active_timetable_id(tx, Some(&tt.id), now_ms).await?;
                tt.id
            }
        }
        None => {
            let tt = timetable::create_timetable(tx, None, plat).await?;
            settings::set_active_timetable_id(tx, Some(&tt.id), now_ms).await?;
            tt.id
        }
    };

    let dev_id = device_id(tx).await?;

    let (item_id, category_id, needs_re_place) = match id_opt {
        Some(eid) => {
            let row: Option<(String, i64, i64, String, String)> = sqlx::query_as(
                "SELECT title, priority, session_minutes, category_id, versions FROM roadmap_item WHERE id = ? AND deleted_at IS NULL",
            )
            .bind(eid)
            .fetch_optional(&mut **tx)
            .await?;
            let (_, old_prio, old_mins, cat_id, versions) = row.ok_or_else(|| {
                AppError::not_found("Không tìm thấy việc dài hạn này", "roadmap_item_not_found")
            })?;

            let schedule_changed = old_prio != priority || old_mins != session_minutes;
            let seq = next_local_seq(tx).await?;
            let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
            let new_vers =
                update_stamp_map(&versions, &["title", "priority", "session_minutes"], &stamp);

            sqlx::query(
                "UPDATE roadmap_item SET title = ?, priority = ?, session_minutes = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
            )
            .bind(&cleaned)
            .bind(priority)
            .bind(session_minutes)
            .bind(now_ms)
            .bind(&dev_id)
            .bind(&new_vers)
            .bind(seq)
            .bind(eid)
            .execute(&mut **tx)
            .await?;

            if schedule_changed {
                let evs: Vec<(String, String)> = sqlx::query_as(
                    "SELECT id, versions FROM event WHERE timetable_id = ? AND roadmap_item_id = ? AND deleted_at IS NULL",
                )
                .bind(&active_id)
                .bind(eid)
                .fetch_all(&mut **tx)
                .await?;
                for (ev_id, ev_vers) in evs {
                    let eseq = next_local_seq(tx).await?;
                    let estamp = make_stamp(tx, now_ms, eseq, &dev_id).await?;
                    let enew = update_stamp_map(&ev_vers, &["deleted_at"], &estamp);
                    sqlx::query(
                        "UPDATE event SET deleted_at = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
                    )
                    .bind(now_ms)
                    .bind(now_ms)
                    .bind(&dev_id)
                    .bind(&enew)
                    .bind(eseq)
                    .bind(&ev_id)
                    .execute(&mut **tx)
                    .await?;
                }
            }

            (eid.to_string(), cat_id, schedule_changed)
        }
        None => {
            let new_id = plat.random.new_uuid_v7(now_ms);
            let cat_id = find_or_create_category_for_item(tx, &cleaned, plat).await?;
            let seq = next_local_seq(tx).await?;
            let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
            let versions = stamp_map(
                &["title", "priority", "session_minutes", "category_id"],
                &stamp,
            );

            sqlx::query(
                "INSERT INTO roadmap_item (id, created_at, updated_at, updated_by, deleted_at, versions, local_seq, title, priority, session_minutes, category_id)
                 VALUES (?, ?, ?, ?, NULL, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&new_id)
            .bind(now_ms)
            .bind(now_ms)
            .bind(&dev_id)
            .bind(&versions)
            .bind(seq)
            .bind(&cleaned)
            .bind(priority)
            .bind(session_minutes)
            .bind(&cat_id)
            .execute(&mut **tx)
            .await?;

            (new_id, cat_id, true)
        }
    };

    let placement = if needs_re_place {
        place_item_in_timetable(tx, &item_id, &active_id, plat).await?
    } else {
        let slots = slots_for_item_in_timetable(tx, &item_id, &active_id).await?;
        let missing = (priority - slots.len() as i64).max(0);
        Placement {
            roadmap_item_id: item_id.clone(),
            title: cleaned.clone(),
            placed: Vec::new(),
            missing,
        }
    };

    let slots = slots_for_item_in_timetable(tx, &item_id, &active_id).await?;
    let missing = (priority - slots.len() as i64).max(0);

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
    let exists: Option<(String,)> = sqlx::query_as(
        "SELECT id FROM roadmap_item WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    if exists.is_none() {
        return Err(AppError::not_found(
            "Không tìm thấy việc dài hạn này",
            "roadmap_item_not_found",
        ));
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
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT versions FROM roadmap_item WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    let (versions,) = row.ok_or_else(|| {
        AppError::not_found("Không tìm thấy việc dài hạn này", "roadmap_item_not_found")
    })?;

    let now_ms = plat.clock.now_ms();
    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let new_vers = update_stamp_map(&versions, &["deleted_at"], &stamp);

    sqlx::query(
        "UPDATE roadmap_item SET deleted_at = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
    )
    .bind(now_ms)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&new_vers)
    .bind(seq)
    .bind(id)
    .execute(&mut **tx)
    .await?;

    // Cascade delete to all events of this roadmap item across all timetables
    let evs: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, versions FROM event WHERE roadmap_item_id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;

    for (ev_id, ev_vers) in evs {
        let eseq = next_local_seq(tx).await?;
        let estamp = make_stamp(tx, now_ms, eseq, &dev_id).await?;
        let enew = update_stamp_map(&ev_vers, &["deleted_at"], &estamp);
        sqlx::query(
            "UPDATE event SET deleted_at = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
        )
        .bind(now_ms)
        .bind(now_ms)
        .bind(&dev_id)
        .bind(&enew)
        .bind(eseq)
        .bind(&ev_id)
        .execute(&mut **tx)
        .await?;
    }

    Ok(())
}
