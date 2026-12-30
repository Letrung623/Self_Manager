use std::sync::Arc;
use std::time::Duration;

use self_manager_core::db::{get_meta, set_meta};
use self_manager_core::error::{AppError, AppResult, ErrorCode};
use self_manager_core::pomodoro::TimerStatus;
use self_manager_core::service::CoreService;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tokio::sync::{Mutex, Notify};

use crate::background::windows::{enabled, sync_autostart, try_sync_autostart};

const LABEL: &str = "note-";
const META_WINDOWS: &str = "note_windows";
const CLOSE_EVENT: &str = "note_window_close";
const SAVE_PLACE_AFTER: Duration = Duration::from_millis(500);
const REACHABLE_PX: i64 = 60;

static STORED: Mutex<()> = Mutex::const_new(());
static MOVED: Notify = Notify::const_new();

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Floating {
    id: String,
    on_top: bool,
    place: Option<Place>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Place {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

impl Place {
    fn reachable_on(&self, x: i32, y: i32, width: u32, height: u32) -> bool {
        let (left, top) = (i64::from(self.x), i64::from(self.y));
        let (x, y) = (i64::from(x), i64::from(y));
        left + i64::from(self.width) >= x + REACHABLE_PX
            && left + REACHABLE_PX <= x + i64::from(width)
            && top >= y
            && top + REACHABLE_PX <= y + i64::from(height)
    }
}

async fn stored(svc: &CoreService) -> AppResult<Vec<Floating>> {
    let mut tx = svc.pool.begin().await?;
    let text = get_meta(&mut tx, META_WINDOWS).await?;
    Ok(text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default())
}

pub async fn any_on_top(svc: &CoreService) -> AppResult<bool> {
    Ok(stored(svc).await?.iter().any(|f| f.on_top))
}

async fn change(svc: &CoreService, edit: impl FnOnce(&mut Vec<Floating>) + Send) -> AppResult<()> {
    let _guard = STORED.lock().await;
    let old = stored(svc).await?;
    let mut new = old.clone();
    edit(&mut new);
    if new == old {
        return Ok(());
    }
    let text = serde_json::to_string(&new).map_err(|e| AppError::io(e.to_string(), "note_windows"))?;
    let mut tx = svc.pool.begin().await?;
    set_meta(&mut tx, META_WINDOWS, &text).await?;
    tx.commit().await?;
    Ok(())
}

fn label(id: &str) -> String {
    format!("{LABEL}{id}")
}

pub fn note_of(label: &str) -> Option<&str> {
    label.strip_prefix(LABEL)
}

pub fn all_open(app: &AppHandle) -> Vec<WebviewWindow> {
    app.webview_windows().into_iter().filter(|(label, _)| note_of(label).is_some()).map(|(_, w)| w).collect()
}

fn window(app: &AppHandle, id: &str) -> Option<WebviewWindow> {
    app.get_webview_window(&label(id))
}

pub fn any_open(app: &AppHandle) -> bool {
    app.webview_windows().keys().any(|l| note_of(l).is_some())
}

fn cannot_open() -> AppError {
    AppError::io("Không mở được cửa sổ ghi chú", "note_window_failed")
}

fn open(app: &AppHandle, note: &Floating, title: &str, focused: bool) -> tauri::Result<()> {
    let url = format!("index.html?note={}&top={}", note.id, u8::from(note.on_top));
    let title = if title.is_empty() { "Ghi chú" } else { title };
    let window = WebviewWindowBuilder::new(app, label(&note.id), WebviewUrl::App(url.into()))
        .title(title)
        .inner_size(320.0, 360.0)
        .min_inner_size(240.0, 200.0)
        .decorations(false)
        .maximizable(false)
        .always_on_top(note.on_top)
        .skip_taskbar(true)
        .disable_drag_drop_handler()
        .focused(focused)
        .visible(false)
        .build()?;
    if let Some(place) = note.place {
        let seen = window.available_monitors()?.iter().any(|m| {
            let (at, size) = (m.position(), m.size());
            place.reachable_on(at.x, at.y, size.width, size.height)
        });
        if seen {
            window.set_position(PhysicalPosition::new(place.x, place.y))?;
        }
        window.set_size(PhysicalSize::new(place.width, place.height))?;
    }
    window.show()?;
    crate::note_desktop::keep_off_lists(&window)
}

pub async fn pin(app: &AppHandle, svc: &CoreService, id: &str) -> AppResult<()> {
    let note = svc.note_get(id).await?;
    if let Some(window) = window(app, id) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = crate::note_desktop::keep_off_lists(&window);
        return window.set_focus().map_err(|_| cannot_open());
    }
    let floating = Floating { id: note.id, on_top: false, place: None };
    open(app, &floating, &note.title, true).map_err(|_| cannot_open())?;
    change(svc, |all| {
        all.retain(|f| f.id != floating.id);
        all.push(floating);
    })
    .await?;
    try_sync_autostart(svc).await;
    Ok(())
}

pub async fn set_on_top(app: &AppHandle, svc: &CoreService, id: &str, on_top: bool) -> AppResult<()> {
    let window = window(app, id);
    if let Some(window) = &window {
        window.set_always_on_top(on_top).map_err(|_| cannot_open())?;
        let _ = crate::note_desktop::keep_off_lists(window);
    }
    let mut was = !on_top;
    let mut done = change(svc, |all| {
        all.iter_mut().filter(|f| f.id == id).for_each(|f| was = std::mem::replace(&mut f.on_top, on_top));
    })
    .await;
    if done.is_ok() {
        done = sync_autostart(svc).await;
    }
    if done.is_err() {
        if let Some(window) = &window {
            let _ = window.set_always_on_top(was);
            let _ = crate::note_desktop::keep_off_lists(window);
        }
        let _ = change(svc, |all| all.iter_mut().filter(|f| f.id == id).for_each(|f| f.on_top = was)).await;
    }
    done
}

pub async fn unpin(app: &AppHandle, svc: &CoreService, id: &str) -> AppResult<()> {
    change(svc, |all| all.retain(|f| f.id != id)).await?;
    try_sync_autostart(svc).await;
    let last = app.webview_windows().keys().filter_map(|l| note_of(l)).all(|open| open == id);
    if last && !stays_without_windows(app, svc).await {
        app.exit(0);
        return Ok(());
    }
    if let Some(window) = window(app, id) {
        window.destroy().map_err(|_| cannot_open())?;
    }
    Ok(())
}

async fn stays_without_windows(app: &AppHandle, svc: &CoreService) -> bool {
    let main_shown = app.get_webview_window("main").is_some_and(|w| w.is_visible().unwrap_or(true));
    main_shown
        || enabled(svc).await.unwrap_or(true)
        || svc.timer_get().await.is_ok_and(|t| t.status == TimerStatus::Running)
}

pub fn ask_to_close(app: &AppHandle, id: &str) {
    let _ = app.emit_to(label(id), CLOSE_EVENT, serde_json::json!({ "id": id }));
}

pub fn moved() {
    MOVED.notify_one();
}

fn places(app: &AppHandle) -> Vec<(String, Place)> {
    app.webview_windows()
        .iter()
        .filter_map(|(label, w)| {
            let id = note_of(label)?;
            if w.is_minimized().unwrap_or(true) || !w.is_visible().unwrap_or(false) {
                return None;
            }
            let (at, size) = (w.outer_position().ok()?, w.inner_size().ok()?);
            Some((id.to_string(), Place { x: at.x, y: at.y, width: size.width, height: size.height }))
        })
        .collect()
}

fn put_places(all: &mut [Floating], places: &[(String, Place)]) {
    for (id, place) in places {
        all.iter_mut().filter(|f| f.id == *id).for_each(|f| f.place = Some(*place));
    }
}

pub async fn keep(app: AppHandle, svc: Arc<CoreService>) {
    let mut gone = Vec::new();
    for floating in stored(&svc).await.unwrap_or_default() {
        match svc.note_get(&floating.id).await {
            Ok(note) => {
                if let Err(e) = open(&app, &floating, &note.title, false) {
                    eprintln!("note window: {e}");
                }
            }
            Err(e) if e.code == ErrorCode::NotFound => gone.push(floating.id),
            Err(e) => eprintln!("note window: {}", e.message),
        }
    }
    if !gone.is_empty() {
        let _ = change(&svc, |all| all.retain(|f| !gone.contains(&f.id))).await;
        try_sync_autostart(&svc).await;
    }
    loop {
        MOVED.notified().await;
        tokio::time::sleep(SAVE_PLACE_AFTER).await;
        let places = places(&app);
        let _ = change(&svc, |all| put_places(all, &places)).await;
    }
}

#[cfg(test)]
mod tests {
    use self_manager_core::platform::Platform;

    use super::*;
    use crate::background::windows::wants_autostart;

    const PLACE: Place = Place { x: 100, y: 50, width: 320, height: 360 };

    fn floating(id: &str) -> Floating {
        Floating { id: id.into(), on_top: false, place: None }
    }

    #[test]
    fn a_window_off_every_screen_is_not_put_back_there() {
        assert!(PLACE.reachable_on(0, 0, 1920, 1080));
        assert!(!PLACE.reachable_on(1920, 0, 1920, 1080));
        assert!(!Place { y: -20, ..PLACE }.reachable_on(0, 0, 1920, 1080));
        assert!(!Place { x: 1900, ..PLACE }.reachable_on(0, 0, 1920, 1080));
        assert!(Place { x: -200, ..PLACE }.reachable_on(0, 0, 1920, 1080));
    }

    #[test]
    fn only_note_windows_carry_a_note() {
        assert_eq!(note_of(&label("ab-1")), Some("ab-1"));
        assert_eq!(note_of("main"), None);
    }

    #[tokio::test]
    async fn a_pinned_note_brings_the_app_back_even_with_the_switch_off() {
        let (plat, ..) = Platform::fake_windows();
        let svc = CoreService::open_in_memory("Laptop", Arc::new(plat)).await.unwrap();
        assert!(wants_autostart(&svc).await.unwrap());
        crate::background::windows::set(&svc, false).await.unwrap();
        change(&svc, |all| all.extend([floating("a"), floating("b")])).await.unwrap();
        assert!(!wants_autostart(&svc).await.unwrap());

        change(&svc, |all| all[0].on_top = true).await.unwrap();
        assert!(wants_autostart(&svc).await.unwrap());
        assert!(!enabled(&svc).await.unwrap());

        change(&svc, |all| all[0].on_top = false).await.unwrap();
        assert!(!wants_autostart(&svc).await.unwrap());
        change(&svc, |all| all[1].on_top = true).await.unwrap();
        change(&svc, |all| all.retain(|f| f.id != "b")).await.unwrap();
        assert!(!wants_autostart(&svc).await.unwrap());
    }

    #[tokio::test]
    async fn places_are_kept_only_for_notes_still_floating() {
        let (plat, ..) = Platform::fake_windows();
        let svc = CoreService::open_in_memory("Laptop", Arc::new(plat)).await.unwrap();
        assert_eq!(stored(&svc).await.unwrap(), []);
        change(&svc, |all| all.extend([floating("a"), floating("b")])).await.unwrap();
        change(&svc, |all| all.retain(|f| f.id != "b")).await.unwrap();
        let places = [("a".to_string(), PLACE), ("b".to_string(), PLACE)];
        change(&svc, |all| put_places(all, &places)).await.unwrap();
        assert_eq!(stored(&svc).await.unwrap(), [Floating { place: Some(PLACE), ..floating("a") }]);
    }
}
