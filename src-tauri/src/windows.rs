use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewWindow};

static HOME_READY: AtomicBool = AtomicBool::new(false);
static PENDING_HOME_EVENTS: Lazy<Mutex<Vec<(String, Value)>>> = Lazy::new(|| Mutex::new(Vec::new()));

pub fn ensure_home(app: &AppHandle) -> bool {
    if app.get_webview_window("home").is_some() {
        return false;
    }
    HOME_READY.store(false, Ordering::Release);
    if let Err(e) = crate::build_window(app, "home", "home/index.html") {
        log::error!("[pip] failed to lazily build home: {}", e);
        return false;
    }
    if let Some(s) = app.try_state::<crate::state::AppState>() {
        let cfg = s.config.lock().raw();
        configure_window(app, &cfg, "home");
    }
    true
}

pub fn emit_to_home(app: &AppHandle, event: &str, payload: Value) {
    ensure_home(app);
    if HOME_READY.load(Ordering::Acquire) {
        let _ = app.emit_to("home", event, payload);
    } else {
        PENDING_HOME_EVENTS.lock().push((event.to_string(), payload));
    }
}

/// Queue home events again until the reloaded page reports ready.
pub fn mark_home_unready() {
    HOME_READY.store(false, Ordering::Release);
}

pub fn mark_home_ready(app: &AppHandle) {
    HOME_READY.store(true, Ordering::Release);
    let queued: Vec<(String, Value)> = {
        let mut q = PENDING_HOME_EVENTS.lock();
        std::mem::take(&mut *q)
    };
    for (event, payload) in queued {
        let _ = app.emit_to("home", &event, payload);
    }
}

pub fn ensure_companion(app: &AppHandle) -> bool {
    if app.get_webview_window("companion").is_some() {
        return false;
    }
    if let Err(e) = crate::build_window(app, "companion", "companion/index.html") {
        log::error!("[pip] failed to lazily build companion: {}", e);
        return false;
    }
    if let Some(s) = app.try_state::<crate::state::AppState>() {
        let cfg = s.config.lock().raw();
        configure_window(app, &cfg, "companion");
    }
    true
}

#[derive(Clone, Copy)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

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

pub fn notch_collapsed_bounds(b: Bounds) -> Bounds {
    // Tight 118x12 CSS footprint (1px bottom anti-alias margin so the 7px bottom border-radius
    // never clips flat on fractional DPI, while keeping adjacent titlebar X buttons clickable).
    let w = 118f64.min(b.w);
    Bounds { x: (b.x + (b.w - w) / 2.0).round(), y: b.y, w, h: 12.0 }
}
pub fn notch_expanded_bounds(b: Bounds) -> Bounds {
    let w = 480f64.min(b.w);
    Bounds { x: (b.x + (b.w - w) / 2.0).round(), y: b.y, w, h: 188.0 }
}

pub fn set_notch_expanded(app: &AppHandle, expanded: bool) {
    let b = primary_bounds(app);
    if let Some(notch) = app.get_webview_window("notch") {
        strip_dwm_frame(&notch);
        if expanded {
            // Only expand from collapsed size; never shrink an already-larger view
            // (e.g. Integrations 356x340, Now Playing 388x262, Quick Ask 660x238).
            let scale = notch.scale_factor().unwrap_or(1.0);
            let cur = notch.inner_size().ok().map(|s| (s.width as f64 / scale, s.height as f64 / scale));
            let base = notch_expanded_bounds(b);
            let w = cur.map(|(cw, _)| cw.max(base.w)).unwrap_or(base.w).min(b.w);
            let h = cur.map(|(_, ch)| ch.max(base.h)).unwrap_or(base.h).min((b.h - 20.0).max(60.0));
            place(&notch, Bounds { x: (b.x + (b.w - w) / 2.0).round(), y: b.y, w, h });
        } else {
            place(&notch, notch_collapsed_bounds(b));
        }
    }
}

pub fn set_notch_region(app: &AppHandle, _x: f64, _y: f64, w: f64, h: f64) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let b = primary_bounds(app);
    let new_w = w.ceil().clamp(118.0, b.w);
    let new_h = h.ceil().clamp(12.0, (b.h - 20.0).max(60.0));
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

