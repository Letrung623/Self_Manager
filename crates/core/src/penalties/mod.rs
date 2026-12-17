use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use crate::db::{device_id, make_stamp, next_local_seq, stamp_map, update_stamp_map};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PenaltyKind {
    TaskDefault,
    TaskOwn,
    PomodoroDefault,
    SmallTaskOwn,
}

impl PenaltyKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::TaskDefault => "task_default",
            Self::TaskOwn => "task_own",
            Self::PomodoroDefault => "pomodoro_default",
            Self::SmallTaskOwn => "small_task_own",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "task_default" => Some(Self::TaskDefault),
            "task_own" => Some(Self::TaskOwn),
            "pomodoro_default" => Some(Self::PomodoroDefault),
            "small_task_own" => Some(Self::SmallTaskOwn),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PenaltyState {
    Pending,
    Served,
    Voided,
}

impl PenaltyState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Served => "served",
            Self::Voided => "voided",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "pending" => Some(Self::Pending),
            "served" => Some(Self::Served),
            "voided" => Some(Self::Voided),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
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

type PenaltyRow = (
    String,
    String,
    Option<String>,
    Option<String>,
    String,
    String,
    Option<i64>,
    Option<String>,
    String,
    i64,
);

fn row_to_penalty(r: PenaltyRow) -> Penalty {
    let kind = PenaltyKind::from_str(&r.1).unwrap_or(PenaltyKind::TaskDefault);
    let source_id = r.2.or(r.3);
    let state = PenaltyState::from_str(&r.8).unwrap_or(PenaltyState::Pending);
    Penalty {
        id: r.0,
        kind,
        source_id,
        source_title: r.4,
        text: r.5,
        due_at: r.6,
        for_date: r.7,
        state,
        created_at: r.9,
    }
}

pub async fn insert_if_absent(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    kind: PenaltyKind,
    task_id: Option<&str>,
    small_task_id: Option<&str>,
    source_title: &str,
    text: &str,
    due_at: Option<i64>,
    for_date: Option<&str>,
    now_ms: i64,
) -> AppResult<Option<Penalty>> {
    let existing: Option<(String,)> =
        sqlx::query_as("SELECT id FROM penalty_event WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?;

    if existing.is_some() {
        return Ok(None);
    }

    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let versions = stamp_map(
        &[
            "kind",
            "task_id",
            "small_task_id",
            "source_title",
            "text",
            "due_at",
            "for_date",
            "state",
            "served_at",
        ],
        &stamp,
    );

    sqlx::query(
        "INSERT INTO penalty_event (id, created_at, updated_at, updated_by, deleted_at, versions, local_seq, kind, task_id, small_task_id, source_title, text, due_at, for_date, state, served_at)
         VALUES (?, ?, ?, ?, NULL, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'pending', NULL)",
    )
    .bind(id)
    .bind(now_ms)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&versions)
    .bind(seq)
    .bind(kind.as_str())
    .bind(task_id)
    .bind(small_task_id)
    .bind(source_title)
    .bind(text)
    .bind(due_at)
    .bind(for_date)
    .execute(&mut **tx)
    .await?;

    Ok(Some(Penalty {
        id: id.to_string(),
        kind,
        source_id: task_id.or(small_task_id).map(|s| s.to_string()),
        source_title: source_title.to_string(),
        text: text.to_string(),
        due_at,
        for_date: for_date.map(|s| s.to_string()),
        state: PenaltyState::Pending,
        created_at: now_ms,
    }))
}

pub async fn list_pending(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Vec<Penalty>> {
    let rows: Vec<PenaltyRow> = sqlx::query_as(
        "SELECT id, kind, task_id, small_task_id, source_title, text, due_at, for_date, state, created_at
         FROM penalty_event
         WHERE deleted_at IS NULL AND state = 'pending'
         ORDER BY created_at ASC, id ASC",
    )
    .fetch_all(&mut **tx)
    .await?;

    Ok(rows.into_iter().map(row_to_penalty).collect())
}

pub async fn serve(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    now_ms: i64,
) -> AppResult<Penalty> {
    let r: Option<PenaltyRow> = sqlx::query_as(
        "SELECT id, kind, task_id, small_task_id, source_title, text, due_at, for_date, state, created_at
         FROM penalty_event
         WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;

    let Some(r) = r else {
        return Err(AppError::not_found(
            "Không tìm thấy hình phạt này",
            "penalty_not_found",
        ));
    };

    let (versions,): (String,) = sqlx::query_as("SELECT versions FROM penalty_event WHERE id = ?")
        .bind(id)
        .fetch_one(&mut **tx)
        .await?;

    if r.8 != "pending" {
        return Err(AppError::conflict(
            "Hình phạt này đã được xử lý trước đó",
            "penalty_not_pending",
        ));
    }

    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let new_versions = update_stamp_map(&versions, &["state", "served_at"], &stamp);

    sqlx::query(
        "UPDATE penalty_event SET state = 'served', served_at = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
    )
    .bind(now_ms)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&new_versions)
    .bind(seq)
    .bind(id)
    .execute(&mut **tx)
    .await?;

    let mut p = row_to_penalty(r);
    p.state = PenaltyState::Served;
    Ok(p)
}

pub async fn void_penalty(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    now_ms: i64,
) -> AppResult<bool> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT state, versions FROM penalty_event WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;

    let Some((state, versions)) = row else {
        return Ok(false);
    };

    if state != "pending" {
        return Ok(false);
    }

    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let new_versions = update_stamp_map(&versions, &["state"], &stamp);

    sqlx::query(
        "UPDATE penalty_event SET state = 'voided', updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
    )
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&new_versions)
    .bind(seq)
    .bind(id)
    .execute(&mut **tx)
    .await?;

    Ok(true)
}
