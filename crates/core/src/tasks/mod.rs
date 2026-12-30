use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use crate::db::{device_id, make_stamp, next_local_seq, stamp_map, update_stamp_map};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::penalties::{self, Penalty, PenaltyKind};
use crate::platform::Platform;
use crate::settings::{self, deserialize_double_option};
use crate::util::{
    clean_optional_text, clean_required_text, position_after, position_between, positions_for_insert,
};

pub const THREE_DAYS_MS: i64 = 72 * 3600 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Quadrant {
    Inbox,
    Deadline,
    Important,
    Minor,
    Delegated,
}

impl Quadrant {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Inbox => "inbox",
            Self::Deadline => "deadline",
            Self::Important => "important",
            Self::Minor => "minor",
            Self::Delegated => "delegated",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "inbox" => Some(Self::Inbox),
            "deadline" => Some(Self::Deadline),
            "important" => Some(Self::Important),
            "minor" => Some(Self::Minor),
            "delegated" => Some(Self::Delegated),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub quadrant: Quadrant,
    pub due_at: Option<i64>,
    pub link: Option<String>,
    pub note: Option<String>,
    pub reward: Option<String>,
    pub penalty: Option<String>,
    pub delegate_name: Option<String>,
    pub auto_pushed_from: Option<Quadrant>,
    pub overdue: bool,
    pub completed_at: Option<i64>,
    pub completed_from: Option<Quadrant>,
    pub source_goal_id: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct TaskPatch {
    #[serde(default)]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    #[ts(optional)]
    pub due_at: Option<Option<i64>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    #[ts(optional)]
    pub link: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    #[ts(optional)]
    pub note: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    #[ts(optional)]
    pub reward: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    #[ts(optional)]
    pub penalty: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    #[ts(optional)]
    pub delegate_name: Option<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TaskListResponse {
    pub inbox: Vec<Task>,
    pub deadline: Vec<Task>,
    pub important: Vec<Task>,
    pub minor: Vec<Task>,
    pub delegated: Vec<Task>,
    pub done: Vec<Task>,
    pub done_count: i64,
    pub done_next: Option<String>,
    pub pending_penalties: Vec<Penalty>,
}

type TaskDbRow = (
    String,
    String,
    String,
    Option<i64>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    String,
    Option<i64>,
    Option<String>,
    Option<String>,
    i64,
    String,
);

fn compute_overdue(quadrant: Quadrant, completed_at: Option<i64>, due_at: Option<i64>, now_ms: i64) -> bool {
    quadrant == Quadrant::Deadline
        && completed_at.is_none()
        && due_at.is_some_and(|d| now_ms > d)
}

/// The user refused the push to Deadline: `auto_pushed_from` then names the task's own board.
fn is_kept(quadrant: &str, auto_pushed_from: Option<&str>) -> bool {
    auto_pushed_from == Some(quadrant)
}

fn row_to_task(r: &TaskDbRow, now_ms: i64) -> Task {
    let quadrant = Quadrant::from_str(&r.2).unwrap_or(Quadrant::Inbox);
    let auto_pushed_from =
        r.9.as_deref().filter(|from| !is_kept(&r.2, Some(from))).and_then(Quadrant::from_str);
    let completed_from = r.12.as_deref().and_then(Quadrant::from_str);
    let overdue = compute_overdue(quadrant, r.11, r.3, now_ms);
    Task {
        id: r.0.clone(),
        title: r.1.clone(),
        quadrant,
        due_at: r.3,
        link: r.4.clone(),
        note: r.5.clone(),
        reward: r.6.clone(),
        penalty: r.7.clone(),
        delegate_name: r.8.clone(),
        auto_pushed_from,
        overdue,
        completed_at: r.11,
        completed_from,
        source_goal_id: r.13.clone(),
        created_at: r.14,
    }
}

async fn fetch_task_row(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<Option<TaskDbRow>> {
    let row: Option<TaskDbRow> = sqlx::query_as(
        "SELECT id, title, quadrant, due_at, link, note, reward, penalty, delegate_name, auto_pushed_from, position, completed_at, completed_from, source_goal_id, created_at, versions
         FROM task
         WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(row)
}

async fn next_position_in_quadrant(
    tx: &mut Transaction<'_, Sqlite>,
    quadrant: &str,
    after_id: Option<&str>,
) -> AppResult<String> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, position FROM task
         WHERE deleted_at IS NULL AND completed_at IS NULL AND quadrant = ?
         ORDER BY position ASC, id ASC",
    )
    .bind(quadrant)
    .fetch_all(&mut **tx)
    .await?;

    match after_id {
        None => {
            if let Some((_, first_pos)) = rows.first() {
                Ok(position_between(None, Some(first_pos)).unwrap_or_else(|| position_after(None)))
            } else {
                Ok(position_after(None))
            }
        }
        Some(target_id) => {
            if let Some(idx) = rows.iter().position(|(id, _)| id == target_id) {
                let prev = Some(rows[idx].1.as_str());
                let next = rows.get(idx + 1).map(|(_, p)| p.as_str());
                Ok(position_between(prev, next).unwrap_or_else(|| position_after(prev)))
            } else {
                let last = rows.last().map(|(_, p)| p.as_str());
                Ok(position_after(last))
            }
        }
    }
}

async fn append_position_in_quadrant(
    tx: &mut Transaction<'_, Sqlite>,
    quadrant: &str,
) -> AppResult<String> {
    let last: Option<(String,)> = sqlx::query_as(
        "SELECT position FROM task
         WHERE deleted_at IS NULL AND completed_at IS NULL AND quadrant = ?
         ORDER BY position DESC, id DESC LIMIT 1",
    )
    .bind(quadrant)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(position_after(last.as_ref().map(|r| r.0.as_str())))
}

pub async fn create(
    tx: &mut Transaction<'_, Sqlite>,
    title: &str,
    source_goal_id: Option<&str>,
    plat: &Platform,
) -> AppResult<Task> {
    let cleaned = clean_required_text(title, 200, "title")?;
    let now_ms = plat.clock.now_ms();
    let id = plat.random.new_uuid_v7(now_ms);
    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let pos = append_position_in_quadrant(tx, "inbox").await?;
    let versions = stamp_map(
        &[
            "title",
            "quadrant",
            "position",
            "source_goal_id",
        ],
        &stamp,
    );

    sqlx::query(
        "INSERT INTO task (id, created_at, updated_at, updated_by, deleted_at, versions, local_seq, title, quadrant, due_at, link, note, reward, penalty, delegate_name, auto_pushed_from, position, completed_at, completed_from, source_goal_id)
         VALUES (?, ?, ?, ?, NULL, ?, ?, ?, 'inbox', NULL, NULL, NULL, NULL, NULL, NULL, NULL, ?, NULL, NULL, ?)",
    )
    .bind(&id)
    .bind(now_ms)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&versions)
    .bind(seq)
    .bind(&cleaned)
    .bind(&pos)
    .bind(source_goal_id)
    .execute(&mut **tx)
    .await?;

    Ok(Task {
        id,
        title: cleaned,
        quadrant: Quadrant::Inbox,
        due_at: None,
        link: None,
        note: None,
        reward: None,
        penalty: None,
        delegate_name: None,
        auto_pushed_from: None,
        overdue: false,
        completed_at: None,
        completed_from: None,
        source_goal_id: source_goal_id.map(|s| s.to_string()),
        created_at: now_ms,
    })
}

pub async fn update(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    patch: TaskPatch,
    plat: &Platform,
) -> AppResult<(Task, Vec<Penalty>)> {
    let row = fetch_task_row(tx, id)
        .await?
        .ok_or_else(|| AppError::not_found("Không tìm thấy việc này", "task_not_found"))?;

    let now_ms = plat.clock.now_ms();
    let quadrant = Quadrant::from_str(&row.2).unwrap_or(Quadrant::Inbox);

    let mut title = row.1.clone();
    let mut due_at = row.3;
    let mut link = row.4.clone();
    let mut note = row.5.clone();
    let mut reward = row.6.clone();
    let mut penalty = row.7.clone();
    let mut delegate_name = row.8.clone();
    let mut auto_pushed_from = row.9.clone();
    let mut changed_fields: Vec<&str> = Vec::new();
    let mut due_changed = false;

    if let Some(t) = patch.title {
        title = clean_required_text(&t, 200, "title")?;
        changed_fields.push("title");
    }
    if let Some(d) = patch.due_at {
        if d != due_at {
            due_changed = true;
            if is_kept(&row.2, row.9.as_deref()) {
                auto_pushed_from = None;
                changed_fields.push("auto_pushed_from");
            }
        }
        due_at = d;
        changed_fields.push("due_at");
    }
    if let Some(l) = patch.link {
        link = clean_optional_text(l, 2000, "link")?;
        changed_fields.push("link");
    }
    if let Some(n) = patch.note {
        note = clean_optional_text(n, 10000, "note")?;
        changed_fields.push("note");
    }
    if let Some(r) = patch.reward {
        reward = clean_optional_text(r, 300, "reward")?;
        changed_fields.push("reward");
    }
    if let Some(p) = patch.penalty {
        penalty = clean_optional_text(p, 300, "penalty")?;
        changed_fields.push("penalty");
    }
    if let Some(dn) = patch.delegate_name {
        delegate_name = clean_optional_text(dn, 100, "delegate_name")?;
        changed_fields.push("delegate_name");
    }

    if (quadrant == Quadrant::Important || quadrant == Quadrant::Minor) && row.11.is_none() {
        match due_at {
            None => {
                return Err(AppError::validation(
                    "Ô này bắt buộc có hạn chót",
                    "due_required",
                )
                .with_field("due_at"));
            }
            Some(d) if due_changed && d <= now_ms => {
                return Err(AppError::validation(
                    "Hạn chót phải ở tương lai",
                    "due_in_past",
                )
                .with_field("due_at"));
            }
            _ => {}
        }
    }

    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let new_versions = update_stamp_map(&row.15, &changed_fields, &stamp);

    sqlx::query(
        "UPDATE task SET title = ?, due_at = ?, link = ?, note = ?, reward = ?, penalty = ?, delegate_name = ?, auto_pushed_from = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
    )
    .bind(&title)
    .bind(due_at)
    .bind(&link)
    .bind(&note)
    .bind(&reward)
    .bind(&penalty)
    .bind(&delegate_name)
    .bind(&auto_pushed_from)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&new_versions)
    .bind(seq)
    .bind(id)
    .execute(&mut **tx)
    .await?;

