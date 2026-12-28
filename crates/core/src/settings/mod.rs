use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use crate::db::{self, device_name, make_stamp, next_local_seq, stamp_map};
use crate::error::{AppError, AppResult};
use crate::platform::Platform;
use crate::util::clean_optional_text;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TimerMode {
    Continuous,
    Stepwise,
}

impl TimerMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Continuous => "continuous",
            Self::Stepwise => "stepwise",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "stepwise" => Self::Stepwise,
            _ => Self::Continuous,
        }
    }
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
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SettingsPatch {
    #[serde(default, deserialize_with = "deserialize_double_option")]
    #[ts(optional)]
    pub owner_name: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    #[ts(optional)]
    pub default_reward_pomodoro: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    #[ts(optional)]
    pub default_penalty_overdue: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    #[ts(optional)]
    pub default_penalty_pomodoro: Option<Option<String>>,
    #[serde(default)]
    #[ts(optional)]
    pub night_enabled: Option<bool>,
    #[serde(default)]
    #[ts(optional)]
    pub prep_minutes: Option<i64>,
    #[serde(default)]
    #[ts(optional)]
    pub work_minutes: Option<i64>,
    #[serde(default)]
    #[ts(optional)]
    pub rest_minutes: Option<i64>,
    #[serde(default)]
    #[ts(optional)]
    pub timer_mode: Option<TimerMode>,
    #[serde(default)]
    #[ts(optional)]
    pub first_launch_done: Option<bool>,
    #[serde(default)]
    #[ts(optional)]
    pub remind_events: Option<bool>,
    #[serde(default)]
    #[ts(optional)]
    pub remind_events_minutes: Option<i64>,
    #[serde(default)]
    #[ts(optional)]
    pub remind_deadlines: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DeviceType {
    Phone,
    Computer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Device {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub device_type: DeviceType,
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
) -> AppResult<Option<serde_json::Value>> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT value FROM setting WHERE id = ? AND deleted_at IS NULL")
            .bind(key)
            .fetch_optional(&mut **tx)
            .await?;
    match row {
        Some((raw,)) => Ok(Some(serde_json::from_str(&raw).unwrap_or(serde_json::Value::Null))),
        None => Ok(None),
    }
}

pub async fn set_raw_setting(
    tx: &mut Transaction<'_, Sqlite>,
    key: &str,
    value: &serde_json::Value,
    now_ms: i64,
) -> AppResult<()> {
    let dev_id = db::device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let versions = stamp_map(&["value"], &stamp);
    let json_val = serde_json::to_string(value).unwrap_or_else(|_| "null".to_string());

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
    .bind(&json_val)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub async fn get_active_timetable_id(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Option<String>> {
    match get_raw_setting(tx, "active_timetable_id").await? {
        Some(serde_json::Value::String(s)) if !s.is_empty() => Ok(Some(s)),
        _ => Ok(None),
    }
}

pub async fn set_active_timetable_id(
    tx: &mut Transaction<'_, Sqlite>,
    timetable_id: Option<&str>,
    now_ms: i64,
) -> AppResult<()> {
    let val = match timetable_id {
        Some(id) => serde_json::Value::String(id.to_string()),
        None => serde_json::Value::Null,
    };
    set_raw_setting(tx, "active_timetable_id", &val, now_ms).await
}

pub async fn load_settings(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Settings> {
    let mut s = Settings::default();
    let rows: Vec<(String, String)> =
        // Theme pictures are large and this runs every second.
        sqlx::query_as("SELECT id, value FROM setting WHERE deleted_at IS NULL AND substr(id, 1, ?) <> ?")
            .bind(crate::theme::PREFIX.len() as i64)
            .bind(crate::theme::PREFIX)
            .fetch_all(&mut **tx)
            .await?;

    for (key, raw) in rows {
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap_or(serde_json::Value::Null);
        match key.as_str() {
            "owner_name" => s.owner_name = v.as_str().map(|x| x.to_string()),
            "default_reward_pomodoro" => s.default_reward_pomodoro = v.as_str().map(|x| x.to_string()),
            "default_penalty_overdue" => s.default_penalty_overdue = v.as_str().map(|x| x.to_string()),
            "default_penalty_pomodoro" => s.default_penalty_pomodoro = v.as_str().map(|x| x.to_string()),
            "night_enabled" => {
                if let Some(b) = v.as_bool() {
                    s.night_enabled = b;
                }
            }
            "prep_minutes" => {
                if let Some(n) = v.as_i64() {
                    s.prep_minutes = n;
                }
            }
            "work_minutes" => {
                if let Some(n) = v.as_i64() {
                    s.work_minutes = n;
                }
            }
            "rest_minutes" => {
                if let Some(n) = v.as_i64() {
                    s.rest_minutes = n;
                }
            }
            "timer_mode" => {
                if let Some(m) = v.as_str() {
                    s.timer_mode = TimerMode::from_str(m);
                }
            }
            "first_launch_done" => {
                if let Some(b) = v.as_bool() {
                    s.first_launch_done = b;
                }
            }
            "remind_events" => {
                if let Some(b) = v.as_bool() {
                    s.remind_events = b;
                }
            }
            "remind_events_minutes" => {
                if let Some(n) = v.as_i64() {
                    s.remind_events_minutes = n;
                }
            }
            "remind_deadlines" => {
                if let Some(b) = v.as_bool() {
                    s.remind_deadlines = b;
                }
            }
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

    if let Some(opt) = patch.owner_name {
        let cleaned = clean_optional_text(opt, 60, "owner_name")?;
        set_raw_setting(
            tx,
            "owner_name",
            &cleaned
                .as_ref()
                .map(|v| serde_json::Value::String(v.clone()))
                .unwrap_or(serde_json::Value::Null),
            now_ms,
        )
        .await?;
        current.owner_name = cleaned;
    }

    if let Some(opt) = patch.default_reward_pomodoro {
        let cleaned = clean_optional_text(opt, 300, "default_reward_pomodoro")?;
        set_raw_setting(
            tx,
            "default_reward_pomodoro",
            &cleaned
                .as_ref()
                .map(|v| serde_json::Value::String(v.clone()))
                .unwrap_or(serde_json::Value::Null),
            now_ms,
        )
        .await?;
        current.default_reward_pomodoro = cleaned;
    }

    if let Some(opt) = patch.default_penalty_overdue {
        let cleaned = clean_optional_text(opt, 300, "default_penalty_overdue")?;
        set_raw_setting(
            tx,
            "default_penalty_overdue",
            &cleaned
                .as_ref()
                .map(|v| serde_json::Value::String(v.clone()))
                .unwrap_or(serde_json::Value::Null),
            now_ms,
        )
        .await?;
        current.default_penalty_overdue = cleaned;
    }

    if let Some(opt) = patch.default_penalty_pomodoro {
        let cleaned = clean_optional_text(opt, 300, "default_penalty_pomodoro")?;
        set_raw_setting(
            tx,
            "default_penalty_pomodoro",
            &cleaned
                .as_ref()
                .map(|v| serde_json::Value::String(v.clone()))
                .unwrap_or(serde_json::Value::Null),
            now_ms,
        )
        .await?;
        current.default_penalty_pomodoro = cleaned;
    }

    if let Some(b) = patch.night_enabled {
        set_raw_setting(tx, "night_enabled", &serde_json::Value::Bool(b), now_ms).await?;
        current.night_enabled = b;
    }

    if let Some(m) = patch.prep_minutes {
        if !(0..=60).contains(&m) {
            return Err(AppError::validation(
                "Thời gian chuẩn bị phải từ 0 đến 60 phút",
                "invalid_prep_minutes",
            )
            .with_field("prep_minutes"));
        }
        set_raw_setting(tx, "prep_minutes", &serde_json::Value::Number(m.into()), now_ms).await?;
        current.prep_minutes = m;
    }

    if let Some(m) = patch.work_minutes {
        if !(1..=180).contains(&m) {
            return Err(AppError::validation(
                "Thời gian làm phải từ 1 đến 180 phút",
                "invalid_work_minutes",
            )
            .with_field("work_minutes"));
        }
        set_raw_setting(tx, "work_minutes", &serde_json::Value::Number(m.into()), now_ms).await?;
        current.work_minutes = m;
    }

    if let Some(m) = patch.rest_minutes {
        if !(1..=60).contains(&m) {
            return Err(AppError::validation(
                "Thời gian nghỉ phải từ 1 đến 60 phút",
                "invalid_rest_minutes",
            )
            .with_field("rest_minutes"));
        }
        set_raw_setting(tx, "rest_minutes", &serde_json::Value::Number(m.into()), now_ms).await?;
        current.rest_minutes = m;
    }

    if let Some(mode) = patch.timer_mode {
        set_raw_setting(
            tx,
            "timer_mode",
            &serde_json::Value::String(mode.as_str().to_string()),
            now_ms,
        )
        .await?;
        sqlx::query("UPDATE timer_state SET mode = ? WHERE id = 1")
            .bind(mode.as_str())
            .execute(&mut **tx)
            .await?;
        current.timer_mode = mode;
    }

    if let Some(b) = patch.first_launch_done {
        set_raw_setting(tx, "first_launch_done", &serde_json::Value::Bool(b), now_ms).await?;
        current.first_launch_done = b;
    }

    if let Some(b) = patch.remind_events {
        set_raw_setting(tx, "remind_events", &serde_json::Value::Bool(b), now_ms).await?;
        current.remind_events = b;
    }

    if let Some(m) = patch.remind_events_minutes {
        if !(1..=180).contains(&m) {
            return Err(AppError::validation(
                "Thời gian báo trước phải từ 1 đến 180 phút",
                "invalid_remind_events_minutes",
            )
            .with_field("remind_events_minutes"));
        }
        set_raw_setting(tx, "remind_events_minutes", &serde_json::Value::Number(m.into()), now_ms).await?;
        current.remind_events_minutes = m;
    }

    if let Some(b) = patch.remind_deadlines {
        set_raw_setting(tx, "remind_deadlines", &serde_json::Value::Bool(b), now_ms).await?;
        current.remind_deadlines = b;
    }

    let timer_row: (String, Option<String>, i64, i64) = sqlx::query_as(
        "SELECT status, phase, phase_total_ms, remaining_ms FROM timer_state WHERE id = 1",
    )
    .fetch_one(&mut **tx)
    .await?;

    let (status, phase, total_ms, rem_ms) = timer_row;
    if (status == "paused" && total_ms == rem_ms) || status == "waiting" {
        if phase.as_deref() == Some("prep") && current.prep_minutes == 0 {
            // A preparation of no length must never run: go back to the work part.
            sqlx::query(
                "UPDATE timer_state SET run_id = NULL, status = 'idle', phase = NULL, cycle = 1,
                 phase_total_ms = 0, phase_ends_at = NULL, remaining_ms = 0 WHERE id = 1",
            )
            .execute(&mut **tx)
            .await?;
        } else if let Some(p) = phase {
            let new_mins = match p.as_str() {
                "prep" => current.prep_minutes,
                "work" => current.work_minutes,
                "rest" => current.rest_minutes,
                _ => 0,
            };
            let new_ms = new_mins * 60_000;
            sqlx::query(
                "UPDATE timer_state SET phase_total_ms = ?, remaining_ms = ? WHERE id = 1",
            )
            .bind(new_ms)
            .bind(new_ms)
            .execute(&mut **tx)
            .await?;
        }
    }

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
    let rows: Vec<(String, String, String, Option<i64>)> = sqlx::query_as(
        "SELECT device_id, name, type, last_synced_at FROM paired_device WHERE revoked_at IS NULL ORDER BY paired_at ASC",
    )
    .fetch_all(&mut **tx)
    .await?;

    let devices: Vec<Device> = rows
        .into_iter()
        .map(|(id, name, typ, last_synced_at)| Device {
            id,
            name,
            device_type: if typ == "phone" {
                DeviceType::Phone
            } else {
                DeviceType::Computer
            },
            connected: false,
            last_synced_at,
        })
        .collect();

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

pub async fn rename_device(
    tx: &mut Transaction<'_, Sqlite>,
    name: &str,
) -> AppResult<SyncStatus> {
    let cleaned = crate::util::clean_required_text(name, 60, "name")?;
    db::set_meta(tx, "device_name", &cleaned).await?;
    get_sync_status(tx).await
}
