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
        let mut scale = app.primary_monitor().ok().flatten().map(|m| m.scale_factor()).filter(|s| *s > 0.0).unwrap_or(1.0);
        let mut b = win::primary_bounds(&app);
        let (mut lx, mut ly) = (f64::NAN, f64::NAN);
        let mut notch_told_away = false;
        let mut ticks = 0u32;
        loop {
            std::thread::sleep(Duration::from_millis(40));
            ticks = ticks.wrapping_add(1);
            if ticks % 25 == 0 {
                let next_scale = app.primary_monitor().ok().flatten().map(|m| m.scale_factor()).filter(|s| *s > 0.0).unwrap_or(1.0);
                let next_b = win::primary_bounds(&app);
                if next_scale != scale || next_b != b {
                    scale = next_scale;
                    b = next_b;
                    win::fit_companion(&app, b);
                }
            }
            let (px, py) = cursor_pos();
            let (logx, logy) = (px as f64 / scale, py as f64 / scale);
            crate::review::cursor(&app, logx - b.x, logy - b.y);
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
            // The pill opens for the user's hand only. Opened by pip's own pointer
            // it would sit on top of what pip is about to click.
            if pip_is_pointing(&app) {
                if !notch_told_away {
                    let _ = app.emit_to("notch", "notch:cursor", json!({ "x": -1.0, "y": -1.0 }));
                    notch_told_away = true;
                }
                continue;
            }
            notch_told_away = false;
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

/// True while pip uses the computer and the pointer is where pip put it.
fn pip_is_pointing(app: &AppHandle) -> bool {
    crate::takeover::pip_has_pointer()
        && app.try_state::<AppState>().map(|s| s.runtime.lock().control_on).unwrap_or(false)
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

/// Ends the chat turn and every job, whether or not pip is using the computer
/// right now.
#[cfg(windows)]
fn stop_everything(app: &AppHandle) {
    // The cancel flags go first, so the action in progress knows it was stopped
    // for good and not only interrupted.
    crate::chat::cancel(app, "");
    if let Some(s) = app.try_state::<AppState>() {
        crate::agent_runner::stop_all_jobs(s.inner(), app);
    }
    crate::review::escape();
    crate::takeover::interrupt();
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
        CallNextHookEx, GetMessageW, MsgWaitForMultipleObjects, PeekMessageW, PostThreadMessageW,
        SetWindowsHookExW, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, LLMHF_INJECTED,
        MSLLHOOKSTRUCT, MSG, PM_NOREMOVE, PM_REMOVE, QS_ALLINPUT, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_MOUSEHWHEEL,
        WM_MOUSEWHEEL, WM_MOUSEMOVE, WM_QUIT, WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_USER, WM_XBUTTONDOWN,
    };

    static APP: OnceCell<AppHandle> = OnceCell::new();
    static THREAD: Lazy<Mutex<Option<u32>>> = Lazy::new(|| Mutex::new(None));
    static ESCAPE: Lazy<Mutex<EscapeKey>> = Lazy::new(|| Mutex::new(EscapeKey::default()));

    /// Windows repeats a held key at least this often.
    const REPEAT_MS: u64 = 1_200;
    /// A second Escape within this time belongs to the one that answered a question.
    const PAIR_MS: u64 = 1_000;

    /// The Escape key as the hook sees it. The app in front gets neither the
    /// press that answers a question nor the one right after it.
    #[derive(Default)]
    pub struct EscapeKey {
        held: bool,
        seen_ms: u64,
        swallowed: bool,
        answered_ms: u64,
    }

    impl EscapeKey {
        /// A press. `answer` is asked for new presses only and says whether a
        /// question was open. Returns whether the press is new.
        pub fn press(&mut self, now: u64, answer: impl FnOnce() -> bool) -> bool {
            let repeat = self.held && now.saturating_sub(self.seen_ms) <= REPEAT_MS;
            self.held = true;
            self.seen_ms = now;
            if repeat {
                return false;
            }
            let answered = answer();
            self.swallowed = answered || (self.answered_ms > 0 && now.saturating_sub(self.answered_ms) <= PAIR_MS);
            self.answered_ms = if answered { now } else { 0 };
            true
        }

        /// Returns whether the app must not see this release.
        pub fn release(&mut self) -> bool {
            self.held = false;
            std::mem::take(&mut self.swallowed)
        }

        /// Whether the hook still has something to keep from the app in front.
        pub fn busy(&self, now: u64) -> bool {
            (self.held && self.swallowed && now.saturating_sub(self.seen_ms) <= REPEAT_MS)
                || (self.answered_ms > 0 && now.saturating_sub(self.answered_ms) <= PAIR_MS)
        }
    }

    fn agent_input(extra: usize) -> bool {
        extra == 0x05C7_D1FE
    }

    fn end_everything() {
        if let Some(app) = APP.get() {
            let a = app.clone();
            std::thread::spawn(move || stop_everything(&a));
        }
    }

    fn physical_input(input: crate::takeover::Input) {
        use crate::takeover::{self, Input};
        if crate::review::is_open() {
            match input {
                Input::Move { x, y } => takeover::note_pointer(x, y, false),
                // The hand that presses the answer still moves a little after.
                _ => takeover::excuse_moves(700),
            }
            return;
        }
        if takeover::report(input) {
            end_everything();
        }
    }

    /// Returns whether the app in front must not see this Escape.
    fn physical_escape(down: bool) -> bool {
        use crate::takeover::{self, Input};
        let mut key = ESCAPE.lock();
        if !down {
            return key.release();
        }
        let mut answered = false;
        let new = key.press(takeover::now_ms(), || {
            answered = crate::review::escape();
            answered
        });
        if new {
            let twice = if answered { takeover::note_answer_escape() } else { takeover::report(Input::Escape) };
            if twice {
                end_everything();
            }
        }
        key.swallowed
    }

    unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let down = matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
            if agent_input(kb.dwExtraInfo) {
                if down {
                    crate::takeover::note_own_button();
                }
            } else if kb.vkCode == VK_ESCAPE.0 as u32 {
                if physical_escape(down) {
                    return LRESULT(1);
                }
            } else if down {
                physical_input(crate::takeover::Input::Key);
            }
        }
        CallNextHookEx(HHOOK::default(), code, wparam, lparam)
    }

    unsafe extern "system" fn mouse_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let msg = wparam.0 as u32;
            if matches!(msg, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN | WM_MOUSEWHEEL | WM_MOUSEHWHEEL) {
                let mouse = &*(lparam.0 as *const MSLLHOOKSTRUCT);
                let own = agent_input(mouse.dwExtraInfo);
                if msg == WM_MOUSEMOVE {
                    if own || mouse.flags & LLMHF_INJECTED != 0 {
                        crate::takeover::note_pointer(mouse.pt.x, mouse.pt.y, true);
                    } else {
                        physical_input(crate::takeover::Input::Move { x: mouse.pt.x, y: mouse.pt.y });
                    }
                } else if own {
                    crate::takeover::note_own_button();
                } else {
                    physical_input(crate::takeover::Input::Button);
                }
            }
        }
        CallNextHookEx(HHOOK::default(), code, wparam, lparam)
    }

    /// The question that Escape just answered may have been the only reason for
    /// the hooks. They stay until its release, and a second Escape, had their time.
    unsafe fn finish_escape(msg: &mut MSG) {
        while ESCAPE.lock().busy(crate::takeover::now_ms()) {
            // Newer hooks have taken over the watch.
            if THREAD.try_lock().map(|slot| slot.is_some()).unwrap_or(true) {
                break;
            }
            MsgWaitForMultipleObjects(None, false, 50, QS_ALLINPUT);
            while PeekMessageW(msg, HWND::default(), 0, 0, PM_REMOVE).as_bool() {}
        }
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
                Ok(keyboard_hook) => {
                    let mouse_hook = match SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), hmod, 0) {
                        Ok(hook) => hook,
                        Err(e) => {
                            let _ = UnhookWindowsHookEx(keyboard_hook);
                            crate::dlog!("[pip] mouse input watch unavailable: {}", e);
                            let _ = tx.send(0);
                            return;
                        }
                    };
                    let _ = tx.send(GetCurrentThreadId());
                    loop {
                        let result = GetMessageW(&mut msg, HWND::default(), 0, 0);
                        if result.0 <= 0 {
                            break;
                        }
                    }
                    finish_escape(&mut msg);
                    let _ = UnhookWindowsHookEx(keyboard_hook);
                    let _ = UnhookWindowsHookEx(mouse_hook);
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

    #[cfg(test)]
    mod tests {
        use super::EscapeKey;

        #[test]
        fn an_escape_that_answers_and_the_one_after_it_stay_away_from_the_app() {
            let mut key = EscapeKey::default();
            assert!(key.press(1_000, || true));
            assert!(key.swallowed && key.busy(1_010));
            assert!(key.release());
            assert!(key.press(1_500, || false));
            assert!(key.swallowed);
            assert!(key.release());
            assert!(!key.busy(1_600));
            assert!(key.press(1_900, || false));
            assert!(!key.release());
        }

        #[test]
        fn a_held_escape_is_one_press() {
            let mut key = EscapeKey::default();
            assert!(key.press(1_000, || true));
            assert!(!key.press(1_500, || panic!("asked again")));
            assert!(!key.press(1_530, || panic!("asked again")));
            assert!(key.swallowed);
            assert!(key.release());
            // A release that never arrived does not block the key for good.
            assert!(key.press(5_000, || false));
            assert!(key.press(9_000, || false));
            assert!(!key.swallowed);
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
    // Whoever closes the question ends the watch then.
    if !crate::review::is_open() {
        esc::stop();
    }
}

/// For a question that was shown while pip was not using the computer.
pub fn stop_esc_watch_if_idle(app: &AppHandle) {
    let busy = app.try_state::<AppState>().map(|s| s.runtime.lock().control_on).unwrap_or(false);
    if !busy {
        stop_esc_watch();
    }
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
