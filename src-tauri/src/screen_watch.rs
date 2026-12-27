//! Waits for the screen to react to an action instead of sleeping a fixed time.
//! A quiet screen is not proof that the action worked.

use crate::desktop::PipHidden;
use parking_lot::Mutex;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    Press,
    Nudge,
    Page,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    /// True as well when the screen could not be watched: "nothing happened"
    /// would make the loop guard skip actions that work. `share` is 0 then.
    pub changed: bool,
    /// Part of the screen that differs from `start()`, counted in blocks.
    pub share: f32,
    pub waited_ms: u64,
    pub settled: bool,
}

/// The sample is 240x135, so one cell is 8x8 pixels on a 1920x1080 screen.
const COLS: usize = 240;
const ROWS: usize = 135;
/// Cells on one side of a block.
const BLOCK: usize = 5;
const BLOCK_COLS: usize = COLS / BLOCK;
const BLOCKS: usize = BLOCK_COLS * (ROWS / BLOCK);
/// Grey levels a cell must move to count.
const DIFFERENT: u8 = 12;
/// One cell alone counts only when it moved this much.
const ALONE: u8 = 40;
/// Up to this many cells on a side, an area must hold still before it counts.
const SMALL: usize = 12;
/// A block that moved in this many samples belongs to something that keeps moving.
const STEADY: u8 = 5;
/// From this many blocks on, a changed area is more than a button that lights up.
const RESIZED: usize = 12;
/// Movement in more than a quarter of the screen is never "a small area".
const LARGE: usize = BLOCKS / 4;

const POLL_MS: u64 = 50;
const STOP_POLL_MS: u64 = 20;
/// Longer than one phase of a blinking caret (530 ms unless the user changed it).
const CARET_MS: u32 = 700;

static SHOWN_IN_RECORDINGS: AtomicBool = AtomicBool::new(false);
static HABITS: Mutex<Habits> = parking_lot::const_mutex(Habits { marks: Vec::new(), last: None });

/// `overlay.showInScreenRecordings`: pip must stay visible to captures, so its
/// own windows would count as changes and only the fixed waits are left.
pub fn show_in_recordings(on: bool) {
    SHOWN_IN_RECORDINGS.store(on, Ordering::Relaxed);
}

#[derive(Clone)]
struct Frame {
    /// The monitor it was taken from: left, top, width, height.
    place: (i32, i32, i32, i32),
    cells: Vec<u8>,
}

impl Frame {
    #[cfg(windows)]
    fn grab() -> Option<Self> {
        let place = crate::desktop::primary_monitor_px();
        let (x, y, w, h) = place;
        let bgra = crate::desktop::grab_screen(x, y, w, h, COLS as i32, ROWS as i32).ok()?;
        let cells = bgra
            .chunks_exact(4)
            .map(|p| ((p[0] as u32 * 29 + p[1] as u32 * 150 + p[2] as u32 * 77) >> 8) as u8)
            .collect();
        Some(Self { place, cells })
    }

    #[cfg(not(windows))]
    fn grab() -> Option<Self> {
        None
    }
}

/// The screen as the model saw it, to tell whether a position still means the
/// same thing when it is used.
pub struct Looked {
    frame: Frame,
    /// Blocks that keep changing without anybody doing anything.
    lively: Vec<bool>,
}

impl Looked {
    pub fn now() -> Option<Self> {
        if SHOWN_IN_RECORDINGS.load(Ordering::Relaxed) {
            return None;
        }
        Some(Self { frame: Frame::grab()?, lively: vec![false; BLOCKS] })
    }

    /// The blocks around a pixel, at most three by three.
    fn around(&self, (x, y): (i32, i32)) -> Vec<usize> {
        let (ox, oy, w, h) = self.frame.place;
        if x < ox || y < oy || x >= ox + w || y >= oy + h {
            return Vec::new();
        }
        let block = (y - oy) as usize * (BLOCKS / BLOCK_COLS) / h as usize * BLOCK_COLS
            + (x - ox) as usize * BLOCK_COLS / w as usize;
        neighbours(block, BLOCK_COLS, BLOCKS / BLOCK_COLS).collect()
    }

    /// Whether something opened, closed or changed its size over this pixel since.
    fn outdated(&self, now: &Frame, ignored: &[bool], at: (i32, i32)) -> bool {
        if self.frame.place != now.place {
            return true;
        }
        let near = self.around(at);
        areas(&self.frame, now, ignored).iter().filter(|area| !area.small).any(|area| {
            let mut blocks = vec![false; BLOCKS];
            for &cell in &area.cells {
                blocks[block_of(cell)] = true;
            }
            blocks.iter().filter(|b| **b).count() >= RESIZED
                && near.iter().filter(|b| blocks[**b] && !self.lively[**b]).count() * 2 > near.len()
        })
    }

