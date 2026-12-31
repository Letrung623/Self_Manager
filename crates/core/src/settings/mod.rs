use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use crate::db::{self, device_name, make_stamp, next_local_seq, stamp_map};
use crate::error::{AppError, AppResult};
use crate::platform::Platform;
use crate::util::{clean_optional_text, clean_required_text};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
#[ts(export)]
pub enum TimerMode {
    Continuous,
    Stepwise,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Settings {
    pub owner_name: Option<String>,
    pub default_reward_pomodoro: Option<String>,
    pub default_penalty_overdue: Option<String>,
    pub default_penalty_pomodoro: Option<String>,
    pub night_enabled: bool,
    pub prep_minutes: i64,
    pub work_minutes: i64,
    pub rest_minutes: i64,
    pub timer_mode: TimerMode,
    pub first_launch_done: bool,
    pub remind_events: bool,
    pub remind_events_minutes: i64,
    pub remind_deadlines: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            owner_name: None,
            default_reward_pomodoro: None,
            default_penalty_overdue: None,
            default_penalty_pomodoro: None,
            night_enabled: false,
            prep_minutes: 10,
            work_minutes: 25,
            rest_minutes: 5,
            timer_mode: TimerMode::Continuous,
            first_launch_done: false,
            remind_events: true,
            remind_events_minutes: 15,
            remind_deadlines: true,
        }
    }
}

