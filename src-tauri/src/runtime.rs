use crate::state::AppState;
use crate::windows as win;
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

static DICTATING: AtomicBool = AtomicBool::new(false);
static DICTATION_STARTED_MS: AtomicU64 = AtomicU64::new(0);
static CLIPPING: AtomicBool = AtomicBool::new(false);
static CLIP_STARTED_MS: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn start(app: &AppHandle) {
    start_cursor_loop(app.clone());
    register_hotkeys(app);
    if let Err(e) = build_tray(app) {
        log::error!("[pip] tray failed: {}", e);
    }
}

#[cfg(windows)]
fn cursor_pos() -> (i32, i32) {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    (pt.x, pt.y)
}
#[cfg(not(windows))]
fn cursor_pos() -> (i32, i32) {
    (0, 0)
}

fn start_cursor_loop(app: AppHandle) {
    std::thread::spawn(move || {
        let scale = app.primary_monitor().ok().flatten().map(|m| m.scale_factor()).unwrap_or(1.0);
        let b = win::primary_bounds(&app);
        let (mut lx, mut ly) = (f64::NAN, f64::NAN);
        loop {
            std::thread::sleep(Duration::from_millis(40));
            let (px, py) = cursor_pos();
            let (logx, logy) = (px as f64 / scale, py as f64 / scale);
            if logx == lx && logy == ly {
                continue;
            }
            lx = logx;
            ly = logy;
            if let Some(comp) = app.get_webview_window("companion") {
                if comp.is_visible().unwrap_or(false) {
                    let _ = app.emit_to("companion", "cursor:pos", json!({ "x": logx - b.x, "y": logy - b.y }));
                }
            }
            let cx = b.x + b.w * 0.5;
            if logy <= b.y + 420.0 && logy >= b.y - 40.0 && (logx - cx).abs() <= 420.0 {
                if let Some(notch) = app.get_webview_window("notch") {
                    if let Ok(npos) = notch.outer_position() {
                        let (nx, ny) = (npos.x as f64 / scale, npos.y as f64 / scale);
                        let _ = app.emit_to("notch", "notch:cursor", json!({ "x": logx - nx, "y": logy - ny }));
                    }
                }
            }

            let island_open = app.try_state::<AppState>().map(|s| s.runtime.lock().island_open).unwrap_or(false);
            if island_open {
                if let Some(home) = app.get_webview_window("home") {
                    if let Ok(pos) = home.outer_position() {
                        let (hx, hy) = (pos.x as f64 / scale, pos.y as f64 / scale);
                        let _ = app.emit_to("home", "cursor:pos", json!({ "x": logx - hx, "y": logy - hy }));
                    }
                }
            }
        }
    });
}

fn register_hotkeys(app: &AppHandle) {
    let cfg = app.state::<AppState>().config.lock().raw();
    let gs = app.global_shortcut();
    let bind = |accel: &str, action: &'static str| {
        if accel.is_empty() {
            return;
        }
        let result = gs.on_shortcut(accel, move |app, _sc, ev| {
            if action == "dictate" {
                match ev.state() {
                    ShortcutState::Pressed => {
                        if !DICTATING.swap(true, Ordering::SeqCst) {
                            DICTATION_STARTED_MS.store(now_ms(), Ordering::SeqCst);
                            win::emit_to_home(app, "voice:command", json!({ "phase": "start", "mode": "dictation" }));
                        } else {
                            DICTATING.store(false, Ordering::SeqCst);
                            win::emit_to_home(app, "voice:command", json!({ "phase": "end", "mode": "dictation" }));
                        }
                    }
                    ShortcutState::Released => {
                        if DICTATING.load(Ordering::SeqCst) {
                            let held = now_ms().saturating_sub(DICTATION_STARTED_MS.load(Ordering::SeqCst));
                            if held >= 450 {
                                DICTATING.store(false, Ordering::SeqCst);
                                win::emit_to_home(app, "voice:command", json!({ "phase": "end", "mode": "dictation" }));
                            }
                        }
                    }
                }
                return;
            }
            if action == "clip" {
                match ev.state() {
                    ShortcutState::Pressed => {
                        if !CLIPPING.swap(true, Ordering::SeqCst) {
                            CLIP_STARTED_MS.store(now_ms(), Ordering::SeqCst);
                            win::emit_to_home(app, "voice:command", json!({ "phase": "start", "mode": "clipboard" }));
                        } else {
                            CLIPPING.store(false, Ordering::SeqCst);
                            win::emit_to_home(app, "voice:command", json!({ "phase": "end", "mode": "clipboard" }));
                        }
                    }
                    ShortcutState::Released => {
                        if CLIPPING.load(Ordering::SeqCst) {
                            let held = now_ms().saturating_sub(CLIP_STARTED_MS.load(Ordering::SeqCst));
                            if held >= 450 {
                                CLIPPING.store(false, Ordering::SeqCst);
                                win::emit_to_home(app, "voice:command", json!({ "phase": "end", "mode": "clipboard" }));
                            }
                        }
                    }
                }
                return;
            }
            if ev.state() != ShortcutState::Pressed {
                return;
            }
            match action {

                "talk" => {
                    win::emit_to_home(app, "hotkey:toggle-listen", json!(null));
                }
                "ask" => {
                    use tauri_plugin_clipboard_manager::ClipboardExt;
                    let text = app.clipboard().read_text().unwrap_or_default();
                    win::open_island(app);
                    win::emit_to_home(app, "hotkey:ask-clipboard", json!({ "text": text }));
                }
                "text" => {
                    win::open_island(app);
                }
                _ => {}
            }
        });
        match result {
            Ok(_) => crate::dlog!("[pip] hotkey registered: {} ({})", accel, action),
            Err(e) => crate::dlog!("[pip] hotkey FAILED: {} ({}): {}", accel, action, e),
        }
    };
    bind(cfg.get("hotkey").and_then(|v| v.as_str()).unwrap_or(""), "talk");
    bind(cfg.get("askHotkey").and_then(|v| v.as_str()).unwrap_or(""), "ask");
    bind(cfg.get("dictationHotkey").and_then(|v| v.as_str()).unwrap_or(""), "dictate");
    bind(cfg.get("textHotkey").and_then(|v| v.as_str()).unwrap_or(""), "text");
    bind(cfg.get("clipboardHotkey").and_then(|v| v.as_str()).unwrap_or(""), "clip");
}

