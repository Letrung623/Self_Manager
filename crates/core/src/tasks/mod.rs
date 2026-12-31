use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use crate::db::{delete_row, insert_row, reorder_row, update_row};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::penalties::{self, Penalty, PenaltyKind, PenaltyState};
use crate::platform::Platform;
use crate::settings::{self, deserialize_double_option};
use crate::util::{clean_optional_text, clean_required_text, position_after, position_between};

pub const THREE_DAYS_MS: i64 = 72 * 3600 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
#[ts(export)]
pub enum Quadrant {
    Inbox,
    Deadline,
    Important,
    Minor,
    Delegated,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::FromRow)]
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
    #[sqlx(skip)]
    pub overdue: bool,
    pub completed_at: Option<i64>,
    pub completed_from: Option<Quadrant>,
    pub source_goal_id: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(default, deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct TaskPatch {
    pub title: Option<String>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub due_at: Option<Option<i64>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub link: Option<Option<String>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub note: Option<Option<String>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub reward: Option<Option<String>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub penalty: Option<Option<String>>,
    #[serde(deserialize_with = "deserialize_double_option")]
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

/// A task as stored. `auto_pushed_from` equal to `quadrant` means the user keeps it in that board.
#[derive(sqlx::FromRow)]
struct TaskRow {
    #[sqlx(flatten)]
    task: Task,
    position: String,
}

impl TaskRow {
    fn is_kept(&self) -> bool {
        self.task.auto_pushed_from == Some(self.task.quadrant)
    }

    fn into_task(self, now_ms: i64) -> Task {
        let kept = self.is_kept();
        let mut task = self.task;
        if kept {
            task.auto_pushed_from = None;
        }
        task.overdue = task.quadrant == Quadrant::Deadline
            && task.completed_at.is_none()
            && task.due_at.is_some_and(|due| now_ms > due);
        task
    }
}

fn completed_error() -> AppError {
    AppError::conflict("Việc đã xong, hãy dùng Hoàn lại để đưa về bảng", "task_already_completed")
}

fn due_required() -> AppError {
    AppError::validation("Ô này bắt buộc có hạn chót", "due_required").with_field("due_at")
}

fn due_in_past() -> AppError {
    AppError::validation("Hạn chót phải ở tương lai", "due_in_past").with_field("due_at")
}

async fn load(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<TaskRow> {
    sqlx::query_as("SELECT * FROM task WHERE id = ? AND deleted_at IS NULL")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::not_found("Không tìm thấy việc này", "task_not_found"))
}

async fn load_open(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<TaskRow> {
    let row = load(tx, id).await?;
    if row.task.completed_at.is_some() {
        return Err(completed_error());
    }
    Ok(row)
}

async fn after_change(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    now_ms: i64,
    plat: &Platform,
) -> AppResult<(Task, Vec<Penalty>)> {
    let new_penalties = evaluate_rules(tx, plat).await?;
    Ok((load(tx, id).await?.into_task(now_ms), new_penalties))
}

/// Ids and positions of the open tasks of one board, in order.
async fn board_positions(
    tx: &mut Transaction<'_, Sqlite>,
    quadrant: Quadrant,
) -> AppResult<Vec<(String, String)>> {
    let rows = sqlx::query_as(
        "SELECT id, position FROM task
         WHERE deleted_at IS NULL AND completed_at IS NULL AND quadrant = ?
         ORDER BY position ASC, id ASC",
    )
    .bind(quadrant)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows)
}

async fn position_in_board(
    tx: &mut Transaction<'_, Sqlite>,
    quadrant: Quadrant,
    after_id: Option<&str>,
) -> AppResult<String> {
    let rows = board_positions(tx, quadrant).await?;
    let position = |i: usize| rows.get(i).map(|(_, p)| p.as_str());
    let Some(at) = rows.iter().position(|(id, _)| Some(id.as_str()) == after_id) else {
        return Ok(position_after(rows.last().map(|(_, p)| p.as_str())));
    };
    Ok(position_between(position(at), position(at + 1)).unwrap_or_else(|| position_after(position(at))))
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
    let cells = [
        ("title", json!(cleaned)),
        ("quadrant", json!(Quadrant::Inbox)),
        ("position", json!(position_in_board(tx, Quadrant::Inbox, None).await?)),
        ("source_goal_id", json!(source_goal_id)),
    ];
    insert_row(tx, "task", &id, now_ms, &cells).await?;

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
    let row = load(tx, id).await?;
    let now_ms = plat.clock.now_ms();
    let due_at = patch.due_at.unwrap_or(row.task.due_at);
    let due_changed = due_at != row.task.due_at;

    let mut cells = Vec::new();
    if let Some(title) = patch.title {
        cells.push(("title", json!(clean_required_text(&title, 200, "title")?)));
    }
    if patch.due_at.is_some() {
        cells.push(("due_at", json!(due_at)));
    }
    if due_changed && row.is_kept() {
        cells.push(("auto_pushed_from", json!(null)));
    }
    for (name, text, max_chars) in [
        ("link", patch.link, 2000),
        ("note", patch.note, 10000),
        ("reward", patch.reward, 300),
        ("penalty", patch.penalty, 300),
        ("delegate_name", patch.delegate_name, 100),
    ] {
        if let Some(text) = text {
            cells.push((name, json!(clean_optional_text(text, max_chars, name)?)));
        }
    }

    if matches!(row.task.quadrant, Quadrant::Important | Quadrant::Minor) && row.task.completed_at.is_none() {
        let due = due_at.ok_or_else(due_required)?;
        if due_changed && due <= now_ms {
            return Err(due_in_past());
        }
    }

    update_row(tx, "task", id, now_ms, &cells).await?;
    after_change(tx, id, now_ms, plat).await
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

    let row = load_open(tx, id).await?;
    let now_ms = plat.clock.now_ms();
    let due_at = due_at_input.or(row.task.due_at);

    let mut quadrant = target;
    let mut auto_pushed_from = None;
    if matches!(target, Quadrant::Important | Quadrant::Minor) {
        let due = due_at.ok_or_else(due_required)?;
        if due <= now_ms {
            return Err(due_in_past());
        }
        if due - now_ms <= THREE_DAYS_MS {
            quadrant = Quadrant::Deadline;
            auto_pushed_from = Some(target);
        }
    }

    let position = if after_id.is_none() && row.task.quadrant == quadrant {
        row.position
    } else {
        position_in_board(tx, quadrant, after_id).await?
    };
    let cells = [
        ("quadrant", json!(quadrant)),
        ("due_at", json!(due_at)),
        ("auto_pushed_from", json!(auto_pushed_from)),
        ("position", json!(position)),
    ];
    update_row(tx, "task", id, now_ms, &cells).await?;
    after_change(tx, id, now_ms, plat).await
}

pub async fn keep_in_board(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    after_id: Option<Option<&str>>,
    plat: &Platform,
) -> AppResult<(Task, Vec<Penalty>)> {
    let task = load_open(tx, id).await?.task;
    let (Quadrant::Deadline, Some(board)) = (task.quadrant, task.auto_pushed_from) else {
        return Err(AppError::conflict(
            "Việc này không phải vừa bị đẩy sang ô Deadline",
            "task_not_pushed",
        ));
    };
    let now_ms = plat.clock.now_ms();
    if task.due_at.is_none_or(|due| due <= now_ms) {
        return Err(due_in_past());
    }

    let cells = [
        ("quadrant", json!(board)),
        ("auto_pushed_from", json!(board)),
        ("position", json!(position_in_board(tx, board, None).await?)),
    ];
    update_row(tx, "task", id, now_ms, &cells).await?;

    if let Some(after) = after_id {
        match reorder(tx, id, after, plat).await {
            Err(e) if e.code == ErrorCode::NotFound => {}
            placed => drop(placed?),
        }
    }
    after_change(tx, id, now_ms, plat).await
}

pub async fn reorder(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    after_id: Option<&str>,
    plat: &Platform,
) -> AppResult<Task> {
    let row = load_open(tx, id).await?;
    let mut others = board_positions(tx, row.task.quadrant).await?;
    others.retain(|(other, _)| other != id);
    let now_ms = plat.clock.now_ms();
    reorder_row(tx, "task", id, after_id, &others, now_ms).await?;
    Ok(load(tx, id).await?.into_task(now_ms))
}

pub async fn complete(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<Task> {
    let task = load(tx, id).await?.task;
    if task.completed_at.is_some() {
        return Err(AppError::conflict(
            "Việc này đã được đánh dấu xong",
            "task_already_completed",
        ));
    }
    if task.quadrant == Quadrant::Inbox {
        return Err(AppError::conflict(
            "Hãy xếp việc vào một ô trước khi đánh dấu xong",
            "cannot_complete_inbox",
        ));
    }

    let now_ms = plat.clock.now_ms();
    let cells = [("completed_at", json!(now_ms)), ("completed_from", json!(task.quadrant))];
    update_row(tx, "task", id, now_ms, &cells).await?;
    Ok(load(tx, id).await?.into_task(now_ms))
}

pub async fn restore(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    quadrant_opt: Option<Quadrant>,
    due_at_opt: Option<i64>,
    plat: &Platform,
) -> AppResult<(Task, Vec<Penalty>)> {
    let task = load(tx, id).await?.task;
    if task.completed_at.is_none() {
        return Err(AppError::conflict(
            "Việc này chưa hoàn thành",
            "task_not_completed",
        ));
    }

    let now_ms = plat.clock.now_ms();
    let mut cells = vec![("completed_at", json!(null)), ("completed_from", json!(null))];
    if let Some(target) = quadrant_opt {
        update_row(tx, "task", id, now_ms, &cells).await?;
        return move_task(tx, id, target, due_at_opt, None, plat).await;
    }

    let original = task.completed_from.unwrap_or(task.quadrant);
    let due_at = due_at_opt.or(task.due_at);
    let kept = task.auto_pushed_from == Some(original)
        && due_at == task.due_at
        && due_at.is_some_and(|due| due > now_ms);
    let (quadrant, auto_pushed_from) = match original {
        _ if kept => (original, Some(original)),
        Quadrant::Important | Quadrant::Minor
            if due_at.is_some_and(|due| due - now_ms <= THREE_DAYS_MS) =>
        {
            (Quadrant::Deadline, Some(original))
        }
        _ => (original, None),
    };
    cells.push(("quadrant", json!(quadrant)));
    cells.push(("due_at", json!(due_at)));
    cells.push(("auto_pushed_from", json!(auto_pushed_from)));
    update_row(tx, "task", id, now_ms, &cells).await?;
    after_change(tx, id, now_ms, plat).await
}

pub async fn delete_task(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<()> {
    load(tx, id).await?;
    delete_row(tx, "task", id, plat.clock.now_ms()).await
}

pub async fn open_link(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<()> {
    let link = load(tx, id).await?.task.link.ok_or_else(|| {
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

    let open_rows: Vec<TaskRow> = sqlx::query_as(
        "SELECT * FROM task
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
    for row in open_rows {
        let board = match row.task.quadrant {
            Quadrant::Inbox => &mut inbox,
            Quadrant::Deadline => &mut deadline,
            Quadrant::Important => &mut important,
            Quadrant::Minor => &mut minor,
            Quadrant::Delegated => &mut delegated,
        };
        board.push(row.into_task(now_ms));
    }

    let done_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM task WHERE deleted_at IS NULL AND completed_at IS NOT NULL",
    )
    .fetch_one(&mut **tx)
    .await?;

    let offset: i64 = match done_cursor {
        None => 0,
        Some(c) => c.parse::<i64>().ok().filter(|offset| *offset >= 0).ok_or_else(|| {
            AppError::validation("Con trỏ phân trang không hợp lệ", "invalid_cursor")
                .with_field("done_cursor")
        })?,
    };

    let done_rows: Vec<TaskRow> = sqlx::query_as(
        "SELECT * FROM task
         WHERE deleted_at IS NULL AND completed_at IS NOT NULL
         ORDER BY completed_at DESC, id DESC
         LIMIT 51 OFFSET ?",
    )
    .bind(offset)
    .fetch_all(&mut **tx)
    .await?;

    let done_next = (done_rows.len() > 50).then(|| (offset + 50).to_string());
    let done = done_rows.into_iter().take(50).map(|r| r.into_task(now_ms)).collect();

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
    let undecided: Vec<TaskRow> = sqlx::query_as(
        "SELECT * FROM task
         WHERE deleted_at IS NULL AND completed_at IS NULL
           AND quadrant IN ('important', 'minor')
           AND due_at IS NOT NULL",
    )
    .fetch_all(&mut **tx)
    .await?;
    for row in undecided {
        let left_ms = row.task.due_at.unwrap_or_default() - now_ms;
        if left_ms <= THREE_DAYS_MS && !(row.is_kept() && left_ms > 0) {
            let cells = [
                ("quadrant", json!(Quadrant::Deadline)),
                ("auto_pushed_from", json!(row.task.quadrant)),
                ("position", json!(position_in_board(tx, Quadrant::Deadline, None).await?)),
            ];
            update_row(tx, "task", &row.task.id, now_ms, &cells).await?;
        }
    }

    let s = settings::load_settings(tx).await?;
    let overdue: Vec<(String, String, i64, Option<String>)> = sqlx::query_as(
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
    for (task_id, title, due_at, own_penalty) in overdue {
        for (kind, prefix, text) in [
            (PenaltyKind::TaskDefault, "task_default", s.default_penalty_overdue.clone()),
            (PenaltyKind::TaskOwn, "task_own", own_penalty),
        ] {
            let penalty = Penalty {
                id: format!("{prefix}:{task_id}"),
                kind,
                source_id: Some(task_id.clone()),
                source_title: title.clone(),
                text: text.unwrap_or_default(),
                due_at: Some(due_at),
                for_date: None,
                state: PenaltyState::Pending,
                created_at: now_ms,
            };
            created.extend(penalties::insert_if_absent(tx, penalty).await?);
        }
    }
    Ok(created)
}