    let new_penalties = evaluate_rules(tx, plat).await?;
    let updated = fetch_task_row(tx, id).await?.unwrap();
    Ok((row_to_task(&updated, now_ms), new_penalties))
}

pub async fn move_task(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    target: Quadrant,
    due_at_input: Option<i64>,
    after_id: Option<&str>,
    plat: &Platform,
) -> AppResult<(Task, Vec<Penalty>)> {
    if target == Quadrant::Inbox {
        return Err(AppError::validation(
            "Không thể chuyển việc về cột nhập nhanh",
            "invalid_target_quadrant",
        )
        .with_field("quadrant"));
    }

    let row = fetch_task_row(tx, id)
        .await?
        .ok_or_else(|| AppError::not_found("Không tìm thấy việc này", "task_not_found"))?;

    if row.11.is_some() {
        return Err(AppError::conflict(
            "Việc đã xong, hãy dùng Hoàn lại để đưa về bảng",
            "task_already_completed",
        ));
    }

    let now_ms = plat.clock.now_ms();
    let effective_due = due_at_input.or(row.3);

    let (actual_quadrant, auto_pushed_from) = match target {
        Quadrant::Important | Quadrant::Minor => {
            let d = effective_due.ok_or_else(|| {
                AppError::validation("Ô này bắt buộc có hạn chót", "due_required")
                    .with_field("due_at")
            })?;
            if d <= now_ms {
                return Err(AppError::validation(
                    "Hạn chót phải ở tương lai",
                    "due_in_past",
                )
                .with_field("due_at"));
            }
            if d - now_ms <= THREE_DAYS_MS {
                (Quadrant::Deadline, Some(target))
            } else {
                (target, None)
            }
        }
        Quadrant::Deadline | Quadrant::Delegated => (target, None),
        Quadrant::Inbox => unreachable!(),
    };

    let pos = if after_id.is_some() {
        next_position_in_quadrant(tx, actual_quadrant.as_str(), after_id).await?
    } else if row.2 == actual_quadrant.as_str() {
        row.10.clone()
    } else {
        append_position_in_quadrant(tx, actual_quadrant.as_str()).await?
    };

    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let new_versions = update_stamp_map(
        &row.15,
        &["quadrant", "due_at", "auto_pushed_from", "position"],
        &stamp,
    );

    sqlx::query(
        "UPDATE task SET quadrant = ?, due_at = ?, auto_pushed_from = ?, position = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
    )
    .bind(actual_quadrant.as_str())
    .bind(effective_due)
    .bind(auto_pushed_from.map(|q| q.as_str()))
    .bind(&pos)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&new_versions)
    .bind(seq)
    .bind(id)
    .execute(&mut **tx)
    .await?;

    let new_penalties = evaluate_rules(tx, plat).await?;
    let updated = fetch_task_row(tx, id).await?.unwrap();
    Ok((row_to_task(&updated, now_ms), new_penalties))
}

