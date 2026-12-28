use self_manager_core::settings::SyncStatus;
use self_manager_core::tasks::{Task, TaskListResponse};
use self_manager_core::theme::color::Color;
use self_manager_core::theme::Look;
use serde::Serialize;

pub const META_BACKGROUND_SYNC: &str = "background_sync";
const TITLES_SHOWN: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WidgetSnapshot {
    pub date: String,
    pub sessions_today: i64,
    pub sync_at_ms: Option<i64>,
    pub boards: [Board; 4],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Board {
    pub key: &'static str,
    pub count: i64,
    pub titles: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BackgroundSyncStatus {
    pub available: bool,
    pub enabled: bool,
}

fn board(key: &'static str, tasks: &[Task]) -> Board {
    let open: Vec<&Task> = tasks.iter().filter(|t| t.completed_at.is_none()).collect();
    Board {
        key,
        count: open.len() as i64,
        titles: open.iter().take(TITLES_SHOWN).map(|t| t.title.clone()).collect(),
    }
}

pub fn snapshot(today: String, tasks: &TaskListResponse, sessions_today: i64, sync: &SyncStatus) -> WidgetSnapshot {
    WidgetSnapshot {
        date: today,
        sessions_today,
        sync_at_ms: sync.devices.iter().filter_map(|d| d.last_synced_at).max(),
        boards: [
            board("deadline", &tasks.deadline),
            board("important", &tasks.important),
            board("minor", &tasks.minor),
            board("delegated", &tasks.delegated),
        ],
    }
}

pub fn dark_page(look: Option<&Look>) -> bool {
    look.and_then(|l| Color::parse(&l.theme.colors.background)).is_some_and(Color::is_dark)
}

#[cfg(target_os = "android")]
pub mod android {
    use std::sync::atomic::Ordering;
    use std::sync::Arc;
    use std::time::Duration;

    use self_manager_core::error::{AppResult, ErrorCode};
    use self_manager_core::reminders::Reminder;
    use self_manager_core::service::CoreService;
    use self_manager_core::theme::Device;
    use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
    use tauri::{AppHandle, Listener, Manager, Wry};
    use tokio::sync::Notify;

    use super::*;
    use crate::note_widgets::{list_rows, note_widget};
    use crate::platform::LOCAL_NETWORK_BLOCKED;
    use crate::update::android::{meta, put};

    /// How far ahead the system knows the reminders: the app may stay closed this long.
    const REMINDERS_AHEAD_MS: i64 = 14 * 24 * 60 * 60 * 1000;
    /// Android lets an app hold 500 alarms; the Pomodoro bell needs some too.
    const REMINDERS_MAX: usize = 200;

    struct Phone(PluginHandle<Wry>);

    pub fn init() -> TauriPlugin<Wry> {
        Builder::new("phone")
            .setup(|app, api| {
                let handle = api.register_android_plugin("app.selfmanager.android", "PhonePlugin")?;
                app.manage(Phone(handle));
                Ok(())
            })
            .build()
    }

    async fn ask(app: &AppHandle, cmd: &str, payload: impl Serialize) -> Result<(), String> {
        app.state::<Phone>()
            .0
            .run_mobile_plugin_async::<serde_json::Value>(cmd, payload)
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub(crate) async fn save_to_downloads(app: &AppHandle, from: &std::path::Path, name: &str) -> Result<(), String> {
        ask(app, "saveToDownloads", serde_json::json!({ "from": from, "name": name })).await
    }

    pub(crate) async fn save_to_pictures(
        app: &AppHandle,
        from: &std::path::Path,
        name: &str,
        mime: &str,
    ) -> Result<(), String> {
        ask(app, "saveToPictures", serde_json::json!({ "from": from, "name": name, "mime": mime })).await
    }

    pub(crate) async fn copy_image(app: &AppHandle, from: &std::path::Path) -> Result<(), String> {
        ask(app, "copyImage", serde_json::json!({ "from": from })).await
    }

    pub(crate) async fn clipboard_image(app: &AppHandle, to: &std::path::Path) -> Result<bool, String> {
        #[derive(serde::Deserialize)]
        struct Answer {
            found: bool,
        }
        app.state::<Phone>()
            .0
            .run_mobile_plugin_async::<Answer>("clipboardImage", serde_json::json!({ "to": to }))
            .await
            .map(|a| a.found)
            .map_err(|e| e.to_string())
    }

    async fn push_notes(app: &AppHandle, svc: &CoreService) -> Result<(), String> {
        #[derive(serde::Deserialize)]
        struct Pinned {
            ids: Vec<String>,
        }
        let pinned = app
            .state::<Phone>()
            .0
            .run_mobile_plugin_async::<Pinned>("pinnedNotes", serde_json::json!({}))
            .await
            .map_err(|e| e.to_string())?;
        let list = list_rows(svc.note_list().await.map_err(|e| e.message)?);
        let mut notes = Vec::new();
        let mut gone = Vec::new();
        for id in pinned.ids {
            match svc.note_get(&id).await {
                Ok(note) => notes.push(note_widget(note)),
                Err(e) if e.code == ErrorCode::NotFound => gone.push(id),
                Err(e) => return Err(e.message),
            }
        }
        ask(app, "showNotes", serde_json::json!({ "list": list, "notes": notes, "gone": gone })).await
    }

    pub(crate) async fn pin_note(app: &AppHandle, svc: &CoreService, id: &str) -> AppResult<bool> {
        #[derive(serde::Deserialize)]
        struct Answer {
            added: bool,
        }
        let note = note_widget(svc.note_get(id).await?);
        Ok(app
            .state::<Phone>()
            .0
            .run_mobile_plugin_async::<Answer>("pinNote", serde_json::json!({ "note": note }))
            .await
            .is_ok_and(|a| a.added))
    }

    pub(crate) async fn show_keyboard(app: &AppHandle) {
        let _ = ask(app, "showKeyboard", serde_json::json!({})).await;
    }

    pub(crate) async fn note_target(app: &AppHandle) -> Option<NoteTarget> {
        #[derive(serde::Deserialize)]
        struct Answer {
            target: Option<NoteTarget>,
        }
        let answer = app
            .state::<Phone>()
            .0
            .run_mobile_plugin_async::<Answer>("noteTarget", serde_json::json!({}))
            .await;
        answer.ok().and_then(|a| a.target)
    }

    #[derive(serde::Deserialize, Serialize)]
    pub(crate) struct NoteTarget {
        id: Option<String>,
    }

    async fn push_widget(app: &AppHandle, svc: &CoreService) -> Result<(), String> {
        let tasks = svc.task_list(None).await.map_err(|e| e.message)?;
        let timer = svc.timer_get().await.map_err(|e| e.message)?;
        let sync = svc.sync_status().await.map_err(|e| e.message)?;
        let snap = snapshot(svc.plat.clock.today_str(), &tasks, timer.sessions_today, &sync);
        ask(app, "showWidget", snap).await
    }

    pub fn watch_widget(app: AppHandle, svc: Arc<CoreService>) {
        let changed = Arc::new(Notify::new());
        for event in ["data_changed", "day_changed", "timer_phase_ended"] {
            let changed = changed.clone();
            app.listen_any(event, move |_| changed.notify_one());
        }
        changed.notify_one();
        tauri::async_runtime::spawn(async move {
            loop {
                changed.notified().await;
                tokio::time::sleep(Duration::from_millis(500)).await;
                let _ = push_widget(&app, &svc).await;
                if let Err(e) = push_notes(&app, &svc).await {
                    eprintln!("note widgets: {e}");
                }
            }
        });
    }

    pub(crate) fn schedule_reminders(app: &AppHandle, reminders: &[Reminder]) {
        let payload = serde_json::json!({ "reminders": reminders });
        if let Err(e) = app.state::<Phone>().0.run_mobile_plugin::<serde_json::Value>("scheduleReminders", payload) {
            eprintln!("reminders: {e}");
        }
    }

    pub fn watch_reminders(app: AppHandle, svc: Arc<CoreService>) {
        let changed = Arc::new(Notify::new());
        for event in ["data_changed", "day_changed"] {
            let changed = changed.clone();
            app.listen_any(event, move |_| changed.notify_one());
        }
        changed.notify_one();
        tauri::async_runtime::spawn(async move {
            let mut planned = None;
            loop {
                changed.notified().await;
                tokio::time::sleep(Duration::from_millis(500)).await;
                let Ok(mut plan) = svc.reminders_upcoming(REMINDERS_AHEAD_MS).await else { continue };
                plan.truncate(REMINDERS_MAX);
                if planned.as_ref() != Some(&plan) {
                    svc.plat.alarm.schedule_reminders(&plan);
                    planned = Some(plan);
                }
            }
        });
    }

    pub fn watch_look(app: AppHandle, svc: Arc<CoreService>) {
        let changed = Arc::new(Notify::new());
        {
            let changed = changed.clone();
            app.listen_any("data_changed", move |_| changed.notify_one());
        }
        changed.notify_one();
        tauri::async_runtime::spawn(async move {
            let mut shown = None;
            loop {
                changed.notified().await;
                let Ok(state) = svc.theme_get(Device::Phone).await else { continue };
                let dark = dark_page(state.look.as_ref());
                if shown != Some(dark) && ask(&app, "systemBars", serde_json::json!({ "dark_page": dark })).await.is_ok() {
                    shown = Some(dark);
                }
            }
        });
    }

    async fn enabled(svc: &CoreService) -> bool {
        meta(svc, META_BACKGROUND_SYNC).await.as_deref() == Some("on")
    }

    pub async fn status(svc: &CoreService) -> BackgroundSyncStatus {
        BackgroundSyncStatus { available: true, enabled: enabled(svc).await }
    }

    pub async fn set_background_sync(app: &AppHandle, svc: &CoreService, on: bool) -> BackgroundSyncStatus {
        put(svc, META_BACKGROUND_SYNC, if on { "on" } else { "off" }).await;
        let _ = ask(app, "backgroundSync", serde_json::json!({ "on": on })).await;
        if on && svc.paired_count().await.unwrap_or(0) > 0 {
            let _ = ask(app, "requestBatteryExemption", serde_json::json!({})).await;
        }
        status(svc).await
    }

    pub fn watch_pairing(app: AppHandle, svc: Arc<CoreService>) {
        let changed = Arc::new(Notify::new());
        {
            let changed = changed.clone();
            app.listen_any("sync_status_changed", move |_| changed.notify_one());
        }
        tauri::async_runtime::spawn(async move {
            let mut known = svc.paired_count().await.unwrap_or(0);
            loop {
                changed.notified().await;
                let Ok(now) = svc.paired_count().await else { continue };
                if now > known && enabled(&svc).await {
                    let _ = ask(&app, "requestBatteryExemption", serde_json::json!({})).await;
                }
                known = now;
            }
        });
    }

    pub async fn local_network(app: &AppHandle, svc: &CoreService, may_ask: bool) -> bool {
        #[derive(serde::Deserialize)]
        struct Answer {
            allowed: bool,
        }
        for ask in [false, true] {
            if ask && !may_ask {
                return false;
            }
            let allowed = app
                .state::<Phone>()
                .0
                .run_mobile_plugin_async::<Answer>("localNetwork", serde_json::json!({ "ask": ask }))
                .await
                .map_or(true, |a| a.allowed);
            let was_blocked = LOCAL_NETWORK_BLOCKED.swap(!allowed, Ordering::Relaxed);
            if allowed {
                if was_blocked {
                    svc.sync_refresh().await;
                }
                return true;
            }
        }
        false
    }

    pub async fn on_start(app: &AppHandle, svc: &CoreService) {
        let paired = svc.paired_count().await.unwrap_or(0) > 0;
        local_network(app, svc, paired).await;
        if enabled(svc).await {
            let _ = ask(app, "backgroundSync", serde_json::json!({ "on": true })).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use self_manager_core::settings::{Device, DeviceType, SyncProblem, SyncState};
    use self_manager_core::tasks::Quadrant;

    fn task(title: &str, quadrant: Quadrant, done: bool) -> Task {
        Task {
            id: title.into(),
            title: title.into(),
            quadrant,
            due_at: None,
            link: None,
            note: None,
            reward: None,
            penalty: None,
            delegate_name: None,
            auto_pushed_from: None,
            overdue: false,
            completed_at: done.then_some(1),
            completed_from: None,
            source_goal_id: None,
            created_at: 0,
        }
    }

    fn device(last_synced_at: Option<i64>) -> Device {
        Device {
            id: "d".into(),
            name: "Laptop".into(),
            device_type: DeviceType::Computer,
            connected: false,
            last_synced_at,
        }
    }

    #[test]
    fn a_dark_look_asks_for_light_system_icons() {
        let look = |name: &str| {
            let theme = self_manager_core::theme::presets::all()
                .into_iter()
                .find(|t| t["meta"]["name"] == name)
                .and_then(|t| self_manager_core::theme::Theme::read(&t, self_manager_core::theme::Device::Phone, &[]).ok());
            Look::from(theme.expect("a sample"))
        };
        assert!(!dark_page(None));
        assert!(!dark_page(Some(&look("Mộng mơ"))));
        assert!(!dark_page(Some(&look("Tối giản"))));
        assert!(dark_page(Some(&look("Hacker"))));
        assert!(dark_page(Some(&look("Đêm yên"))));
    }

    #[test]
    fn shows_open_tasks_of_each_board_with_the_latest_sync() {
        let deadline: Vec<Task> =
            ["A", "B", "C", "D", "E"].iter().map(|t| task(t, Quadrant::Deadline, false)).collect();
        let tasks = TaskListResponse {
            inbox: vec![task("waiting", Quadrant::Inbox, false)],
            deadline,
            important: vec![task("done", Quadrant::Important, true), task("open", Quadrant::Important, false)],
            minor: vec![],
            delegated: vec![task("Lan", Quadrant::Delegated, false)],
            done: vec![],
            done_count: 0,
            done_next: None,
            pending_penalties: vec![],
        };
        let sync = SyncStatus {
            state: SyncState::Synced,
            this_device_name: "Phone".into(),
            devices: vec![device(Some(5)), device(None), device(Some(9))],
            problem: SyncProblem::None,
            problem_device_id: None,
        };
        let s = snapshot("2026-12-21".into(), &tasks, 2, &sync);
        assert_eq!(s.sync_at_ms, Some(9));
        assert_eq!(s.sessions_today, 2);
        let keys: Vec<_> = s.boards.iter().map(|b| b.key).collect();
        assert_eq!(keys, ["deadline", "important", "minor", "delegated"]);
        assert_eq!((s.boards[0].count, s.boards[0].titles.clone()), (5, vec!["A".into(), "B".into(), "C".into()]));
        assert_eq!((s.boards[1].count, s.boards[1].titles.clone()), (1, vec!["open".into()]));
        assert_eq!(s.boards[2].count, 0);
        assert_eq!(s.boards[3].titles, ["Lan"]);
    }
}
