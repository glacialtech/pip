//! pip's own pointer. It presses, drags and scrolls without taking the user's
//! mouse away.

use parking_lot::Mutex;
use serde_json::json;

static AT: Mutex<Option<(i32, i32)>> = Mutex::new(None);

/// The pixel pip's pointer is on, once it was used in this run.
pub fn at() -> Option<(i32, i32)> {
    *AT.lock()
}

pub fn note(x: i32, y: i32) {
    *AT.lock() = Some((x, y));
}

/// How long the pointer on screen takes to get there.
pub fn flight_ms(_to: (i32, i32)) -> u64 {
    let Some(from) = at() else { return 120; };
    let dx = (from.0 - _to.0) as f64;
    let dy = (from.1 - _to.1) as f64;
    (90.0 + dx.hypot(dy) * 0.16).round().clamp(90.0, 390.0) as u64
}

fn post(payload: serde_json::Value, timeout_ms: u64) -> Result<(), String> {
    crate::desktop::may_act()?;
    #[cfg(windows)]
    {
        crate::desktop::native_request("input", payload, timeout_ms).map(|_| ())
    }
    #[cfg(not(windows))]
    {
        let _ = (payload, timeout_ms);
        Err("Pip's separate pointer is available on Windows only.".into())
    }
}

/// Presses a mouse button at a pixel. `button` is left, right, middle, double or triple.
pub fn click(x: i32, y: i32, button: &str, modifiers: &str) -> Result<(), String> {
    if !modifiers.trim().is_empty() {
        return Err("Pip's separate pointer cannot hold modifier keys. Use a named control or a keyboard shortcut.".into());
    }
    post(json!({"action":"click", "x":x, "y":y, "button":button, "background":true}), 3000)?;
    note(x, y);
    Ok(())
}

/// Rests the pointer on a pixel, so the app there reacts as to a real one.
pub fn hover(x: i32, y: i32) -> Result<(), String> {
    post(json!({"action":"move", "x":x, "y":y, "background":true}), 1500)?;
    note(x, y);
    Ok(())
}

/// Drags from one pixel to another within about `ms`, then holds still before
/// letting go, so nothing keeps gliding.
pub fn drag(from: (i32, i32), to: (i32, i32), ms: u64) -> Result<(), String> {
    post(json!({"action":"drag", "fromX":from.0, "fromY":from.1, "toX":to.0, "toY":to.1, "ms":ms, "background":true}), ms.clamp(48, 1000) + 1500)?;
    note(to.0, to.1);
    Ok(())
}

/// Turns the wheel over a pixel. Positive is up, away from the user.
pub fn scroll(x: i32, y: i32, notches: i32) -> Result<(), String> {
    for turn in crate::desktop::scroll_turns(notches.clamp(-60, 60)) {
        post(json!({"action":"scroll", "x":x, "y":y, "delta":turn, "background":true}), 2000)?;
    }
    note(x, y);
    Ok(())
}