/// Takes a task back out of Deadline, to the board it was pushed from, and holds it there until
/// it is due. `after_id`: absent for the end of the board, `None` for the first place.
pub async fn keep_in_board(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    after_id: Option<Option<&str>>,
    plat: &Platform,
) -> AppResult<(Task, Vec<Penalty>)> {
    let row = fetch_task_row(tx, id)
        .await?
        .ok_or_else(|| AppError::not_found("Không tìm thấy việc này", "task_not_found"))?;
    if row.11.is_some() {
        return Err(AppError::conflict(
            "Việc đã xong, hãy dùng Hoàn lại để đưa về bảng",
            "task_already_completed",
        ));
    }
    let board = match (row.2.as_str(), &row.9) {
        ("deadline", Some(from)) => from.clone(),
        _ => {
            return Err(AppError::conflict(
                "Việc này không phải vừa bị đẩy sang ô Deadline",
                "task_not_pushed",
            ))
        }
    };
    let now_ms = plat.clock.now_ms();
    if row.3.is_none_or(|due| due <= now_ms) {
        return Err(AppError::validation("Hạn chót phải ở tương lai", "due_in_past")
            .with_field("due_at"));
    }

    let pos = append_position_in_quadrant(tx, &board).await?;
    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let new_versions =
        update_stamp_map(&row.15, &["quadrant", "auto_pushed_from", "position"], &stamp);
    sqlx::query(
        "UPDATE task SET quadrant = ?, auto_pushed_from = ?, position = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
    )
    .bind(&board)
    .bind(&board)
    .bind(&pos)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&new_versions)
    .bind(seq)
    .bind(id)
    .execute(&mut **tx)
    .await?;

    if let Some(after) = after_id {
        match reorder(tx, id, after, plat).await {
            // The task it stood behind has left the board since: the end of the board will do.
            Err(e) if e.code == ErrorCode::NotFound => {}
            placed => drop(placed?),
        }
    }

    let new_penalties = evaluate_rules(tx, plat).await?;
    let updated = fetch_task_row(tx, id).await?.unwrap();
    Ok((row_to_task(&updated, now_ms), new_penalties))
}

