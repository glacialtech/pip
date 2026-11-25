//! Window geometry and native-flag helpers — port of src/main/windows.js plus the
//! window choreography that lived in main.js (showInactive, moveTop, content
//! protection, click-through). Four frameless/transparent/always-on-top webviews:
//! home (island), notch (pill), companion (full-screen cursor overlay), board.

use serde_json::Value;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewWindow};

#[derive(Clone, Copy)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Logical bounds of the primary display (Electron's screen.getPrimaryDisplay().bounds).
pub fn primary_bounds(app: &AppHandle) -> Bounds {
    if let Ok(Some(mon)) = app.primary_monitor() {
        let scale = mon.scale_factor();
        let pos = mon.position();
        let size = mon.size();
        return Bounds {
            x: pos.x as f64 / scale,
            y: pos.y as f64 / scale,
            w: size.width as f64 / scale,
            h: size.height as f64 / scale,
        };
    }
    Bounds { x: 0.0, y: 0.0, w: 1280.0, h: 800.0 }
}

pub fn island_bounds(b: Bounds) -> Bounds {
    let w = 1000f64.min(b.w - 40.0);
    let h = 920f64.min((b.h * 0.92).round());
    Bounds { x: (b.x + (b.w - w) / 2.0).round(), y: b.y, w, h }
}
// The notch window is permanently interactive (toggling click-through blanks a
// transparent WebView2 window on Windows), so the window's *size* is its hit region.
// Collapsed it's just the pill (tiny dead-zone at top-center); expanded it grows to the
// panel footprint (max 660x238 in notch.css). We resize on expand/collapse instead.
pub fn notch_collapsed_bounds(b: Bounds) -> Bounds {
    // A small starting footprint; the exact size is refined by set_notch_region from the
    // renderer's measured content, so there's no wide dead-zone around the pill.
    let w = 200f64.min(b.w);
    Bounds { x: (b.x + (b.w - w) / 2.0).round(), y: b.y, w, h: 64.0 }
}
pub fn notch_expanded_bounds(b: Bounds) -> Bounds {
    let w = 1280f64.min(b.w);
    Bounds { x: (b.x + (b.w - w) / 2.0).round(), y: b.y, w, h: 340.0 }
}

/// Resize the notch to its collapsed (pill) or expanded (panel) footprint, keeping it
/// centered at the top. Called by notch_setInteractive as the renderer expands/collapses.
pub fn set_notch_expanded(app: &AppHandle, expanded: bool) {
    let b = primary_bounds(app);
    let bb = if expanded { notch_expanded_bounds(b) } else { notch_collapsed_bounds(b) };
    if let Some(notch) = app.get_webview_window("notch") {
        place(&notch, bb);
    }
}

/// Resize the notch window to tightly fit its visible content (the pill, plus the
/// side-mascot dock / expanded panel), keeping it centered at the top. The renderer
/// reports the content's symmetric width + height (CSS px). Because the pill is centered
/// in the window and the window is centered on screen, the pill never moves as the window
/// resizes — so there is no dead-zone around it and no window-region box.
pub fn set_notch_region(app: &AppHandle, _x: f64, _y: f64, w: f64, h: f64) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let b = primary_bounds(app);
    // Keep a small transparent breathing margin around the pill so rounded corners,
    // bump scaleX(1.08), and spring overshoot never clip into a flat rectangle.
    let new_w = (w + 18.0).clamp(136.0, b.w);
    let new_h = (h + 12.0).clamp(24.0, (b.h - 20.0).max(60.0));
    let new_x = (b.x + (b.w - new_w) / 2.0).round();
    if let Some(notch) = app.get_webview_window("notch") {
        strip_dwm_frame(&notch);
        place(&notch, Bounds { x: new_x, y: b.y, w: new_w, h: new_h });
    }
}
pub fn board_bounds(b: Bounds) -> Bounds {
    let w = 820f64.min(b.w - 60.0);
    let h = 560f64.min(b.h - 100.0);
    Bounds {
        x: (b.x + (b.w - w) / 2.0).round(),
        y: (b.y + (90f64).max((b.h - h) / 2.0 - 20.0)).round(),
        w,
        h,
    }
}