    /// This place changes all the time, so a change there says nothing.
    pub fn lively_at(&mut self, at: (i32, i32)) {
        for block in self.around(at) {
            self.lively[block] = true;
        }
    }

    /// The places that were found to change all the time stay known.
    pub fn after(mut self, older: Option<&Looked>) -> Self {
        if let Some(older) = older {
            self.lively.clone_from(&older.lively);
        }
        self
    }
}

/// Cells that moved and touch each other.
struct Area {
    cells: Vec<usize>,
    small: bool,
    caret: bool,
}

fn block_of(cell: usize) -> usize {
    cell / COLS / BLOCK * BLOCK_COLS + cell % COLS / BLOCK
}

fn neighbours(at: usize, cols: usize, rows: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (at % cols, at / cols);
    (y.saturating_sub(1)..=(y + 1).min(rows - 1))
        .flat_map(move |ny| (x.saturating_sub(1)..=(x + 1).min(cols - 1)).map(move |nx| ny * cols + nx))
}

fn areas(a: &Frame, b: &Frame, ignored: &[bool]) -> Vec<Area> {
    let moved: Vec<u8> = a.cells.iter().zip(&b.cells).map(|(a, b)| a.abs_diff(*b)).collect();
    let mut open: Vec<bool> = moved.iter().zip(ignored).map(|(d, skip)| *d >= DIFFERENT && !skip).collect();
    let mut found = Vec::new();
    for start in 0..open.len() {
        if !open[start] {
            continue;
        }
        open[start] = false;
        let mut cells = vec![start];
        let mut next = 0;
        while next < cells.len() {
            for near in neighbours(cells[next], COLS, ROWS) {
                if std::mem::take(&mut open[near]) {
                    cells.push(near);
                }
            }
            next += 1;
        }
        if cells.len() == 1 && moved[start] < ALONE {
            continue;
        }
        let (mut x0, mut x1, mut y0, mut y1) = (COLS, 0, ROWS, 0);
        for cell in &cells {
            (x0, x1) = (x0.min(cell % COLS), x1.max(cell % COLS));
            (y0, y1) = (y0.min(cell / COLS), y1.max(cell / COLS));
        }
        let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
        found.push(Area {
            cells,
            small: w <= SMALL && h <= SMALL,
            caret: is_caret(&moved, (x0, y0), (w, h)),
        });
    }
    found
}

/// A text cursor is a narrow upright bar. The check mark in a checkbox covers as
/// few cells, but it leans to one side or is about as wide as it is high.
fn is_caret(moved: &[u8], (x0, y0): (usize, usize), (w, h): (usize, usize)) -> bool {
    if w > 2 || !(2..=6).contains(&h) {
        return false;
    }
    let at = |x: usize, y: usize| moved[(y0 + y) * COLS + x0 + x] as f32;
    let rows: Vec<f32> = (0..h).map(|y| (0..w).map(|x| at(x, y)).sum()).collect();
    let columns: Vec<f32> = (0..w).map(|x| (0..h).map(|y| at(x, y)).sum()).collect();
    // With at most two columns, the right one's part says where a row leans. The
    // rows of an upright bar all lean alike.
    let leans = (0..h).filter(|y| w == 2 && rows[*y] >= DIFFERENT as f32).map(|y| at(1, y) / rows[y]);
    let (least, most) = leans.fold((1.0f32, 0.0f32), |(a, b), lean| (a.min(lean), b.max(lean)));
    if most - least > 0.07 {
        return false;
    }
    let widest = rows.iter().copied().fold(0.0, f32::max);
    let tallest = columns.iter().copied().fold(0.0, f32::max);
    // Two black pixels in a cell of eight make 64. A wider bar must be twice as high.
    widest <= 70.0 || tallest / widest >= 1.9
}

/// What the samples since `start()` say. Times are milliseconds since then.
struct Judge {
    first: Frame,
    last: Frame,
    ignored: Vec<bool>,
    /// When each cell moved last, and in how many samples each block moved.
    moved_at: Vec<u32>,
    moves: Vec<u8>,
    changed: bool,
    quiet_since: u32,
}

impl Judge {
    fn new(first: Frame, ignored: Vec<bool>) -> Self {
        Self {
            last: first.clone(),
            first,
            ignored,
            moved_at: vec![0; COLS * ROWS],
            moves: vec![0; BLOCKS],
            changed: false,
            quiet_since: 0,
        }
    }

