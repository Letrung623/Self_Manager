use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use crate::db::{self, device_id, make_stamp, next_local_seq, stamp_map, update_stamp_map};
use crate::error::{AppError, AppResult};
use crate::penalties::{self, Penalty, PenaltyKind};
use crate::platform::Platform;
use crate::settings::{self, deserialize_double_option, TimerMode};
use crate::util::{clean_optional_text, clean_required_text, position_after, position_between};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SmallTask {
    pub id: String,
    pub title: String,
    pub repeats_daily: bool,
    pub done: bool,
    pub reward: Option<String>,
    pub penalty: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SmallTaskPatch {
    #[serde(default)]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub repeats_daily: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    #[ts(optional)]
    pub reward: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    #[ts(optional)]
    pub penalty: Option<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SmallTaskList {
    pub date: String,
    pub items: Vec<SmallTask>,
    pub total: i64,
    pub done: i64,
    pub current_id: Option<String>,
    pub can_undo: bool,
    pub reward_text: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TimerStatus {
    Idle,
    Running,
    Paused,
    Waiting,
}

impl TimerStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Waiting => "waiting",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "running" => Self::Running,
            "paused" => Self::Paused,
            "waiting" => Self::Waiting,
            _ => Self::Idle,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TimerPhase {
    Prep,
    Work,
    Rest,
}

impl TimerPhase {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Prep => "prep",
            Self::Work => "work",
            Self::Rest => "rest",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "prep" => Some(Self::Prep),
            "work" => Some(Self::Work),
            "rest" => Some(Self::Rest),
            _ => None,
        }
    }
}

/// What the user picked to run. Not stored: a prep phase means Prep, anything else, idle included, Focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TimerPart {
    Prep,
    Focus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Timer {
    pub status: TimerStatus,
    pub phase: Option<TimerPhase>,
    pub mode: TimerMode,
    pub cycle: i64,
    pub phase_total_ms: i64,
    pub remaining_ms: i64,
    pub phase_ends_at: Option<i64>,
    pub sessions_today: i64,
    pub focus_minutes_today: i64,
    pub alarm_ready: bool,
}

type SmallTaskRow = (
    String,
    String,
    String,
    i64,
    Option<String>,
    Option<String>,
    i64,
    String,
    Option<String>,
    String,
);

async fn is_done_on_or_by(
    tx: &mut Transaction<'_, Sqlite>,
    small_task_id: &str,
    repeats_daily: bool,
    date_str: &str,
) -> AppResult<bool> {
    let row: Option<(String,)> = if repeats_daily {
        sqlx::query_as(
            "SELECT id FROM daily_completion
             WHERE small_task_id = ? AND date = ? AND deleted_at IS NULL LIMIT 1",
        )
        .bind(small_task_id)
        .bind(date_str)
        .fetch_optional(&mut **tx)
        .await?
    } else {
        sqlx::query_as(
            "SELECT id FROM daily_completion
             WHERE small_task_id = ? AND date <= ? AND deleted_at IS NULL LIMIT 1",
        )
        .bind(small_task_id)
        .bind(date_str)
        .fetch_optional(&mut **tx)
        .await?
    };
    Ok(row.is_some())
}

async fn is_visible_today(
    tx: &mut Transaction<'_, Sqlite>,
    small_task_id: &str,
    repeats_daily: bool,
    today_str: &str,
) -> AppResult<bool> {
    if repeats_daily {
        return Ok(true);
    }
    let done_before: Option<(String,)> = sqlx::query_as(
        "SELECT id FROM daily_completion
         WHERE small_task_id = ? AND date < ? AND deleted_at IS NULL LIMIT 1",
    )
    .bind(small_task_id)
    .bind(today_str)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(done_before.is_none())
}

pub async fn list_small_tasks(
    tx: &mut Transaction<'_, Sqlite>,
    plat: &Platform,
) -> AppResult<SmallTaskList> {
    let today_str = plat.clock.today_str();
    let rows: Vec<SmallTaskRow> = sqlx::query_as(
        "SELECT id, title, position, repeats_daily, reward, penalty, penalty_rev, created_on, deleted_on, versions
         FROM small_task
         WHERE deleted_at IS NULL
         ORDER BY position ASC, id ASC",
    )
    .fetch_all(&mut **tx)
    .await?;

    let mut items = Vec::new();
    let mut done_count = 0_i64;
    let mut current_id = None;

    for r in rows {
        let repeats = r.3 != 0;
        if !is_visible_today(tx, &r.0, repeats, &today_str).await? {
            continue;
        }
        let done = is_done_on_or_by(tx, &r.0, repeats, &today_str).await?;
        if done {
            done_count += 1;
        } else if current_id.is_none() {
            current_id = Some(r.0.clone());
        }
        items.push(SmallTask {
            id: r.0,
            title: r.1,
            repeats_daily: repeats,
            done,
            reward: r.4,
            penalty: r.5,
        });
    }

    let (undo_count,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM tick_undo WHERE date = ?")
            .bind(&today_str)
            .fetch_one(&mut **tx)
            .await?;

    let s = settings::load_settings(tx).await?;
    let total = items.len() as i64;

    Ok(SmallTaskList {
        date: today_str,
        items,
        total,
        done: done_count,
        current_id,
        can_undo: undo_count > 0,
        reward_text: s.default_reward_pomodoro,
    })
}

pub async fn create_small_task(
    tx: &mut Transaction<'_, Sqlite>,
    title: &str,
    plat: &Platform,
) -> AppResult<SmallTaskList> {
    let cleaned = clean_required_text(title, 200, "title")?;
    let now_ms = plat.clock.now_ms();
    let today_str = plat.clock.today_str();
    let id = plat.random.new_uuid_v7(now_ms);
    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;

    let last_pos: Option<(String,)> = sqlx::query_as(
        "SELECT position FROM small_task WHERE deleted_at IS NULL ORDER BY position DESC, id DESC LIMIT 1",
    )
    .fetch_optional(&mut **tx)
    .await?;
    let pos = position_after(last_pos.as_ref().map(|r| r.0.as_str()));
    let versions = stamp_map(
        &[
            "title",
            "position",
            "repeats_daily",
            "penalty_rev",
            "created_on",
        ],
        &stamp,
    );

    sqlx::query(
        "INSERT INTO small_task (id, created_at, updated_at, updated_by, deleted_at, versions, local_seq, title, position, repeats_daily, reward, penalty, penalty_rev, created_on, deleted_on)
         VALUES (?, ?, ?, ?, NULL, ?, ?, ?, ?, 0, NULL, NULL, 1, ?, NULL)",
    )
    .bind(&id)
    .bind(now_ms)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&versions)
    .bind(seq)
    .bind(&cleaned)
    .bind(&pos)
    .bind(&today_str)
    .execute(&mut **tx)
    .await?;

    list_small_tasks(tx, plat).await
}

pub async fn update_small_task(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    patch: SmallTaskPatch,
    plat: &Platform,
) -> AppResult<SmallTaskList> {
    let row: Option<SmallTaskRow> = sqlx::query_as(
        "SELECT id, title, position, repeats_daily, reward, penalty, penalty_rev, created_on, deleted_on, versions
         FROM small_task WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;

    let row = row.ok_or_else(|| {
        AppError::not_found("Không tìm thấy việc nhỏ này", "small_task_not_found")
    })?;

    let now_ms = plat.clock.now_ms();
    let mut title = row.1;
    let mut repeats = row.3;
    let mut reward = row.4;
    let mut penalty = row.5;
    let mut penalty_rev = row.6;
    let mut changed: Vec<&str> = Vec::new();

    if let Some(t) = patch.title {
        title = clean_required_text(&t, 200, "title")?;
        changed.push("title");
    }
    if let Some(r) = patch.repeats_daily {
        repeats = if r { 1 } else { 0 };
        changed.push("repeats_daily");
    }
    if let Some(rw) = patch.reward {
        reward = clean_optional_text(rw, 300, "reward")?;
        changed.push("reward");
    }
    if let Some(pn) = patch.penalty {
        let cleaned = clean_optional_text(pn, 300, "penalty")?;
        if cleaned != penalty {
            penalty_rev += 1;
            changed.push("penalty_rev");
        }
        penalty = cleaned;
        changed.push("penalty");
    }

    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let new_versions = update_stamp_map(&row.9, &changed, &stamp);

    sqlx::query(
        "UPDATE small_task SET title = ?, repeats_daily = ?, reward = ?, penalty = ?, penalty_rev = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
    )
    .bind(&title)
    .bind(repeats)
    .bind(&reward)
    .bind(&penalty)
    .bind(penalty_rev)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&new_versions)
    .bind(seq)
    .bind(id)
    .execute(&mut **tx)
    .await?;

    list_small_tasks(tx, plat).await
}

async fn apply_done_state(
    tx: &mut Transaction<'_, Sqlite>,
    small_task_id: &str,
    date_str: &str,
    done: bool,
    now_ms: i64,
) -> AppResult<()> {
    let cid = format!("{small_task_id}:{date_str}");
    let existing: Option<(Option<i64>, String)> =
        sqlx::query_as("SELECT deleted_at, versions FROM daily_completion WHERE id = ?")
            .bind(&cid)
            .fetch_optional(&mut **tx)
            .await?;

    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;

    if done {
        match existing {
            Some((_, versions)) => {
                let new_versions = update_stamp_map(&versions, &["deleted_at", "done_at"], &stamp);
                sqlx::query(
                    "UPDATE daily_completion SET deleted_at = NULL, done_at = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
                )
                .bind(now_ms)
                .bind(now_ms)
                .bind(&dev_id)
                .bind(&new_versions)
                .bind(seq)
                .bind(&cid)
                .execute(&mut **tx)
                .await?;
            }
            None => {
                let versions = stamp_map(&["small_task_id", "date", "done_at", "deleted_at"], &stamp);
                sqlx::query(
                    "INSERT INTO daily_completion (id, created_at, updated_at, updated_by, deleted_at, versions, local_seq, small_task_id, date, done_at)
                     VALUES (?, ?, ?, ?, NULL, ?, ?, ?, ?, ?)",
                )
                .bind(&cid)
                .bind(now_ms)
                .bind(now_ms)
                .bind(&dev_id)
                .bind(&versions)
                .bind(seq)
                .bind(small_task_id)
                .bind(date_str)
                .bind(now_ms)
                .execute(&mut **tx)
                .await?;
            }
        }
    } else if let Some((_, versions)) = existing {
        let new_versions = update_stamp_map(&versions, &["deleted_at"], &stamp);
        sqlx::query(
            "UPDATE daily_completion SET deleted_at = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
        )
        .bind(now_ms)
        .bind(now_ms)
        .bind(&dev_id)
        .bind(&new_versions)
        .bind(seq)
        .bind(&cid)
        .execute(&mut **tx)
        .await?;
    } else {
        let prev: Option<(String, String)> = sqlx::query_as(
            "SELECT id, versions FROM daily_completion WHERE small_task_id = ? AND deleted_at IS NULL ORDER BY date DESC LIMIT 1",
        )
        .bind(small_task_id)
        .fetch_optional(&mut **tx)
        .await?;
        if let Some((pid, pvers)) = prev {
            let new_versions = update_stamp_map(&pvers, &["deleted_at"], &stamp);
            sqlx::query(
                "UPDATE daily_completion SET deleted_at = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
            )
            .bind(now_ms)
            .bind(now_ms)
            .bind(&dev_id)
            .bind(&new_versions)
            .bind(seq)
            .bind(&pid)
            .execute(&mut **tx)
            .await?;
        }
    }

    Ok(())
}

pub async fn set_done(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    done: bool,
    plat: &Platform,
) -> AppResult<SmallTaskList> {
    let row: Option<(i64,)> =
        sqlx::query_as("SELECT repeats_daily FROM small_task WHERE id = ? AND deleted_at IS NULL")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?;
    let (repeats_int,) = row.ok_or_else(|| {
        AppError::not_found("Không tìm thấy việc nhỏ này", "small_task_not_found")
    })?;
    let repeats = repeats_int != 0;
    let today_str = plat.clock.today_str();
    let was_done = is_done_on_or_by(tx, id, repeats, &today_str).await?;
    let now_ms = plat.clock.now_ms();

    apply_done_state(tx, id, &today_str, done, now_ms).await?;

    if was_done != done {
        sqlx::query("INSERT INTO tick_undo (small_task_id, date, was_done) VALUES (?, ?, ?)")
            .bind(id)
            .bind(&today_str)
            .bind(if was_done { 1 } else { 0 })
            .execute(&mut **tx)
            .await?;
    }

    list_small_tasks(tx, plat).await
}

pub async fn undo_last_tick(
    tx: &mut Transaction<'_, Sqlite>,
    plat: &Platform,
) -> AppResult<SmallTaskList> {
    let today_str = plat.clock.today_str();
    let row: Option<(i64, String, i64)> = sqlx::query_as(
        "SELECT seq, small_task_id, was_done FROM tick_undo WHERE date = ? ORDER BY seq DESC LIMIT 1",
    )
    .bind(&today_str)
    .fetch_optional(&mut **tx)
    .await?;

    let Some((seq, task_id, was_done)) = row else {
        return Err(AppError::conflict(
            "Không còn thao tác tick nào trong hôm nay để hoàn tác",
            "nothing_to_undo",
        ));
    };

    sqlx::query("DELETE FROM tick_undo WHERE seq = ?")
        .bind(seq)
        .execute(&mut **tx)
        .await?;

    let now_ms = plat.clock.now_ms();
    apply_done_state(tx, &task_id, &today_str, was_done != 0, now_ms).await?;

    list_small_tasks(tx, plat).await
}

pub async fn reorder_small_task(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    after_id: Option<&str>,
    plat: &Platform,
) -> AppResult<SmallTaskList> {
    let today_str = plat.clock.today_str();
    let all_rows: Vec<(String, String, i64, String)> = sqlx::query_as(
        "SELECT id, position, repeats_daily, versions FROM small_task WHERE deleted_at IS NULL ORDER BY position ASC, id ASC",
    )
    .fetch_all(&mut **tx)
    .await?;

    let mut visible: Vec<(String, String, String)> = Vec::new();
    for (tid, pos, rep, vers) in all_rows {
        if is_visible_today(tx, &tid, rep != 0, &today_str).await? {
            visible.push((tid, pos, vers));
        }
    }

    let current_idx = visible.iter().position(|(tid, _, _)| tid == id);
    let Some(idx) = current_idx else {
        return Err(AppError::not_found(
            "Không tìm thấy việc nhỏ này",
            "small_task_not_found",
        ));
    };
    let versions = visible[idx].2.clone();

    let others: Vec<(String, String)> = visible
        .into_iter()
        .filter(|(tid, _, _)| tid != id)
        .map(|(tid, pos, _)| (tid, pos))
        .collect();

    let new_pos = match after_id {
        None => {
            if let Some((_, first_pos)) = others.first() {
                position_between(None, Some(first_pos))
            } else {
                position_after(None)
            }
        }
        Some(aid) => {
            if let Some(pos_idx) = others.iter().position(|(tid, _)| tid == aid) {
                let prev = Some(others[pos_idx].1.as_str());
                let next = others.get(pos_idx + 1).map(|(_, p)| p.as_str());
                position_between(prev, next)
            } else {
                return Err(AppError::not_found(
                    "Không tìm thấy vị trí đích",
                    "after_small_task_not_found",
                ));
            }
        }
    };

    let now_ms = plat.clock.now_ms();
    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let new_versions = update_stamp_map(&versions, &["position"], &stamp);

    sqlx::query(
        "UPDATE small_task SET position = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
    )
    .bind(&new_pos)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&new_versions)
    .bind(seq)
    .bind(id)
    .execute(&mut **tx)
    .await?;

    list_small_tasks(tx, plat).await
}

