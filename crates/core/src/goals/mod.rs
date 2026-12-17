use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use crate::db::{device_id, make_stamp, next_local_seq, stamp_map, update_stamp_map};
use crate::error::{AppError, AppResult};
use crate::platform::Platform;
use crate::tasks::{self, Task};
use crate::util::{clean_required_text, position_after};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum GoalLevel {
    Year,
    Quarter,
    Week,
}

impl GoalLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Year => "year",
            Self::Quarter => "quarter",
            Self::Week => "week",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "year" => Some(Self::Year),
            "quarter" => Some(Self::Quarter),
            "week" => Some(Self::Week),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Goal {
    pub id: String,
    pub parent_id: Option<String>,
    pub level: GoalLevel,
    pub title: String,
    pub achieved: bool,
    pub week_total: i64,
    pub week_achieved: i64,
    pub progress_percent: Option<i64>,
}

type GoalDbRow = (
    String,
    String,
    Option<String>,
    String,
    Option<i64>,
    String,
    String,
);

async fn fetch_all_goals(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Vec<GoalDbRow>> {
    let rows: Vec<GoalDbRow> = sqlx::query_as(
        "SELECT id, level, parent_id, title, achieved_at, position, versions
         FROM goal
         WHERE deleted_at IS NULL
         ORDER BY CASE level WHEN 'year' THEN 0 WHEN 'quarter' THEN 1 ELSE 2 END, position ASC, id ASC",
    )
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows)
}

fn build_goal_dtos(rows: &[GoalDbRow]) -> Vec<Goal> {
    let mut week_counts: HashMap<&str, (i64, i64)> = HashMap::new();
    let mut quarter_to_year: HashMap<&str, &str> = HashMap::new();

    for r in rows {
        if r.1 == "quarter" {
            if let Some(ref pid) = r.2 {
                quarter_to_year.insert(r.0.as_str(), pid.as_str());
            }
        }
    }

    for r in rows {
        if r.1 == "week" {
            if let Some(ref qid) = r.2 {
                let entry = week_counts.entry(qid.as_str()).or_insert((0, 0));
                entry.0 += 1;
                if r.4.is_some() {
                    entry.1 += 1;
                }
                if let Some(&yid) = quarter_to_year.get(qid.as_str()) {
                    let yentry = week_counts.entry(yid).or_insert((0, 0));
                    yentry.0 += 1;
                    if r.4.is_some() {
                        yentry.1 += 1;
                    }
                }
            }
        }
    }

    rows.iter()
        .map(|r| {
            let level = GoalLevel::from_str(&r.1).unwrap_or(GoalLevel::Year);
            let (week_total, week_achieved) = if level == GoalLevel::Week {
                (0, 0)
            } else {
                week_counts.get(r.0.as_str()).copied().unwrap_or((0, 0))
            };
            let progress_percent = if week_total > 0 {
                Some(((week_achieved as f64 / week_total as f64) * 100.0).round() as i64)
            } else {
                None
            };
            Goal {
                id: r.0.clone(),
                parent_id: r.2.clone(),
                level,
                title: r.3.clone(),
                achieved: r.4.is_some(),
                week_total,
                week_achieved,
                progress_percent,
            }
        })
        .collect()
}