    fn step(&mut self, now: u32, frame: Frame) {
        if frame.place != self.first.place || frame.place != self.last.place {
            // Another resolution or monitor: nothing can be compared any more.
            self.changed = true;
            self.quiet_since = now;
            self.last = frame;
            return;
        }
        let motion = areas(&self.last, &frame, &self.ignored);
        let mut moving = vec![false; BLOCKS];
        for area in &motion {
            for &cell in &area.cells {
                self.moved_at[cell] = now;
                moving[block_of(cell)] = true;
            }
        }
        let steady = moving.iter().filter(|m| **m).count() <= LARGE
            && motion.iter().filter(|area| !area.caret).all(|area| {
                area.cells.iter().all(|cell| {
                    neighbours(block_of(*cell), BLOCK_COLS, BLOCKS / BLOCK_COLS).any(|b| self.moves[b] >= STEADY)
                })
            });
        if !steady {
            self.quiet_since = now;
        }
        for (count, moved) in self.moves.iter_mut().zip(moving) {
            *count = count.saturating_add(moved as u8);
        }
        self.last = frame;
        self.changed = self.changed || self.reacted(now);
    }

    /// True once something differs from the start that is not a caret or a spinner.
    fn reacted(&self, now: u32) -> bool {
        let mut carets = 0;
        areas(&self.first, &self.last, &self.ignored).iter().any(|area| {
            if !area.small {
                return true;
            }
            let still = now - area.cells.iter().map(|c| self.moved_at[*c]).max().unwrap_or(now);
            if still == 0 {
                return false;
            }
            // A caret that went to another place leaves two marks at once.
            carets += area.caret as usize;
            !area.caret || carets > 1 || still >= CARET_MS
        })
    }

    fn share(&self) -> f32 {
        if self.first.place != self.last.place {
            return 1.0;
        }
        let mut blocks = vec![false; BLOCKS];
        for area in areas(&self.first, &self.last, &self.ignored) {
            for cell in area.cells {
                blocks[block_of(cell)] = true;
            }
        }
        blocks.iter().filter(|b| **b).count() as f32 / BLOCKS as f32
    }

    /// Some(settled) when the wait is over. `begun` is when `settle()` was called.
    fn done(&self, now: u32, begun: u32, pace: Pace) -> Option<bool> {
        let waited = now.saturating_sub(begun);
        let quiet = now.saturating_sub(self.quiet_since) >= pace.quiet;
        if waited >= pace.max {
            return Some(quiet);
        }
        if !self.changed {
            return (waited >= pace.first).then_some(quiet);
        }
        (quiet && waited >= pace.min).then_some(true)
    }
}

/// Things that move without pip doing anything, such as a running clock on a
/// page. They are learned between two actions, where no reaction is expected.
struct Habits {
    marks: Vec<(u8, Option<Instant>)>,
    last: Option<(Frame, Instant)>,
}

impl Habits {
    const REMEMBERED: Duration = Duration::from_secs(30);

    fn mark(&mut self, cell: usize, times: u8, now: Instant) {
        self.marks.resize(COLS * ROWS, (0, None));
        for near in neighbours(cell, COLS, ROWS) {
            let (count, at) = &mut self.marks[near];
            // A cell touches its marked neighbours several times in one go.
            if *at != Some(now) {
                *count = count.saturating_add(times);
                *at = Some(now);
            }
        }
    }

    fn forget_old(&mut self, now: Instant) {
        for mark in &mut self.marks {
            if mark.1.is_some_and(|at| now.duration_since(at) > Self::REMEMBERED) {
                *mark = (0, None);
            }
        }
    }

    /// Learns from what moved since the last action and returns the cells to ignore.
    fn begin(&mut self, frame: &Frame, now: Instant) -> Vec<bool> {
        self.forget_old(now);
        if let Some((last, at)) = self.last.take() {
            if last.place != frame.place {
                self.marks.clear();
            } else if now.duration_since(at) <= Self::REMEMBERED {
                let moved = areas(&last, frame, &[false; COLS * ROWS]);
                if moved.iter().map(|a| a.cells.len()).sum::<usize>() > COLS * ROWS / 4 {
                    self.marks.clear();
                } else {
                    for area in moved.iter().filter(|a| a.small) {
                        for &cell in &area.cells {
                            self.mark(cell, 1, now);
                        }
                    }
                }
            }
        }
        let mut ignored: Vec<bool> = self.marks.iter().map(|(count, _)| *count >= 2).collect();
        ignored.resize(COLS * ROWS, false);
        ignored
    }