pub async fn delete_small_task(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<SmallTaskList> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT versions FROM small_task WHERE id = ? AND deleted_at IS NULL")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?;

    let (versions,) = row.ok_or_else(|| {
        AppError::not_found("Không tìm thấy việc nhỏ này", "small_task_not_found")
    })?;

    let now_ms = plat.clock.now_ms();
    let today_str = plat.clock.today_str();
    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let new_versions = update_stamp_map(&versions, &["deleted_at", "deleted_on"], &stamp);

    sqlx::query(
        "UPDATE small_task SET deleted_at = ?, deleted_on = ?, updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?",
    )
    .bind(now_ms)
    .bind(&today_str)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&new_versions)
    .bind(seq)
    .bind(id)
    .execute(&mut **tx)
    .await?;

    list_small_tasks(tx, plat).await
}

pub async fn open_small_tasks_at_end_of(
    tx: &mut Transaction<'_, Sqlite>,
    date: &str,
) -> AppResult<Vec<String>> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT id, repeats_daily FROM small_task
         WHERE created_on <= ? AND (deleted_on IS NULL OR deleted_on > ?)",
    )
    .bind(date)
    .bind(date)
    .fetch_all(&mut **tx)
    .await?;
    let mut open = Vec::new();
    for (id, repeats) in rows {
        if !is_done_on_or_by(tx, &id, repeats != 0, date).await? {
            open.push(id);
        }
    }
    Ok(open)
}