pub async fn tree(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Vec<Goal>> {
    let rows = fetch_all_goals(tx).await?;
    Ok(build_goal_dtos(&rows))
}

pub async fn save(
    tx: &mut Transaction<'_, Sqlite>,
    id_opt: Option<&str>,
    level: GoalLevel,
    parent_id: Option<&str>,
    title: &str,
    plat: &Platform,
) -> AppResult<Goal> {
    let cleaned = clean_required_text(title, 300, "title")?;

    // Validate level vs parent_id (P-08)
    match level {
        GoalLevel::Year => {
            if parent_id.is_some() {
                return Err(AppError::validation(
                    "Mục tiêu 1 năm không có mục tiêu cha",
                    "invalid_parent_level",
                )
                .with_field("parent_id"));
            }
        }
        GoalLevel::Quarter => {
            let pid = parent_id.ok_or_else(|| {
                AppError::validation(
                    "Mục tiêu 3 tháng phải thuộc một mục tiêu 1 năm",
                    "parent_required",
                )
                .with_field("parent_id")
            })?;
            let parent_lvl: Option<(String,)> = sqlx::query_as(
                "SELECT level FROM goal WHERE id = ? AND deleted_at IS NULL",
            )
            .bind(pid)
            .fetch_optional(&mut **tx)
            .await?;
            match parent_lvl {
                None => {
                    return Err(AppError::not_found(
                        "Không tìm thấy mục tiêu cha",
                        "parent_goal_not_found",
                    ));
                }
                Some((pl,)) if pl != "year" => {
                    return Err(AppError::validation(
                        "Mục tiêu 3 tháng phải thuộc mục tiêu 1 năm",
                        "invalid_parent_level",
                    )
                    .with_field("parent_id"));
                }
                _ => {}
            }
        }
        GoalLevel::Week => {
            let pid = parent_id.ok_or_else(|| {
                AppError::validation(
                    "Mục tiêu tuần phải thuộc một mục tiêu 3 tháng",
                    "parent_required",
                )
                .with_field("parent_id")
            })?;
            let parent_lvl: Option<(String,)> = sqlx::query_as(
                "SELECT level FROM goal WHERE id = ? AND deleted_at IS NULL",
            )
            .bind(pid)
            .fetch_optional(&mut **tx)
            .await?;
            match parent_lvl {
                None => {
                    return Err(AppError::not_found(
                        "Không tìm thấy mục tiêu cha",
                        "parent_goal_not_found",
                    ));
                }
                Some((pl,)) if pl != "quarter" => {
                    return Err(AppError::validation(
                        "Mục tiêu tuần phải thuộc mục tiêu 3 tháng",
                        "invalid_parent_level",
                    )
                    .with_field("parent_id"));
                }
                _ => {}
            }
        }
    }

    let now_ms = plat.clock.now_ms();
    let dev_id = device_id(tx).await?;

    let saved_id = match id_opt {
        Some(eid) => {
            let existing: Option<(String, String)> = sqlx::query_as(
                "SELECT level, versions FROM goal WHERE id = ? AND deleted_at IS NULL",
            )
            .bind(eid)
            .fetch_optional(&mut **tx)
            .await?;
            let (old_lvl, versions) = existing.ok_or_else(|| {
                AppError::not_found("Không tìm thấy mục tiêu này", "goal_not_found")
            })?;
            if old_lvl != level.as_str() {
                return Err(AppError::validation(
                    "Không thể đổi tầng của mục tiêu đã tạo",
                    "cannot_change_level",
                )
                .with_field("level"));
            }
            let seq = next_local_seq(tx).await?;
            let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
            let new_vers = update_stamp_map(&versions, &["parent_id", "title"], &stamp);
            sqlx::query(
                "UPDATE goal SET parent_id = ?, title = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
            )
            .bind(parent_id)
            .bind(&cleaned)
            .bind(now_ms)
            .bind(&dev_id)
            .bind(&new_vers)
            .bind(seq)
            .bind(eid)
            .execute(&mut **tx)
            .await?;
            eid.to_string()
        }
        None => {
            let last_pos: Option<(String,)> = if let Some(pid) = parent_id {
                sqlx::query_as(
                    "SELECT position FROM goal WHERE deleted_at IS NULL AND parent_id = ? ORDER BY position DESC, id DESC LIMIT 1",
                )
                .bind(pid)
                .fetch_optional(&mut **tx)
                .await?
            } else {
                sqlx::query_as(
                    "SELECT position FROM goal WHERE deleted_at IS NULL AND parent_id IS NULL ORDER BY position DESC, id DESC LIMIT 1",
                )
                .fetch_optional(&mut **tx)
                .await?
            };
            let pos = position_after(last_pos.as_ref().map(|r| r.0.as_str()));
            let new_id = plat.random.new_uuid_v7(now_ms);
            let seq = next_local_seq(tx).await?;
            let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
            let versions = stamp_map(&["level", "parent_id", "title", "position"], &stamp);

            sqlx::query(
                "INSERT INTO goal (id, created_at, updated_at, updated_by, deleted_at, versions, local_seq, level, parent_id, title, achieved_at, position)
                 VALUES (?, ?, ?, ?, NULL, ?, ?, ?, ?, ?, NULL, ?)",
            )
            .bind(&new_id)
            .bind(now_ms)
            .bind(now_ms)
            .bind(&dev_id)
            .bind(&versions)
            .bind(seq)
            .bind(level.as_str())
            .bind(parent_id)
            .bind(&cleaned)
            .bind(&pos)
            .execute(&mut **tx)
            .await?;
            new_id
        }
    };

    let all = tree(tx).await?;
    Ok(all.into_iter().find(|g| g.id == saved_id).unwrap())
}

pub async fn set_achieved(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    achieved: bool,
    plat: &Platform,
) -> AppResult<Goal> {
    let existing: Option<(String,)> = sqlx::query_as(
        "SELECT versions FROM goal WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    let (versions,) = existing.ok_or_else(|| {
        AppError::not_found("Không tìm thấy mục tiêu này", "goal_not_found")
    })?;

    let now_ms = plat.clock.now_ms();
    let achieved_at = if achieved { Some(now_ms) } else { None };
    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let new_vers = update_stamp_map(&versions, &["achieved_at"], &stamp);

    sqlx::query(
        "UPDATE goal SET achieved_at = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
    )
    .bind(achieved_at)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&new_vers)
    .bind(seq)
    .bind(id)
    .execute(&mut **tx)
    .await?;

    let all = tree(tx).await?;
    Ok(all.into_iter().find(|g| g.id == id).unwrap())
}

