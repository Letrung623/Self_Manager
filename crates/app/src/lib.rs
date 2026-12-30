pub mod background;
pub mod backup_files;
pub mod commands;
pub mod copies;
pub mod errors;
#[cfg(windows)]
pub mod note_desktop;
#[cfg(windows)]
pub mod note_folder;
pub mod note_images;
pub mod note_widgets;
#[cfg(windows)]
pub mod note_windows;
pub mod phone;
pub mod platform;
pub mod reading;
pub mod update;
pub mod web;
#[cfg(windows)]
pub mod agents;
#[cfg(windows)]
pub mod mcp;

use std::sync::Arc;
#[cfg(target_os = "android")]
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::commands::AppCoreState;
use crate::platform::{
    init_secret_store, make_local_qr, KeyringSecrets, MdnsDiscovery, NotifyAlarm, OsFiles,
    TauriEventSink,
};
use crate::reading::PdfiumReader;
use crate::web::HttpsWeb;
use self_manager_core::errlog::ErrorLog;
use self_manager_core::platform::{OsRandom, Platform, SystemClock};
use self_manager_core::pomodoro::TimerStatus;
use self_manager_core::service::CoreService;
#[cfg(windows)]
use tauri::menu::{Menu, MenuItem};
#[cfg(windows)]
use tauri::tray::TrayIconBuilder;
#[cfg(target_os = "android")]
use tauri::Emitter;
use tauri::{Manager, RunEvent, WindowEvent};

const DIARY_BACKGROUND_LIMIT: Duration = Duration::from_secs(60);

pub(crate) fn test_data_dir() -> Option<std::path::PathBuf> {
    if !cfg!(debug_assertions) {
        return None;
    }
    // The compiled-in value is for the update test: an installer starts the app without our environment.
    std::env::var_os("SELF_MANAGER_TEST_DIR").or(option_env!("SELF_MANAGER_TEST_DIR").map(Into::into)).map(Into::into)
}

/// Whether a window of this app is the one the user has in front. Tauri's `is_focused` is false
/// while the page itself has the keyboard, which is nearly always.
#[cfg(windows)]
fn in_front() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0;
    // A missing window (locked screen, no window in front) leaves `pid` at 0.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
    pid == std::process::id()
}

