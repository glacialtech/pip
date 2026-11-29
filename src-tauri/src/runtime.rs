//! Runtime glue that lived in main.js: the cursor-tracking loop (companion + island
//! pointer), global hotkeys, and a tray icon (frameless windows have no taskbar entry,
//! so the tray is how you summon or quit pip).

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

/// Poll the cursor and feed the companion overlay (and the island when open) its
/// position in each window's own CSS coordinates. ~25 Hz; a simplification of the
/// adaptive-rate loop in main.js, enough for the mascot to track smoothly.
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
            let _ = app.emit_to("companion", "cursor:pos", json!({ "x": logx - b.x, "y": logy - b.y }));
            let cx = b.x + b.w * 0.5;
            if logy <= b.y + 300.0 && logy >= b.y - 40.0 && (logx - cx).abs() <= 420.0 {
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
                            let _ = app.emit_to("home", "voice:command", json!({ "phase": "start", "mode": "dictation" }));
                        } else {
                            DICTATING.store(false, Ordering::SeqCst);
                            let _ = app.emit_to("home", "voice:command", json!({ "phase": "end", "mode": "dictation" }));
                        }
                    }
                    ShortcutState::Released => {
                        if DICTATING.load(Ordering::SeqCst) {
                            let held = now_ms().saturating_sub(DICTATION_STARTED_MS.load(Ordering::SeqCst));
                            if held >= 450 {
                                DICTATING.store(false, Ordering::SeqCst);
                                let _ = app.emit_to("home", "voice:command", json!({ "phase": "end", "mode": "dictation" }));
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
                // talk: start listening without opening the island (reply via bubble)
                "talk" => {
                    let _ = app.emit_to("home", "hotkey:toggle-listen", json!(null));
                }
                "ask" => {
                    if let Some(h) = app.get_webview_window("home") {
                        let _ = h.show();
                        let _ = h.set_focus();
                    }
                    let _ = app.emit_to("home", "hotkey:ask-clipboard", json!({ "text": "" }));
                }
                "text" => {
                    win::open_island(app);
                }
                _ => {}
            }
        });
        match result {
            Ok(_) => eprintln!("[pip] hotkey registered: {} ({})", accel, action),
            Err(e) => eprintln!("[pip] hotkey FAILED: {} ({}): {}", accel, action, e),
        }
    };
    bind(cfg.get("hotkey").and_then(|v| v.as_str()).unwrap_or(""), "talk");
    bind(cfg.get("askHotkey").and_then(|v| v.as_str()).unwrap_or(""), "ask");
    bind(cfg.get("dictationHotkey").and_then(|v| v.as_str()).unwrap_or(""), "dictate");
    bind(cfg.get("textHotkey").and_then(|v| v.as_str()).unwrap_or(""), "text");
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
