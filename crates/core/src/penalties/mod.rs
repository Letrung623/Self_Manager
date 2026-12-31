use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use crate::db::{insert_row, update_row};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
#[ts(export)]
pub enum PenaltyKind {
    TaskDefault,
    TaskOwn,
    PomodoroDefault,
    SmallTaskOwn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
#[ts(export)]
pub enum PenaltyState {
    Pending,
    Served,
    Voided,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::FromRow)]
#[ts(export)]
pub struct Penalty {
    pub id: String,
    pub kind: PenaltyKind,
    pub source_id: Option<String>,
    pub source_title: String,
    pub text: String,
    pub due_at: Option<i64>,
    pub for_date: Option<String>,
    pub state: PenaltyState,
    pub created_at: i64,
}

/// `None` when the penalty has no text or was already given.
pub async fn insert_if_absent(
    tx: &mut Transaction<'_, Sqlite>,
    penalty: Penalty,
) -> AppResult<Option<Penalty>> {
    let existing: Option<String> = sqlx::query_scalar("SELECT id FROM penalty_event WHERE id = ?")
        .bind(&penalty.id)
        .fetch_optional(&mut **tx)
        .await?;
    if penalty.text.trim().is_empty() || existing.is_some() {
        return Ok(None);
    }

    let (task_id, small_task_id) = match penalty.kind {
        PenaltyKind::TaskDefault | PenaltyKind::TaskOwn => (penalty.source_id.as_ref(), None),
        PenaltyKind::PomodoroDefault | PenaltyKind::SmallTaskOwn => (None, penalty.source_id.as_ref()),
    };
    let cells = [
        ("kind", json!(penalty.kind)),
        ("task_id", json!(task_id)),
        ("small_task_id", json!(small_task_id)),
        ("source_title", json!(penalty.source_title)),
        ("text", json!(penalty.text)),
        ("due_at", json!(penalty.due_at)),
        ("for_date", json!(penalty.for_date)),
        ("state", json!(penalty.state)),
        ("served_at", json!(null)),
    ];
    insert_row(tx, "penalty_event", &penalty.id, penalty.created_at, &cells).await?;
    Ok(Some(penalty))
}

pub async fn list_pending(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Vec<Penalty>> {
    let rows = sqlx::query_as(
        "SELECT *, COALESCE(task_id, small_task_id) AS source_id
         FROM penalty_event
         WHERE deleted_at IS NULL AND state = 'pending'
         ORDER BY created_at ASC, id ASC",
    )
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows)
}

pub async fn serve(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    now_ms: i64,
) -> AppResult<Penalty> {
    let mut penalty: Penalty = sqlx::query_as(
        "SELECT *, COALESCE(task_id, small_task_id) AS source_id
         FROM penalty_event
         WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| AppError::not_found("Không tìm thấy hình phạt này", "penalty_not_found"))?;
    if penalty.state != PenaltyState::Pending {
        return Err(AppError::conflict(
            "Hình phạt này đã được xử lý trước đó",
            "penalty_not_pending",
        ));
    }

    penalty.state = PenaltyState::Served;
    let cells = [("state", json!(penalty.state)), ("served_at", json!(now_ms))];
    update_row(tx, "penalty_event", id, now_ms, &cells).await?;
    Ok(penalty)
}

pub async fn void_penalty(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    now_ms: i64,
) -> AppResult<bool> {
    let state: Option<PenaltyState> =
        sqlx::query_scalar("SELECT state FROM penalty_event WHERE id = ? AND deleted_at IS NULL")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?;
    if state != Some(PenaltyState::Pending) {
        return Ok(false);
    }
    update_row(tx, "penalty_event", id, now_ms, &[("state", json!(PenaltyState::Voided))]).await?;
    Ok(true)
}