#[cfg(windows)]
fn show_window(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Also runs before an update ends the process, which skips Tauri's exit event.
pub(crate) fn before_exit(app: &tauri::AppHandle) {
    app.state::<AppCoreState>().svc.sync_stop();
    #[cfg(windows)]
    if let Some(host) = app.try_state::<Arc<crate::mcp::host::McpHost>>() {
        host.remove_endpoint_now();
    }
}

#[cfg(target_os = "android")]
static IN_FRONT: AtomicBool = AtomicBool::new(true);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[allow(unused_mut)]
    let mut builder = tauri::Builder::default();
    // Two test folders are two devices, so they may run side by side.
    #[cfg(windows)]
    if test_data_dir().is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if !background::windows::started_by_windows(args.into_iter()) {
                show_window(app);
            }
        }));
    }
    #[cfg(windows)]
    {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }
    #[cfg(target_os = "android")]
    {
        builder = builder
            .plugin(tauri_plugin_barcode_scanner::init())
            .plugin(tauri_plugin_opener::init())
            .plugin(tauri_plugin_fs::init())
            .plugin(crate::update::android::init())
            .plugin(crate::phone::android::init());
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            init_secret_store()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            let handle = app.handle().clone();
            let data_dir = handle
                .path()
                .app_data_dir()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
            let data_dir = test_data_dir().unwrap_or(data_dir);
            let errors = Arc::new(ErrorLog::new(&data_dir));
            crate::errors::install_panic_hook(errors.clone());
            let db_path = data_dir.join("selfmanager.db");

            let reading = handle.path().resource_dir().unwrap_or_default().join("resources/reading");
            #[cfg(windows)]
            let (device_name, platform_name, agents): (_, _, Arc<dyn self_manager_core::platform::Agents>) = (
                std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".into()),
                "windows",
                Arc::new(crate::agents::LocalAgents),
            );
            #[cfg(target_os = "android")]
            let (device_name, platform_name, agents): (_, _, Arc<dyn self_manager_core::platform::Agents>) = (
                "Điện thoại Android".to_string(),
                "android",
                Arc::new(self_manager_core::platform::NoAgents),
            );
            let alarm = Arc::new(NotifyAlarm::new(handle.clone()));
            let plat = Arc::new(Platform {
                clock: Arc::new(SystemClock),
                random: Arc::new(OsRandom),
                alarm: alarm.clone(),
                secrets: Arc::new(KeyringSecrets),
                web: Arc::new(HttpsWeb::new()),
                agents,
                pdf: Arc::new(PdfiumReader::new(&reading)),
                files: Arc::new(OsFiles::new(handle.clone())),
                discovery: Arc::new(MdnsDiscovery::default()),
                qr: Arc::from(make_local_qr()),
                events: Arc::new(TauriEventSink::new(handle.clone())),
                platform_name,
            });

            let (svc, restored) = tauri::async_runtime::block_on(async {
                let restored = crate::copies::before_open(&handle, &db_path).await?;
                Ok::<_, self_manager_core::error::AppError>((CoreService::open(&db_path, &device_name, plat).await?, restored))
            })
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
            let svc = Arc::new(svc);

            app.manage(AppCoreState { svc: svc.clone(), errors, db_path });
            tauri::async_runtime::spawn(crate::copies::keep_copying(handle.clone(), svc.clone()));

            // The window is made hidden (tauri.conf.json), so it never flashes at another size first.
            #[cfg(windows)]
            {
                use background::windows::MainWindow;
                let version = app.package_info().version.to_string();
                let main_window = tauri::async_runtime::block_on(background::windows::on_start(
                    &svc,
                    &version,
                    background::windows::started_by_windows(std::env::args()),
                ))
                .unwrap_or(MainWindow::Normal);
                if main_window == MainWindow::Maximized {
                    if let Some(w) = handle.get_webview_window("main") {
                        let _ = w.maximize();
                    }
                }
                // A restore restarts the app with the arguments it had, `--hidden` included.
                if restored || main_window != MainWindow::Tray {
                    show_window(&handle);
                }
                note_desktop::watch(handle.clone());
                tauri::async_runtime::spawn(note_windows::keep(handle.clone(), svc.clone()));
                app.manage(note_folder::start(&handle, svc.clone()));
            }

            #[cfg(windows)]
            {
                app.manage(crate::update::windows::Updates::default());
                tauri::async_runtime::spawn(crate::update::windows::keep_checking(handle.clone(), svc.clone()));
            }

            #[cfg(windows)]
            {
                let ui = Arc::new(crate::mcp::window::WindowUi::new(handle.clone()));
                app.manage(ui.clone());
                let host = Arc::new(crate::mcp::host::McpHost::new(
                    &data_dir,
                    svc.clone(),
                    ui,
                    &app.package_info().version.to_string(),
                ));
                app.manage(host.clone());
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = host.start().await {
                        eprintln!("MCP: {}", e.message);
                    }
                });
                tauri::async_runtime::spawn(crate::mcp::autoconnect::keep_connecting(handle.clone()));
            }

            // Android 13+ blocks notifications until the owner allows them; the Pomodoro bell
            // is one, so ask once at start. Later starts see the saved answer and skip this.
            #[cfg(target_os = "android")]
            {
                use tauri_plugin_notification::{NotificationExt, PermissionState};
                let h = handle.clone();
                let svc_update = svc.clone();
                tauri::async_runtime::spawn(async move {
                    let n = h.clone();
                    let _ = tauri::async_runtime::spawn_blocking(move || {
                        let n = n.notification();
                        if matches!(n.permission_state(), Ok(PermissionState::Prompt | PermissionState::PromptWithRationale)) {
                            let _ = n.request_permission();
                        }
                    })
                    .await;
                    // After the notification prompt, so the sync notification can show.
                    crate::phone::android::on_start(&h, &svc_update).await;
                    // After the notification prompt, so the two questions do not overlap.
                    crate::update::android::on_start(h, svc_update).await;
                });
            }

            #[cfg(target_os = "android")]
            crate::phone::android::watch_widget(handle.clone(), svc.clone());
            #[cfg(target_os = "android")]
            crate::phone::android::watch_look(handle.clone(), svc.clone());
            #[cfg(target_os = "android")]
            crate::phone::android::watch_reminders(handle.clone(), svc.clone());
            #[cfg(target_os = "android")]
            crate::phone::android::watch_pairing(handle.clone(), svc.clone());

            let svc_sync = svc.clone();
            tauri::async_runtime::spawn(async move {
                let _ = svc_sync.sync_start().await;
            });

            #[cfg(windows)]
            {
            let show_item = MenuItem::with_id(app, "show", "Mở Self Manager", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .tooltip("Self Manager")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_window(app),
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;
            }

            let svc_bg = svc.clone();
            tauri::async_runtime::spawn(async move {
                let mut tick = 0u64;
                let mut away_since: Option<Instant> = None;
                #[cfg(windows)]
                let mut last_minute = None;
                loop {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    tick += 1;
                    #[cfg(windows)]
                    let in_front = in_front();
                    #[cfg(target_os = "android")]
                    let in_front = IN_FRONT.load(Ordering::Relaxed);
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
                    #[cfg(windows)]
                    {
                        // The wall clock, not `tick`: marks fall on whole minutes, and the first
                        // look after a sleep must come at once.
                        let minute = Some(svc_bg.plat.clock.now_ms() / 60_000);
                        if minute != last_minute {
                            last_minute = minute;
                            for r in svc_bg.reminders_due().await.unwrap_or_default() {
                                svc_bg.plat.alarm.notify(&r.title, &r.body);
                            }
                        }
                    }
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            #[cfg(target_os = "android")]
            match event {
                WindowEvent::Suspended => IN_FRONT.store(false, Ordering::Relaxed),
                WindowEvent::Resumed => {
                    IN_FRONT.store(true, Ordering::Relaxed);
                    let svc = window.state::<AppCoreState>().svc.clone();
                    let (app, svc_sync) = (window.app_handle().clone(), svc.clone());
                    tauri::async_runtime::spawn(async move {
                        crate::phone::android::local_network(&app, &svc_sync, false).await;
                        svc_sync.sync_wake();
                    });
                    tauri::async_runtime::spawn(crate::update::android::check(window.app_handle().clone(), svc, false));
                    let _ = window.emit("note_open", ());
                }
                _ => {}
            }
            #[cfg(windows)]
            if let Some(id) = note_windows::note_of(window.label()) {
                match event {
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        note_windows::ask_to_close(window.app_handle(), id);
                    }
                    WindowEvent::Moved(_) | WindowEvent::Resized(_) => note_windows::moved(),
                    _ => {}
                }
                return;
            }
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
                #[cfg(windows)]
                let stays = tauri::async_runtime::block_on(background::windows::enabled(&state.svc)).unwrap_or(false);
                #[cfg(not(windows))]
                let stays = false;
                #[cfg(windows)]
                let notes_float = note_windows::any_open(window.app_handle());
                #[cfg(not(windows))]
                let notes_float = false;
                if running || stays || notes_float {
                    api.prevent_close();
                    let _ = window.hide();
                }
                #[cfg(windows)]
                if stays {
                    let _ = tauri::async_runtime::block_on(background::windows::explain_once(&state.svc));
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::task_list,
            commands::task_create,
            commands::task_update,
            commands::task_move,
            commands::task_keepInBoard,
            commands::task_reorder,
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
            commands::timer_select,
            commands::timer_pause,
            commands::timer_resetPhase,
            commands::timer_get,
            commands::stash_dropped_file,
            commands::update_status,
            commands::update_set,
            commands::update_check,
            commands::update_install,
            commands::backgroundSync_status,
            commands::backgroundSync_set,
            commands::background_status,
            commands::background_set,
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
            commands::aiUndo_list,
            commands::aiUndo_restore,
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
            commands::note_list,
            commands::note_get,
            commands::note_create,
            commands::note_save,
            commands::note_setColor,
            commands::note_delete,
            commands::note_imageAdd,
            commands::note_imageGet,
            commands::note_imageSave,
            commands::note_imageCopy,
            commands::note_imagePasted,
            commands::note_pin,
            commands::note_unpin,
            commands::note_setOnTop,
            commands::note_widgetTarget,
            commands::note_showKeyboard,
            commands::note_folder,
            commands::note_folderCheck,
            commands::note_folderSet,
            commands::note_folderMissing,
            commands::sync_now,
            commands::sync_log,
            commands::sync_allowNetwork,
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
            commands::copies_offer,
            commands::copies_restore,
            commands::theme_get,
            commands::theme_presets,
            commands::theme_check,
            commands::theme_apply,
            commands::theme_reset,
            commands::theme_restore,
            commands::theme_design,
            commands::theme_import,
            commands::theme_images,
            commands::theme_imageData,
            commands::theme_imageAdd,
            commands::theme_imageDelete,
            commands::theme_export,
            commands::errors_record,
            commands::errors_export,
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                before_exit(app);
            }
        });
}
