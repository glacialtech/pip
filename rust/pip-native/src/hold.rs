//! Keeps pip's pointer resting on a spot, so what opened under it stays open
//! until pip moves on.
//!
//! A posted mouse message cannot do that: the browser asks Windows to say when
//! the mouse leaves, and the user's mouse is somewhere else, so Windows says so
//! at once. Windows takes a second pointer in the form of a pen, which hovers
//! without moving the mouse. Chromium (browsers and most desktop apps built on
//! it) treats that pen as a pointer of its own. Everywhere else Windows turns
//! the pen into the mouse, so other programs get posted messages and nothing
//! rests there.
//!
//! The user's mouse stays where it is. The one exception is `scroll`.

use crate::win;
use std::sync::{Mutex, MutexGuard, Once};
use std::thread;
use std::time::{Duration, Instant};

/// The pen goes out of range when it is silent for about half a second.
const REFRESH: Duration = Duration::from_millis(60);
/// Nobody asked for anything this long: the run that rested here is gone.
const FORGOTTEN: Duration = Duration::from_secs(120);
/// The user's mouse must move this many pixels within a few refreshes to count
/// as a hand. A bumped desk moves it too. `takeover.rs` uses the same measure.
const HAND: i32 = 24;
const HAND_WINDOW: Duration = Duration::from_millis(250);
/// Chromium leaves the mouse out for this long after a pen.
const PEN_FADES: Duration = Duration::from_millis(950);
/// Time for the browser to take in one message before the next one matters.
const TAKEN_IN: Duration = Duration::from_millis(12);

/// Windows reports a press of the pen as one of the mouse too, and may take the
/// mouse along. For this long neither is a hand.
const OWN_PRESS: Duration = Duration::from_millis(200);
const AFTER_LIFT: Duration = Duration::from_millis(12);