/// Toggle click-through (mouse events pass through the window to whatever is behind it).
///
/// tao's GTK backend panics inside `set_ignore_cursor_events` when the window's GDK window
/// isn't realized yet (`event_loop.rs` does `window.window().unwrap()` on a `None`), which
/// aborts pip at startup on Linux. Windows has no such constraint. So on non-Windows we only
/// apply it once the window is actually visible/realized; callers that need an overlay
/// click-through from the start show it first, then call this.
pub fn set_click_through(win: &WebviewWindow, ignore: bool) {
    #[cfg(not(windows))]
    {
        if !win.is_visible().unwrap_or(false) {
            return;
        }
    }
    let _ = win.set_ignore_cursor_events(ignore);
}

pub fn capture_preferred(cfg: &Value) -> bool {
    let hide = cfg.pointer("/awareness/hideFromCapture").and_then(|v| v.as_bool()).unwrap_or(false);
    let show_in_rec = cfg.pointer("/overlay/showInScreenRecordings").and_then(|v| v.as_bool()).unwrap_or(false);
    hide && !show_in_rec
}

pub fn apply_capture_protection(app: &AppHandle, cfg: &Value) {
    let protect = capture_preferred(cfg);
    for label in ["home", "notch", "companion", "board"] {
        if let Some(win) = app.get_webview_window(label) {
            let _ = win.set_content_protected(protect);
        }
    }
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
                let _ = notch.set_content_protected(protect);
                if overlay_on {
                    show_inactive(&notch);
                    // Click-through until the cursor is actually over the pill (see ipc::notch_hit);
                    // hover still works because runtime.rs streams the cursor position to the notch.
                    // Must come AFTER show_inactive: on GTK, set_ignore_cursor_events panics if the
                    // window isn't realized yet (tao event_loop.rs unwraps the GDK window).
                    set_click_through(&notch, true);
                    move_top(&notch);
                }
            }
        }
        "companion" => {
            if let Some(companion) = app.get_webview_window("companion") {
                strip_dwm_frame(&companion);
                place(&companion, b);
                let _ = companion.set_always_on_top(true);
                let _ = companion.set_content_protected(protect);

                let enabled = cfg.pointer("/companion/enabled").and_then(|v| v.as_bool()).unwrap_or(true);
                let dock_when_idle = cfg.pointer("/companion/dockWhenIdle").and_then(|v| v.as_bool()).unwrap_or(true);
                if overlay_on && enabled && !dock_when_idle {
                    show_inactive(&companion);
                    set_click_through(&companion, true);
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

#[allow(dead_code)]
pub fn configure_all(app: &AppHandle, cfg: &Value) {
    for label in ["home", "notch", "companion", "board"] {
        configure_window(app, cfg, label);
    }
}

pub fn open_island(app: &AppHandle) {
    ensure_home(app);
    let b = primary_bounds(app);
    if let Some(home) = app.get_webview_window("home") {
        place(&home, island_bounds(b));
        strip_dwm_frame(&home);
        let _ = home.unminimize();
        let _ = home.show();
        set_click_through(&home, false);
        let _ = home.set_always_on_top(true);
        let _ = home.set_focus();
        move_top(&home);
        if let Some(s) = app.try_state::<crate::state::AppState>() {
            s.runtime.lock().island_open = true;
        }
        emit_to_home(app, "island:open", serde_json::json!({ "from": "pill" }));
        crate::dlog!(
            "[pip] open_island: visible={:?} pos={:?} size={:?}",
            home.is_visible(),
            home.outer_position().ok(),
            home.inner_size().ok()
        );
    } else {
        crate::dlog!("[pip] open_island: home window missing");
    }
}

/// The first-run tour dims the whole screen: stretch the island window over the full monitor
/// (the island itself is centered at the top, so it doesn't move), then put it back.
pub fn set_home_fullscreen(app: &AppHandle, on: bool) {
    let b = primary_bounds(app);
    if let Some(home) = app.get_webview_window("home") {
        place(&home, if on { b } else { island_bounds(b) });
        strip_dwm_frame(&home);
        if on {
            set_click_through(&home, false);
            move_top(&home);
        }
    }
}

pub fn yield_to_desktop(app: &AppHandle) {
    if let Some(s) = app.try_state::<crate::state::AppState>() {
        s.runtime.lock().island_open = false;
    }
    if let Some(home) = app.get_webview_window("home") {
        set_click_through(&home, true);
    }
    let _ = app.emit_to("home", "island:close", serde_json::json!({}));
}

pub fn draw_desktop(app: &AppHandle, commands: &Value) {
    let b = primary_bounds(app);
    let created_now = ensure_companion(app);
    if let Some(comp) = app.get_webview_window("companion") {
        place(&comp, b);
        show_inactive(&comp);
        set_click_through(&comp, true);
        move_top(&comp);
    }
    if let Some(notch) = app.get_webview_window("notch") {
        if notch.is_visible().unwrap_or(false) {
            move_top(&notch);
        }
    }
    let payload = serde_json::json!({ "commands": commands });
    let _ = app.emit_to("companion", "draw:commands", payload.clone());
    if created_now {
        let app_c = app.clone();
        std::thread::spawn(move || {
            for delay_ms in [140u64, 340u64] {
                std::thread::sleep(std::time::Duration::from_millis(delay_ms));
                let _ = app_c.emit_to("companion", "draw:commands", payload.clone());
            }
        });
    }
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
        crate::runtime::start_esc_watch(app);
    } else {
        crate::runtime::stop_esc_watch();
    }
    let created_now = if on {
        let c = ensure_companion(app);
        if let Some(comp) = app.get_webview_window("companion") {
            show_inactive(&comp);
            set_click_through(&comp, true);
            move_top(&comp);
        }
        if let Some(notch) = app.get_webview_window("notch") {
            if notch.is_visible().unwrap_or(false) {
                move_top(&notch);
            }
        }
        c
    } else {
        false
    };
    let payload = serde_json::json!({ "on": on, "label": label, "color": color });
    let _ = app.emit_to("companion", "control:state", payload.clone());
    if created_now {
        let app_c = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(160));
            let _ = app_c.emit_to("companion", "control:state", payload);
        });
    }
}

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
    #[repr(C)]
    struct Margins {
        cx_left_width: i32,
        cx_right_width: i32,
        cy_top_height: i32,
        cy_bottom_height: i32,
    }

    #[repr(C)]
    struct DwmBlurBehind {
        dw_flags: u32,
        f_enable: i32,
        h_rgn_blur: *mut core::ffi::c_void,
        f_transition_on_maximized: i32,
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
        fn DwmEnableBlurBehindWindow(
            hwnd: *mut core::ffi::c_void,
            p_blur_behind: *const DwmBlurBehind,
        ) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateRectRgn(x1: i32, y1: i32, x2: i32, y2: i32) -> *mut core::ffi::c_void;
        fn DeleteObject(ho: *mut core::ffi::c_void) -> i32;
    }

    if let Some(h) = hwnd_of(win) {
        unsafe {

            let ncrp_default: u32 = 0;
            let corner_do_not_round: u32 = 1;
            let color_none: u32 = 0xFFFFFFFE;
            let backdrop_none: u32 = 1;
            let sz = std::mem::size_of::<u32>() as u32;
            let _ = DwmSetWindowAttribute(h.0, 2, &ncrp_default as *const _ as *const _, sz);
            let _ = DwmSetWindowAttribute(h.0, 33, &corner_do_not_round as *const _ as *const _, sz);
            let _ = DwmSetWindowAttribute(h.0, 34, &color_none as *const _ as *const _, sz);
            let _ = DwmSetWindowAttribute(h.0, 38, &backdrop_none as *const _ as *const _, sz);

            let zero_margins = Margins {
                cx_left_width: 0,
                cx_right_width: 0,
                cy_top_height: 0,
                cy_bottom_height: 0,
            };
            let _ = DwmExtendFrameIntoClientArea(h.0, &zero_margins);

            let rgn = CreateRectRgn(0, 0, -1, -1);
            let bb = DwmBlurBehind {
                dw_flags: 0x00000001 | 0x00000002,
                f_enable: 1,
                h_rgn_blur: rgn,
                f_transition_on_maximized: 0,
            };
            let _ = DwmEnableBlurBehindWindow(h.0, &bb);
            if !rgn.is_null() {
                let _ = DeleteObject(rgn);
            }
        }
    }
}
#[cfg(not(windows))]
pub fn strip_dwm_frame(_win: &WebviewWindow) {}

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