    fn end(&mut self, judge: &Judge, elapsed: u32, now: Instant) {
        // Another page: what moved on the old one says nothing about it.
        if judge.share() > 0.25 {
            self.marks.clear();
        }
        // A video or a spinner that was still running when the wait ended.
        for cell in 0..COLS * ROWS {
            if judge.moves[block_of(cell)] > STEADY + 1 && judge.moved_at[cell] + 150 >= elapsed {
                self.mark(cell, 2, now);
            }
        }
        self.last = Some((judge.last.clone(), now));
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Pace {
    /// How long to wait for the first change.
    first: u32,
    quiet: u32,
    min: u32,
    max: u32,
}

fn pace(after: After, last: bool, browser: bool) -> Pace {
    // The next action only needs the reaction to be on the screen, not finished.
    let (quiet, min, max) = match (after, last) {
        (After::Page, true) => (300, 400, 4000),
        (After::Page, false) => (250, 300, 4000),
        (_, true) => (if browser { 200 } else { 120 }, 180, 2500),
        (_, false) => (if browser { 100 } else { 60 }, 0, 1500),
    };
    let first = match after {
        After::Press => 1500,
        After::Nudge => 400,
        After::Page => 2500,
    };
    Pace { first, quiet, min, max }
}

/// Used when the screen cannot be watched. The old wait was 650 ms before a look.
fn fixed_wait(after: After, last: bool) -> u64 {
    match (after, last) {
        (After::Page, true) => 900,
        (After::Page, false) => 650,
        (After::Press, true) => 650,
        (After::Nudge, true) => 400,
        (After::Press, false) => 250,
        (After::Nudge, false) => 120,
    }
}

type Stop<'a> = &'a (dyn Fn() -> bool + Send + Sync);

/// None when the user stopped first. A sample that hangs does not hold up a stop.
async fn unless_stopped<T>(work: impl Future<Output = T>, stop: Stop<'_>) -> Option<T> {
    tokio::pin!(work);
    loop {
        if stop() {
            return None;
        }
        tokio::select! {
            done = &mut work => return Some(done),
            _ = tokio::time::sleep(Duration::from_millis(STOP_POLL_MS)) => {}
        }
    }
}

struct Shot {
    frame: Frame,
    browser: bool,
    on_primary: bool,
}

pub struct Watch {
    /// None when the screen cannot be watched.
    judge: Option<Judge>,
    began: Instant,
    /// Held over the whole action, so pip's windows are neither a change nor
    /// flicker in a recording between two samples.
    hidden: Option<PipHidden>,
}

impl Watch {
    pub async fn start() -> Watch {
        let watchable = cfg!(windows) && !SHOWN_IN_RECORDINGS.load(Ordering::Relaxed);
        let first = if watchable {
            tokio::task::spawn_blocking(|| {
                let hidden = PipHidden::new();
                let frame = Frame::grab()?;
                let mut ignored = HABITS.lock().begin(&frame, Instant::now());
                if let Some(rect) = front::tray() {
                    cover(&mut ignored, frame.place, rect);
                }
                Some((Judge::new(frame, ignored), hidden))
            })
            .await
            .ok()
            .flatten()
        } else {
            None
        };
        let (judge, hidden) = first.unzip();
        Watch { judge, began: Instant::now(), hidden }
    }

    pub async fn settle(&mut self, after: After, last: bool, stop: &(dyn Fn() -> bool + Send + Sync)) -> Seen {
        if self.judge.is_some() {
            // Picks up pip's windows that opened since start(). The new hold
            // begins before the old one ends, so nothing is switched twice.
            if let Some(Ok(hidden)) = unless_stopped(tokio::task::spawn_blocking(PipHidden::new), stop).await {
                self.hidden = Some(hidden);
            }
        }
        let seen = self
            .wait(after, last, stop, || async {
                tokio::task::spawn_blocking(|| {
                    Some(Shot {
                        frame: Frame::grab()?,
                        browser: front::is_browser(),
                        on_primary: front::on_primary(),
                    })
                })
                .await
                .ok()
                .flatten()
            })
            .await;
        self.hidden = None;
        if let Some(judge) = &self.judge {
            HABITS.lock().end(judge, self.elapsed(), Instant::now());
        }
        seen
    }

    /// Whether the place of this pixel looked different when the model saw it.
    pub fn outdated(&self, seen: &Looked, at: (i32, i32)) -> bool {
        self.judge.as_ref().is_some_and(|judge| seen.outdated(&judge.first, &judge.ignored, at))
    }

    /// Share of the screen that differs from `start()` in the newest sample.
    pub fn since_start(&self) -> f32 {
        self.judge.as_ref().map_or(0.0, Judge::share)
    }

    fn elapsed(&self) -> u32 {
        self.began.elapsed().as_millis() as u32
    }

    async fn wait<F: Future<Output = Option<Shot>>>(
        &mut self,
        after: After,
        last: bool,
        stop: Stop<'_>,
        sample: impl Fn() -> F,
    ) -> Seen {
        let started = Instant::now();
        let begun = self.elapsed();
        let mut settled = false;
        let mut blind = self.judge.is_none();
        while !blind {
            let taken = Instant::now();
            let shot = match unless_stopped(sample(), stop).await {
                Some(Some(shot)) => shot,
                Some(None) => {
                    blind = true;
                    break;
                }
                None => break,
            };
            let now = self.elapsed();
            let Some(judge) = self.judge.as_mut() else { break };
            judge.step(now, shot.frame);
            if let Some(quiet) = judge.done(now, begun, pace(after, last, shot.browser)) {
                settled = quiet;
                break;
            }
            if !judge.changed && !shot.on_primary {
                // Only the primary monitor is sampled, so fall back to a fixed wait.
                blind = true;
                break;
            }
            let rest = Duration::from_millis(POLL_MS).saturating_sub(taken.elapsed()).max(Duration::from_millis(5));
            if unless_stopped(tokio::time::sleep(rest), stop).await.is_none() {
                break;
            }
        }
        if blind {
            let left = Duration::from_millis(fixed_wait(after, last)).saturating_sub(started.elapsed());
            unless_stopped(tokio::time::sleep(left), stop).await;
        }
        Seen {
            changed: blind || self.judge.as_ref().is_some_and(|j| j.changed),
            share: if blind { 0.0 } else { self.since_start() },
            waited_ms: started.elapsed().as_millis() as u64,
            settled,
        }
    }
}

/// Ignores the cells under a rectangle given as left, top, right, bottom in pixels.
fn cover(ignored: &mut [bool], (ox, oy, w, h): (i32, i32, i32, i32), (x0, y0, x1, y1): (i32, i32, i32, i32)) {
    let range = |from: i32, to: i32, origin: i32, size: i32, cells: usize| {
        let cell = |px: i32| (px - origin).clamp(0, size) as usize * cells;
        cell(from) / size as usize..cell(to).div_ceil(size as usize)
    };
    for y in range(y0, y1, oy, h, ROWS) {
        for x in range(x0, x1, ox, w, COLS) {
            ignored[y * COLS + x] = true;
        }
    }
}

/// False when the window in front is on a monitor that screenshots do not show.
pub fn front_is_in_picture() -> bool {
    front::on_primary()
}

#[cfg(windows)]
mod front {
    use windows::core::{w, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::{
        MonitorFromPoint, MonitorFromWindow, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, FindWindowW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
    };

    fn rect(hwnd: HWND) -> Option<(i32, i32, i32, i32)> {
        let mut r = RECT::default();
        unsafe { GetWindowRect(hwnd, &mut r) }.ok()?;
        Some((r.left, r.top, r.right, r.bottom))
    }

    /// The clock and the tray icons, which change on their own. Found by window
    /// class, which is the same in every language of Windows.
    pub fn tray() -> Option<(i32, i32, i32, i32)> {
        let tray = unsafe {
            let bar = FindWindowW(w!("Shell_TrayWnd"), None).ok()?;
            rect(FindWindowExW(bar, None, w!("TrayNotifyWnd"), None).ok()?)?
        };
        let front = rect(unsafe { GetForegroundWindow() }).unwrap_or_default();
        // A full-screen app lies on top of it.
        let covered = front.0 <= tray.0 && front.1 <= tray.1 && front.2 >= tray.2 && front.3 >= tray.3;
        (!covered).then_some(tray)
    }

    pub fn is_browser() -> bool {
        let mut path = [0u16; 512];
        let mut len = path.len() as u32;
        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
            let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
            let named = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut len);
            let _ = CloseHandle(process);
            if named.is_err() {
                return false;
            }
        }
        let path = String::from_utf16_lossy(&path[..len as usize]);
        crate::desktop::is_browser_process_name(path.rsplit('\\').next().unwrap_or(""))
    }

    pub fn on_primary() -> bool {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd == HWND::default() {
                return true;
            }
            MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST)
                == MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY)
        }
    }
}