pub async fn reorder(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    after_id: Option<&str>,
    plat: &Platform,
) -> AppResult<Task> {
    let row = fetch_task_row(tx, id)
        .await?
        .ok_or_else(|| AppError::not_found("Không tìm thấy việc này", "task_not_found"))?;
    if row.11.is_some() {
        return Err(AppError::conflict(
            "Việc đã xong, hãy dùng Hoàn lại để đưa về bảng",
            "task_already_completed",
        ));
    }

    let mut rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT id, position, versions FROM task
         WHERE deleted_at IS NULL AND completed_at IS NULL AND quadrant = ? AND id <> ?
         ORDER BY position ASC, id ASC",
    )
    .bind(&row.2)
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    let at = match after_id {
        None => 0,
        Some(after) => {
            rows.iter().position(|(other, _, _)| other == after).ok_or_else(|| {
                AppError::not_found("Không tìm thấy vị trí đích", "after_task_not_found")
            })? + 1
        }
    };
    let others: Vec<&str> = rows.iter().map(|(_, pos, _)| pos.as_str()).collect();
    let placed = positions_for_insert(&others, at);
    rows.insert(at, (id.to_string(), row.10.clone(), row.15.clone()));

    let now_ms = plat.clock.now_ms();
    let dev_id = device_id(tx).await?;
    for (i, pos) in placed {
        let (task_id, _, versions) = &rows[i];
        let seq = next_local_seq(tx).await?;
        let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
        sqlx::query(
            "UPDATE task SET position = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
        )
        .bind(pos)
        .bind(now_ms)
        .bind(&dev_id)
        .bind(update_stamp_map(versions, &["position"], &stamp))
        .bind(seq)
        .bind(task_id)
        .execute(&mut **tx)
        .await?;
    }

    let updated = fetch_task_row(tx, id).await?.unwrap();
    Ok(row_to_task(&updated, now_ms))
}

