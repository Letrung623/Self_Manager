use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use crate::db::{self, delete_row, insert_row, is_live, reorder_row, update_row};
use crate::error::{AppError, AppResult};
use crate::penalties::{self, Penalty, PenaltyKind, PenaltyState};
use crate::platform::Platform;
use crate::settings::{self, deserialize_double_option, Settings, TimerMode};
use crate::util::{clean_optional_text, clean_required_text, position_after};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::FromRow)]
#[ts(export)]
pub struct SmallTask {
    pub id: String,
    pub title: String,
    pub repeats_daily: bool,
    #[sqlx(skip)]
    pub done: bool,
    pub reward: Option<String>,
    pub penalty: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(default, deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct SmallTaskPatch {
    pub title: Option<String>,
    pub repeats_daily: Option<bool>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub reward: Option<Option<String>>,
    #[serde(deserialize_with = "deserialize_double_option")]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
#[ts(export)]
pub enum TimerStatus {
    Idle,
    Running,
    Paused,
    Waiting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
#[ts(export)]
pub enum TimerPhase {
    Prep,
    Work,
    Rest,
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

#[derive(sqlx::FromRow)]
struct SmallTaskRow {
    #[sqlx(flatten)]
    task: SmallTask,
    position: String,
    penalty_rev: i64,
}

fn small_task_not_found() -> AppError {
    AppError::not_found("Không tìm thấy việc nhỏ này", "small_task_not_found")
}

/// A daily task must be done on that very day, any other task on that day or before.
async fn is_done_on_or_by(tx: &mut Transaction<'_, Sqlite>, task: &SmallTask, date_str: &str) -> AppResult<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM daily_completion
         WHERE small_task_id = ?1 AND deleted_at IS NULL AND (date = ?2 OR (NOT ?3 AND date < ?2)))",
    )
    .bind(&task.id)
    .bind(date_str)
    .bind(task.repeats_daily)
    .fetch_one(&mut **tx)
    .await?)
}

/// The list as shown on `date_str`: a task that does not repeat is gone the day after it was done.
async fn small_tasks_on(tx: &mut Transaction<'_, Sqlite>, date_str: &str) -> AppResult<Vec<SmallTaskRow>> {
    let mut rows: Vec<SmallTaskRow> = sqlx::query_as(
        "SELECT * FROM small_task
         WHERE deleted_at IS NULL
           AND (repeats_daily OR NOT EXISTS (
                SELECT 1 FROM daily_completion c
                WHERE c.small_task_id = small_task.id AND c.date < ? AND c.deleted_at IS NULL))
         ORDER BY position ASC, id ASC",
    )
    .bind(date_str)
    .fetch_all(&mut **tx)
    .await?;
    for row in &mut rows {
        row.task.done = is_done_on_or_by(tx, &row.task, date_str).await?;
    }
    Ok(rows)
}

async fn load_small_task(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<SmallTaskRow> {
    sqlx::query_as("SELECT * FROM small_task WHERE id = ? AND deleted_at IS NULL")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(small_task_not_found)
}

pub async fn list_small_tasks(
    tx: &mut Transaction<'_, Sqlite>,
    plat: &Platform,
) -> AppResult<SmallTaskList> {
    let date = plat.clock.today_str();
    let items: Vec<SmallTask> = small_tasks_on(tx, &date).await?.into_iter().map(|r| r.task).collect();
    let can_undo = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM tick_undo WHERE date = ?)")
        .bind(&date)
        .fetch_one(&mut **tx)
        .await?;
    Ok(SmallTaskList {
        date,
        total: items.len() as i64,
        done: items.iter().filter(|t| t.done).count() as i64,
        current_id: items.iter().find(|t| !t.done).map(|t| t.id.clone()),
        items,
        can_undo,
        reward_text: settings::load_settings(tx).await?.default_reward_pomodoro,
    })
}

pub async fn create_small_task(
    tx: &mut Transaction<'_, Sqlite>,
    title: &str,
    plat: &Platform,
) -> AppResult<SmallTaskList> {
    let cleaned = clean_required_text(title, 200, "title")?;
    let now_ms = plat.clock.now_ms();
    let id = plat.random.new_uuid_v7(now_ms);
    let last_pos: Option<String> = sqlx::query_scalar(
        "SELECT position FROM small_task WHERE deleted_at IS NULL ORDER BY position DESC, id DESC LIMIT 1",
    )
    .fetch_optional(&mut **tx)
    .await?;
    let cells = [
        ("title", json!(cleaned)),
        ("position", json!(position_after(last_pos.as_deref()))),
        ("repeats_daily", json!(false)),
        ("penalty_rev", json!(1)),
        ("created_on", json!(plat.clock.today_str())),
    ];
    insert_row(tx, "small_task", &id, now_ms, &cells).await?;
    list_small_tasks(tx, plat).await
}

pub async fn update_small_task(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    patch: SmallTaskPatch,
    plat: &Platform,
) -> AppResult<SmallTaskList> {
    let row = load_small_task(tx, id).await?;
    let mut cells = Vec::new();
    if let Some(title) = patch.title {
        cells.push(("title", json!(clean_required_text(&title, 200, "title")?)));
    }
    if let Some(repeats) = patch.repeats_daily {
        cells.push(("repeats_daily", json!(repeats)));
    }
    if let Some(reward) = patch.reward {
        cells.push(("reward", json!(clean_optional_text(reward, 300, "reward")?)));
    }
    if let Some(penalty) = patch.penalty {
        let penalty = clean_optional_text(penalty, 300, "penalty")?;
        if penalty != row.task.penalty {
            cells.push(("penalty_rev", json!(row.penalty_rev + 1)));
        }
        cells.push(("penalty", json!(penalty)));
    }
    update_row(tx, "small_task", id, plat.clock.now_ms(), &cells).await?;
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
    let table = "daily_completion";
    let existing: Option<String> = sqlx::query_scalar("SELECT id FROM daily_completion WHERE id = ?")
        .bind(&cid)
        .fetch_optional(&mut **tx)
        .await?;

    if done {
        let mut cells = vec![("deleted_at", json!(null)), ("done_at", json!(now_ms))];
        if existing.is_some() {
            return update_row(tx, table, &cid, now_ms, &cells).await;
        }
        cells.push(("small_task_id", json!(small_task_id)));
        cells.push(("date", json!(date_str)));
        return insert_row(tx, table, &cid, now_ms, &cells).await;
    }

    let undone = match existing {
        Some(id) => Some(id),
        None => {
            sqlx::query_scalar(
                "SELECT id FROM daily_completion WHERE small_task_id = ? AND deleted_at IS NULL ORDER BY date DESC LIMIT 1",
            )
            .bind(small_task_id)
            .fetch_optional(&mut **tx)
            .await?
        }
    };
    match undone {
        Some(id) => delete_row(tx, table, &id, now_ms).await,
        None => Ok(()),
    }
}

pub async fn set_done(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    done: bool,
    plat: &Platform,
) -> AppResult<SmallTaskList> {
    let task = load_small_task(tx, id).await?.task;
    let today_str = plat.clock.today_str();
    let was_done = is_done_on_or_by(tx, &task, &today_str).await?;

    apply_done_state(tx, id, &today_str, done, plat.clock.now_ms()).await?;

    if was_done != done {
        sqlx::query("INSERT INTO tick_undo (small_task_id, date, was_done) VALUES (?, ?, ?)")
            .bind(id)
            .bind(&today_str)
            .bind(was_done)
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
    let (seq, task_id, was_done): (i64, String, bool) = sqlx::query_as(
        "SELECT seq, small_task_id, was_done FROM tick_undo WHERE date = ? ORDER BY seq DESC LIMIT 1",
    )
    .bind(&today_str)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| {
        AppError::conflict("Không còn thao tác tick nào trong hôm nay để hoàn tác", "nothing_to_undo")
    })?;

    sqlx::query("DELETE FROM tick_undo WHERE seq = ?")
        .bind(seq)
        .execute(&mut **tx)
        .await?;

    apply_done_state(tx, &task_id, &today_str, was_done, plat.clock.now_ms()).await?;
    list_small_tasks(tx, plat).await
}

pub async fn reorder_small_task(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    after_id: Option<&str>,
    plat: &Platform,
) -> AppResult<SmallTaskList> {
    let mut others: Vec<(String, String)> = small_tasks_on(tx, &plat.clock.today_str())
        .await?
        .into_iter()
        .map(|r| (r.task.id, r.position))
        .collect();
    let at = others.iter().position(|(other, _)| other == id).ok_or_else(small_task_not_found)?;
    others.remove(at);
    reorder_row(tx, "small_task", id, after_id, &others, plat.clock.now_ms()).await?;
    list_small_tasks(tx, plat).await
}

pub async fn delete_small_task(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    plat: &Platform,
) -> AppResult<SmallTaskList> {
    if !is_live(tx, "small_task", id).await? {
        return Err(small_task_not_found());
    }
    let now_ms = plat.clock.now_ms();
    let cells = [("deleted_at", json!(now_ms)), ("deleted_on", json!(plat.clock.today_str()))];
    update_row(tx, "small_task", id, now_ms, &cells).await?;
    list_small_tasks(tx, plat).await
}

async fn open_rows_at_end_of(tx: &mut Transaction<'_, Sqlite>, date: &str) -> AppResult<Vec<SmallTaskRow>> {
    let rows: Vec<SmallTaskRow> = sqlx::query_as(
        "SELECT * FROM small_task WHERE created_on <= ?1 AND (deleted_on IS NULL OR deleted_on > ?1)",
    )
    .bind(date)
    .fetch_all(&mut **tx)
    .await?;
    let mut open = Vec::new();
    for row in rows {
        if !is_done_on_or_by(tx, &row.task, date).await? {
            open.push(row);
        }
    }
    Ok(open)
}

pub async fn open_small_tasks_at_end_of(
    tx: &mut Transaction<'_, Sqlite>,
    date: &str,
) -> AppResult<Vec<String>> {
    Ok(open_rows_at_end_of(tx, date).await?.into_iter().map(|r| r.task.id).collect())
}

pub async fn close_missed_days(
    tx: &mut Transaction<'_, Sqlite>,
    plat: &Platform,
) -> AppResult<(bool, Vec<Penalty>)> {
    let yesterday = plat.clock.today() - chrono::Duration::days(1);
    let last_closed = db::get_meta(tx, "last_closed_date")
        .await?
        .and_then(|date| NaiveDate::parse_from_str(&date, "%Y-%m-%d").ok())
        .unwrap_or(yesterday);
    if last_closed >= yesterday {
        return Ok((false, Vec::new()));
    }

    sqlx::query("DELETE FROM tick_undo WHERE date < ?")
        .bind(plat.clock.today_str())
        .execute(&mut **tx)
        .await?;

    let default_penalty = settings::load_settings(tx).await?.default_penalty_pomodoro.unwrap_or_default();
    let mut created = Vec::new();
    let mut day = last_closed;
    while day < yesterday {
        day += chrono::Duration::days(1);
        let date = day.format("%Y-%m-%d").to_string();
        let penalty = |id: String, kind, source_id, source_title, text| Penalty {
            id,
            kind,
            source_id,
            source_title,
            text,
            due_at: None,
            for_date: Some(date.clone()),
            state: PenaltyState::Pending,
            created_at: plat.clock.midnight_ms(day + chrono::Duration::days(1)),
        };
        let open = open_rows_at_end_of(tx, &date).await?;
        if !open.is_empty() {
            let default = penalty(
                format!("pomodoro_default:{date}"),
                PenaltyKind::PomodoroDefault,
                None,
                format!("chưa xong danh sách Pomodoro ngày {}", day.format("%d/%m")),
                default_penalty.clone(),
            );
            created.extend(penalties::insert_if_absent(tx, default).await?);
        }
        for SmallTaskRow { task, penalty_rev, .. } in open {
            let own = penalty(
                format!("small_task_own:{}:{penalty_rev}", task.id),
                PenaltyKind::SmallTaskOwn,
                Some(task.id),
                task.title,
                task.penalty.unwrap_or_default(),
            );
            created.extend(penalties::insert_if_absent(tx, own).await?);
        }
        db::set_meta(tx, "last_closed_date", &date).await?;
    }
    Ok((true, created))
}

#[derive(sqlx::FromRow)]
pub(crate) struct TimerRow {
    run_id: Option<String>,
    status: TimerStatus,
    phase: Option<TimerPhase>,
    cycle: i64,
    mode: TimerMode,
    phase_total_ms: i64,
    phase_ends_at: Option<i64>,
    remaining_ms: i64,
    day: Option<String>,
}

impl TimerRow {
    async fn load(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Self> {
        Ok(sqlx::query_as("SELECT * FROM timer_state WHERE id = 1").fetch_one(&mut **tx).await?)
    }

    async fn save(&self, tx: &mut Transaction<'_, Sqlite>) -> AppResult<()> {
        sqlx::query(
            "UPDATE timer_state SET run_id = ?, status = ?, phase = ?, cycle = ?, mode = ?, phase_total_ms = ?, phase_ends_at = ?, remaining_ms = ?, day = ? WHERE id = 1",
        )
        .bind(&self.run_id)
        .bind(self.status)
        .bind(self.phase)
        .bind(self.cycle)
        .bind(self.mode)
        .bind(self.phase_total_ms)
        .bind(self.phase_ends_at)
        .bind(self.remaining_ms)
        .bind(&self.day)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    fn make_idle(&mut self) {
        self.run_id = None;
        self.status = TimerStatus::Idle;
        self.phase = None;
        self.cycle = 1;
        self.phase_total_ms = 0;
        self.phase_ends_at = None;
        self.remaining_ms = 0;
    }

    /// `start_ms` is when the phase starts to count down; `None` when it waits for the user.
    fn enter(&mut self, phase: TimerPhase, s: &Settings, start_ms: Option<i64>) {
        let total_ms = phase_ms(phase, s);
        self.phase = Some(phase);
        self.phase_total_ms = total_ms;
        self.phase_ends_at = start_ms.map(|start| start + total_ms);
        self.remaining_ms = total_ms;
    }

    async fn into_timer(
        self,
        tx: &mut Transaction<'_, Sqlite>,
        now_ms: i64,
        plat: &Platform,
    ) -> AppResult<Timer> {
        let (sessions_today, focus_minutes_today) = sqlx::query_as(
            "SELECT count(*), COALESCE(sum(minutes), 0) FROM focus_session WHERE deleted_at IS NULL AND date = ?",
        )
        .bind(plat.clock.today_str())
        .fetch_one(&mut **tx)
        .await?;
        let running = self.status == TimerStatus::Running;
        let phase_ends_at = self.phase_ends_at.filter(|_| running);
        let remaining_ms = if running {
            phase_ends_at.map_or(0, |end| end - now_ms)
        } else {
            self.remaining_ms
        };
        Ok(Timer {
            status: self.status,
            phase: self.phase,
            mode: self.mode,
            cycle: self.cycle,
            phase_total_ms: self.phase_total_ms.max(0),
            remaining_ms: remaining_ms.max(0),
            phase_ends_at,
            sessions_today,
            focus_minutes_today,
            alarm_ready: plat.alarm.is_ready(),
        })
    }
}

fn phase_ms(phase: TimerPhase, s: &Settings) -> i64 {
    let minutes = match phase {
        TimerPhase::Prep => s.prep_minutes,
        TimerPhase::Work => s.work_minutes,
        TimerPhase::Rest => s.rest_minutes,
    };
    minutes * 60_000
}

/// A phase that has not started yet takes the lengths the user just set.
pub(crate) async fn apply_new_lengths(tx: &mut Transaction<'_, Sqlite>, s: &Settings) -> AppResult<()> {
    let mut row = TimerRow::load(tx).await?;
    let untouched = row.status == TimerStatus::Paused && row.phase_total_ms == row.remaining_ms;
    let Some(phase) = row.phase.filter(|_| untouched || row.status == TimerStatus::Waiting) else {
        return Ok(());
    };
    if phase == TimerPhase::Prep && s.prep_minutes == 0 {
        row.make_idle();
    } else {
        row.enter(phase, s, None);
    }
    row.save(tx).await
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
    let existing: Option<String> = sqlx::query_scalar("SELECT id FROM focus_session WHERE id = ?")
        .bind(&id)
        .fetch_optional(&mut **tx)
        .await?;
    if existing.is_some() {
        return Ok(());
    }

    let date_str = plat.clock.date_str_of_ms(ended_at_ms);
    let current = small_tasks_on(tx, &date_str).await?.into_iter().map(|r| r.task).find(|t| !t.done);
    let cells = [
        ("ended_at", json!(ended_at_ms)),
        ("date", json!(date_str)),
        ("minutes", json!(minutes.clamp(1, 180))),
        ("small_task_id", json!(current.as_ref().map(|t| &t.id))),
        ("small_task_title", json!(current.as_ref().map(|t| &t.title))),
    ];
    insert_row(tx, "focus_session", &id, ended_at_ms, &cells).await
}

fn schedule_remaining_alarms(row: &TimerRow, s: &Settings, plat: &Platform) {
    let Some(mut end_ms) = row.phase_ends_at.filter(|_| row.status == TimerStatus::Running) else {
        plat.alarm.cancel_all();
        return;
    };
    let mut ends = vec![end_ms];
    let mut phase = row.phase.unwrap_or(TimerPhase::Work);
    let mut cycle = row.cycle;
    loop {
        phase = match phase {
            TimerPhase::Work => TimerPhase::Rest,
            TimerPhase::Rest if row.mode == TimerMode::Continuous && cycle < 4 => {
                cycle += 1;
                TimerPhase::Work
            }
            _ => break,
        };
        end_ms += phase_ms(phase, s);
        ends.push(end_ms);
    }
    plat.alarm.schedule_phase_ends(&ends);
}

pub struct Reconciled {
    pub timer: Timer,
    pub ended: Vec<TimerPhase>,
    pub new_day: bool,
}

pub async fn reconcile_timer(
    tx: &mut Transaction<'_, Sqlite>,
    plat: &Platform,
) -> AppResult<Reconciled> {
    let mut row = TimerRow::load(tx).await?;
    let s = settings::load_settings(tx).await?;
    let now_ms = plat.clock.now_ms();
    let mut ended = Vec::new();

    while row.status == TimerStatus::Running {
        let Some(end_ms) = row.phase_ends_at.filter(|end| *end <= now_ms) else {
            break;
        };
        let phase = row.phase.unwrap_or(TimerPhase::Work);
        if phase == TimerPhase::Work {
            let run_id = row.run_id.as_deref().unwrap_or("run");
            let minutes = (row.phase_total_ms / 60_000).max(1);
            record_focus_session(tx, run_id, row.cycle, end_ms, minutes, plat).await?;
        }

        let (title, body) = match phase {
            TimerPhase::Prep => ("Hết giờ chuẩn bị", "Bấm Chạy để bắt đầu phiên làm việc."),
            TimerPhase::Work => ("Xong phiên làm việc!", "Nghỉ ngắn một chút nhé."),
            TimerPhase::Rest => ("Hết giờ nghỉ", "Sẵn sàng cho vòng tiếp theo."),
        };
        plat.alarm.ring_and_notify(title, body);
        ended.push(phase);
        row.day = Some(plat.clock.date_str_of_ms(end_ms));

        match phase {
            TimerPhase::Work => row.enter(TimerPhase::Rest, &s, Some(end_ms)),
            TimerPhase::Rest if row.cycle < 4 => {
                row.cycle += 1;
                if row.mode == TimerMode::Stepwise {
                    row.status = TimerStatus::Waiting;
                    row.enter(TimerPhase::Work, &s, None);
                } else {
                    row.enter(TimerPhase::Work, &s, Some(end_ms));
                }
            }
            TimerPhase::Prep | TimerPhase::Rest => row.make_idle(),
        }
    }

    if !ended.is_empty() {
        row.save(tx).await?;
        schedule_remaining_alarms(&row, &s, plat);
    }

    let new_day = matches!(row.status, TimerStatus::Paused | TimerStatus::Waiting)
        && row.day.as_ref().is_none_or(|day| *day < plat.clock.today_str());
    if new_day {
        row.make_idle();
        row.mode = s.timer_mode;
        row.save(tx).await?;
    }

    let timer = row.into_timer(tx, now_ms, plat).await?;
    Ok(Reconciled { timer, ended, new_day })
}

pub async fn timer_start(
    tx: &mut Transaction<'_, Sqlite>,
    plat: &Platform,
) -> AppResult<Timer> {
    reconcile_timer(tx, plat).await?;
    let mut row = TimerRow::load(tx).await?;
    let s = settings::load_settings(tx).await?;
    let now_ms = plat.clock.now_ms();

    match row.status {
        TimerStatus::Running => {
            return Err(AppError::conflict(
                "Đồng hồ đang chạy",
                "timer_already_running",
            ));
        }
        TimerStatus::Paused | TimerStatus::Waiting => {
            row.phase_ends_at = Some(now_ms + row.remaining_ms);
        }
        TimerStatus::Idle => {
            row.run_id = Some(plat.random.new_uuid_v7(now_ms));
            row.cycle = 1;
            row.mode = s.timer_mode;
            row.enter(TimerPhase::Work, &s, Some(now_ms));
        }
    }

    row.status = TimerStatus::Running;
    row.day = Some(plat.clock.today_str());
    row.save(tx).await?;
    schedule_remaining_alarms(&row, &s, plat);
    row.into_timer(tx, now_ms, plat).await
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

    let mut row = TimerRow::load(tx).await?;
    let s = settings::load_settings(tx).await?;
    let now_ms = plat.clock.now_ms();

    row.make_idle();
    row.mode = s.timer_mode;
    if part == TimerPart::Prep {
        if s.prep_minutes == 0 {
            return Err(AppError::validation(
                "Hãy đặt thời gian chuẩn bị ít nhất 1 phút",
                "prep_is_zero",
            )
            .with_field("part"));
        }
        row.run_id = Some(plat.random.new_uuid_v7(now_ms));
        row.status = TimerStatus::Waiting;
        row.day = Some(plat.clock.today_str());
        row.enter(TimerPhase::Prep, &s, None);
    }
    row.save(tx).await?;
    plat.alarm.cancel_all();
    row.into_timer(tx, now_ms, plat).await
}

/// Stops the countdown with this much time left.
async fn pause_with(
    tx: &mut Transaction<'_, Sqlite>,
    mut row: TimerRow,
    remaining_ms: i64,
    now_ms: i64,
    plat: &Platform,
) -> AppResult<Timer> {
    row.status = TimerStatus::Paused;
    row.phase_ends_at = None;
    row.remaining_ms = remaining_ms;
    row.day = Some(plat.clock.today_str());
    row.save(tx).await?;
    plat.alarm.cancel_all();
    row.into_timer(tx, now_ms, plat).await
}

pub async fn timer_pause(
    tx: &mut Transaction<'_, Sqlite>,
    plat: &Platform,
) -> AppResult<Timer> {
    reconcile_timer(tx, plat).await?;
    let row = TimerRow::load(tx).await?;
    let now_ms = plat.clock.now_ms();

    if row.status != TimerStatus::Running {
        return Err(AppError::conflict(
            "Đồng hồ không đang chạy",
            "timer_not_running",
        ));
    }

    let remaining_ms = row.phase_ends_at.map_or(row.remaining_ms, |end| (end - now_ms).max(0));
    pause_with(tx, row, remaining_ms, now_ms, plat).await
}

pub async fn timer_reset_phase(
    tx: &mut Transaction<'_, Sqlite>,
    plat: &Platform,
) -> AppResult<Timer> {
    reconcile_timer(tx, plat).await?;
    let row = TimerRow::load(tx).await?;
    let now_ms = plat.clock.now_ms();

    if row.status == TimerStatus::Idle {
        return Err(AppError::conflict(
            "Đồng hồ đang ở trạng thái nghỉ",
            "timer_idle",
        ));
    }

    let total_ms = row.phase_total_ms;
    pause_with(tx, row, total_ms, now_ms, plat).await
}
