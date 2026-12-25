//! Who holds the mouse and keyboard. The input hooks in `runtime.rs` report what
//! the user does. A computer run asks here before every action, steps back while
//! the user is busy, and carries on from a fresh look once they stop.
//!
//! The rules follow Freefall's `InputArbiter` (MIT License, Copyright (c) 2026
//! Freefall contributors, https://github.com/walidboulanouar/freefall).
// The input hooks exist on Windows only.
#![cfg_attr(not(windows), allow(dead_code))]

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The user counts as done once nothing came in for this long.
const IDLE_MS: u64 = 1_500;
/// Someone writing to pip pauses to think, so they get longer.
const IDLE_IN_PIP_MS: u64 = 6_000;
/// After this long pip stops waiting and says so.
const MAX_PAUSE: Duration = Duration::from_secs(180);

const ESC_TWICE_MS: std::ops::RangeInclusive<u64> = 50..=1_000;

/// A bumped desk moves the pointer too, so only a real movement counts.
const MOVE_WINDOW_MS: u64 = 250;
const MOVE_EVENTS: u32 = 3;
const MOVE_PX: i32 = 24;
const JITTER_PX: i32 = 3;
/// After this long without any movement the pointer may be anywhere, because the
/// hooks do not run all the time.
const MOVE_FORGET_MS: u64 = 1_000;

static STARTED: Lazy<Instant> = Lazy::new(Instant::now);
static HANDS: Lazy<Mutex<Hands>> = Lazy::new(|| Mutex::new(Hands::default()));
static TAKEOVERS: AtomicU64 = AtomicU64::new(0);
static LAST_INPUT_MS: AtomicU64 = AtomicU64::new(0);
static OWN_BUTTON_MS: AtomicU64 = AtomicU64::new(0);
static MOVES_EXCUSED_UNTIL: AtomicU64 = AtomicU64::new(0);
static PIP_HAS_POINTER: AtomicBool = AtomicBool::new(false);