pub async fn complete(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<Task> {
    let row = fetch_task_row(tx, id)
        .await?
        .ok_or_else(|| AppError::not_found("Không tìm thấy việc này", "task_not_found"))?;

    if row.11.is_some() {
        return Err(AppError::conflict(
            "Việc này đã được đánh dấu xong",
            "task_already_completed",
        ));
    }
    if row.2 == "inbox" {
        return Err(AppError::conflict(
            "Hãy xếp việc vào một ô trước khi đánh dấu xong",
            "cannot_complete_inbox",
        ));
    }

    let now_ms = plat.clock.now_ms();
    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let new_versions = update_stamp_map(&row.15, &["completed_at", "completed_from"], &stamp);

    sqlx::query(
        "UPDATE task SET completed_at = ?, completed_from = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
    )
    .bind(now_ms)
    .bind(&row.2)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&new_versions)
    .bind(seq)
    .bind(id)
    .execute(&mut **tx)
    .await?;

    let updated = fetch_task_row(tx, id).await?.unwrap();
    Ok(row_to_task(&updated, now_ms))
}

pub async fn restore(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    quadrant_opt: Option<Quadrant>,
    due_at_opt: Option<i64>,
    plat: &Platform,
) -> AppResult<(Task, Vec<Penalty>)> {
    let row = fetch_task_row(tx, id)
        .await?
        .ok_or_else(|| AppError::not_found("Không tìm thấy việc này", "task_not_found"))?;

    if row.11.is_none() {
        return Err(AppError::conflict(
            "Việc này chưa hoàn thành",
            "task_not_completed",
        ));
    }

    let now_ms = plat.clock.now_ms();
    let dev_id = device_id(tx).await?;

    match quadrant_opt {
        None => {
            let orig_q = row
                .12
                .as_deref()
                .and_then(Quadrant::from_str)
                .unwrap_or_else(|| Quadrant::from_str(&row.2).unwrap_or(Quadrant::Deadline));
            let effective_due = due_at_opt.or(row.3);
            let kept = is_kept(orig_q.as_str(), row.9.as_deref())
                && effective_due == row.3
                && effective_due.is_some_and(|d| d > now_ms);

            let (final_q, auto_pushed) = match orig_q {
                _ if kept => (orig_q, Some(orig_q)),
                Quadrant::Important | Quadrant::Minor => {
                    if let Some(d) = effective_due {
                        if d - now_ms <= THREE_DAYS_MS {
                            (Quadrant::Deadline, Some(orig_q))
                        } else {
                            (orig_q, None)
                        }
                    } else {
                        (orig_q, None)
                    }
                }
                other => (other, None),
            };

            let seq = next_local_seq(tx).await?;
            let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
            let new_versions = update_stamp_map(
                &row.15,
                &[
                    "quadrant",
                    "due_at",
                    "auto_pushed_from",
                    "completed_at",
                    "completed_from",
                ],
                &stamp,
            );

            sqlx::query(
                "UPDATE task SET quadrant = ?, due_at = ?, auto_pushed_from = ?, completed_at = NULL, completed_from = NULL, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
            )
            .bind(final_q.as_str())
            .bind(effective_due)
            .bind(auto_pushed.map(|q| q.as_str()))
            .bind(now_ms)
            .bind(&dev_id)
            .bind(&new_versions)
            .bind(seq)
            .bind(id)
            .execute(&mut **tx)
            .await?;

            let new_penalties = evaluate_rules(tx, plat).await?;
            let updated = fetch_task_row(tx, id).await?.unwrap();
            Ok((row_to_task(&updated, now_ms), new_penalties))
        }
        Some(target_q) => {
            if target_q == Quadrant::Inbox {
                return Err(AppError::validation(
                    "Không thể chuyển việc về cột nhập nhanh",
                    "invalid_target_quadrant",
                )
                .with_field("quadrant"));
            }
            let effective_due = due_at_opt.or(row.3);
            if target_q == Quadrant::Important || target_q == Quadrant::Minor {
                let d = effective_due.ok_or_else(|| {
                    AppError::validation("Ô này bắt buộc có hạn chót", "due_required")
                        .with_field("due_at")
                })?;
                if d <= now_ms {
                    return Err(AppError::validation(
                        "Hạn chót phải ở tương lai",
                        "due_in_past",
                    )
                    .with_field("due_at"));
                }
            }
            let seq = next_local_seq(tx).await?;
            let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
            let new_versions = update_stamp_map(&row.15, &["completed_at", "completed_from"], &stamp);
            sqlx::query(
                "UPDATE task SET completed_at = NULL, completed_from = NULL, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
            )
            .bind(now_ms)
            .bind(&dev_id)
            .bind(&new_versions)
            .bind(seq)
            .bind(id)
            .execute(&mut **tx)
            .await?;

            move_task(tx, id, target_q, due_at_opt, None, plat).await
        }
    }
}