pub async fn close_missed_days(
    tx: &mut Transaction<'_, Sqlite>,
    plat: &Platform,
) -> AppResult<(bool, Vec<Penalty>)> {
    let today = plat.clock.today();
    let today_str = plat.clock.today_str();
    let last_closed_str = db::get_meta(tx, "last_closed_date")
        .await?
        .unwrap_or_else(|| (today - chrono::Duration::days(1)).format("%Y-%m-%d").to_string());

    let last_closed = NaiveDate::parse_from_str(&last_closed_str, "%Y-%m-%d")
        .unwrap_or_else(|_| today - chrono::Duration::days(1));

    if last_closed >= today - chrono::Duration::days(1) {
        return Ok((false, Vec::new()));
    }

    sqlx::query("DELETE FROM tick_undo WHERE date < ?")
        .bind(&today_str)
        .execute(&mut **tx)
        .await?;

    let s = settings::load_settings(tx).await?;
    let small_tasks: Vec<(String, String, i64, Option<String>, i64, String, Option<String>)> =
        sqlx::query_as(
            "SELECT id, title, repeats_daily, penalty, penalty_rev, created_on, deleted_on FROM small_task",
        )
        .fetch_all(&mut **tx)
        .await?;

    let mut created_penalties = Vec::new();
    let mut day = last_closed + chrono::Duration::days(1);
    let end_day = today - chrono::Duration::days(1);

    while day <= end_day {
        let d_str = day.format("%Y-%m-%d").to_string();
        let next_midnight_ms = plat.clock.midnight_ms(day + chrono::Duration::days(1));
        let mut open_tasks: Vec<&(String, String, i64, Option<String>, i64, String, Option<String>)> =
            Vec::new();

        for st in &small_tasks {
            if st.5.as_str() > d_str.as_str() {
                continue;
            }
            if let Some(ref del_on) = st.6 {
                if del_on.as_str() <= d_str.as_str() {
                    continue;
                }
            }
            let done = is_done_on_or_by(tx, &st.0, st.2 != 0, &d_str).await?;
            if !done {
                open_tasks.push(st);
            }
        }

        if !open_tasks.is_empty() {
            if let Some(ref def_text) = s.default_penalty_pomodoro {
                if !def_text.trim().is_empty() {
                    let pid = format!("pomodoro_default:{d_str}");
                    let source_title = format!(
                        "chưa xong danh sách Pomodoro ngày {}/{}",
                        day.format("%d"),
                        day.format("%m")
                    );
                    if let Some(p) = penalties::insert_if_absent(
                        tx,
                        &pid,
                        PenaltyKind::PomodoroDefault,
                        None,
                        None,
                        &source_title,
                        def_text,
                        None,
                        Some(&d_str),
                        next_midnight_ms,
                    )
                    .await?
                    {
                        created_penalties.push(p);
                    }
                }
            }

            for st in open_tasks {
                if let Some(ref own_text) = st.3 {
                    if !own_text.trim().is_empty() {
                        let pid = format!("small_task_own:{}:{}", st.0, st.4);
                        if let Some(p) = penalties::insert_if_absent(
                            tx,
                            &pid,
                            PenaltyKind::SmallTaskOwn,
                            None,
                            Some(&st.0),
                            &st.1,
                            own_text,
                            None,
                            Some(&d_str),
                            next_midnight_ms,
                        )
                        .await?
                        {
                            created_penalties.push(p);
                        }
                    }
                }
            }
        }

        db::set_meta(tx, "last_closed_date", &d_str).await?;
        day += chrono::Duration::days(1);
    }

    Ok((true, created_penalties))
}

