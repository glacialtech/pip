//! pip's own pointer. It presses, drags and scrolls without taking the user's
//! mouse away, and stays where it is until the next step: what opened under it
//! stays open while the model thinks.

use parking_lot::Mutex;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};

static AT: Mutex<Option<(i32, i32)>> = Mutex::new(None);

/// Whether pip may take the user's mouse for a moment when an app ignores its own
/// pointer. A setting, off unless the user turns it on.
static BORROW: AtomicBool = AtomicBool::new(false);

pub fn may_borrow(yes: bool) {
    BORROW.store(yes, Ordering::Relaxed);
}

/// The last spots the pointer rested on, oldest first. Empty when it rests nowhere.
/// A submenu opens only from its menu, so one spot is not enough to go back.
static TRAIL: Mutex<Vec<(i32, i32)>> = Mutex::new(Vec::new());
const TRAIL_LEN: usize = 3;

fn keep_trail(trail: &mut Vec<(i32, i32)>, at: (i32, i32)) {
    if trail.last() != Some(&at) {
        trail.push(at);
        if trail.len() > TRAIL_LEN {
            trail.remove(0);
        }
    }
}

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
    (80.0 + dx.hypot(dy) * 0.12).round().clamp(80.0, 260.0) as u64
}

/// The answer says whether the pointer rests on the spot now.
fn post(payload: serde_json::Value, timeout_ms: u64) -> Result<bool, String> {
    crate::desktop::may_act()?;
    #[cfg(windows)]
    {
        let reply = crate::desktop::native_request("input", payload, timeout_ms)?;
        Ok(reply["message"].as_str().is_some_and(|m| m.contains("rest")))
    }
    #[cfg(not(windows))]
    {
        let _ = (payload, timeout_ms);
        Err("Pip's separate pointer is available on Windows only.".into())
    }
}

fn landed(x: i32, y: i32, rests: bool) {
    note(x, y);
    let mut trail = TRAIL.lock();
    if rests || !trail.is_empty() {
        keep_trail(&mut trail, (x, y));
    }
}

/// Whether the pointer should rest somewhere and does not, because the user's
/// hand was on the mouse.
pub fn slipped() -> bool {
    #[cfg(windows)]
    {
        !TRAIL.lock().is_empty()
            && crate::desktop::native_request("input", json!({"action":"resting"}), 1500)
                .is_ok_and(|reply| reply["message"] == "gone")
    }
    #[cfg(not(windows))]
    false
}

/// Goes back to where it rested, the way it came, so that menus open again.
pub fn hover_again() {
    let trail = TRAIL.lock().clone();
    for (x, y) in trail {
        if post(json!({"action":"move", "x":x, "y":y, "background":true}), 1500).is_err() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(180));
    }
}

/// Gives the browser back to the user's mouse. `for_good` when the task is over.
pub fn let_go(for_good: bool) {
    let mut trail = TRAIL.lock();
    let rested = !trail.is_empty();
    if for_good {
        *AT.lock() = None;
        trail.clear();
    }
    drop(trail);
    #[cfg(windows)]
    if rested {
        // The helper may be busy, and nobody has to wait for this.
        std::thread::spawn(|| crate::desktop::native_request("input", json!({"action":"release"}), 3000));
    }
}

/// Presses a mouse button at a pixel. `button` is left, right, middle, double or triple.
pub fn click(x: i32, y: i32, button: &str, modifiers: &str) -> Result<(), String> {
    if !modifiers.trim().is_empty() {
        return Err("Pip's separate pointer cannot hold modifier keys. Use a named control or a keyboard shortcut.".into());
    }
    post(json!({"action":"click", "x":x, "y":y, "button":button, "borrow":BORROW.load(Ordering::Relaxed), "background":true}), 4000).map(|rests| landed(x, y, rests))?;
    Ok(())
}

/// Rests the pointer on a pixel, so the app there reacts as to a real one.
pub fn hover(x: i32, y: i32) -> Result<(), String> {
    let rests = post(json!({"action":"move", "x":x, "y":y, "background":true}), 1500)?;
    landed(x, y, rests);
    Ok(())
}

/// Drags from one pixel to another within about `ms`, then holds still before
/// letting go, so nothing keeps gliding.
/// With `mouse` it drags like a mouse, for things that make nothing of a pen.
/// More than two points make a line that bends.
pub fn drag(way: &[(i32, i32)], ms: u64, mouse: bool) -> Result<(), String> {
    let Some(&from) = way.first() else { return Err("A drag needs a start and an end.".into()) };
    let path = way.iter().map(|(x, y)| format!("{x},{y}")).collect::<Vec<_>>().join(" ");
    // A long way takes the helper longer than `ms`: it passes up to 240 points.
    let rests = post(json!({"action":"drag", "path":path, "ms":ms, "mouse":mouse, "borrow":BORROW.load(Ordering::Relaxed), "background":true}), ms + 13_000)?;
    // It goes back to the start, like the one on the overlay.
    landed(from.0, from.1, rests);
    Ok(())
}

/// Turns the wheel over a pixel. Positive is up, away from the user. With `rest`
/// the pointer stays there, for things that close when it leaves.
pub fn scroll(x: i32, y: i32, notches: i32, rest: bool) -> Result<(), String> {
    let mut rests = false;
    for turn in crate::desktop::scroll_turns(notches.clamp(-60, 60)) {
        rests |= post(json!({"action":"scroll", "x":x, "y":y, "delta":turn, "rest":rest, "background":true}), 2000)?;
    }
    landed(x, y, rests);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_back_keeps_the_newest_spots_once_each() {
        let mut trail = Vec::new();
        for at in [(1, 1), (2, 2), (2, 2), (3, 3), (4, 4)] {
            keep_trail(&mut trail, at);
        }
        assert_eq!(trail, [(2, 2), (3, 3), (4, 4)]);
    }
}