pub fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(default, deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct SettingsPatch {
    #[serde(deserialize_with = "deserialize_double_option")]
    pub owner_name: Option<Option<String>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub default_reward_pomodoro: Option<Option<String>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub default_penalty_overdue: Option<Option<String>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub default_penalty_pomodoro: Option<Option<String>>,
    pub night_enabled: Option<bool>,
    pub prep_minutes: Option<i64>,
    pub work_minutes: Option<i64>,
    pub rest_minutes: Option<i64>,
    pub timer_mode: Option<TimerMode>,
    pub first_launch_done: Option<bool>,
    pub remind_events: Option<bool>,
    pub remind_events_minutes: Option<i64>,
    pub remind_deadlines: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
#[ts(export)]
pub enum DeviceType {
    Phone,
    Computer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::FromRow)]
#[ts(export)]
pub struct Device {
    #[sqlx(rename = "device_id")]
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    #[sqlx(rename = "type")]
    pub device_type: DeviceType,
    #[sqlx(skip)]
    pub connected: bool,
    pub last_synced_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SyncState {
    Unpaired,
    Synced,
    Syncing,
    Disconnected,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SyncProblem {
    None,
    NoNetwork,
    PeerUnreachable,
    VersionMismatch,
    ClockSkew,
    PermissionNeeded,
    NotPaired,
    BadData,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SyncStatus {
    pub state: SyncState,
    pub this_device_name: String,
    pub devices: Vec<Device>,
    pub problem: SyncProblem,
    pub problem_device_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AppState {
    pub today: String,
    pub weekday: i64,
    pub iso_week: i64,
    pub platform: String,
}

pub async fn get_raw_setting(
    tx: &mut Transaction<'_, Sqlite>,
    key: &str,
) -> AppResult<Option<Value>> {
    let raw: Option<String> =
        sqlx::query_scalar("SELECT value FROM setting WHERE id = ? AND deleted_at IS NULL")
            .bind(key)
            .fetch_optional(&mut **tx)
            .await?;
    Ok(raw.map(|raw| serde_json::from_str(&raw).unwrap_or(Value::Null)))
}

pub async fn set_raw_setting(
    tx: &mut Transaction<'_, Sqlite>,
    key: &str,
    value: &Value,
    now_ms: i64,
) -> AppResult<()> {
    let dev_id = db::device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let versions = stamp_map(&["value"], &stamp);

    sqlx::query(
        "INSERT INTO setting (id, created_at, updated_at, updated_by, deleted_at, versions, local_seq, value)
         VALUES (?, ?, ?, ?, NULL, ?, ?, ?)
         ON CONFLICT(id) DO UPDATE SET
           updated_at = excluded.updated_at,
           updated_by = excluded.updated_by,
           deleted_at = NULL,
           versions = excluded.versions,
           local_seq = excluded.local_seq,
           value = excluded.value",
    )
    .bind(key)
    .bind(now_ms)
    .bind(now_ms)
    .bind(&dev_id)
    .bind(&versions)
    .bind(seq)
    .bind(value.to_string())
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub async fn get_active_timetable_id(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Option<String>> {
    match get_raw_setting(tx, "active_timetable_id").await? {
        Some(Value::String(s)) if !s.is_empty() => Ok(Some(s)),
        _ => Ok(None),
    }
}

pub async fn set_active_timetable_id(
    tx: &mut Transaction<'_, Sqlite>,
    timetable_id: Option<&str>,
    now_ms: i64,
) -> AppResult<()> {
    set_raw_setting(tx, "active_timetable_id", &json!(timetable_id), now_ms).await
}

pub async fn load_settings(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Settings> {
    let mut s = Settings::default();
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT id, value FROM setting WHERE deleted_at IS NULL AND substr(id, 1, ?) <> ?")
            .bind(crate::theme::PREFIX.len() as i64)
            .bind(crate::theme::PREFIX)
            .fetch_all(&mut **tx)
            .await?;

    for (key, raw) in rows {
        let v: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
        let text = v.as_str().map(str::to_string);
        match key.as_str() {
            "owner_name" => s.owner_name = text,
            "default_reward_pomodoro" => s.default_reward_pomodoro = text,
            "default_penalty_overdue" => s.default_penalty_overdue = text,
            "default_penalty_pomodoro" => s.default_penalty_pomodoro = text,
            "night_enabled" => s.night_enabled = v.as_bool().unwrap_or(s.night_enabled),
            "prep_minutes" => s.prep_minutes = v.as_i64().unwrap_or(s.prep_minutes),
            "work_minutes" => s.work_minutes = v.as_i64().unwrap_or(s.work_minutes),
            "rest_minutes" => s.rest_minutes = v.as_i64().unwrap_or(s.rest_minutes),
            "timer_mode" => s.timer_mode = serde_json::from_value(v).unwrap_or(s.timer_mode),
            "first_launch_done" => s.first_launch_done = v.as_bool().unwrap_or(s.first_launch_done),
            "remind_events" => s.remind_events = v.as_bool().unwrap_or(s.remind_events),
            "remind_events_minutes" => {
                s.remind_events_minutes = v.as_i64().unwrap_or(s.remind_events_minutes);
            }
            "remind_deadlines" => s.remind_deadlines = v.as_bool().unwrap_or(s.remind_deadlines),
            _ => {}
        }
    }
    Ok(s)
}

pub async fn update_settings(
    tx: &mut Transaction<'_, Sqlite>,
    patch: SettingsPatch,
    plat: &Platform,
) -> AppResult<Settings> {
    let now_ms = plat.clock.now_ms();
    let mut current = load_settings(tx).await?;

    for (key, text, max_chars, field) in [
        ("owner_name", patch.owner_name, 60, &mut current.owner_name),
        ("default_reward_pomodoro", patch.default_reward_pomodoro, 300, &mut current.default_reward_pomodoro),
        ("default_penalty_overdue", patch.default_penalty_overdue, 300, &mut current.default_penalty_overdue),
        ("default_penalty_pomodoro", patch.default_penalty_pomodoro, 300, &mut current.default_penalty_pomodoro),
    ] {
        if let Some(text) = text {
            *field = clean_optional_text(text, max_chars, key)?;
            set_raw_setting(tx, key, &json!(field), now_ms).await?;
        }
    }

    for (key, minutes, allowed, what, field) in [
        ("prep_minutes", patch.prep_minutes, 0..=60, "chuẩn bị", &mut current.prep_minutes),
        ("work_minutes", patch.work_minutes, 1..=180, "làm", &mut current.work_minutes),
        ("rest_minutes", patch.rest_minutes, 1..=60, "nghỉ", &mut current.rest_minutes),
        (
            "remind_events_minutes",
            patch.remind_events_minutes,
            1..=180,
            "báo trước",
            &mut current.remind_events_minutes,
        ),
    ] {
        let Some(minutes) = minutes else { continue };
        if !allowed.contains(&minutes) {
            return Err(AppError::validation(
                format!("Thời gian {what} phải từ {} đến {} phút", allowed.start(), allowed.end()),
                format!("invalid_{key}"),
            )
            .with_field(key));
        }
        set_raw_setting(tx, key, &json!(minutes), now_ms).await?;
        *field = minutes;
    }

    for (key, on, field) in [
        ("night_enabled", patch.night_enabled, &mut current.night_enabled),
        ("first_launch_done", patch.first_launch_done, &mut current.first_launch_done),
        ("remind_events", patch.remind_events, &mut current.remind_events),
        ("remind_deadlines", patch.remind_deadlines, &mut current.remind_deadlines),
    ] {
        if let Some(on) = on {
            set_raw_setting(tx, key, &json!(on), now_ms).await?;
            *field = on;
        }
    }

    if let Some(mode) = patch.timer_mode {
        set_raw_setting(tx, "timer_mode", &json!(mode), now_ms).await?;
        sqlx::query("UPDATE timer_state SET mode = ? WHERE id = 1")
            .bind(mode)
            .execute(&mut **tx)
            .await?;
        current.timer_mode = mode;
    }

    crate::pomodoro::apply_new_lengths(tx, &current).await?;
    Ok(current)
}

pub fn app_state(plat: &Platform) -> AppState {
    use chrono::Datelike;
    let dt = plat.clock.local_datetime();
    let date = dt.date_naive();
    let weekday = date.weekday().number_from_monday() as i64;
    let iso_week = date.iso_week().week() as i64;
    AppState {
        today: date.format("%Y-%m-%d").to_string(),
        weekday,
        iso_week,
        platform: plat.platform_name.to_string(),
    }
}

pub async fn get_sync_status(tx: &mut Transaction<'_, Sqlite>) -> AppResult<SyncStatus> {
    let this_device_name = device_name(tx).await?;
    let devices: Vec<Device> =
        sqlx::query_as("SELECT * FROM paired_device WHERE revoked_at IS NULL ORDER BY paired_at ASC")
            .fetch_all(&mut **tx)
            .await?;
    let state = if devices.is_empty() {
        SyncState::Unpaired
    } else {
        SyncState::Disconnected
    };

    Ok(SyncStatus {
        state,
        this_device_name,
        devices,
        problem: SyncProblem::None,
        problem_device_id: None,
    })
}

pub async fn rename_device(tx: &mut Transaction<'_, Sqlite>, name: &str) -> AppResult<()> {
    let cleaned = clean_required_text(name, 60, "name")?;
    db::set_meta(tx, "device_name", &cleaned).await
}
