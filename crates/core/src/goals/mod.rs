use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use crate::db::{delete_row, insert_row, is_live, update_row};
use crate::error::{AppError, AppResult};
use crate::platform::Platform;
use crate::tasks::{self, Task};
use crate::util::{clean_required_text, position_after};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
#[ts(export)]
pub enum GoalLevel {
    Year,
    Quarter,
    Week,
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

#[derive(sqlx::FromRow)]
struct GoalRow {
    id: String,
    level: GoalLevel,
    parent_id: Option<String>,
    title: String,
    achieved_at: Option<i64>,
}

async fn fetch_all_goals(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Vec<GoalRow>> {
    let rows = sqlx::query_as(
        "SELECT id, level, parent_id, title, achieved_at
         FROM goal
         WHERE deleted_at IS NULL
         ORDER BY CASE level WHEN 'year' THEN 0 WHEN 'quarter' THEN 1 ELSE 2 END, position ASC, id ASC",
    )
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows)
}

fn build_goal_dtos(rows: Vec<GoalRow>) -> Vec<Goal> {
    let year_of: HashMap<&str, &str> = rows
        .iter()
        .filter(|r| r.level == GoalLevel::Quarter)
        .filter_map(|r| Some((r.id.as_str(), r.parent_id.as_deref()?)))
        .collect();
    let mut week_counts: HashMap<String, (i64, i64)> = HashMap::new();
    for r in rows.iter().filter(|r| r.level == GoalLevel::Week) {
        let quarter = r.parent_id.as_deref();
        let year = quarter.and_then(|q| year_of.get(q).copied());
        for id in quarter.into_iter().chain(year) {
            let (total, achieved) = week_counts.entry(id.to_string()).or_default();
            *total += 1;
            *achieved += i64::from(r.achieved_at.is_some());
        }
    }

    rows.into_iter()
        .map(|r| {
            let (week_total, week_achieved) = match r.level {
                GoalLevel::Week => (0, 0),
                _ => week_counts.get(&r.id).copied().unwrap_or_default(),
            };
            let progress_percent = (week_total > 0)
                .then(|| ((week_achieved as f64 / week_total as f64) * 100.0).round() as i64);
            Goal {
                id: r.id,
                parent_id: r.parent_id,
                level: r.level,
                title: r.title,
                achieved: r.achieved_at.is_some(),
                week_total,
                week_achieved,
                progress_percent,
            }
        })
        .collect()
}

pub async fn tree(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Vec<Goal>> {
    Ok(build_goal_dtos(fetch_all_goals(tx).await?))
}

async fn goal(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<Goal> {
    Ok(tree(tx).await?.into_iter().find(|g| g.id == id).unwrap())
}

async fn level_of(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<Option<GoalLevel>> {
    Ok(sqlx::query_scalar("SELECT level FROM goal WHERE id = ? AND deleted_at IS NULL")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?)
}

fn goal_not_found() -> AppError {
    AppError::not_found("Không tìm thấy mục tiêu này", "goal_not_found")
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

    let parent_rule = match level {
        GoalLevel::Year => None,
        GoalLevel::Quarter => Some((
            GoalLevel::Year,
            "Mục tiêu 3 tháng phải thuộc một mục tiêu 1 năm",
            "Mục tiêu 3 tháng phải thuộc mục tiêu 1 năm",
        )),
        GoalLevel::Week => Some((
            GoalLevel::Quarter,
            "Mục tiêu tuần phải thuộc một mục tiêu 3 tháng",
            "Mục tiêu tuần phải thuộc mục tiêu 3 tháng",
        )),
    };
    let refused = |message: &str, reason: &str| {
        Err(AppError::validation(message, reason).with_field("parent_id"))
    };
    match (parent_rule, parent_id) {
        (None, None) => {}
        (None, Some(_)) => {
            return refused("Mục tiêu 1 năm không có mục tiêu cha", "invalid_parent_level");
        }
        (Some((_, required, _)), None) => return refused(required, "parent_required"),
        (Some((parent_level, _, wrong_level)), Some(pid)) => {
            let found = level_of(tx, pid).await?.ok_or_else(|| {
                AppError::not_found("Không tìm thấy mục tiêu cha", "parent_goal_not_found")
            })?;
            if found != parent_level {
                return refused(wrong_level, "invalid_parent_level");
            }
        }
    }

    let now_ms = plat.clock.now_ms();
    let saved_id = match id_opt {
        Some(eid) => {
            if level_of(tx, eid).await?.ok_or_else(goal_not_found)? != level {
                return Err(AppError::validation(
                    "Không thể đổi tầng của mục tiêu đã tạo",
                    "cannot_change_level",
                )
                .with_field("level"));
            }
            let cells = [("parent_id", json!(parent_id)), ("title", json!(cleaned))];
            update_row(tx, "goal", eid, now_ms, &cells).await?;
            eid.to_string()
        }
        None => {
            let last_pos: Option<String> = sqlx::query_scalar(
                "SELECT position FROM goal WHERE deleted_at IS NULL AND parent_id IS ? ORDER BY position DESC, id DESC LIMIT 1",
            )
            .bind(parent_id)
            .fetch_optional(&mut **tx)
            .await?;
            let new_id = plat.random.new_uuid_v7(now_ms);
            let cells = [
                ("level", json!(level)),
                ("parent_id", json!(parent_id)),
                ("title", json!(cleaned)),
                ("position", json!(position_after(last_pos.as_deref()))),
            ];
            insert_row(tx, "goal", &new_id, now_ms, &cells).await?;
            new_id
        }
    };
    goal(tx, &saved_id).await
}

pub async fn set_achieved(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    achieved: bool,
    plat: &Platform,
) -> AppResult<Goal> {
    if !is_live(tx, "goal", id).await? {
        return Err(goal_not_found());
    }
    let now_ms = plat.clock.now_ms();
    let achieved_at = achieved.then_some(now_ms);
    update_row(tx, "goal", id, now_ms, &[("achieved_at", json!(achieved_at))]).await?;
    goal(tx, id).await
}

pub async fn delete_goal(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    confirmed_count: i64,
    plat: &Platform,
) -> AppResult<i64> {
    let rows = fetch_all_goals(tx).await?;
    if !rows.iter().any(|r| r.id == id) {
        return Err(goal_not_found());
    }

    let mut to_delete = vec![id.to_string()];
    let mut idx = 0;
    while idx < to_delete.len() {
        let cur = to_delete[idx].clone();
        let children = rows.iter().filter(|r| r.parent_id.as_ref() == Some(&cur));
        to_delete.extend(children.map(|r| r.id.clone()));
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
    for gid in &to_delete {
        delete_row(tx, "goal", gid, now_ms).await?;
    }
    Ok(actual_count)
}

pub async fn to_task(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<Task> {
    let title: String = sqlx::query_scalar("SELECT title FROM goal WHERE id = ? AND deleted_at IS NULL")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(goal_not_found)?;

    let open_task: Option<String> = sqlx::query_scalar(
        "SELECT id FROM task WHERE source_goal_id = ? AND deleted_at IS NULL AND completed_at IS NULL LIMIT 1",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    if open_task.is_some() {
        return Err(AppError::conflict(
            "Việc này đã có ở Actually Output",
            "goal_task_already_exists",
        ));
    }

    tasks::create(tx, &title, Some(id), plat).await
}