pub fn now_ms() -> u64 {
    STARTED.elapsed().as_millis() as u64 + 1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Escape,
    Key,
    /// A click or the wheel.
    Button,
    Move { x: i32, y: i32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Too small to mean anything.
    Ignore,
    /// Part of what the user is already doing.
    Busy,
    /// The user wants the computer.
    TakeOver,
    /// Escape twice: end everything.
    StopAll,
}

#[derive(Default)]
struct Hands {
    last_escape: u64,
    burst_from: u64,
    burst_events: u32,
    burst_at: (i32, i32),
    last_at: Option<(i32, i32)>,
    last_move: u64,
}

fn far(a: (i32, i32), b: (i32, i32), px: i32) -> bool {
    let (dx, dy) = ((a.0 - b.0) as i64, (a.1 - b.1) as i64);
    dx * dx + dy * dy >= (px as i64) * (px as i64)
}

impl Hands {
    fn judge(&mut self, input: Input, now: u64) -> Verdict {
        match input {
            Input::Escape => {
                let gap = now.saturating_sub(self.last_escape);
                if self.last_escape > 0 && ESC_TWICE_MS.contains(&gap) {
                    self.last_escape = 0;
                    return Verdict::StopAll;
                }
                // A held key repeats faster than anyone presses twice.
                if self.last_escape == 0 || gap > *ESC_TWICE_MS.end() {
                    self.last_escape = now;
                }
                Verdict::TakeOver
            }
            Input::Key | Input::Button => Verdict::TakeOver,
            Input::Move { x, y } => {
                let at = (x, y);
                let known = self.last_at.filter(|_| now.saturating_sub(self.last_move) <= MOVE_FORGET_MS);
                self.last_move = now;
                let Some(last) = known else {
                    self.last_at = Some(at);
                    self.burst_from = now;
                    self.burst_events = 1;
                    self.burst_at = at;
                    return Verdict::Ignore;
                };
                if now.saturating_sub(self.burst_from) > MOVE_WINDOW_MS {
                    self.burst_from = now;
                    self.burst_events = 0;
                    self.burst_at = last;
                }
                self.burst_events += 1;
                let moved = far(last, at, JITTER_PX);
                if moved {
                    self.last_at = Some(at);
                }
                if self.burst_events >= MOVE_EVENTS && far(self.burst_at, at, MOVE_PX) {
                    self.burst_from = now;
                    self.burst_events = 0;
                    self.burst_at = at;
                    return Verdict::TakeOver;
                }
                if moved {
                    Verdict::Busy
                } else {
                    Verdict::Ignore
                }
            }
        }
    }

    /// The pointer went somewhere without the user. What they had moved so far
    /// stays counted, so a drag of pip's does not hide a hand on the mouse.
    fn carried(&mut self, x: i32, y: i32, now: u64) {
        if let Some(last) = self.last_at {
            self.burst_at = (self.burst_at.0 + x - last.0, self.burst_at.1 + y - last.1);
            self.last_at = Some((x, y));
            self.last_move = now;
        }
    }
}

/// Called from the input hooks for everything the user does. It must stay quick:
/// Windows drops a hook that holds up the mouse. True means "end everything".
pub fn report(input: Input) -> bool {
    let now = now_ms();
    if matches!(input, Input::Move { .. }) {
        PIP_HAS_POINTER.store(false, Ordering::Relaxed);
    }
    if matches!(input, Input::Move { .. }) && now < MOVES_EXCUSED_UNTIL.load(Ordering::Relaxed) {
        return false;
    }
    let verdict = HANDS.lock().judge(input, now);
    if verdict != Verdict::Ignore {
        LAST_INPUT_MS.store(now, Ordering::Relaxed);
    }
    if matches!(verdict, Verdict::TakeOver | Verdict::StopAll) {
        TAKEOVERS.fetch_add(1, Ordering::SeqCst);
    }
    verdict == Verdict::StopAll
}

/// The pointer moved, but not as a sign that the user wants the computer: pip
/// moved it, or the user is on their way to a question of pip's.
pub fn note_pointer(x: i32, y: i32, by_pip: bool) {
    PIP_HAS_POINTER.store(by_pip, Ordering::Relaxed);
    HANDS.lock().carried(x, y, now_ms());
}

/// Whether the pointer is where pip put it.
pub fn pip_has_pointer() -> bool {
    PIP_HAS_POINTER.load(Ordering::Relaxed)
}

/// Escape answered a question. That is not a takeover, but it is the first half
/// of Escape twice. True means "end everything".
pub fn note_answer_escape() -> bool {
    HANDS.lock().judge(Input::Escape, now_ms()) == Verdict::StopAll
}

/// How often the user has taken over so far. Compare two readings.
pub fn count() -> u64 {
    TAKEOVERS.load(Ordering::SeqCst)
}

/// Becomes true once the user takes over, counted from the moment of this call.
pub fn since_now() -> impl Fn() -> bool + Send + Sync + 'static {
    let from = count();
    move || count() != from
}

/// Ends the action in progress, for the Stop button.
pub fn interrupt() {
    TAKEOVERS.fetch_add(1, Ordering::SeqCst);
}

/// A hand that just pressed a button of pip's still moves a little. Movement in
/// the next moments is not a takeover.
pub fn excuse_moves(ms: u64) {
    MOVES_EXCUSED_UNTIL.store(now_ms() + ms, Ordering::Relaxed);
}

/// The input hooks saw a click that pip made itself.
pub fn note_own_button() {
    OWN_BUTTON_MS.store(now_ms(), Ordering::Relaxed);
}

/// Whether pip itself clicked within this time, so a press of one of pip's own
/// buttons may not be the user's.
pub fn own_button_within(ms: u64) -> bool {
    let at = OWN_BUTTON_MS.load(Ordering::Relaxed);
    at > 0 && now_ms().saturating_sub(at) <= ms
}

/// The user is done talking to pip, for example after sending a message, so the
/// run does not wait out the rest of the pause.
pub fn let_go() {
    LAST_INPUT_MS.store(0, Ordering::Relaxed);
}