#[cfg(not(windows))]
mod front {
    pub fn tray() -> Option<(i32, i32, i32, i32)> {
        None
    }

    pub fn is_browser() -> bool {
        false
    }

    pub fn on_primary() -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACE: (i32, i32, i32, i32) = (0, 0, 1920, 1080);

    /// A 1920x1080 screen that is averaged down the way the capture does it.
    #[derive(Clone)]
    struct Screen(Vec<u8>);

    impl Screen {
        fn new() -> Self {
            Screen(vec![240; 1920 * 1080])
        }

        fn paint(mut self, x: usize, y: usize, w: usize, h: usize, grey: u8) -> Self {
            for row in y..y + h {
                self.0[row * 1920 + x..row * 1920 + x + w].fill(grey);
            }
            self
        }

        fn caret(self, x: usize, y: usize) -> Self {
            self.paint(x, y, 1, 18, 0)
        }

        /// A check mark: a short stroke down and a long one up, 2 px thick.
        fn tick(mut self, x: usize, y: usize) -> Self {
            for i in 0..4 {
                self = self.paint(x + i, y + 5 + i, 2, 2, 20);
            }
            for i in 0..7 {
                self = self.paint(x + 4 + i, y + 8 - i, 2, 2, 20);
            }
            self
        }

        /// Words of `text` as upright strokes, close enough to print for 8 px cells.
        fn line(mut self, x: usize, y: usize, letters: usize) -> Self {
            for i in (0..letters).filter(|i| i % 6 != 5) {
                self = self.paint(x + i * 7, y, 2, 10, 30).paint(x + i * 7, y + 4, 5, 2, 30);
            }
            self
        }