fn place(win: &WebviewWindow, bb: Bounds) {
    let _ = win.set_size(LogicalSize::new(bb.w, bb.h));
    let _ = win.set_position(LogicalPosition::new(bb.x, bb.y));
}

/// Whether Pip windows should be excluded from screen recordings.
pub fn capture_preferred(cfg: &Value) -> bool {
    let hide = cfg.pointer("/awareness/hideFromCapture").and_then(|v| v.as_bool()).unwrap_or(true);
    let show_in_rec = cfg.pointer("/overlay/showInScreenRecordings").and_then(|v| v.as_bool()).unwrap_or(false);
    hide && !show_in_rec
}

pub fn configure_window(app: &AppHandle, cfg: &Value, label: &str) {
    let b = primary_bounds(app);
    let protect = capture_preferred(cfg);
    let overlay_on = cfg.pointer("/overlay/enabled").and_then(|v| v.as_bool()).unwrap_or(true);

    match label {
        "home" => {
            if let Some(home) = app.get_webview_window("home") {
                strip_dwm_frame(&home);
                place(&home, island_bounds(b));
                let _ = home.set_always_on_top(true);
                let _ = home.set_content_protected(protect);
                if !overlay_on {
                    let _ = home.show();
                    let _ = home.set_focus();
                }
            }
        }
        "notch" => {
            if let Some(notch) = app.get_webview_window("notch") {
                strip_dwm_frame(&notch);
                place(&notch, notch_collapsed_bounds(b));
                let _ = notch.set_always_on_top(true);
                let _ = notch.set_ignore_cursor_events(false);
                let _ = notch.set_content_protected(protect);
                if overlay_on {
                    show_inactive(&notch);
                    move_top(&notch);
                }
            }
        }
        "companion" => {
            if let Some(companion) = app.get_webview_window("companion") {
                strip_dwm_frame(&companion);
                place(&companion, b);
                let _ = companion.set_always_on_top(true);
                let _ = companion.set_ignore_cursor_events(true);
                let _ = companion.set_content_protected(protect);
                // Match Electron: the full-screen cursor overlay stays HIDDEN while idle
                // (it docks into the notch). A screen-covering always-on-top overlay at
                // idle makes the whole UI feel unresponsive. It is shown on demand
                // (draw_desktop / agent steps / cursor mascot), or only if the user turned
                // off "dock when idle".
                let enabled = cfg.pointer("/companion/enabled").and_then(|v| v.as_bool()).unwrap_or(true);
                let dock_when_idle = cfg.pointer("/companion/dockWhenIdle").and_then(|v| v.as_bool()).unwrap_or(true);
                if overlay_on && enabled && !dock_when_idle {
                    show_inactive(&companion);
                    move_top(&companion);
                } else {
                    let _ = companion.hide();
                }
            }
        }
        "board" => {
            if let Some(board) = app.get_webview_window("board") {
                strip_dwm_frame(&board);
                place(&board, board_bounds(b));
                let _ = board.set_always_on_top(true);
                let _ = board.set_content_protected(protect);
            }
        }
        _ => {}
    }
}

/// Position every pre-declared window and apply the native flags Electron set at
/// creation time. Called once on setup; later phases re-run pieces on settings change.
#[allow(dead_code)]
pub fn configure_all(app: &AppHandle, cfg: &Value) {
    for label in ["home", "notch", "companion", "board"] {
        configure_window(app, cfg, label);
    }
}

