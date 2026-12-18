#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use self_manager_app::commands::{self, AppCoreState};
use self_manager_app::reading::PdfiumReader;
use self_manager_app::agents::LocalAgents;
use self_manager_app::web::HttpsWeb;
use self_manager_app::windows_platform::{
    make_local_qr, TauriEventSink, WindowsAlarm, WindowsDiscovery, WindowsFiles,
    WindowsSecrets,
};
use self_manager_core::platform::{OsRandom, Platform, SystemClock};
use self_manager_core::pomodoro::TimerStatus;
use self_manager_core::service::CoreService;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Manager, RunEvent, WindowEvent};

const DIARY_BACKGROUND_LIMIT: Duration = Duration::from_secs(60);

/// Debug builds can run on a throwaway folder instead of the owner's data.
fn test_data_dir() -> Option<std::path::PathBuf> {
    cfg!(debug_assertions).then(|| std::env::var_os("SELF_MANAGER_TEST_DIR"))?.map(Into::into)
}

fn main() {
    let mut builder = tauri::Builder::default();
    // Two test folders are two devices, so they may run side by side.
    if test_data_dir().is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.set_focus();
            }
        }));
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let handle = app.handle().clone();
            let data_dir = handle
                .path()
                .app_data_dir()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
            let data_dir = test_data_dir().unwrap_or(data_dir);
            let db_path = data_dir.join("selfmanager.db");

            let reading = handle.path().resource_dir().unwrap_or_default().join("resources/reading");
            let device_name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".into());
            let alarm = Arc::new(WindowsAlarm::new(handle.clone()));
            let plat = Arc::new(Platform {
                clock: Arc::new(SystemClock),
                random: Arc::new(OsRandom),
                alarm: alarm.clone(),
                secrets: Arc::new(WindowsSecrets),
                web: Arc::new(HttpsWeb::new()),
                agents: Arc::new(LocalAgents),
                pdf: Arc::new(PdfiumReader::new(&reading)),
                files: Arc::new(WindowsFiles),
                discovery: Arc::new(WindowsDiscovery::default()),
                qr: Arc::from(make_local_qr()),
                events: Arc::new(TauriEventSink::new(handle.clone())),
                platform_name: "windows",
            });

            let svc = tauri::async_runtime::block_on(async {
                CoreService::open(&db_path, &device_name, plat).await
            })
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
            let svc = Arc::new(svc);

            app.manage(AppCoreState { svc: svc.clone() });

            // Without a paired device this opens nothing on the network.
            let svc_sync = svc.clone();
            tauri::async_runtime::spawn(async move {
                let _ = svc_sync.sync_start().await;
            });

            // Tray icon so closing window while timer runs keeps running in tray (P-04)
            let show_item = MenuItem::with_id(app, "show", "Mở Self Manager", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .tooltip("Self Manager")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;

            // Background scheduler & timer reconciliation loop
            let svc_bg = svc.clone();
            tauri::async_runtime::spawn(async move {
                let mut tick = 0u64;
                let mut away_since: Option<Instant> = None;
                loop {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    tick += 1;
                    // AC-42: the diary closes after 60 s in the background.
                    let in_front = handle
                        .get_webview_window("main")
                        .is_some_and(|w| w.is_focused().unwrap_or(false));
                    if in_front {
                        away_since = None;
                    } else if away_since.get_or_insert_with(Instant::now).elapsed()
                        >= DIARY_BACKGROUND_LIMIT
                    {
                        svc_bg.diary_lock("background").await;
                    }
                    if let Ok(timer) = svc_bg.timer_get().await {
                        if timer.status == TimerStatus::Running && timer.remaining_ms == 0 {
                            let _ = svc_bg.run_scheduler().await;
                        }
                    }
                    if tick % 60 == 0 {
                        let _ = svc_bg.run_scheduler().await;
                    }
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppCoreState>();
                let running = tauri::async_runtime::block_on(async {
                    state
                        .svc
                        .timer_get()
                        .await
                        .map(|t| t.status == TimerStatus::Running)
                        .unwrap_or(false)
                });
                if running {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::task_list,
            commands::task_create,
            commands::task_update,
            commands::task_move,
            commands::task_complete,
            commands::task_restore,
            commands::penalty_serve,
            commands::task_delete,
            commands::task_openLink,
            commands::smallTask_list,
            commands::smallTask_create,
            commands::smallTask_update,
            commands::smallTask_setDone,
            commands::smallTask_undoLastTick,
            commands::smallTask_reorder,
            commands::smallTask_delete,
            commands::timer_start,
            commands::timer_pause,
            commands::timer_resetPhase,
            commands::timer_get,
            commands::stash_dropped_file,
            commands::timetable_import,
            commands::timetable_importAi,
            commands::ai_status,
            commands::ai_save,
            commands::ai_update,
            commands::ai_test,
            commands::ai_forget,
            commands::ai_agents,
            commands::ai_chooseAgent,
            commands::timetable_importAgent,
            commands::timetable_create,
            commands::timetable_list,
            commands::timetable_get,
            commands::timetable_rename,
            commands::timetable_delete,
            commands::timetable_activate,
            commands::timetable_week,
            commands::event_save,
            commands::event_delete,
            commands::category_list,
            commands::category_save,
            commands::category_delete,
            commands::roadmap_list,
            commands::roadmap_save,
            commands::roadmap_delete,
            commands::roadmap_place,
            commands::goal_tree,
            commands::goal_save,
            commands::goal_setAchieved,
            commands::goal_delete,
            commands::goal_toTask,
            commands::settings_get,
            commands::settings_update,
            commands::app_state,
            commands::sync_status,
            commands::device_rename,
            commands::system_openSettings,
            commands::diary_status,
            commands::diary_setup,
            commands::diary_unlock,
            commands::diary_lock,
            commands::diary_changePin,
            commands::diary_newRecoveryCode,
            commands::diary_recover,
            commands::diary_erase,
            commands::diary_list,
            commands::diary_get,
            commands::diary_save,
            commands::diary_unify,
            commands::pair_offer,
            commands::pair_stopOffer,
            commands::pair_accept,
            commands::pair_resolveDiary,
            commands::pair_cancel,
            commands::pair_revoke,
            commands::backup_export,
            commands::backup_inspect,
            commands::backup_restore,
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<AppCoreState>().svc.sync_stop();
            }
        });
}