        fn frame(&self) -> Frame {
            let cell = |i: usize| {
                let (x, y) = (i % COLS * 8, i / COLS * 8);
                let sum: u32 = (y..y + 8).map(|r| self.0[r * 1920 + x..r * 1920 + x + 8].iter().map(|p| *p as u32).sum::<u32>()).sum();
                (sum / 64) as u8
            };
            Frame { place: PLACE, cells: (0..COLS * ROWS).map(cell).collect() }
        }
    }

    fn judge(first: &Screen) -> Judge {
        Judge::new(first.frame(), vec![false; COLS * ROWS])
    }

    /// Runs the wait on a made-up clock with a sample every 50 ms.
    /// Returns whether it changed, when it ended and whether it settled.
    fn play(judge: &mut Judge, pace: Pace, screen: impl Fn(u32) -> Frame) -> (bool, u32, bool) {
        let mut now = 0;
        loop {
            now += 50;
            judge.step(now, screen(now));
            if let Some(settled) = judge.done(now, 0, pace) {
                return (judge.changed, now, settled);
            }
        }
    }

    fn press() -> Pace {
        pace(After::Press, true, false)
    }

    #[test]
    fn a_blinking_caret_is_not_a_change() {
        for x in [400, 403, 407] {
            for y in [300, 303, 306] {
                let (off, on) = (Screen::new().frame(), Screen::new().caret(x, y).frame());
                for shown_first in [true, false] {
                    let at = |now: u32| if ((now + 200) / 530 % 2 == 0) == shown_first { on.clone() } else { off.clone() };
                    let mut judge = Judge::new(at(0), vec![false; COLS * ROWS]);
                    assert_eq!(play(&mut judge, press(), at), (false, 1500, true), "caret at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn a_caret_that_moved_is_a_change() {
        let mut judge = judge(&Screen::new().caret(400, 300));
        let moved = Screen::new().caret(400, 324).frame();
        assert!(play(&mut judge, press(), |_| moved.clone()).0);
    }

    #[test]
    fn a_checkbox_counts_at_every_position() {
        for x in 400..408 {
            for y in 300..308 {
                let empty = Screen::new().paint(x, y, 13, 13, 90).paint(x + 1, y + 1, 11, 11, 255);
                let ticked = empty.clone().tick(x + 1, y + 1).frame();
                let mut judge = judge(&empty);
                let (changed, ended, settled) = play(&mut judge, press(), |_| ticked.clone());
                assert!(changed && settled && ended <= 300, "checkbox at {x},{y} ended after {ended}");
            }
        }
    }

    #[test]
    fn a_menu_and_a_new_line_of_text_count() {
        let empty = Screen::new();
        let menu = empty.clone().paint(500, 200, 240, 320, 255).paint(500, 200, 240, 1, 120).paint(500, 519, 240, 1, 120).line(520, 220, 12).line(520, 250, 9);
        let text = empty.clone().line(300, 400, 30);
        for after in [menu, text] {
            let mut judge = judge(&empty);
            let after = after.frame();
            assert_eq!(play(&mut judge, press(), |_| after.clone()), (true, 200, true));
            assert!(judge.share() > 0.0 && judge.share() < 0.1);
        }
    }

    #[test]
    fn a_small_spinner_is_not_a_change_and_does_not_block_the_reaction() {
        let spinner = |s: Screen, now: u32| {
            let (dx, dy) = [(12, 0), (20, 4), (24, 12), (20, 20), (12, 24), (4, 20), (0, 12), (4, 4)][(now / 50 % 8) as usize];
            s.paint(900 + dx, 500 + dy, 8, 8, 60)
        };
        let mut judge1 = judge(&spinner(Screen::new(), 0));
        let (changed, ended, settled) = play(&mut judge1, press(), |now| spinner(Screen::new(), now).frame());
        assert_eq!((changed, ended, settled), (false, 1500, true));

        let mut judge2 = judge(&spinner(Screen::new(), 0));
        let (changed, ended, settled) = play(&mut judge2, press(), |now| {
            spinner(if now >= 200 { Screen::new().line(300, 700, 30) } else { Screen::new() }, now).frame()
        });
        assert!(changed && settled && ended < 700, "ended after {ended}");
    }

    #[test]
    fn a_running_clock_is_learned_and_the_tray_is_ignored() {
        let clock = |second: usize| Screen::new().paint(1000, 50 + second % 3 * 4, 7, 4, 20).paint(1000, 50, 2, 10, 20);
        let mut habits = Habits { marks: Vec::new(), last: None };
        let start = Instant::now();
        let mut results = Vec::new();
        for turn in 0..4usize {
            let now = start + Duration::from_secs(turn as u64 * 3);
            let first = clock(turn * 2).frame();
            let ignored = habits.begin(&first, now);
            let mut judge = Judge::new(first, ignored);
            let ticked = clock(turn * 2 + 1).frame();
            results.push(play(&mut judge, press(), |at| if at < 400 { clock(turn * 2).frame() } else { ticked.clone() }).0);
            habits.end(&judge, 1500, now + Duration::from_secs(1));
        }
        assert_eq!(results[2..], [false, false]);
        // A checkbox elsewhere still counts, and the memory fades.
        let later = start + Duration::from_secs(10);
        let first = clock(7).frame();
        let ignored = habits.begin(&first, later);
        assert!(ignored.iter().any(|i| *i));
        let mut judge = Judge::new(first, ignored);
        assert!(play(&mut judge, press(), |_| clock(7).tick(400, 300).frame()).0);
        assert!(habits.begin(&clock(7).frame(), later + Duration::from_secs(60)).iter().all(|i| !i));

        let mut ignored = vec![false; COLS * ROWS];
        cover(&mut ignored, PLACE, (1700, 1032, 1920, 1080));
        let mut judge = Judge::new(Screen::new().frame(), ignored);
        let minute = Screen::new().paint(1850, 1040, 10, 10, 0).frame();
        assert!(!play(&mut judge, press(), |_| minute.clone()).0);
        assert_eq!(judge.share(), 0.0);
    }

    #[test]
    fn only_a_small_moving_area_ends_the_wait_early() {
        let video = |w: usize, h: usize, now: u32| Screen::new().paint(100, 100, w, h, (now / 50 % 5 * 40) as u8).frame();
        let mut small = Judge::new(video(480, 270, 0), vec![false; COLS * ROWS]);
        let (changed, ended, settled) = play(&mut small, press(), |now| video(480, 270, now));
        assert!(changed && settled && ended <= 500, "ended after {ended}");
        let mut large = Judge::new(video(1600, 900, 0), vec![false; COLS * ROWS]);
        assert_eq!(play(&mut large, press(), |now| video(1600, 900, now)), (true, 2500, false));
    }

    #[test]
    fn the_wait_follows_the_reaction() {
        let empty = Screen::new().frame();
        let page = Screen::new().paint(0, 0, 1920, 900, 40).frame();
        let at = |change: u32| {
            let (empty, page) = (empty.clone(), page.clone());
            move |now: u32| if now >= change { page.clone() } else { empty.clone() }
        };
        let run = |after, last, browser, change| {
            play(&mut Judge::new(empty.clone(), vec![false; COLS * ROWS]), pace(after, last, browser), at(change))
        };
        assert_eq!(run(After::Press, true, false, 1000), (true, 1150, true));
        assert_eq!(run(After::Press, true, true, 1000), (true, 1200, true));
        assert_eq!(run(After::Press, false, false, 100), (true, 200, true));
        assert_eq!(run(After::Press, true, false, 9999), (false, 1500, true));
        assert_eq!(run(After::Nudge, true, false, 9999), (false, 400, true));
        assert_eq!(run(After::Page, true, true, 50), (true, 400, true));
        assert_eq!(run(After::Page, true, true, 2000), (true, 2300, true));
    }

    #[test]
    fn a_position_is_outdated_when_its_surroundings_changed_size() {
        let none = vec![false; COLS * ROWS];
        let small = Screen::new().paint(1500, 700, 300, 200, 60);
        let large = Screen::new().paint(900, 300, 900, 600, 60);
        let mut seen = Looked { frame: large.frame(), lively: vec![false; BLOCKS] };
        assert!(seen.outdated(&small.frame(), &none, (1000, 400)), "the panel closed");
        assert!(!seen.outdated(&large.frame(), &none, (1000, 400)));
        assert!(!seen.outdated(&small.frame(), &none, (200, 200)), "far away");
        let lit = large.clone().paint(1000, 400, 80, 40, 120);
        assert!(!seen.outdated(&lit.frame(), &none, (1040, 420)), "only a button that lit up");
        seen.lively_at((1000, 400));
        assert!(!seen.outdated(&small.frame(), &none, (1000, 400)), "it changes all the time");
    }

    #[test]
    fn share_compares_with_the_start_and_a_new_resolution_is_all_new() {
        let mut judge = judge(&Screen::new());
        judge.step(50, Screen::new().paint(0, 0, 1920, 520, 0).frame());
        assert!((judge.share() - 13.0 / 27.0).abs() < 0.001);
        judge.step(100, Screen::new().frame());
        assert_eq!(judge.share(), 0.0);
        let mut other = Screen::new().frame();
        other.place.2 = 1280;
        judge.step(150, other);
        assert_eq!((judge.changed, judge.share()), (true, 1.0));
    }

    fn watch(judge: Option<Judge>) -> Watch {
        Watch { judge, began: Instant::now(), hidden: None }
    }

    #[tokio::test]
    async fn stop_ends_every_wait_at_once() {
        for seeing in [true, false] {
            let mut watch = watch(seeing.then(|| judge(&Screen::new())));
            let started = Instant::now();
            let stopped_at = Duration::from_millis(100);
            // The sample never returns, like a capture that hangs.
            let seen = watch
                .wait(After::Page, true, &|| started.elapsed() >= stopped_at, || std::future::pending::<Option<Shot>>())
                .await;
            assert!(!seen.settled);
            // 50 ms is the promise; the rest is for a busy test machine.
            assert!(started.elapsed() < stopped_at + Duration::from_millis(150));
        }
    }

    #[tokio::test]
    async fn without_samples_the_wait_is_fixed_and_unsettled() {
        for judge in [None, Some(judge(&Screen::new()))] {
            let seen = watch(judge).wait(After::Nudge, false, &|| false, || async { None }).await;
            assert!(seen.changed && !seen.settled && seen.share == 0.0);
            assert!(seen.waited_ms >= 115, "waited {}", seen.waited_ms);
        }
    }

    #[tokio::test]
    async fn a_window_on_another_monitor_counts_as_changed_and_uses_fixed_wait() {
        let empty = Screen::new().frame();
        let mut w = watch(Some(judge(&Screen::new())));
        let seen = w
            .wait(After::Nudge, false, &|| false, || {
                let frame = empty.clone();
                async move { Some(Shot { frame, browser: false, on_primary: false }) }
            })
            .await;
        assert!(seen.changed && !seen.settled && seen.share == 0.0);
        assert!(seen.waited_ms >= 115 && seen.waited_ms < 350, "waited {}", seen.waited_ms);

        // If the primary monitor actually changed too, that real change still counts.
        let changed = Screen::new().paint(0, 0, 1920, 520, 40).frame();
        let mut w = watch(Some(judge(&Screen::new())));
        let seen = w
            .wait(After::Nudge, false, &|| false, || {
                let frame = changed.clone();
                async move { Some(Shot { frame, browser: false, on_primary: false }) }
            })
            .await;
        assert!(seen.changed && seen.settled && seen.share > 0.2);

        // On the primary monitor, an unchanged screen still reports no change.
        let mut w = watch(Some(judge(&Screen::new())));
        let seen = w
            .wait(After::Nudge, false, &|| false, || {
                let frame = empty.clone();
                async move { Some(Shot { frame, browser: false, on_primary: true }) }
            })
            .await;
        assert!(!seen.changed && seen.share == 0.0);
    }
}