type TimerDbRow = (
    Option<String>,
    String,
    Option<String>,
    i64,
    String,
    i64,
    Option<i64>,
    i64,
    // Local day of the last touch: a start, pause, reset or phase end.
    Option<String>,
);

async fn load_timer_row(tx: &mut Transaction<'_, Sqlite>) -> AppResult<TimerDbRow> {
    let row: TimerDbRow = sqlx::query_as(
        "SELECT run_id, status, phase, cycle, mode, phase_total_ms, phase_ends_at, remaining_ms, day
         FROM timer_state WHERE id = 1",
    )
    .fetch_one(&mut **tx)
    .await?;
    Ok(row)
}

async fn save_timer_row(tx: &mut Transaction<'_, Sqlite>, row: &TimerDbRow) -> AppResult<()> {
    sqlx::query(
        "UPDATE timer_state SET run_id = ?, status = ?, phase = ?, cycle = ?, mode = ?, phase_total_ms = ?, phase_ends_at = ?, remaining_ms = ?, day = ? WHERE id = 1",
    )
    .bind(&row.0)
    .bind(&row.1)
    .bind(&row.2)
    .bind(row.3)
    .bind(&row.4)
    .bind(row.5)
    .bind(row.6)
    .bind(row.7)
    .bind(&row.8)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn today_counters(tx: &mut Transaction<'_, Sqlite>, today_str: &str) -> AppResult<(i64, i64)> {
    let row: (i64, i64) = sqlx::query_as(
        "SELECT count(*), COALESCE(sum(minutes), 0) FROM focus_session WHERE deleted_at IS NULL AND date = ?",
    )
    .bind(today_str)
    .fetch_one(&mut **tx)
    .await?;
    Ok(row)
}

async fn current_open_small_task(
    tx: &mut Transaction<'_, Sqlite>,
    today_str: &str,
) -> AppResult<Option<(String, String)>> {
    let rows: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT id, title, repeats_daily FROM small_task WHERE deleted_at IS NULL ORDER BY position ASC, id ASC",
    )
    .fetch_all(&mut **tx)
    .await?;

    for (id, title, rep) in rows {
        let repeats = rep != 0;
        if !is_visible_today(tx, &id, repeats, today_str).await? {
            continue;
        }
        if !is_done_on_or_by(tx, &id, repeats, today_str).await? {
            return Ok(Some((id, title)));
        }
    }
    Ok(None)
}