/// Show the chat island (home window) and tell the renderer to unfold it. The single
/// entry point used by the notch click, the hotkey, and the tray — ported from
/// main.js focusHome(). Logs the resulting visibility/geometry for diagnosis.
pub fn open_island(app: &AppHandle) {
    let b = primary_bounds(app);
    if let Some(home) = app.get_webview_window("home") {
        place(&home, island_bounds(b));
        strip_dwm_frame(&home);
        let _ = home.unminimize();
        let _ = home.show();
        let _ = home.set_ignore_cursor_events(false);
        let _ = home.set_always_on_top(true);
        let _ = home.set_focus();
        move_top(&home);
        if let Some(s) = app.try_state::<crate::state::AppState>() {
            s.runtime.lock().island_open = true;
        }
        let _ = app.emit_to("home", "island:open", serde_json::json!({ "from": "pill" }));
        eprintln!(
            "[pip] open_island: visible={:?} pos={:?} size={:?}",
            home.is_visible(),
            home.outer_position().ok(),
            home.inner_size().ok()
        );
    } else {
        eprintln!("[pip] open_island: home window missing");
    }
}

pub fn draw_desktop(app: &AppHandle, commands: &Value) {
    let b = primary_bounds(app);
    if app.get_webview_window("companion").is_none() {
        let _ = crate::build_window(app, "companion", "companion/index.html");
        if let Some(s) = app.try_state::<crate::state::AppState>() {
            let cfg = s.config.lock().raw();
            configure_window(app, &cfg, "companion");
        }
    }
    if let Some(comp) = app.get_webview_window("companion") {
        place(&comp, b);
        show_inactive(&comp);
        move_top(&comp);
    }
    if let Some(notch) = app.get_webview_window("notch") {
        if notch.is_visible().unwrap_or(false) {
            move_top(&notch);
        }
    }
    let _ = app.emit_to("companion", "draw:commands", serde_json::json!({ "commands": commands }));
}

pub fn draw_board(app: &AppHandle, commands: &Value) {
    let b = primary_bounds(app);
    let mut created_now = false;
    if app.get_webview_window("board").is_none() {
        let _ = crate::build_window(app, "board", "board/index.html");
        if let Some(s) = app.try_state::<crate::state::AppState>() {
            let cfg = s.config.lock().raw();
            configure_window(app, &cfg, "board");
        }
        created_now = true;
    }
    if let Some(board) = app.get_webview_window("board") {
        place(&board, board_bounds(b));
        show_inactive(&board);
        move_top(&board);
    }
    let payload = serde_json::json!({ "commands": commands });
    let _ = app.emit_to("board", "draw:commands", payload.clone());
    if created_now {
        let app_c = app.clone();
        std::thread::spawn(move || {
            for delay_ms in [140u64, 340u64] {
                std::thread::sleep(std::time::Duration::from_millis(delay_ms));
                let _ = app_c.emit_to("board", "draw:commands", payload.clone());
            }
        });
    }
}

pub fn set_control_border(app: &AppHandle, on: bool, label: &str, color: &str) {
    if let Some(s) = app.try_state::<crate::state::AppState>() {
        s.runtime.lock().control_on = on;
    }
    if on {
        if let Some(comp) = app.get_webview_window("companion") {
            show_inactive(&comp);
            move_top(&comp);
        }
        if let Some(notch) = app.get_webview_window("notch") {
            if notch.is_visible().unwrap_or(false) {
                move_top(&notch);
            }
        }
    }
    let _ = app.emit_to(
        "companion",
        "control:state",
        serde_json::json!({ "on": on, "label": label, "color": color }),
    );
}

// --- Win32-backed helpers for behaviours Tauri has no cross-platform API for ---

#[cfg(windows)]
fn hwnd_of(win: &WebviewWindow) -> Option<windows::Win32::Foundation::HWND> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = win.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(w) => Some(windows::Win32::Foundation::HWND(w.hwnd.get() as *mut core::ffi::c_void)),
        _ => None,
    }
}