const IN_RANGE: u32 = 0x2;
const IN_CONTACT: u32 = 0x4;
const FIRST_BUTTON: u32 = 0x10;
const DOWN: u32 = 0x1_0000;
const UPDATE: u32 = 0x2_0000;
const UP: u32 = 0x4_0000;
const PT_PEN: u32 = 3;
const PEN_BARREL: u32 = 1;
const PEN_MASK_PRESSURE: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PointerInfo {
    kind: u32,
    id: u32,
    frame: u32,
    flags: u32,
    source: isize,
    target: isize,
    pixel: [i32; 2],
    himetric: [i32; 2],
    pixel_raw: [i32; 2],
    himetric_raw: [i32; 2],
    time: u32,
    history: u32,
    input_data: i32,
    keys: u32,
    performance: u64,
    button_change: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PenInfo {
    pointer: PointerInfo,
    flags: u32,
    mask: u32,
    pressure: u32,
    rotation: u32,
    tilt_x: i32,
    tilt_y: i32,
    /// The union this belongs to is as large as its touch variant.
    rest: [u32; 6],
}

#[repr(C)]
struct PointerTypeInfo {
    kind: u32,
    pen: PenInfo,
}

type Create = unsafe extern "system" fn(u32, u32, u32) -> isize;
type Inject = unsafe extern "system" fn(isize, *const PointerTypeInfo, u32) -> i32;

struct Pen {
    device: isize,
    inject: Inject,
}

impl Pen {
    fn new() -> Option<Pen> {
        // Looked up by name: Windows before 1809 has no such pen.
        let create: Create = unsafe { std::mem::transmute(win::user32_function(b"CreateSyntheticPointerDevice\0")?) };
        let inject: Inject = unsafe { std::mem::transmute(win::user32_function(b"InjectSyntheticPointerInput\0")?) };
        let device = unsafe { create(PT_PEN, 1, 1) };
        (device != 0).then_some(Pen { device, inject })
    }

    fn send(&self, (x, y): (i32, i32), flags: u32, barrel: bool) -> bool {
        let info = PointerTypeInfo {
            kind: PT_PEN,
            pen: PenInfo {
                pointer: PointerInfo { kind: PT_PEN, id: 1, flags, pixel: [x, y], ..Default::default() },
                flags: if barrel { PEN_BARREL } else { 0 },
                mask: PEN_MASK_PRESSURE,
                pressure: if flags & IN_CONTACT != 0 { 512 } else { 0 },
                ..Default::default()
            },
        };
        unsafe { (self.inject)(self.device, &info, 1) != 0 }
    }

    fn hover(&self, at: (i32, i32)) -> bool {
        self.send(at, IN_RANGE | UPDATE, false)
    }

    fn away(&self, at: (i32, i32)) {
        self.send(at, UPDATE, false);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Rest {
    at: (i32, i32),
    /// Where the user's mouse was a moment ago, and when that was.
    mouse: (i32, i32),
    since: Instant,
    asked: Instant,
}

#[derive(Default)]
struct State {
    pen: Option<Pen>,
    tried_pen: bool,
    rest: Option<Rest>,
    /// Programs that saw the pen. They take posted mouse messages for echoes of
    /// it until a real mouse comes by, so the pen goes on there.
    met: Vec<u32>,
    pressed: Option<Press>,
}

/// The last press of the pen: where it went down and where the mouse was before.
#[derive(Clone, Copy)]
struct Press {
    down: (i32, i32),
    mouse: (i32, i32),
    when: Instant,
}

impl Press {
    /// Where the mouse has to go back to, if the pen took it along.
    fn took_mouse(&self, now: (i32, i32)) -> Option<(i32, i32)> {
        let at_pen = (now.0 - self.down.0).abs() <= 2 && (now.1 - self.down.1).abs() <= 2;
        (at_pen && now != self.mouse).then_some(self.mouse)
    }
}

static STATE: Mutex<State> = Mutex::new(State { pen: None, tried_pen: false, rest: None, met: Vec::new(), pressed: None });
static KEEPER: Once = Once::new();

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// Whether the hand on the mouse is the user's, judged between two refreshes.
fn hand_moved(rest: &Rest, now: (i32, i32)) -> bool {
    (now.0 - rest.mouse.0).abs() >= HAND || (now.1 - rest.mouse.1).abs() >= HAND
}

impl State {
    fn pen(&mut self) -> Option<&Pen> {
        if !self.tried_pen {
            self.tried_pen = true;
            self.pen = Pen::new();
        }
        self.pen.as_ref()
    }

    fn end(&mut self) {
        if let (Some(rest), Some(pen)) = (self.rest.take(), &self.pen) {
            pen.away(rest.at);
        }
    }

    fn rest(&mut self, at: (i32, i32), process: u32) -> bool {
        if !self.pen().is_some_and(|pen| pen.hover(at)) {
            self.rest = None;
            return false;
        }
        if !self.met.contains(&process) {
            self.met.push(process);
        }
        self.rest = Some(Rest { at, mouse: win::cursor(), since: Instant::now(), asked: Instant::now() });
        true
    }

    /// After a press or a turn of the wheel the browser asks where the mouse is and
    /// tells the page that the pointer left. A pen that moves says at once that it
    /// is still there, before anything closes. One that lies still does not.
    fn stir(&self, at: (i32, i32)) {
        for step in 1..=8 {
            thread::sleep(AFTER_LIFT);
            if let Some(pen) = &self.pen {
                pen.hover((at.0 + step % 2, at.1));
            }
        }
    }

    fn lifted(&mut self, down: (i32, i32), mouse: (i32, i32)) {
        self.pressed = Some(Press { down, mouse, when: Instant::now() });
        self.return_mouse();
        self.stir(down);
        self.return_mouse();
    }

    /// Once it saw a pen, Chromium drops posted mouse messages until a real one
    /// comes. The user's mouse gives it one by going two pixels aside and back.
    /// False when that mouse is over another program.
    fn wake(&self, process: u32) -> bool {
        let there = win::process_at(win::cursor()) == Some(process);
        if there {
            win::nudge_mouse();
            thread::sleep(TAKEN_IN);
        }
        there
    }

    /// True while what the mouse does may still come from the pen.
    fn return_mouse(&mut self) -> bool {
        let Some(press) = self.pressed.filter(|press| press.when.elapsed() < OWN_PRESS) else {
            self.pressed = None;
            return false;
        };
        if let Some(back) = press.took_mouse(win::cursor()) {
            win::put_cursor(back);
        }
        true
    }

    fn refresh(&mut self) {
        let own_press = self.return_mouse();
        let Some(rest) = &mut self.rest else { return };
        let now = win::cursor();
        let hand = hand_moved(rest, now) || (!own_press && win::mouse_button_down());
        if rest.since.elapsed() >= HAND_WINDOW {
            rest.mouse = now;
            rest.since = Instant::now();
        }
        let (at, asked) = (rest.at, rest.asked);
        if hand {
            // The browser ignores the mouse while a pen is near.
            self.end();
        } else if asked.elapsed() > FORGOTTEN {
            self.end();
        } else if !self.pen.as_ref().is_some_and(|pen| pen.hover(at)) {
            self.rest = None;
        }
    }

    /// The program, if it saw the pen.
    fn pen_user(&self, process: Option<u32>) -> Option<u32> {
        process.filter(|p| self.met.contains(p))
    }

    /// For what a pen cannot do. None when posted messages reach the page now.
    /// Otherwise only the user's mouse can, if pip may borrow it.
    fn as_mouse(&mut self, after: (i32, i32), process: u32, borrow: bool, real: impl FnOnce() -> bool) -> Option<bool> {
        // A pen that goes on hovering would make the page deaf again.
        self.end();
        thread::sleep(TAKEN_IN);
        if self.wake(process) {
            return None;
        }
        let mut done = false;
        if borrow {
            thread::sleep(PEN_FADES);
            done = win::with_mouse(real);
        }
        self.rest(after, process);
        Some(done)
    }
}

fn keep() {
    KEEPER.call_once(|| {
        thread::spawn(|| loop {
            thread::sleep(REFRESH);
            state().refresh();
        });
    });
}

/// Rests on a spot of a Chromium program. False when there is no such pen.
pub fn rest(at: (i32, i32), process: u32) -> bool {
    keep();
    state().rest(at, process)
}

/// False when nothing rests, also when the user's hand ended it.
pub fn resting() -> bool {
    let mut state = state();
    if let Some(rest) = &mut state.rest {
        rest.asked = Instant::now();
    }
    state.rest.is_some()
}

pub fn release() {
    state().end();
}

/// A press at a spot in a program that knows the pen. None when a posted click
/// is right. The pointer rests there afterwards.
pub fn click(at: (i32, i32), chromium: Option<u32>, button: &str, borrow: bool) -> Option<bool> {
    let mut state = state();
    let process = state.pen_user(chromium)?;
    let (barrel, times) = match button {
        "right" => (true, 1),
        "double" => (false, 2),
        "triple" => (false, 3),
        "middle" => return state.as_mouse(at, process, borrow, || win::real_click(at, "middle")),
        _ => (false, 1),
    };
    if !state.rest(at, process) {
        return None;
    }
    thread::sleep(Duration::from_millis(25));
    let mouse = win::cursor();
    let Some(pen) = &state.pen else { return None };
    let mut sent = true;
    for time in 0..times {
        if time > 0 {
            thread::sleep(Duration::from_millis(50));
        }
        sent &= pen.send(at, IN_RANGE | IN_CONTACT | FIRST_BUTTON | DOWN, barrel);
        thread::sleep(Duration::from_millis(30));
        sent &= pen.send(at, IN_RANGE | UP, barrel);
    }
    state.lifted(at, mouse);
    Some(sent)
}

/// A drag with the pen. `as_mouse` when the page made nothing of the pen. None
/// when a posted drag is right.
pub fn drag(way: &[(i32, i32)], ms: u64, chromium: Option<u32>, as_mouse: bool, borrow: bool) -> Option<bool> {
    let (&from, &to) = (way.first()?, way.last()?);
    let mut state = state();
    let Some(process) = state.pen_user(chromium) else {
        // Programs that ask Windows where the mouse is take no posted drag.
        return (as_mouse && borrow).then(|| win::with_mouse(|| win::real_drag(way)));
    };
    if as_mouse {
        return state.as_mouse(from, process, borrow, || win::real_drag(way));
    }
    if !state.rest(from, process) {
        return None;
    }
    thread::sleep(Duration::from_millis(20));
    let mouse = win::cursor();
    let Some(pen) = &state.pen else { return None };
    let points = win::along(way, 14);
    let pause = Duration::from_millis((ms / points.len().max(1) as u64).clamp(6, 40));
    let held = IN_RANGE | IN_CONTACT | FIRST_BUTTON;
    let mut sent = pen.send(from, held | DOWN, false);
    for at in points {
        thread::sleep(pause);
        sent &= pen.send(at, held | UPDATE, false);
    }
    // Held still for a moment, so that nothing keeps gliding.
    thread::sleep(Duration::from_millis(40));
    sent &= pen.send(to, held | UPDATE, false);
    sent &= pen.send(to, IN_RANGE | UP, false);
    // Back to where it began: what was open under it closes when a long drag ends
    // outside, and the next step goes on inside.
    sent &= pen.hover(from);
    state.lifted(from, mouse);
    Some(sent)
}

/// Turns the wheel. A pen has none, so the page gets a posted one. When the
/// user's mouse is over another program that does not work, and the mouse goes
/// there and back within a few hundredths of a second.
pub fn scroll(at: (i32, i32), notches: i32, chromium: Option<u32>) -> Option<bool> {
    let mut state = state();
    let process = state.pen_user(chromium)?;
    if !state.rest(at, process) {
        return None;
    }
    let sent = if state.wake(process) {
        win::posted_wheel(at, notches)
    } else {
        win::with_mouse(|| win::real_wheel(at, notches))
    };
    thread::sleep(TAKEN_IN);
    state.stir(at);
    if let Some(rest) = &mut state.rest {
        rest.mouse = win::cursor();
    }
    Some(sent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pen_has_the_size_windows_expects() {
        assert_eq!(std::mem::size_of::<PointerInfo>(), 96);
        assert_eq!(std::mem::size_of::<PointerTypeInfo>(), 152);
    }

    #[test]
    fn only_a_hand_ends_a_rest() {
        let rest = Rest { at: (500, 500), mouse: (100, 100), since: Instant::now(), asked: Instant::now() };
        assert!(!hand_moved(&rest, (113, 98)));
        assert!(hand_moved(&rest, (130, 100)));
    }

    #[test]
    fn the_mouse_goes_back_only_when_the_pen_took_it() {
        let press = Press { down: (500, 500), mouse: (100, 100), when: Instant::now() };
        assert_eq!(press.took_mouse((501, 500)), Some((100, 100)));
        assert_eq!(press.took_mouse((100, 100)), None);
        // The user moved it meanwhile.
        assert_eq!(press.took_mouse((140, 130)), None);
    }

    #[test]
    fn a_program_that_never_saw_the_pen_gets_posted_clicks() {
        let state = State { met: vec![7], ..Default::default() };
        assert_eq!(state.pen_user(Some(7)), Some(7));
        assert_eq!(state.pen_user(Some(8)), None);
        assert_eq!(state.pen_user(None), None);
    }
}