pub async fn delete_task(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<()> {
    let row = fetch_task_row(tx, id)
        .await?
        .ok_or_else(|| AppError::not_found("Không tìm thấy việc này", "task_not_found"))?;

    let now_ms = plat.clock.now_ms();
    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let new_versions = update_stamp_map(&row.15, &["deleted_at"], &stamp);

    sqlx::query(
        "UPDATE task SET deleted_at = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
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

pub async fn open_link(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<()> {
    let row = fetch_task_row(tx, id)
        .await?
        .ok_or_else(|| AppError::not_found("Không tìm thấy việc này", "task_not_found"))?;

    let link = row.4.ok_or_else(|| {
        AppError::validation("Việc này chưa có địa chỉ / link", "link_empty").with_field("link")
    })?;

    let lower = link.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return Err(AppError::unsupported(
            "Chỉ mở được liên kết bắt đầu bằng http:// hoặc https://",
            "unsupported_link_scheme",
        ));
    }

    plat.files.open_external_url(&link)
}

pub async fn list(
    tx: &mut Transaction<'_, Sqlite>,
    done_cursor: Option<&str>,
    plat: &Platform,
) -> AppResult<(TaskListResponse, Vec<Penalty>)> {
    let new_penalties = evaluate_rules(tx, plat).await?;
    let now_ms = plat.clock.now_ms();

    let active_rows: Vec<TaskDbRow> = sqlx::query_as(
        "SELECT id, title, quadrant, due_at, link, note, reward, penalty, delegate_name, auto_pushed_from, position, completed_at, completed_from, source_goal_id, created_at, versions
         FROM task
         WHERE deleted_at IS NULL AND completed_at IS NULL
         ORDER BY position ASC, id ASC",
    )
    .fetch_all(&mut **tx)
    .await?;

    let mut inbox = Vec::new();
    let mut deadline = Vec::new();
    let mut important = Vec::new();
    let mut minor = Vec::new();
    let mut delegated = Vec::new();

    for r in &active_rows {
        let t = row_to_task(r, now_ms);
        match t.quadrant {
            Quadrant::Inbox => inbox.push(t),
            Quadrant::Deadline => deadline.push(t),
            Quadrant::Important => important.push(t),
            Quadrant::Minor => minor.push(t),
            Quadrant::Delegated => delegated.push(t),
        }
    }

    let (done_count,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM task WHERE deleted_at IS NULL AND completed_at IS NOT NULL",
    )
    .fetch_one(&mut **tx)
    .await?;

    let offset: i64 = match done_cursor {
        None => 0,
        Some(c) => c.parse::<i64>().map_err(|_| {
            AppError::validation("Con trỏ phân trang không hợp lệ", "invalid_cursor")
                .with_field("done_cursor")
        })?,
    };
    if offset < 0 {
        return Err(AppError::validation(
            "Con trỏ phân trang không hợp lệ",
            "invalid_cursor",
        )
        .with_field("done_cursor"));
    }

    let done_rows: Vec<TaskDbRow> = sqlx::query_as(
        "SELECT id, title, quadrant, due_at, link, note, reward, penalty, delegate_name, auto_pushed_from, position, completed_at, completed_from, source_goal_id, created_at, versions
         FROM task
         WHERE deleted_at IS NULL AND completed_at IS NOT NULL
         ORDER BY completed_at DESC, id DESC
         LIMIT 51 OFFSET ?",
    )
    .bind(offset)
    .fetch_all(&mut **tx)
    .await?;

    let has_more = done_rows.len() > 50;
    let done: Vec<Task> = done_rows
        .iter()
        .take(50)
        .map(|r| row_to_task(r, now_ms))
        .collect();
    let done_next = if has_more {
        Some((offset + 50).to_string())
    } else {
        None
    };

    let pending_penalties = penalties::list_pending(tx).await?;

    Ok((
        TaskListResponse {
            inbox,
            deadline,
            important,
            minor,
            delegated,
            done,
            done_count,
            done_next,
            pending_penalties,
        },
        new_penalties,
    ))
}

pub async fn evaluate_rules(
    tx: &mut Transaction<'_, Sqlite>,
    plat: &Platform,
) -> AppResult<Vec<Penalty>> {
    let now_ms = plat.clock.now_ms();
    let dev_id = device_id(tx).await?;

    let push_rows: Vec<(String, String, i64, String, Option<String>)> = sqlx::query_as(
        "SELECT id, quadrant, due_at, versions, auto_pushed_from FROM task
         WHERE deleted_at IS NULL AND completed_at IS NULL
           AND quadrant IN ('important', 'minor')
           AND due_at IS NOT NULL",
    )
    .fetch_all(&mut **tx)
    .await?;

    for (tid, old_q, due_at, versions, from) in push_rows {
        let kept = is_kept(&old_q, from.as_deref()) && due_at > now_ms;
        if !kept && due_at - now_ms <= THREE_DAYS_MS {
            let pos = append_position_in_quadrant(tx, "deadline").await?;
            let seq = next_local_seq(tx).await?;
            let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
            let new_versions =
                update_stamp_map(&versions, &["quadrant", "auto_pushed_from", "position"], &stamp);

            sqlx::query(
                "UPDATE task SET quadrant = 'deadline', auto_pushed_from = ?, position = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
            )
            .bind(&old_q)
            .bind(&pos)
            .bind(now_ms)
            .bind(&dev_id)
            .bind(&new_versions)
            .bind(seq)
            .bind(&tid)
            .execute(&mut **tx)
            .await?;
        }
    }

    let s = settings::load_settings(tx).await?;
    let overdue_rows: Vec<(String, String, i64, Option<String>)> = sqlx::query_as(
        "SELECT id, title, due_at, penalty FROM task
         WHERE deleted_at IS NULL AND completed_at IS NULL
           AND quadrant = 'deadline'
           AND due_at IS NOT NULL
           AND ? > due_at
         ORDER BY due_at ASC, id ASC",
    )
    .bind(now_ms)
    .fetch_all(&mut **tx)
    .await?;

    let mut created = Vec::new();
    for (tid, title, due_at, own_penalty) in overdue_rows {
        if let Some(ref def_text) = s.default_penalty_overdue {
            if !def_text.trim().is_empty() {
                let pid = format!("task_default:{tid}");
                if let Some(p) = penalties::insert_if_absent(
                    tx,
                    &pid,
                    PenaltyKind::TaskDefault,
                    Some(&tid),
                    None,
                    &title,
                    def_text,
                    Some(due_at),
                    None,
                    now_ms,
                )
                .await?
                {
                    created.push(p);
                }
            }
        }
        if let Some(ref own_text) = own_penalty {
            if !own_text.trim().is_empty() {
                let pid = format!("task_own:{tid}");
                if let Some(p) = penalties::insert_if_absent(
                    tx,
                    &pid,
                    PenaltyKind::TaskOwn,
                    Some(&tid),
                    None,
                    &title,
                    own_text,
                    Some(due_at),
                    None,
                    now_ms,
                )
                .await?
                {
                    created.push(p);
                }
            }
        }
    }

    Ok(created)
}