async fn record_focus_session(
    tx: &mut Transaction<'_, Sqlite>,
    run_id: &str,
    cycle: i64,
    ended_at_ms: i64,
    minutes: i64,
    plat: &Platform,
) -> AppResult<()> {
    let id = format!("{run_id}:{cycle}");
    let existing: Option<(String,)> =
        sqlx::query_as("SELECT id FROM focus_session WHERE id = ?")
            .bind(&id)
            .fetch_optional(&mut **tx)
            .await?;
    if existing.is_some() {
        return Ok(());
    }

    let date_str = plat.clock.date_str_of_ms(ended_at_ms);
    let current = current_open_small_task(tx, &date_str).await?;
    let (st_id, st_title) = match current {
        Some((i, t)) => (Some(i), Some(t)),
        None => (None, None),
    };

    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, ended_at_ms, seq, &dev_id).await?;
    let versions = stamp_map(
        &[
            "ended_at",
            "date",
            "minutes",
            "small_task_id",
            "small_task_title",
        ],
        &stamp,
    );

    sqlx::query(
        "INSERT INTO focus_session (id, created_at, updated_at, updated_by, deleted_at, versions, local_seq, ended_at, date, minutes, small_task_id, small_task_title)
         VALUES (?, ?, ?, ?, NULL, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(ended_at_ms)
    .bind(ended_at_ms)
    .bind(&dev_id)
    .bind(&versions)
    .bind(seq)
    .bind(ended_at_ms)
    .bind(&date_str)
    .bind(minutes.clamp(1, 180))
    .bind(st_id)
    .bind(st_title)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

fn schedule_remaining_alarms(row: &TimerDbRow, s: &settings::Settings, plat: &Platform) {
    if row.1 != "running" {
        plat.alarm.cancel_all();
        return;
    }
    let Some(mut end_ms) = row.6 else {
        plat.alarm.cancel_all();
        return;
    };
    let mut ends = vec![end_ms];
    if row.4 == "continuous" {
        let mut phase = row.2.as_deref().and_then(TimerPhase::from_str).unwrap_or(TimerPhase::Work);
        let mut cycle = row.3;
        loop {
            match phase {
                TimerPhase::Prep => break,
                TimerPhase::Work => {
                    phase = TimerPhase::Rest;
                    end_ms += s.rest_minutes * 60_000;
                    ends.push(end_ms);
                }
                TimerPhase::Rest => {
                    if cycle >= 4 {
                        break;
                    }
                    cycle += 1;
                    phase = TimerPhase::Work;
                    end_ms += s.work_minutes * 60_000;
                    ends.push(end_ms);
                }
            }
        }
    } else if row.2.as_deref() == Some("work") {
        end_ms += s.rest_minutes * 60_000;
        ends.push(end_ms);
    }
    plat.alarm.schedule_phase_ends(&ends);
}

fn build_timer_dto(
    row: &TimerDbRow,
    now_ms: i64,
    sessions_today: i64,
    focus_minutes_today: i64,
    plat: &Platform,
) -> Timer {
    let status = TimerStatus::from_str(&row.1);
    let phase = row.2.as_deref().and_then(TimerPhase::from_str);
    let mode = TimerMode::from_str(&row.4);
    let remaining_ms = if status == TimerStatus::Running {
        row.6.map(|e| (e - now_ms).max(0)).unwrap_or(0)
    } else {
        row.7.max(0)
    };
    Timer {
        status,
        phase,
        mode,
        cycle: row.3,
        phase_total_ms: row.5.max(0),
        remaining_ms,
        phase_ends_at: if status == TimerStatus::Running { row.6 } else { None },
        sessions_today,
        focus_minutes_today,
        alarm_ready: plat.alarm.is_ready(),
    }
}

fn make_idle(row: &mut TimerDbRow) {
    row.0 = None;
    row.1 = "idle".to_string();
    row.2 = None;
    row.3 = 1;
    row.5 = 0;
    row.6 = None;
    row.7 = 0;
}

pub struct Reconciled {
    pub timer: Timer,
    pub ended: Vec<TimerPhase>,
    /// A timer left paused or waiting on an earlier day went back to idle.
    pub new_day: bool,
}

pub async fn reconcile_timer(
    tx: &mut Transaction<'_, Sqlite>,
    plat: &Platform,
) -> AppResult<Reconciled> {
    let mut row = load_timer_row(tx).await?;
    let s = settings::load_settings(tx).await?;
    let now_ms = plat.clock.now_ms();
    let mut ended_phases = Vec::new();

    while row.1 == "running" {
        let Some(end_ms) = row.6 else {
            break;
        };
        if end_ms > now_ms {
            break;
        }
        let phase = row
            .2
            .as_deref()
            .and_then(TimerPhase::from_str)
            .unwrap_or(TimerPhase::Work);
        let run_id = row.0.clone().unwrap_or_else(|| "run".to_string());

        if phase == TimerPhase::Work {
            let mins = (row.5 / 60_000).max(1);
            record_focus_session(tx, &run_id, row.3, end_ms, mins, plat).await?;
        }

        let (notif_title, notif_body) = match phase {
            TimerPhase::Prep => ("Hết giờ chuẩn bị", "Bấm Chạy để bắt đầu phiên làm việc."),
            TimerPhase::Work => ("Xong phiên làm việc!", "Nghỉ ngắn một chút nhé."),
            TimerPhase::Rest => ("Hết giờ nghỉ", "Sẵn sàng cho vòng tiếp theo."),
        };
        plat.alarm.ring_and_notify(notif_title, notif_body);
        ended_phases.push(phase);
        row.8 = Some(plat.clock.date_str_of_ms(end_ms));

        match phase {
            TimerPhase::Prep => {
                make_idle(&mut row);
                break;
            }
            TimerPhase::Work => {
                let dur = s.rest_minutes * 60_000;
                row.2 = Some("rest".to_string());
                row.5 = dur;
                row.6 = Some(end_ms + dur);
                row.7 = dur;
            }
            TimerPhase::Rest => {
                if row.3 >= 4 {
                    make_idle(&mut row);
                    break;
                } else if row.4 == "stepwise" {
                    let dur = s.work_minutes * 60_000;
                    row.1 = "waiting".to_string();
                    row.2 = Some("work".to_string());
                    row.3 += 1;
                    row.5 = dur;
                    row.6 = None;
                    row.7 = dur;
                    break;
                } else {
                    let dur = s.work_minutes * 60_000;
                    row.2 = Some("work".to_string());
                    row.3 += 1;
                    row.5 = dur;
                    row.6 = Some(end_ms + dur);
                    row.7 = dur;
                }
            }
        }
    }

    if !ended_phases.is_empty() {
        save_timer_row(tx, &row).await?;
        schedule_remaining_alarms(&row, &s, plat);
    }

    let today_str = plat.clock.today_str();
    // A phase still running over midnight is left alone; only an abandoned run is dropped.
    let new_day = matches!(row.1.as_str(), "paused" | "waiting")
        && row.8.as_deref().is_none_or(|day| day < today_str.as_str());
    if new_day {
        make_idle(&mut row);
        row.4 = s.timer_mode.as_str().to_string();
        save_timer_row(tx, &row).await?;
    }

    let (sessions_today, focus_minutes_today) = today_counters(tx, &today_str).await?;
    let dto = build_timer_dto(&row, now_ms, sessions_today, focus_minutes_today, plat);
    Ok(Reconciled { timer: dto, ended: ended_phases, new_day })
}

pub async fn timer_get(
    tx: &mut Transaction<'_, Sqlite>,
    plat: &Platform,
) -> AppResult<Reconciled> {
    reconcile_timer(tx, plat).await
}

pub async fn timer_start(
    tx: &mut Transaction<'_, Sqlite>,
    plat: &Platform,
) -> AppResult<Timer> {
    reconcile_timer(tx, plat).await?;
    let mut row = load_timer_row(tx).await?;
    let s = settings::load_settings(tx).await?;
    let now_ms = plat.clock.now_ms();

    match row.1.as_str() {
        "running" => {
            return Err(AppError::conflict(
                "Đồng hồ đang chạy",
                "timer_already_running",
            ));
        }
        "paused" | "waiting" => {
            row.1 = "running".to_string();
            row.6 = Some(now_ms + row.7);
        }
        _ => {
            let run_id = plat.random.new_uuid_v7(now_ms);
            let dur = s.work_minutes * 60_000;
            row.0 = Some(run_id);
            row.1 = "running".to_string();
            row.2 = Some("work".to_string());
            row.3 = 1;
            row.4 = s.timer_mode.as_str().to_string();
            row.5 = dur;
            row.6 = Some(now_ms + dur);
            row.7 = dur;
        }
    }

    row.8 = Some(plat.clock.today_str());
    save_timer_row(tx, &row).await?;
    schedule_remaining_alarms(&row, &s, plat);

    let today_str = plat.clock.today_str();
    let (sessions_today, focus_minutes_today) = today_counters(tx, &today_str).await?;
    Ok(build_timer_dto(&row, now_ms, sessions_today, focus_minutes_today, plat))
}

pub async fn timer_select(
    tx: &mut Transaction<'_, Sqlite>,
    part: TimerPart,
    plat: &Platform,
) -> AppResult<Timer> {
    let current = reconcile_timer(tx, plat).await?.timer;
    let selected = match current.phase {
        Some(TimerPhase::Prep) => TimerPart::Prep,
        _ => TimerPart::Focus,
    };
    if selected == part {
        return Ok(current);
    }

    let mut row = load_timer_row(tx).await?;
    let s = settings::load_settings(tx).await?;
    let now_ms = plat.clock.now_ms();
    let today_str = plat.clock.today_str();

    make_idle(&mut row);
    row.4 = s.timer_mode.as_str().to_string();
    if part == TimerPart::Prep {
        if s.prep_minutes == 0 {
            return Err(AppError::validation(
                "Hãy đặt thời gian chuẩn bị ít nhất 1 phút",
                "prep_is_zero",
            )
            .with_field("part"));
        }
        let dur = s.prep_minutes * 60_000;
        row.0 = Some(plat.random.new_uuid_v7(now_ms));
        row.1 = "waiting".to_string();
        row.2 = Some("prep".to_string());
        row.5 = dur;
        row.7 = dur;
        row.8 = Some(today_str.clone());
    }
    save_timer_row(tx, &row).await?;
    plat.alarm.cancel_all();

    let (sessions_today, focus_minutes_today) = today_counters(tx, &today_str).await?;
    Ok(build_timer_dto(&row, now_ms, sessions_today, focus_minutes_today, plat))
}

pub async fn timer_pause(
    tx: &mut Transaction<'_, Sqlite>,
    plat: &Platform,
) -> AppResult<Timer> {
    reconcile_timer(tx, plat).await?;
    let mut row = load_timer_row(tx).await?;
    let now_ms = plat.clock.now_ms();

    if row.1 != "running" {
        return Err(AppError::conflict(
            "Đồng hồ không đang chạy",
            "timer_not_running",
        ));
    }

    let rem = row.6.map(|e| (e - now_ms).max(0)).unwrap_or(row.7);
    row.1 = "paused".to_string();
    row.6 = None;
    row.7 = rem;

    row.8 = Some(plat.clock.today_str());
    save_timer_row(tx, &row).await?;
    plat.alarm.cancel_all();

    let today_str = plat.clock.today_str();
    let (sessions_today, focus_minutes_today) = today_counters(tx, &today_str).await?;
    Ok(build_timer_dto(&row, now_ms, sessions_today, focus_minutes_today, plat))
}

pub async fn timer_reset_phase(
    tx: &mut Transaction<'_, Sqlite>,
    plat: &Platform,
) -> AppResult<Timer> {
    reconcile_timer(tx, plat).await?;
    let mut row = load_timer_row(tx).await?;
    let now_ms = plat.clock.now_ms();

    if row.1 == "idle" {
        return Err(AppError::conflict(
            "Đồng hồ đang ở trạng thái nghỉ",
            "timer_idle",
        ));
    }

    row.1 = "paused".to_string();
    row.6 = None;
    row.7 = row.5;

    row.8 = Some(plat.clock.today_str());
    save_timer_row(tx, &row).await?;
    plat.alarm.cancel_all();

    let today_str = plat.clock.today_str();
    let (sessions_today, focus_minutes_today) = today_counters(tx, &today_str).await?;
    Ok(build_timer_dto(&row, now_ms, sessions_today, focus_minutes_today, plat))
}