pub async fn delete_goal(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    confirmed_count: i64,
    plat: &Platform,
) -> AppResult<i64> {
    let rows = fetch_all_goals(tx).await?;
    if !rows.iter().any(|r| r.0 == id) {
        return Err(AppError::not_found(
            "Không tìm thấy mục tiêu này",
            "goal_not_found",
        ));
    }

    // BFS subtree
    let mut to_delete = vec![id.to_string()];
    let mut idx = 0;
    while idx < to_delete.len() {
        let cur = to_delete[idx].clone();
        for r in &rows {
            if r.2.as_deref() == Some(cur.as_str()) {
                to_delete.push(r.0.clone());
            }
        }
        idx += 1;
    }

    let actual_count = to_delete.len() as i64;
    if confirmed_count != actual_count {
        return Err(AppError::conflict(
            format!("Số mục tiêu con đã thay đổi (hiện có {actual_count} mục)"),
            "goal_subtree_count_mismatch",
        )
        .with_count(actual_count));
    }

    let now_ms = plat.clock.now_ms();
    let dev_id = device_id(tx).await?;
    for gid in &to_delete {
        let versions = &rows.iter().find(|r| r.0 == *gid).unwrap().6;
        let seq = next_local_seq(tx).await?;
        let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
        let new_vers = update_stamp_map(versions, &["deleted_at"], &stamp);
        sqlx::query(
            "UPDATE goal SET deleted_at = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
        )
        .bind(now_ms)
        .bind(now_ms)
        .bind(&dev_id)
        .bind(&new_vers)
        .bind(seq)
        .bind(gid)
        .execute(&mut **tx)
        .await?;
    }

    Ok(actual_count)
}

pub async fn to_task(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<Task> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT title, level FROM goal WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    let (title, _level) = row.ok_or_else(|| {
        AppError::not_found("Không tìm thấy mục tiêu này", "goal_not_found")
    })?;

    let existing: Option<(String,)> = sqlx::query_as(
        "SELECT id FROM task WHERE source_goal_id = ? AND deleted_at IS NULL AND completed_at IS NULL LIMIT 1",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;

    if existing.is_some() {
        return Err(AppError::conflict(
            "Việc này đã có ở Actually Output",
            "goal_task_already_exists",
        ));
    }

    tasks::create(tx, &title, Some(id), plat).await
}