fn stop_everything(app: &AppHandle) {
    let on = app
        .try_state::<AppState>()
        .map(|s| s.runtime.lock().control_on)
        .unwrap_or(false);
    if !on {
        return;
    }
    crate::chat::cancel(app, "");
    if let Some(s) = app.try_state::<AppState>() {
        crate::agent_runner::stop_all_jobs(s.inner(), app);
    }
    let _ = app.emit("computer:stopped", json!({}));
}

#[cfg(windows)]
mod esc {
    use super::*;
    use once_cell::sync::{Lazy, OnceCell};
    use parking_lot::Mutex;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetMessageW, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
        UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, PM_NOREMOVE,
        WH_KEYBOARD_LL, WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN, WM_USER,
    };

    static APP: OnceCell<AppHandle> = OnceCell::new();
    static THREAD: Lazy<Mutex<Option<u32>>> = Lazy::new(|| Mutex::new(None));
    static LAST_FIRE: AtomicU64 = AtomicU64::new(0);

    unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let msg = wparam.0 as u32;
            if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
                let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
                let injected = (kb.flags.0 & LLKHF_INJECTED.0) != 0;
                if kb.vkCode == VK_ESCAPE.0 as u32 && !injected {
                    let now = now_ms();
                    if now.saturating_sub(LAST_FIRE.swap(now, Ordering::SeqCst)) > 400 {
                        if let Some(app) = APP.get() {
                            let a = app.clone();
                            std::thread::spawn(move || stop_everything(&a));
                        }
                    }
                }
            }
        }
        CallNextHookEx(HHOOK::default(), code, wparam, lparam)
    }

    pub fn start(app: &AppHandle) {
        let _ = APP.set(app.clone());
        let mut slot = THREAD.lock();
        if slot.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel::<u32>();
        std::thread::spawn(move || unsafe {
            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, HWND::default(), WM_USER, WM_USER, PM_NOREMOVE);
            let hmod = GetModuleHandleW(PCWSTR::null())
                .map(|m| HINSTANCE(m.0))
                .unwrap_or_default();
            match SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), hmod, 0) {
                Ok(hook) => {
                    let _ = tx.send(GetCurrentThreadId());
                    while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {}
                    let _ = UnhookWindowsHookEx(hook);
                }
                Err(e) => {
                    crate::dlog!("[pip] esc watch unavailable: {}", e);
                    let _ = tx.send(0);
                }
            }
        });
        if let Ok(tid) = rx.recv_timeout(Duration::from_secs(2)) {
            if tid != 0 {
                *slot = Some(tid);
            }
        }
    }

    pub fn stop() {
        if let Some(tid) = THREAD.lock().take() {
            unsafe {
                let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    }
}

#[cfg(not(windows))]
mod esc {
    use super::*;
    pub fn start(_app: &AppHandle) {}
    pub fn stop() {}
}

pub fn start_esc_watch(app: &AppHandle) {
    esc::start(app);
}

pub fn stop_esc_watch() {
    esc::stop();
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open pip", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit pip", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &settings, &quit])?;
    let mut builder = TrayIconBuilder::new()
        .tooltip("pip")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => win::open_island(app),
            "settings" => {
                win::open_island(app);
                let _ = app.emit_to("home", "ui:openSettings", json!(null));
            }
            "quit" => crate::ipc::quit_immediately(app),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}
