//! Runtime glue that lived in main.js: the cursor-tracking loop (companion + island
//! pointer), global hotkeys, and a tray icon (frameless windows have no taskbar entry,
//! so the tray is how you summon or quit pip).

use crate::state::AppState;
use crate::windows as win;
use serde_json::json;
use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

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
            let nb = win::notch_expanded_bounds(b);
            if logy <= nb.y + nb.h + 40.0 && logy >= nb.y - 40.0 && logx >= nb.x - 40.0 && logx <= nb.x + nb.w + 40.0 {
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
    let mut bind = |accel: &str, action: &'static str| {
        if accel.is_empty() {
            return;
        }
        let result = gs.on_shortcut(accel, move |app, _sc, ev| {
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
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}