#[cfg(windows)]
pub fn strip_dwm_frame(win: &WebviewWindow) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, GWL_STYLE,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_BORDER,
        WS_CAPTION, WS_DLGFRAME, WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME, WS_EX_STATICEDGE,
        WS_EX_WINDOWEDGE, WS_THICKFRAME,
    };

    #[repr(C)]
    struct Margins {
        cx_left_width: i32,
        cx_right_width: i32,
        cy_top_height: i32,
        cy_bottom_height: i32,
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut core::ffi::c_void,
            dw_attribute: u32,
            pv_attribute: *const core::ffi::c_void,
            cb_attribute: u32,
        ) -> i32;
        fn DwmExtendFrameIntoClientArea(
            hwnd: *mut core::ffi::c_void,
            p_mar_inset: *const Margins,
        ) -> i32;
    }

    if let Some(h) = hwnd_of(win) {
        unsafe {
            // Strip any residual Win32 border/thickframe bits tao adds, without disabling DWM
            // composition (DWMNCRP_DISABLED forces classic Windows fallback borders!).
            let style = GetWindowLongPtrW(h, GWL_STYLE);
            let clean_style = style
                & !((WS_CAPTION.0 | WS_THICKFRAME.0 | WS_BORDER.0 | WS_DLGFRAME.0) as isize);
            if clean_style != style {
                SetWindowLongPtrW(h, GWL_STYLE, clean_style);
                let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
                let clean_ex = ex
                    & !((WS_EX_DLGMODALFRAME.0
                        | WS_EX_WINDOWEDGE.0
                        | WS_EX_CLIENTEDGE.0
                        | WS_EX_STATICEDGE.0) as isize);
                SetWindowLongPtrW(h, GWL_EXSTYLE, clean_ex);
                let _ = SetWindowPos(
                    h,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
            }

            // Keep DWM composition enabled (DWMNCRP_USEWINDOWSTYLE = 0) with sheet-of-glass
            // margins (-1) for per-pixel WebView2 alpha and zero DWM border/shadow/backdrop.
            let ncrp_default: u32 = 0; // DWMNCRP_USEWINDOWSTYLE
            let corner_do_not_round: u32 = 1; // DWMWCP_DONOTROUND
            let color_none: u32 = 0xFFFFFFFE; // DWMWA_COLOR_NONE
            let backdrop_none: u32 = 1; // DWMSBT_NONE
            let sz = std::mem::size_of::<u32>() as u32;
            let _ = DwmSetWindowAttribute(h.0, 2, &ncrp_default as *const _ as *const _, sz);
            let _ = DwmSetWindowAttribute(h.0, 33, &corner_do_not_round as *const _ as *const _, sz);
            let _ = DwmSetWindowAttribute(h.0, 34, &color_none as *const _ as *const _, sz);
            let _ = DwmSetWindowAttribute(h.0, 38, &backdrop_none as *const _ as *const _, sz);
            let margins = Margins {
                cx_left_width: -1,
                cx_right_width: -1,
                cy_top_height: -1,
                cy_bottom_height: -1,
            };
            let _ = DwmExtendFrameIntoClientArea(h.0, &margins);
        }
    }
}
#[cfg(not(windows))]
pub fn strip_dwm_frame(_win: &WebviewWindow) {}

/// Show a window without activating it (Electron's win.showInactive()).
#[cfg(windows)]
pub fn show_inactive(win: &WebviewWindow) {
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWNOACTIVATE};
    strip_dwm_frame(win);
    let _ = win.show();
    if let Some(h) = hwnd_of(win) {
        unsafe { let _ = ShowWindow(h, SW_SHOWNOACTIVATE); }
    }
}
#[cfg(not(windows))]
pub fn show_inactive(win: &WebviewWindow) {
    let _ = win.show();
}

/// Raise a window to the top of the z-order without activating it (win.moveTop()).
#[cfg(windows)]
pub fn move_top(win: &WebviewWindow) {
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE};
    if let Some(h) = hwnd_of(win) {
        unsafe {
            let _ = SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}
#[cfg(not(windows))]
pub fn move_top(_win: &WebviewWindow) {}
