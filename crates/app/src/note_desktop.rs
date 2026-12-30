//! Floating notes behave like paper on the desk: no taskbar button, no place in Alt+Tab, and still
//! there when Win+D shows the desktop.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::Duration;

use tauri::{AppHandle, WebviewWindow};
use tokio::sync::Notify;
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW, IsWindowVisible, SetWindowLongPtrW,
    SetWindowPos, EVENT_SYSTEM_FOREGROUND, GWL_EXSTYLE, HWND_NOTOPMOST, HWND_TOPMOST, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, WINEVENT_OUTOFCONTEXT, WS_DISABLED, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

/// Windows moves the desktop shortly before or after the event that announces it.
const LOOKS_AFTER_EVENT: u32 = 5;
const LOOK_EVERY: Duration = Duration::from_millis(100);
const LOOK_WHILE_SHOWN: Duration = Duration::from_millis(250);

static FRONT_CHANGED: Notify = Notify::const_new();
/// An unseen window that stays an ordinary one. The desktop above it means Win+D is on.
static MARKER: AtomicIsize = AtomicIsize::new(0);

fn ex_style(hwnd: HWND) -> u32 {
    // SAFETY: a handle of a window that is gone makes the call return 0.
    unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 }
}

/// To call again after showing the window or changing whether it is on top: the window library
/// writes its own styles then.
pub fn keep_off_lists(window: &WebviewWindow) -> tauri::Result<()> {
    let hwnd = window.hwnd()?.0 as HWND;
    let style = (ex_style(hwnd) | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW;
    // SAFETY: only this window's own style changes; a dead handle makes the call fail.
    unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style as isize) };
    window.set_skip_taskbar(true)
}

fn is_desktop(hwnd: HWND) -> bool {
    let mut name = [0u16; 16];
    // SAFETY: the length passed is the length of `name`.
    let len = unsafe { GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32) };
    let name = String::from_utf16_lossy(&name[..len.max(0) as usize]);
    (name == "WorkerW" || name == "Progman") && unsafe { IsWindowVisible(hwnd) } != 0
}

/// Goes from the front window to the back one and stops at the desktop or the marker.
unsafe extern "system" fn look_at(hwnd: HWND, shown: LPARAM) -> BOOL {
    if hwnd as isize == MARKER.load(Ordering::Relaxed) {
        return 0;
    }
    if is_desktop(hwnd) {
        // SAFETY: `desktop_shown` passes a pointer to a bool that outlives the enumeration.
        unsafe { *(shown as *mut bool) = true };
        return 0;
    }
    1
}

fn desktop_shown() -> bool {
    let mut shown = false;
    // SAFETY: `look_at` runs only during this call and writes only to `shown`.
    unsafe { EnumWindows(Some(look_at), (&raw mut shown) as LPARAM) };
    shown
}

fn put_after(hwnd: HWND, after: HWND) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    // SAFETY: plain values; a dead handle makes the call fail.
    unsafe { SetWindowPos(hwnd, after, 0, 0, 0, 0, flags) };
}

fn arrange(app: &AppHandle, shown: bool) {
    let notes = crate::note_windows::all_open(app);
    let handles: Vec<HWND> = notes.iter().filter_map(|w| Some(w.hwnd().ok()?.0 as HWND)).collect();
    for (note, &hwnd) in notes.iter().zip(&handles) {
        let raised = ex_style(hwnd) & WS_EX_TOPMOST != 0;
        if raised == shown || note.is_always_on_top().unwrap_or(true) {
            continue;
        }
        if shown {
            put_after(hwnd, HWND_TOPMOST);
            continue;
        }
        put_after(hwnd, HWND_NOTOPMOST);
        // That leaves the note over the app the person went to; put it behind.
        let front = unsafe { GetForegroundWindow() };
        if !front.is_null() && !handles.contains(&front) && ex_style(front) & WS_EX_TOPMOST == 0 {
            put_after(hwnd, front);
        }
    }
}

unsafe extern "system" fn on_front_changed(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    FRONT_CHANGED.notify_one();
}

/// Call on the main thread: the event and the marker window need its message loop.
pub fn watch(app: AppHandle) {
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    // SAFETY: `class` ends in zero and outlives the call; the callback is a plain function.
    let marker = unsafe {
        let null = std::ptr::null_mut();
        let marker = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            std::ptr::null(),
            WS_POPUP | WS_DISABLED,
            0,
            0,
            0,
            0,
            null,
            null,
            null,
            std::ptr::null(),
        );
        SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, null, Some(on_front_changed), 0, 0, WINEVENT_OUTOFCONTEXT);
        marker
    };
    if marker.is_null() {
        eprintln!("note desktop: no marker window");
        return;
    }
    MARKER.store(marker as isize, Ordering::Relaxed);
    tauri::async_runtime::spawn(async move {
        loop {
            FRONT_CHANGED.notified().await;
            let mut looks = 0;
            while looks < LOOKS_AFTER_EVENT {
                let shown = !crate::note_windows::all_open(&app).is_empty() && desktop_shown();
                arrange(&app, shown);
                looks = if shown { 0 } else { looks + 1 };
                tokio::time::sleep(if shown { LOOK_WHILE_SHOWN } else { LOOK_EVERY }).await;
            }
        }
    });
}