/// Whether the user touched the mouse or keyboard within this time. Only known
/// while the input hooks run.
pub fn user_active_within(ms: u64) -> bool {
    let at = LAST_INPUT_MS.load(Ordering::Relaxed);
    at > 0 && now_ms().saturating_sub(at) <= ms
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waited {
    Idle,
    Cancelled,
    /// The user kept working for minutes.
    StillBusy,
}

/// Waits until the user has let go of the mouse and keyboard.
pub async fn until_idle(cancelled: &(dyn Fn() -> bool + Send + Sync)) -> Waited {
    let started = Instant::now();
    loop {
        if cancelled() {
            return Waited::Cancelled;
        }
        let needed = if crate::windows::pip_in_front() { IDLE_IN_PIP_MS } else { IDLE_MS };
        if !user_active_within(needed) {
            return Waited::Idle;
        }
        if started.elapsed() > MAX_PAUSE {
            return Waited::StillBusy;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_clicks_take_over_at_once() {
        let mut h = Hands::default();
        assert_eq!(h.judge(Input::Key, 10), Verdict::TakeOver);
        assert_eq!(h.judge(Input::Button, 20), Verdict::TakeOver);
    }

    #[test]
    fn escape_once_takes_over_and_twice_ends_everything() {
        let mut h = Hands::default();
        assert_eq!(h.judge(Input::Escape, 1_000), Verdict::TakeOver);
        assert_eq!(h.judge(Input::Escape, 1_400), Verdict::StopAll);
        // The pair is used up, so a third press starts over.
        assert_eq!(h.judge(Input::Escape, 1_600), Verdict::TakeOver);
        assert_eq!(h.judge(Input::Escape, 3_000), Verdict::TakeOver);
        assert_eq!(h.judge(Input::Escape, 3_020), Verdict::TakeOver);
        assert_eq!(h.judge(Input::Escape, 3_500), Verdict::StopAll);
    }

    #[test]
    fn a_bump_is_ignored_and_a_real_movement_is_not() {
        let mut h = Hands::default();
        assert_eq!(h.judge(Input::Move { x: 500, y: 500 }, 1_000), Verdict::Ignore);
        assert_eq!(h.judge(Input::Move { x: 501, y: 500 }, 1_010), Verdict::Ignore);
        assert_eq!(h.judge(Input::Move { x: 501, y: 501 }, 1_020), Verdict::Ignore);
        assert_eq!(h.judge(Input::Move { x: 506, y: 501 }, 1_030), Verdict::Busy);

        let mut h = Hands::default();
        h.judge(Input::Move { x: 0, y: 0 }, 1_000);
        assert_eq!(h.judge(Input::Move { x: 12, y: 0 }, 1_010), Verdict::Busy);
        assert_eq!(h.judge(Input::Move { x: 30, y: 0 }, 1_020), Verdict::TakeOver);
    }

    #[test]
    fn a_pointer_that_pip_moved_does_not_make_a_bump_look_like_a_takeover() {
        let mut h = Hands::default();
        h.judge(Input::Move { x: 100, y: 100 }, 1_000);
        h.carried(900, 700, 1_100);
        for (step, at) in [(901, 700), (901, 701), (902, 701), (902, 702)].into_iter().enumerate() {
            let verdict = h.judge(Input::Move { x: at.0, y: at.1 }, 1_110 + step as u64 * 10);
            assert_eq!(verdict, Verdict::Ignore, "{:?}", at);
        }

        // Pip keeps dragging while the user pulls the mouse the other way.
        let mut h = Hands::default();
        h.judge(Input::Move { x: 100, y: 100 }, 1_000);
        h.carried(120, 100, 1_010);
        h.judge(Input::Move { x: 110, y: 100 }, 1_015);
        h.carried(140, 100, 1_020);
        assert_eq!(h.judge(Input::Move { x: 124, y: 100 }, 1_025), Verdict::TakeOver);
    }

    #[test]
    fn the_first_movement_after_a_pause_only_says_where_the_pointer_is() {
        let mut h = Hands::default();
        h.judge(Input::Move { x: 0, y: 0 }, 1_000);
        assert_eq!(h.judge(Input::Move { x: 800, y: 0 }, 60_000), Verdict::Ignore);
        assert_eq!(h.judge(Input::Move { x: 801, y: 0 }, 60_010), Verdict::Ignore);
        assert_eq!(h.judge(Input::Move { x: 801, y: 1 }, 60_020), Verdict::Ignore);
    }

    #[test]
    fn slow_drift_over_a_long_time_is_not_a_takeover() {
        let mut h = Hands::default();
        for step in 0..60 {
            let verdict = h.judge(Input::Move { x: step, y: 0 }, 1_000 + step as u64 * 100);
            assert_ne!(verdict, Verdict::TakeOver, "step {}", step);
        }
    }

    #[test]
    fn a_reading_changes_only_after_the_user_acts() {
        // Other tests report takeovers at the same time.
        assert!((0..100).any(|_| !since_now()()));
        let taken = since_now();
        interrupt();
        assert!(taken());
    }
}
