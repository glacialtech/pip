//! One run that uses the computer: a chat turn, a direct command or a step of a
//! background job. Every call goes through here, one at a time and in order.
//!
//! The rules for takeovers, repeats and actions without an effect follow
//! Freefall's brain loop (MIT License, Copyright (c) 2026 Freefall contributors,
//! https://github.com/walidboulanouar/freefall).

use crate::desktop::{self, SomObservation};
use crate::llm::{self, ToolCall, ToolTurn};
use crate::loop_guard::{LoopGuard, Step};
use crate::places;
use crate::screen_watch::{After, Looked, Seen, Watch};
use crate::takeover::{self, Waited};
use crate::timing::{self, Part};
use crate::tools::{self, ExecBatchResult};
use crate::trail::Trail;
use futures_util::future::BoxFuture;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::AppHandle;
use tokio::sync::{MutexGuard, Notify};

/// More than this share of the screen changed: what the model saw is gone.
const BIG_CHANGE: f32 = 0.04;
/// Actions one answer may plan without looking at the screen in between.
const MAX_BLIND: usize = 8;

async fn timed<T>(part: Part, work: impl Future<Output = T>) -> T {
    let since = std::time::Instant::now();
    let done = work.await;
    timing::add(part, since);
    done
}

const STOPPED: &str = "Stopped by the user.";
const INTERRUPTED: &str = "The user interrupted; re-check the screen before acting. The step that was running may have happened in part, so see what is there before you do it again.";
/// How long menus and previews take to open again.
const HOVER_OPENS: Duration = Duration::from_millis(350);
const STILL_BUSY: &str = "The user kept using the computer, so the run ended.";
const CHANGED: &str = "Not run: the screen changed after an earlier call of this answer, so this id or position may belong to something else now. Use the new look at the screen.";
const OUTDATED: &str = "Not run: this part of the screen changed after your screenshot, so the position may be something else now. Use the new look at the screen.";
/// So often in a row a position may be refused before its place counts as one
/// that changes all the time, such as a video.
const OUTDATED_MAX: u8 = 2;
const NO_CLOSEUP: &str = "Not run: `closeup` needs x and y from 0 to 1 in the close-up of the newest look, and it has none. Use positions on the whole screen.";
const RENUMBERED: &str = "Not run: the controls got new numbers after an earlier call of this answer. Use the ids from the new look at the screen.";
const OTHER_RUN: &str = "Not run: something else used the screen since you last looked, so the id, position or focus may be wrong. Look at the screen again.";
const STILL_MOVING: &str = "\nThe screen was still changing when this picture was taken. If something is loading, `wait` and look again before you rely on it.";
const OTHER_MONITOR: &str = "\nTHE WINDOW IN FRONT IS ON ANOTHER MONITOR and not in this picture, so positions cannot reach it. Bring it here with `key` \"win+shift+left\", then look.";
/// How often a word is looked for before the call gives up.
const PLACE_TRIES: usize = 3;
const NO_OFFSET: &str = "Not run: `dx` and `dy` are parts of the screen from -1 to 1, and a drag needs its start as fromX and fromY from 0 to 1 or none at all.";
const PAUSED_LABEL: &str = "you are using the computer";
const FAILED_BEFORE: &str = "Not run: an earlier call of this answer did not go through. Check its result first.";
const FOCUS_UNKNOWN: &str = "Not run: an earlier call of this answer was left out, so the focus may be somewhere else. Look at the screen first.";
const TOO_MANY: &str = "Not run: too many actions in one answer. Look at the results so far, then go on.";
const REPEATED: &str = "You already made this exact call. Do not repeat it unless something is different now.";
const UNREADABLE: &str = "Not run: the arguments were cut off or are not valid JSON. Send the call again.";
const BROKE_OFF: &str = "Not run: your answer broke off before this call.";
const OUT_OF_ORDER: &str = "Not run: this call could only be read after later ones had started. Send it again if it is still needed.";

// ---------------------------------------------------------------- the screen

/// Held for the calls of one answer and the look that follows, so two runs
/// never act on the same screen at the same time.
static SCREEN: Lazy<tokio::sync::Mutex<()>> = Lazy::new(|| tokio::sync::Mutex::new(()));
static CHATS_WAITING: AtomicUsize = AtomicUsize::new(0);
/// Goes up whenever a run acts or looks. Another number than the run's own last
/// one means that somebody else was there.
static USES: AtomicU64 = AtomicU64::new(0);
static NEXT_RUN: AtomicU64 = AtomicU64::new(1);
/// Runs that have touched the screen, with their stop flags.
static ACTIVE: Lazy<Mutex<HashMap<u64, Arc<AtomicBool>>>> = Lazy::new(|| Mutex::new(HashMap::new()));

struct Waiting<'a>(&'a AtomicUsize);
impl<'a> Waiting<'a> {
    fn new(count: &'a AtomicUsize) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Waiting(count)
    }
}
impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

async fn take_screen<'a>(screen: &'a tokio::sync::Mutex<()>, chats: &'a AtomicUsize, chat: bool) -> MutexGuard<'a, ()> {
    if chat {
        let _waiting = Waiting::new(chats);
        return screen.lock().await;
    }
    loop {
        while chats.load(Ordering::SeqCst) > 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let held = screen.lock().await;
        // A chat turn may have lined up while this job waited in the queue.
        if chats.load(Ordering::SeqCst) == 0 {
            return held;
        }
    }
}

/// Takes the control border away unless another run still uses the screen.
pub fn calm(app: &AppHandle) {
    if !ACTIVE.lock().values().any(|stop| !stop.load(Ordering::Relaxed)) {
        crate::windows::set_control_border(app, false, "", "");
        crate::pointer::let_go(true);
    }
}

// ------------------------------------------------------------- what a call is

fn name_of(call: &Value) -> String {
    call.get("tool").and_then(Value::as_str).unwrap_or("").trim().to_lowercase()
}

/// Calls that work on the user's screen with pip's mouse or keyboard.
fn touches(tool: &str, args: &Value) -> bool {
    tools::is_desktop_tool(tool)
        || tool == "desktop_step"
        || (tool == "rewrite"
            && (args.get("paste").and_then(Value::as_bool).unwrap_or(false)
                || args.get("source").and_then(Value::as_str) == Some("selection")))
}

fn looks(tool: &str) -> bool {
    matches!(tool, "screen" | "zoom" | "screen_text" | "ui_list" | "game_observe")
}

/// Calls that need the screen lock while they run.
fn needs_screen(tool: &str, args: &Value) -> bool {
    touches(tool, args) || looks(tool)
}

fn has(args: &Value, keys: &[&str]) -> bool {
    keys.iter().any(|k| args.get(k).map(|v| !v.is_null()).unwrap_or(false))
}

/// Whether a call opens an app or site that the user did not name.
fn leaves_unasked(request: &str, tool: &str, args: &Value) -> bool {
    let opens = tool == "open" || (tool == "browser" && matches!(args["action"].as_str(), Some("open" | "navigate")));
    let target = ["target", "url", "app", "path"].iter().find_map(|k| args.get(k).and_then(Value::as_str));
    opens && target.is_some_and(|t| !crate::screen_task::clearly_asked(request, t))
}

fn uses_id(tool: &str, args: &Value) -> bool {
    match tool {
        "click" | "move" | "type" | "scroll" => has(args, &["id", "element", "elementId"]),
        "drag" => has(args, &["fromId", "toId"]),
        _ => false,
    }
}

/// Calls that only make sense on the screen the model saw when it wrote them.
fn uses_position(tool: &str, args: &Value) -> bool {
    // Looked up when it runs, so an older screenshot does not matter.
    if places::is_live(tool, args) {
        return false;
    }
    match tool {
        "click" | "move" | "drag" => true,
        "type" => uses_id(tool, args),
        "scroll" => uses_id(tool, args) || has(args, &["x", "y"]),
        _ => false,
    }
}

/// Calls that go to whatever has the keyboard or the pointer.
fn uses_focus(tool: &str, args: &Value) -> bool {
    match tool {
        "type" | "scroll" => !uses_position(tool, args) && !places::is_live(tool, args),
        "key" => true,
        "rewrite" => touches(tool, args),
        _ => false,
    }
}

/// Whether another run using the screen invalidates this call.
fn stale_keeps_out(stale: bool, knew_screen: bool, tool: &str, args: &Value) -> bool {
    stale && (uses_position(tool, args) || (knew_screen && uses_focus(tool, args)))
}

/// A run pauses for user input only after it has touched the screen itself.
fn should_give_way(acted: bool, taken_before: u64, taken_now: u64) -> bool {
    acted && taken_now != taken_before
}

fn is_click(tool: &str) -> bool {
    matches!(tool, "click" | "ui_click" | "click_text")
}

/// A call with x and y in the close-up, as a call with x and y on the screen.
fn on_screen(call: &Value, closeup: Option<[f64; 4]>) -> Result<Value, &'static str> {
    let mut call = call.clone();
    let Some(args) = call.as_object_mut() else { return Ok(call) };
    if args.remove("closeup") != Some(json!(true)) {
        return Ok(call);
    }
    let Some([left, top, width, height]) = closeup else { return Err(NO_CLOSEUP) };
    for (axis, from, size) in [("x", left, width), ("y", top, height)] {
        let at = args.get(axis).and_then(Value::as_f64).filter(|v| (0.0..=1.0).contains(v)).ok_or(NO_CLOSEUP)?;
        args.insert(axis.into(), json!(from + at * size));
    }
    Ok(call)
}

/// A move or drag by an offset, as one with places on the screen. The pointer flies
/// ahead of the action, so the offset has to be worked out before that.
fn from_offset(mut call: Value, tool: &str, pointer: (f64, f64)) -> Result<Value, &'static str> {
    if !matches!(tool, "move" | "drag") || !has(&call, &["dx", "dy"]) {
        return Ok(call);
    }
    let Some(args) = call.as_object_mut() else { return Ok(call) };
    let mut offset = |key: &str| match args.remove(key).filter(|v| !v.is_null()) {
        None => Ok(0.0),
        Some(v) => v.as_f64().filter(|v| (-1.0..=1.0).contains(v)).ok_or(NO_OFFSET),
    };
    let (dx, dy) = (offset("dx")?, offset("dy")?);
    // A place that is given in full wins.
    if has(&call, &["id", "x", "y", "toX", "toY", "toId", "path"]) {
        return Ok(call);
    }
    if tool == "move" {
        call["x"] = json!((pointer.0 + dx).clamp(0.0, 1.0));
        call["y"] = json!((pointer.1 + dy).clamp(0.0, 1.0));
        return Ok(call);
    }
    if has(&call, &["fromId"]) {
        return Err(NO_OFFSET);
    }
    for (from, to, middle, by) in [("fromX", "toX", pointer.0, dx), ("fromY", "toY", pointer.1, dy)] {
        let start = match call.get(from).filter(|v| !v.is_null()) {
            None => middle,
            Some(v) => v.as_f64().filter(|v| (0.0..=1.0).contains(v)).ok_or(NO_OFFSET)?,
        };
        call[from] = json!(start);
        call[to] = json!((start + by).clamp(0.0, 1.0));
    }
    Ok(call)
}

/// Calls that press somewhere, so something should happen.
fn presses(tool: &str) -> bool {
    is_click(tool) || tool == "drag"
}

fn reaction(tool: &str) -> After {
    match tool {
        "open" | "navigate" | "focus" | "discord" => After::Page,
        "type" | "ui_type" | "scroll" | "move" => After::Nudge,
        _ => After::Press,
    }
}

fn is_text_role(role: &str) -> bool {
    matches!(role, "Edit" | "ComboBox" | "Document" | "password")
}

/// Whether a click went into a text field, where a blinking caret is all there
/// is to see.
async fn went_into_text(tool: &str, args: &Value) -> bool {
    if tool == "drag" {
        return false;
    }
    let by_name = tool != "click";
    let args = args.clone();
    tokio::task::spawn_blocking(move || {
        if !by_name {
            return crate::targets::for_input("click", &args).is_some_and(|t| t.secure || is_text_role(&t.role));
        }
        let wanted = ["name", "text"].iter().find_map(|k| args.get(k).and_then(Value::as_str)).unwrap_or("").trim().to_lowercase();
        crate::targets::for_input("key", &json!({})).is_some_and(|t| {
            let name = t.name.trim().to_lowercase();
            (t.secure || is_text_role(&t.role))
                && !name.is_empty()
                && !wanted.is_empty()
                && (name.contains(&wanted) || wanted.contains(&name))
        })
    })
    .await
    .unwrap_or(false)
}

fn what(tool: &str, args: &Value) -> String {
    match (tool, has(args, &["id"])) {
        ("click", true) => format!("clicking #{}", args["id"].as_str().map(|s| s.trim_start_matches('#').to_string()).unwrap_or_else(|| args["id"].to_string())),
        _ => tools::action_label(tool, args),
    }
}

fn no_change_note(tool: &str, args: &Value) -> String {
    format!("No visible screen change after {}. Verify the target position or try a different control.", what(tool, args))
}

/// Two attempts are the same whatever reason the model gives for them.
fn without_reason(call: &Value) -> Value {
    let mut call = call.clone();
    if let Some(args) = call.as_object_mut() {
        args.remove("why");
        args.remove("reason");
    }
    call
}

fn skipped(tool: &str, reason: &str) -> Value {
    json!({ "tool": tool, "ok": false, "error": reason, "result": reason, "skipped": true })
}

// ------------------------------------------------------------ rules of a batch

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Halt {
    /// The user took over.
    Interrupted,
    /// A call failed, was refused, declined or held back as a repeat.
    Failed,
}

/// What the calls of one answer have led to so far.
#[derive(Debug, Default)]
struct Batch {
    actions: usize,
    changed: bool,
    renumbered: bool,
    /// A call was left out, so a later one cannot count on the focus.
    gap: bool,
    halt: Option<Halt>,
}

impl Batch {
    /// Why this call must not run any more, if so.
    fn keeps_out(&self, tool: &str, args: &Value) -> Option<&'static str> {
        match self.halt {
            Some(Halt::Interrupted) => return Some(INTERRUPTED),
            // A look does no harm and is what the model needs now.
            Some(Halt::Failed) if !looks(tool) => return Some(FAILED_BEFORE),
            _ => {}
        }
        if self.actions >= MAX_BLIND && touches(tool, args) {
            return Some(TOO_MANY);
        }
        if self.changed && uses_position(tool, args) {
            return Some(CHANGED);
        }
        if self.renumbered && uses_id(tool, args) {
            return Some(RENUMBERED);
        }
        if self.gap && uses_focus(tool, args) {
            return Some(FOCUS_UNKNOWN);
        }
        None
    }

    fn leave_out(&mut self, tool: &str, args: &Value, reason: &str) -> Value {
        if touches(tool, args) {
            self.gap = true;
        }
        let mut receipt = skipped(tool, reason);
        if self.halt == Some(Halt::Interrupted) {
            receipt["interrupted"] = json!(true);
        }
        receipt
    }

    /// Takes in the result of a call that ran.
    fn note(&mut self, tool: &str, args: &Value, receipt: &Value) {
        let on = |key: &str| receipt.get(key).and_then(Value::as_bool) == Some(true);
        let acts = touches(tool, args) || tools::is_mutator(tool, args);
        if on("interrupted") {
            self.halt = Some(Halt::Interrupted);
        } else if !on("ok") && (acts || on("refused") || on("declined")) {
            self.halt = Some(Halt::Failed);
        } else if on("ok") && acts && !touches(tool, args) && !matches!(tool, "clipboard" | "write") {
            // A command, Office or the browser extension may have put something
            // else on the screen, and nothing measured that.
            self.changed = true;
        }
    }

    fn note_change(&mut self, after: After, seen: &Seen) {
        // Changed with a share of zero means that the screen could not be
        // watched. A new app or page still counts as a change then.
        let unseen = seen.changed && seen.share == 0.0;
        if seen.share > BIG_CHANGE || (unseen && matches!(after, After::Page)) {
            self.changed = true;
        }
    }
}

// --------------------------------------------------------------------- the run

/// Why a run is over before the model said so.
#[derive(Debug, Clone, PartialEq)]
pub enum End {
    Cancelled,
    /// The user kept the mouse and keyboard for minutes.
    StillBusy,
    Stuck(String),
}

impl End {
    fn reason(&self) -> &str {
        match self {
            End::Cancelled => STOPPED,
            End::StillBusy => STILL_BUSY,
            End::Stuck(why) => why,
        }
    }
}

/// What the user reads when they did not let go.
pub const STILL_BUSY_REPLY: &str = "You were still using the computer, so I stopped here. Tell me when I should go on.";

/// What one call came to.
pub struct Done {
    pub receipt: Value,
    pub artifacts: Vec<Value>,
    pub images: Vec<String>,
}

impl Done {
    fn only(receipt: Value) -> Self {
        Done { receipt, artifacts: Vec::new(), images: Vec::new() }
    }

    pub fn ok(&self) -> bool {
        self.receipt.get("ok").and_then(Value::as_bool) == Some(true)
    }
}

/// The screen after a batch.
pub struct Look {
    pub obs: SomObservation,
    pub layout: String,
    /// The user took over since the look before this one.
    pub interrupted: bool,
    /// What is new, where the last click went, and whether the run goes in circles.
    pub news: String,
}

/// So often may a step lead back to the same screen before the run ends.
const CIRCLES_MAX: usize = 6;

pub struct Run {
    id: u64,
    chat: bool,
    cancelled: Arc<AtomicBool>,
    guard: LoopGuard,
    /// Repeats of calls that do not touch the screen get a hint, nothing more:
    /// reading a file again or skipping three songs is fine.
    other: LoopGuard,
    batch: Batch,
    held: Option<MutexGuard<'static, ()>>,
    /// The words of the user, to tell whether they named what is opened.
    request: Option<String>,
    /// The last action that changed something, when more calls could still have
    /// followed it. It gets the full wait before the screen is looked at.
    unsettled: Option<(Watch, After)>,
    /// The screen of the last look.
    seen: Option<Looked>,
    /// The last action worked and changed something.
    smooth: bool,
    /// The wait after the last action ended before the screen came to rest.
    moving: bool,
    /// No action of this run came after that look.
    fresh: bool,
    /// How many positions in a row were refused because of it.
    outdated: u8,
    /// What the steps of this run led to, to notice going round in circles.
    trail: Trail,
    /// The part of the screen in the close-up of the last look.
    closeup: Option<[f64; 4]>,
    /// The last action went to a bare position, which may need correcting.
    aimed: bool,
    /// Clicks and drags that did nothing visible. The same one goes out with the mouse next.
    quiet: Vec<(String, Value)>,
    /// `takeover::count()` at the last look or first action.
    taken: u64,
    /// `USES` when this run last had the screen.
    seen_uses: u64,
    /// Whether this run has touched the screen at least once.
    acted: bool,
    /// Whether this run has looked at the screen at least once.
    looked: bool,
    stale: bool,
    interrupted: bool,
    wants_look: bool,
    end: Option<End>,
}

impl Drop for Run {
    fn drop(&mut self) {
        ACTIVE.lock().remove(&self.id);
    }
}

impl Run {
    pub fn chat(cancelled: Arc<AtomicBool>) -> Self {
        Self::new(cancelled, true)
    }

    pub fn job(cancelled: Arc<AtomicBool>) -> Self {
        Self::new(cancelled, false)
    }

    fn new(cancelled: Arc<AtomicBool>, chat: bool) -> Self {
        Run {
            id: NEXT_RUN.fetch_add(1, Ordering::Relaxed),
            chat,
            cancelled,
            guard: LoopGuard::default(),
            other: LoopGuard::default(),
            batch: Batch::default(),
            held: None,
            request: None,
            unsettled: None,
            seen: None,
            smooth: false,
            moving: false,
            fresh: false,
            outdated: 0,
            trail: Trail::default(),
            closeup: None,
            aimed: false,
            quiet: Vec::new(),
            taken: takeover::count(),
            seen_uses: USES.load(Ordering::SeqCst),
            acted: false,
            looked: false,
            stale: false,
            interrupted: false,
            wants_look: false,
            end: None,
        }
    }

    fn stopped(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    pub fn ended(&self) -> Option<&End> {
        self.end.as_ref()
    }

    /// Keeps the run in the window in front: something that these words do not
    /// name is opened only on the second try.
    pub fn stay_in_front(&mut self, request: &str) {
        self.request = Some(request.to_string());
    }

    /// Whether this run has used the mouse or keyboard.
    pub fn acted(&self) -> bool {
        self.acted
    }

    /// Whether the last step did what steps should do, so that the next one
    /// needs no long thinking.
    pub fn goes_well(&self) -> bool {
        self.acted && self.smooth
    }

    /// Whether the screen has to be looked at before the model goes on.
    pub fn wants_look(&self) -> bool {
        self.wants_look
    }

    /// The user said more, so attempts that failed before are worth another try.
    pub fn renew(&mut self) {
        if self.end != Some(End::Cancelled) {
            self.end = None;
        }
        self.guard = LoopGuard::default();
        self.other = LoopGuard::default();
        self.quiet.clear();
    }

    /// Starts the calls of a new answer.
    pub fn begin(&mut self) {
        self.batch = Batch::default();
        self.unsettled = None;
        self.held = None;
    }

    /// The result of a call the loop would handle itself, if it must not run.
    pub fn keeps_out(&mut self, call: &Value) -> Option<Value> {
        let tool = name_of(call);
        if self.stopped() {
            self.end = Some(End::Cancelled);
        }
        if let Some(end) = &self.end {
            return Some(skipped(&tool, end.reason()));
        }
        let reason = self.batch.keeps_out(&tool, call)?;
        self.wants_look |= touches(&tool, call);
        Some(self.batch.leave_out(&tool, call, reason))
    }

    /// Runs one call. `last` tells whether it is known to be the last action of
    /// the answer. It is asked after the action, when more is known.
    pub async fn act(
        &mut self,
        app: &AppHandle,
        call: &Value,
        thread_id: Option<&str>,
        task_id: Option<&str>,
        last: &(dyn Fn() -> bool + Send + Sync),
    ) -> Done {
        if let Some(receipt) = self.keeps_out(call) {
            return Done::only(receipt);
        }
        let tool = name_of(call);
        let placed = match on_screen(call, self.closeup).and_then(|call| from_offset(call, &tool, desktop::pointer_fraction())) {
            Ok(placed) => placed,
            Err(reason) => {
                self.wants_look = true;
                self.batch.halt = Some(Halt::Failed);
                return Done::only(skipped(&tool, reason));
            }
        };
        let mut call = &placed;
        if call.get("_raw").is_some() {
            self.batch.halt = Some(Halt::Failed);
            return Done::only(skipped(&tool, UNREADABLE));
        }
        if self.request.take_if(|request| leaves_unasked(request, &tool, call)).is_some() {
            crate::debug_log::push("info", "computer", "held an app or site back that the user did not name");
            self.wants_look = true;
            let receipt = self.batch.leave_out(&tool, call, crate::screen_task::LOOK_IN_FRONT);
            self.batch.halt = Some(Halt::Failed);
            return Done::only(receipt);
        }
        let touch = touches(&tool, call);
        let screen = needs_screen(&tool, call);
        if screen {
            if !self.hold().await {
                self.end = Some(End::Cancelled);
                return Done::only(skipped(&tool, STOPPED));
            }
        } else if self.held.is_some() {
            self.release_screen().await;
            if self.stopped() {
                self.end = Some(End::Cancelled);
                return Done::only(skipped(&tool, STOPPED));
            }
        }
        if screen && should_give_way(self.acted, self.taken, takeover::count()) {
            return Done::only(self.stepped_back(app, &tool, call).await);
        }
        if touch && stale_keeps_out(self.stale, self.acted || self.looked, &tool, call) {
            self.wants_look = true;
            return Done::only(self.batch.leave_out(&tool, call, OTHER_RUN));
        }

        let live = places::is_live(&tool, call);
        let mut found_at = None;
        let looked_up;
        if live {
            // What the steps before set in motion has to come to rest first.
            self.rest().await;
            self.smooth = false;
            match self.place(call).await {
                Ok((placed, note)) => {
                    looked_up = placed;
                    call = &looked_up;
                    found_at = Some(note);
                }
                Err(reason) => {
                    self.wants_look = true;
                    let receipt = self.batch.leave_out(&tool, call, &format!("Not run: {reason}"));
                    self.batch.halt = Some(Halt::Failed);
                    return Done::only(receipt);
                }
            }
        }

        let mut hint = None;
        if touch {
            // Every way out before the action has worked is a step that did not.
            self.smooth = false;
            self.aimed = matches!(tool.as_str(), "click" | "move" | "scroll") && uses_position(&tool, call) && !uses_id(&tool, call);
            match self.guard.check(&tool, call) {
                Step::Go => {}
                Step::Warn(note) => hint = Some(note),
                Step::Skip(reason) => {
                    self.wants_look = true;
                    let receipt = self.batch.leave_out(&tool, call, &reason);
                    self.batch.halt = Some(Halt::Failed);
                    return Done::only(receipt);
                }
                Step::Stuck(reason) => {
                    self.end = Some(End::Stuck(reason.clone()));
                    return Done::only(skipped(&tool, &reason));
                }
            }
        } else if !looks(&tool) && tool != "browser" && self.other.check(&tool, call) != Step::Go {
            hint = Some(REPEATED.to_string());
        }

        let mut args = call.clone();
        if presses(&tool) && self.quiet.contains(&(tool.clone(), without_reason(call))) {
            args["mouse"] = json!(true);
        }

        if touch {
            self.unsettled = None;
        }
        let mut watch = if touch && tool != "desktop_step" { Some(timed(Part::Before, Watch::start()).await) } else { None };
        // Sampling the screen takes a moment, and the user may have used it.
        if self.stopped() {
            self.end = Some(End::Cancelled);
            return Done::only(skipped(&tool, STOPPED));
        }
        if touch && should_give_way(self.acted, self.taken, takeover::count()) {
            drop(watch);
            return Done::only(self.stepped_back(app, &tool, call).await);
        }
        if let Some(watch) = &watch {
            if live {
                self.fresh = false;
            } else if self.is_outdated(watch, &tool, call).await {
                self.wants_look = true;
                // It was not tried, so the same step again is no repeat.
                self.guard.screen_changed();
                let receipt = self.batch.leave_out(&tool, call, OUTDATED);
                self.batch.halt = Some(Halt::Failed);
                return Done::only(receipt);
            }
        }
        let taken = takeover::count();
        if touch {
            if !self.acted {
                // Mouse moves before the first action do not interrupt a fresh run.
                self.taken = taken;
                self.acted = true;
            }
            ACTIVE.lock().insert(self.id, self.cancelled.clone());
            self.batch.actions += 1;
            self.wants_look = true;
        }
        if touch {
            timing::act();
            self.trail.step(&tool, call);
            self.moving = false;
        }
        let out = tools::execute_calls(app, std::slice::from_ref(&args), thread_id, task_id).await;
        if screen {
            self.used_screen();
        }
        let mut receipt = out.results.into_iter().next()
            .unwrap_or_else(|| tools::tool_failure(&tool, "The call gave no result.".into()));
        if let Some(note) = hint {
            receipt["repeatHint"] = json!(note);
        }
        if let Some(note) = found_at {
            receipt["place"] = json!(note);
        }
        self.batch.note(&tool, call, &receipt);
        let ok = receipt.get("ok").and_then(Value::as_bool) == Some(true);

        if self.batch.halt == Some(Halt::Interrupted) {
            self.give_way(app).await;
        } else if ok && tool == "screen" {
            self.batch.renumbered = true;
            self.taken = taken;
            self.looked = true;
            self.stale = false;
            self.wants_look = false;
        } else if ok && tool == "wait" {
            // Waiting is for seeing what came of it.
            self.wants_look |= self.acted || self.looked;
            self.moving = false;
        } else if ok && looks(&tool) {
            self.looked = true;
        } else if ok && !self.stopped() {
            if let Some(mut watch) = watch.take() {
                let after = reaction(&tool);
                let is_last = last();
                let (seen, cut_short) = self.settle(&mut watch, after, is_last).await;
                self.smooth = seen.changed;
                receipt["screenReaction"] = json!({ "changed": seen.changed, "share": seen.share,
                    "waitedMs": seen.waited_ms, "settled": seen.settled });
                // A wait that the user cut short says nothing about the action.
                if !seen.changed && !cut_short && (presses(&tool) || tool == "key") {
                    if presses(&tool) && !self.quiet.contains(&(tool.clone(), without_reason(call))) {
                        self.quiet.push((tool.clone(), without_reason(call)));
                    }
                    if tool == "key" || !went_into_text(&tool, call).await {
                        receipt["screenNote"] = json!(no_change_note(&tool, call));
                    }
                }
                if !is_last && seen.changed {
                    self.unsettled = Some((watch, after));
                }
            }
        }
        Done { receipt, artifacts: out.artifacts, images: out.images }
    }

    /// Runs calls that are all known already.
    pub async fn execute(
        &mut self,
        app: &AppHandle,
        calls: &[Value],
        thread_id: Option<&str>,
        task_id: Option<&str>,
    ) -> ExecBatchResult {
        self.begin();
        let mut out = ExecBatchResult { results: Vec::new(), artifacts: Vec::new(), images: Vec::new() };
        let last_action = last_action(calls);
        for (index, call) in calls.iter().enumerate() {
            let done = self.act(app, call, thread_id, task_id, &|| Some(index) == last_action).await;
            out.results.push(done.receipt);
            out.artifacts.extend(done.artifacts);
            out.images.extend(done.images);
        }
        out
    }

    /// Lets the screen come to rest after the last action, looks at it and hands
    /// it to whoever waits next.
    pub async fn look(&mut self, app: &AppHandle, with_layout: bool) -> Option<Look> {
        self.rest().await;
        loop {
            if should_give_way(self.acted, self.taken, takeover::count()) {
                self.give_way(app).await;
            }
            if self.stopped() || self.end.is_some() || !self.hold().await {
                self.held = None;
                return None;
            }
            if !should_give_way(self.acted, self.taken, takeover::count()) {
                break;
            }
        }
        // The user's hand ended the hover, so what was open under it may be closed.
        let slipped = tokio::task::spawn_blocking(|| {
            let slipped = crate::pointer::slipped();
            if slipped {
                crate::pointer::hover_again();
            }
            slipped
        });
        if slipped.await.unwrap_or(false) {
            tokio::time::sleep(HOVER_OPENS).await;
        }
        // Read first, so that input during the capture still counts as new.
        let taken = takeover::count();
        let on_top = app.clone();
        let app = app.clone();
        let closeup = self.acted && self.aimed;
        let look = tokio::task::spawn_blocking(move || {
            let hidden = desktop::PipHidden::new();
            let obs = desktop::capture_som_observation(Some(&app), closeup).ok()?;
            let seen = Looked::now();
            drop(hidden);
            let layout = if with_layout { desktop::ui_layout_summary() } else { String::new() };
            Some((obs, layout, seen, crate::screen_watch::front_is_in_picture()))
        })
        .await
        .ok()
        .flatten();
        self.used_screen();
        self.held = None;
        self.wants_look = false;
        let interrupted = std::mem::take(&mut self.interrupted);
        crate::windows::keep_overlay_on_top(&on_top);
        let (obs, layout, seen, in_picture) = look?;
        self.seen = seen.map(|new| new.after(self.seen.as_ref()));
        self.closeup = obs.closeup.as_ref().map(|c| c.area);
        self.fresh = true;
        self.taken = taken;
        self.looked = true;
        self.stale = false;
        let mut news = self.trail.look(&obs.words);
        if std::mem::take(&mut self.moving) {
            news.push_str(STILL_MOVING);
        }
        if !in_picture {
            news.push_str(OTHER_MONITOR);
        }
        if self.trail.rounds() >= CIRCLES_MAX {
            self.end = Some(End::Stuck("The same steps led back to the same screen again and again.".into()));
        }
        Some(Look { obs, layout, interrupted, news })
    }

    /// Ends a batch that needs no look.
    pub async fn close(&mut self) {
        self.release_screen().await;
    }

    async fn release_screen(&mut self) {
        self.rest().await;
        self.held = None;
    }

    /// Reads the screen for the words a call names its place by. Labels often come a
    /// moment after the picture, so a word that is missing is looked for again.
    async fn place(&self, call: &Value) -> Result<(Value, String), String> {
        let taken = takeover::count();
        let mut tries = 0;
        loop {
            let asked = call.clone();
            let placed = tokio::task::spawn_blocking(move || {
                let words = desktop::words_now();
                places::resolve(&asked, &words, desktop::screen_size(), desktop::pointer_fraction())
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
            tries += 1;
            if placed.is_ok() || tries == PLACE_TRIES || self.stopped() || takeover::count() != taken {
                return placed;
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }

    async fn rest(&mut self) {
        if let Some((mut watch, after)) = self.unsettled.take() {
            if !self.stopped() {
                self.settle(&mut watch, after, true).await;
            }
        }
    }

    /// Also says whether the wait was cut short by a stop or a takeover.
    async fn settle(&mut self, watch: &mut Watch, after: After, last: bool) -> (Seen, bool) {
        let cancelled = self.cancelled.clone();
        let taken = self.taken;
        let stop = move || cancelled.load(Ordering::Relaxed) || takeover::count() != taken;
        let seen = timed(Part::Settle, watch.settle(after, last, &stop)).await;
        if seen.changed {
            self.guard.screen_changed();
            self.quiet.clear();
        }
        self.batch.note_change(after, &seen);
        // Without a share the screen could not be watched, which says nothing.
        self.moving = last && !seen.settled && seen.share > 0.0;
        (seen, stop())
    }

    /// Whether the place a call aims at changed by itself since the screenshot.
    /// Controls with a number are found again, so only bare positions can be wrong.
    async fn is_outdated(&mut self, watch: &Watch, tool: &str, call: &Value) -> bool {
        let fresh = std::mem::take(&mut self.fresh);
        let acts = is_click(tool) || matches!(tool, "drag" | "scroll");
        if !acts || uses_id(tool, call) || !uses_position(tool, call) {
            return false;
        }
        let slipped = tokio::task::spawn_blocking(crate::pointer::slipped).await.unwrap_or(false);
        let Some(seen) = &mut self.seen else { return slipped };
        // Scrolling a little beside the place does no harm, a click may. A drag
        // that goes on where one just ended moves its own target.
        let must_hit = is_click(tool) || tool == "drag" && fresh;
        let spots = if must_hit { desktop::spots_of(tool, call) } else { Vec::new() };
        let moved: Vec<(i32, i32)> = spots.into_iter().filter(|&at| watch.outdated(seen, at)).collect();
        if moved.is_empty() && !slipped {
            self.outdated = 0;
            return false;
        }
        self.outdated += 1;
        if self.outdated <= OUTDATED_MAX {
            return true;
        }
        self.outdated = 0;
        for at in moved {
            seen.lively_at(at);
        }
        false
    }

    fn used_screen(&mut self) {
        self.seen_uses = USES.fetch_add(1, Ordering::SeqCst) + 1;
    }

    /// Waits for the screen. False when the run was stopped meanwhile.
    async fn hold(&mut self) -> bool {
        if self.held.is_some() {
            return true;
        }
        let cancelled = self.cancelled.clone();
        let stopped = async move {
            while !cancelled.load(Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        tokio::select! {
            biased;
            _ = stopped => return false,
            held = take_screen(&SCREEN, &CHATS_WAITING, self.chat) => self.held = Some(held),
        }
        if USES.load(Ordering::SeqCst) != self.seen_uses {
            self.stale = true;
        }
        true
    }

    /// The result of a call that did not start because the user took over.
    async fn stepped_back(&mut self, app: &AppHandle, tool: &str, call: &Value) -> Value {
        self.give_way(app).await;
        let reason = self.end.as_ref().map(End::reason).unwrap_or(INTERRUPTED);
        let mut receipt = self.batch.leave_out(tool, call, reason);
        receipt["interrupted"] = json!(true);
        receipt
    }

    /// Steps back until the user is done. What was planned before does not run.
    async fn give_way(&mut self, app: &AppHandle) {
        self.held = None;
        self.unsettled = None;
        self.quiet.clear();
        self.guard.screen_changed();
        self.batch.halt = Some(Halt::Interrupted);
        if self.stopped() {
            self.end = Some(End::Cancelled);
            return;
        }
        crate::pointer::let_go(false);
        crate::windows::set_control_phase(app, "paused", PAUSED_LABEL);
        let cancelled = self.cancelled.clone();
        let waited = takeover::until_idle(&move || cancelled.load(Ordering::Relaxed)).await;
        match waited {
            Waited::Idle => {
                crate::windows::set_control_phase(app, "working", "");
                self.resumed();
            }
            Waited::Cancelled => self.end = Some(End::Cancelled),
            Waited::StillBusy => self.end = Some(End::StillBusy),
        }
    }

    fn resumed(&mut self) {
        // The look that follows may fail. Without this the next call would
        // take the same takeover for a new one.
        self.taken = takeover::count();
        self.stale = true;
        self.interrupted = true;
        self.wants_look = true;
    }
}

/// Whether a call works on the user's screen.
pub fn is_action(call: &ToolCall) -> bool {
    touches(&call.name, &call.args)
}

fn last_action(calls: &[Value]) -> Option<usize> {
    calls.iter().rposition(|c| touches(&name_of(c), c))
}

// ------------------------------------------- acting while the model still writes

#[derive(Clone, Copy, PartialEq, Eq)]
enum Writing {
    Going,
    Done,
    Broken,
}

struct Line {
    calls: VecDeque<ToolCall>,
    /// A call came that the loop handles itself. It and all after it wait for
    /// the whole answer.
    held_back: bool,
    writing: Writing,
}

/// Hands the calls of an answer over while the model still writes it.
pub struct Queue {
    line: Mutex<Line>,
    wake: Notify,
    loop_only: &'static [&'static str],
}

impl Queue {
    pub fn new(loop_only: &'static [&'static str]) -> Self {
        Queue {
            line: Mutex::new(Line { calls: VecDeque::new(), held_back: false, writing: Writing::Going }),
            wake: Notify::new(),
            loop_only,
        }
    }

    /// A call is complete.
    pub fn offer(&self, call: &ToolCall) {
        let mut line = self.line.lock();
        if line.held_back || self.loop_only.contains(&call.name.as_str()) {
            line.held_back = true;
            return;
        }
        line.calls.push_back(call.clone());
        drop(line);
        self.wake.notify_one();
    }

    fn finish(&self, ok: bool) {
        self.line.lock().writing = if ok { Writing::Done } else { Writing::Broken };
        self.wake.notify_one();
    }

    /// The next call to run, or None once nothing may start early any more.
    async fn next(&self) -> Option<ToolCall> {
        loop {
            {
                let mut line = self.line.lock();
                if line.writing == Writing::Broken {
                    return None;
                }
                if let Some(call) = line.calls.pop_front() {
                    return Some(call);
                }
                if line.writing == Writing::Done {
                    return None;
                }
            }
            self.wake.notified().await;
        }
    }

    fn is_last(&self) -> bool {
        let line = self.line.lock();
        line.writing == Writing::Done && line.calls.is_empty() && !line.held_back
    }

    /// Calls that were complete but had not started when the answer broke off.
    fn left_over(&self) -> Vec<ToolCall> {
        self.line.lock().calls.drain(..).collect()
    }
}

/// Whatever runs the calls of a queue.
pub trait Hands: Send {
    fn run<'a>(&'a mut self, call: &'a ToolCall, last: &'a (dyn Fn() -> bool + Send + Sync)) -> BoxFuture<'a, Done>;
}

/// The real ones: a run on the user's screen.
pub struct OnScreen<'r> {
    pub run: &'r mut Run,
    pub app: &'r AppHandle,
    pub thread_id: Option<&'r str>,
    pub task_id: Option<&'r str>,
    /// Told about each call before it starts.
    pub starting: &'r mut (dyn FnMut(&ToolCall) + Send),
}

impl Hands for OnScreen<'_> {
    fn run<'a>(&'a mut self, call: &'a ToolCall, last: &'a (dyn Fn() -> bool + Send + Sync)) -> BoxFuture<'a, Done> {
        Box::pin(async move {
            (self.starting)(call);
            self.run.act(self.app, &as_value(call), self.thread_id, self.task_id, last).await
        })
    }
}

pub struct Ran {
    pub call: ToolCall,
    pub done: Done,
}

/// An answer of the model with the calls that already ran.
pub struct Answer {
    pub turn: ToolTurn,
    pub ran: Vec<Ran>,
    /// The stream failed after something ran. What did not run stays undone.
    pub broke: Option<String>,
}

/// Reads an answer and runs its calls side by side. The error means that nothing
/// ran, so another provider may get the same request.
pub async fn follow<S>(queue: &Queue, stream: S, said: &Mutex<String>, hands: &mut dyn Hands) -> Result<Answer, String>
where
    S: Future<Output = Result<ToolTurn, String>>,
{
    let writing = async {
        let result = stream.await;
        queue.finish(result.is_ok());
        result
    };
    let acting = async {
        let mut ran = Vec::new();
        while let Some(call) = queue.next().await {
            let done = hands.run(&call, &|| queue.is_last()).await;
            ran.push(Ran { call, done });
        }
        ran
    };
    let (result, ran) = tokio::join!(writing, acting);
    match result {
        Ok(turn) => Ok(Answer { turn, ran, broke: None }),
        Err(error) if ran.is_empty() => Err(error),
        Err(error) => {
            let mut calls: Vec<ToolCall> = ran.iter().map(|r| r.call.clone()).collect();
            calls.extend(queue.left_over());
            let text = said.lock().clone();
            Ok(Answer { turn: ToolTurn { text, calls, carry: None }, ran, broke: Some(error) })
        }
    }
}

/// What is left to do with each call of a complete answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// Ran already, at this place in `ran`.
    Ran(usize),
    /// Its turn is now.
    Now,
    /// Never runs, for this reason.
    Never(&'static str),
}

/// `late_ok` names the calls that may still run after calls behind them.
pub fn due(calls: &[ToolCall], ran: &[Ran], broke: bool, late_ok: &[&str]) -> Vec<Due> {
    let mut used = vec![false; ran.len()];
    let mut out: Vec<Due> = calls
        .iter()
        .map(|call| {
            let at = ran.iter().enumerate().position(|(i, r)| !used[i] && r.call.id == call.id && r.call.name == call.name);
            match at {
                Some(i) => {
                    used[i] = true;
                    Due::Ran(i)
                }
                None => Due::Now,
            }
        })
        .collect();
    let last_ran = out.iter().rposition(|d| matches!(d, Due::Ran(_)));
    for (i, due) in out.iter_mut().enumerate() {
        if *due != Due::Now {
            continue;
        }
        if broke {
            *due = Due::Never(BROKE_OFF);
        } else if last_ran.is_some_and(|last| i < last) && !late_ok.contains(&calls[i].name.as_str()) {
            *due = Due::Never(OUT_OF_ORDER);
        }
    }
    out
}

/// The arguments of a model's call in the form the tools take.
pub fn as_value(call: &ToolCall) -> Value {
    let mut args = call.args.as_object().cloned().unwrap_or_default();
    args.insert("tool".into(), json!(call.name));
    Value::Object(args)
}

pub fn not_run(tool: &str, reason: &str) -> Value {
    skipped(tool, reason)
}

// ------------------------------------------------------------------ the history

/// One answer and its results. Providers reject a history in which a call has no
/// result, so calls that never got one are reported as not run.
pub fn answer_messages(turn: &ToolTurn, mut results: Vec<Option<String>>) -> Vec<Value> {
    let calls = &turn.calls;
    results.resize(calls.len(), None);
    let mut out = vec![llm::assistant_tool_message(turn)];
    out.extend(calls.iter().zip(results).map(|(call, result)| {
        let content = result.unwrap_or_else(|| skipped(&call.name, STOPPED).to_string());
        llm::tool_result_message(&call.id, &content)
    }));
    out
}

const LOOK_MARK: &str = "[Look at the screen]";
const TABLE_MARK: &str = "[Interactive Elements on Screen (";
const CLOSEUP: &str = "Close-up around your pointer. To hit something in it exactly, pass `closeup:true` and x and y as 0..1 fractions of this close-up.";
const LAST_LOOK: &str = "[The look before the newest one, only to compare what changed. Its ids and positions no longer count.]";
const OLD_LOOK: &str = "[An earlier look at the screen was here. Its ids and positions no longer count.]";
const OLD_TABLE: &str = "[An earlier list of controls was here. Its ids no longer count.]";
const OLD_IMAGE: &str = "[An earlier screenshot was here.]";

/// The text that goes with a screenshot. The words in the list heading also pick
/// the tools of the next request, so they stay.
pub fn look_text(intro: &str, look: &Look) -> String {
    let obs = &look.obs;
    let mut text = String::from(LOOK_MARK);
    if look.interrupted {
        text.push_str(&format!(" {}", INTERRUPTED));
    }
    text.push_str(&format!(" {}", intro));
    text.push_str(&look.news);
    if !(obs.window_title.is_empty() && obs.process.is_empty()) {
        text.push_str(&format!(" Front window: \"{}\" ({}).", obs.window_title, obs.process));
    }
    if !obs.browser_url.is_empty() {
        text.push_str(&format!(" Active browser URL: {}.", obs.browser_url));
    }
    if !look.layout.is_empty() {
        text.push_str(&format!("\n[UI layout bounds (0..1, Pip excluded):\n{}]", look.layout));
    }
    if !obs.elements_table.is_empty() {
        text.push('\n');
        text.push_str(&table_text(&obs.elements_table));
    }
    text
}

pub fn table_text(table: &str) -> String {
    format!(
        "{}Set-of-Mark #id badges match the screenshot; pass id:N to click, move, type, or scroll, or call zoom on small unlabeled icons):\n{}]",
        TABLE_MARK, table
    )
}

pub fn look_message(intro: &str, look: &Look) -> Value {
    let mut parts = vec![
        json!({ "type": "text", "text": look_text(intro, look) }),
        json!({ "type": "image_url", "image_url": { "url": look.obs.image_data_url } }),
    ];
    if let Some(closeup) = &look.obs.closeup {
        parts.push(json!({ "type": "text", "text": CLOSEUP }));
        parts.push(json!({ "type": "image_url", "image_url": { "url": closeup.image_data_url } }));
    }
    json!({ "role": "user", "content": parts })
}

fn is_image(part: &Value) -> bool {
    part.get("type").and_then(Value::as_str) == Some("image_url")
}

pub fn has_image(message: &Value) -> bool {
    message.get("content").and_then(Value::as_array).is_some_and(|parts| parts.iter().any(is_image))
}

fn cut_table(text: &mut String) {
    if let Some(at) = text.find(TABLE_MARK) {
        text.truncate(at);
        text.push_str(OLD_TABLE);
    }
}

/// Keeps the two newest screenshots, so the model can compare them, and the newest
/// list of controls. Older ones cost tokens and tempt the model to use ids that
/// mean something else by now.
pub fn forget_old_looks(messages: &mut [Value]) {
    let (mut images_seen, mut table_seen) = (0, false);
    for message in messages.iter_mut().rev() {
        let role = message.get("role").and_then(Value::as_str).unwrap_or("");
        if role != "user" && role != "tool" {
            continue;
        }
        let Some(content) = message.get_mut("content") else { continue };
        let texts: Vec<&str> = match content {
            Value::String(text) => vec![text.as_str()],
            Value::Array(parts) => parts.iter().filter_map(|p| p.get("text").and_then(Value::as_str)).collect(),
            _ => continue,
        };
        let is_look = texts.iter().any(|t| t.starts_with(LOOK_MARK));
        let has_table = is_look || texts.iter().any(|t| t.contains(TABLE_MARK));
        if is_look && table_seen {
            let picture = content.as_array().and_then(|parts| parts.iter().find(|p| is_image(p))).cloned();
            *content = match picture.filter(|_| images_seen == 1) {
                Some(picture) => json!([{ "type": "text", "text": LAST_LOOK }, picture]),
                None => json!(OLD_LOOK),
            };
            images_seen += 1;
            continue;
        }
        if has_table && table_seen {
            match content {
                Value::String(text) => cut_table(text),
                Value::Array(parts) => {
                    for part in parts.iter_mut() {
                        if let Some(Value::String(text)) = part.get_mut("text") {
                            cut_table(text);
                        }
                    }
                }
                _ => {}
            }
        }
        table_seen |= has_table;
        if let Value::Array(parts) = content {
            if parts.iter().any(is_image) {
                if images_seen > 1 {
                    parts.retain(|p| !is_image(p) && !p.get("text").and_then(Value::as_str).is_some_and(|t| t.starts_with("Frame ")));
                    parts.push(json!({ "type": "text", "text": OLD_IMAGE }));
                }
                images_seen += 1;
            }
        }
    }
}

fn plain_text(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(parts)) => parts.iter().filter_map(|p| p.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

/// The same history without pictures, for a model that cannot see.
pub fn without_images(messages: &[Value]) -> Vec<Value> {
    messages
        .iter()
        .map(|m| {
            if !has_image(m) {
                return m.clone();
            }
            let mut plain = m.clone();
            plain["content"] = json!(plain_text(m.get("content")));
            plain
        })
        .collect()
}

/// The history without tool calls, for models and requests that have none.
pub fn plain_talk(messages: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut say = |role: &str, text: String| {
        if text.trim().is_empty() {
            return;
        }
        if let Some(last) = out.last_mut().filter(|m| m["role"] == role && role != "system") {
            let joined = format!("{}\n{}", last["content"].as_str().unwrap_or(""), text);
            last["content"] = json!(joined);
            return;
        }
        out.push(json!({ "role": role, "content": text }));
    };
    for m in messages {
        let text = plain_text(m.get("content"));
        match m.get("role").and_then(Value::as_str).unwrap_or("user") {
            "assistant" => {
                say("assistant", text);
                for call in m.get("tool_calls").and_then(Value::as_array).into_iter().flatten() {
                    let part = |at: &str| call.pointer(at).and_then(Value::as_str).unwrap_or("").chars().take(300).collect::<String>();
                    say("assistant", format!("[You called {} {}]", part("/function/name"), part("/function/arguments")));
                }
            }
            "tool" => say("user", format!("[Result: {}]", text.chars().take(600).collect::<String>())),
            "system" => say("system", text),
            _ => say("user", text),
        }
    }
    out
}

/// The history as plain talk, for one last answer without any tools.
pub fn last_request(messages: &[Value], end: &str) -> Vec<Value> {
    let mut out = plain_talk(messages);
    let ask = format!(
        "[The run ended: {} You have no tools now, so do not write tool calls. Tell the user in two or three plain sentences what you tried, what happened, and what they can do or tell you so it works. Do not claim that anything is done unless a result above shows it.]",
        end
    );
    match out.last_mut().filter(|m| m["role"] == "user") {
        Some(last) => last["content"] = json!(format!("{}\n{}", last["content"].as_str().unwrap_or(""), ask)),
        None => out.push(json!({ "role": "user", "content": ask })),
    }
    out
}

/// What the model says about its own work when it stops.
#[derive(Debug, PartialEq)]
pub enum Verdict<'t> {
    /// Finished, with a better answer for the user if there is one.
    Done(&'t str),
    /// Only the user can go on, with the question if it was not asked yet.
    Ask(&'t str),
    Unfinished,
}

/// Asks for proof before a run may end. The answer starts with a fixed word, so
/// it can be read in any language.
pub fn check_note(request: &str) -> String {
    format!(
        "[System: Check before you stop. The user asked: \"{}\". Compare that with this newest screenshot and the results above, not with what you meant to do.\n\
         - Something is missing, or not visible: make the next tool call now. A greyed-out button needs an earlier step first; find it and do it.\n\
         - Everything is done and you can see it: answer with the word DONE. Your last message stays as the answer; add the right one after DONE only if it was wrong.\n\
         - Only the user can go on (paying, deleting, sending, a password, a real choice): answer with the word ASK, and the question if you have not asked it yet.\n\
         \"I cannot\" and \"please do it yourself\" are neither.]",
        request
    )
}

pub fn verdict(text: &str) -> Verdict<'_> {
    let text = text.trim_start_matches(|c: char| !c.is_alphanumeric());
    let end = text.find(|c: char| !c.is_alphanumeric()).unwrap_or(text.len());
    let rest = text[end..].trim_start_matches(|c: char| c.is_whitespace() || ".:*!,-\u{2013}\u{2014}]\"".contains(c)).trim_end();
    match &text[..end] {
        "DONE" => Verdict::Done(rest),
        "ASK" => Verdict::Ask(rest),
        _ => Verdict::Unfinished,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(id: &str, name: &str) -> ToolCall {
        ToolCall { id: id.into(), name: name.into(), args: json!({}) }
    }

    fn ran(id: &str, name: &str) -> Ran {
        Ran { call: call(id, name), done: Done::only(json!({ "tool": name, "ok": true })) }
    }

    fn seen(changed: bool, share: f32, settled: bool) -> Seen {
        Seen { changed, share, waited_ms: 300, settled }
    }

    #[test]
    fn a_big_change_holds_back_ids_and_positions_only() {
        let mut batch = Batch::default();
        batch.note_change(After::Press, &seen(true, 0.03, true));
        assert_eq!(batch.keeps_out("click", &json!({ "id": 3 })), None);
        batch.note_change(After::Press, &seen(true, 0.05, true));
        for (tool, args) in [
            ("click", json!({ "id": 3 })),
            ("click", json!({ "x": 0.5, "y": 0.5 })),
            ("move", json!({ "id": 3 })),
            ("type", json!({ "id": 3, "text": "a" })),
            ("scroll", json!({ "x": 0.2, "y": 0.2, "amount": -3 })),
            ("drag", json!({ "fromX": 0.1, "fromY": 0.1, "toX": 0.2, "toY": 0.2 })),
        ] {
            assert_eq!(batch.keeps_out(tool, &args), Some(CHANGED), "{}", tool);
        }
        for (tool, args) in [
            ("ui_click", json!({ "name": "Save" })),
            ("click_text", json!({ "text": "Save" })),
            ("type", json!({ "text": "a" })),
            ("key", json!({ "keys": "enter" })),
            ("scroll", json!({ "amount": -3 })),
            ("web_fetch", json!({ "url": "https://example.com" })),
        ] {
            assert_eq!(batch.keeps_out(tool, &args), None, "{}", tool);
        }
    }

    #[test]
    fn typing_does_not_follow_a_click_that_was_left_out() {
        let mut batch = Batch { changed: true, ..Batch::default() };
        let click = json!({ "id": 5 });
        let reason = batch.keeps_out("click", &click).unwrap();
        let receipt = batch.leave_out("click", &click, reason);
        assert_eq!((receipt["ok"].as_bool(), receipt["skipped"].as_bool()), (Some(false), Some(true)));
        assert_eq!(batch.keeps_out("type", &json!({ "text": "secret" })), Some(FOCUS_UNKNOWN));
        assert_eq!(batch.keeps_out("key", &json!({ "keys": "enter" })), Some(FOCUS_UNKNOWN));
        assert_eq!(batch.keeps_out("ui_click", &json!({ "name": "Save" })), None);
    }

    #[test]
    fn a_failed_refused_or_declined_action_ends_the_batch() {
        for (tool, receipt) in [
            ("click", json!({ "ok": false, "error": "gone" })),
            ("run", json!({ "ok": false, "refused": true })),
            ("key", json!({ "ok": false, "refused": true, "declined": true })),
            ("browser", json!({ "ok": false, "refused": true })),
        ] {
            let mut batch = Batch::default();
            batch.note(tool, &json!({}), &receipt);
            assert_eq!(batch.keeps_out("ui_click", &json!({ "name": "OK" })), Some(FAILED_BEFORE), "{}", tool);
            assert_eq!(batch.keeps_out("write", &json!({})), Some(FAILED_BEFORE), "{}", tool);
            assert_eq!(batch.keeps_out("screen", &json!({})), None, "{}", tool);
        }
    }

    #[test]
    fn a_failed_read_does_not_hold_back_the_others() {
        let mut batch = Batch::default();
        batch.note("web_fetch", &json!({}), &json!({ "ok": false, "error": "404" }));
        assert_eq!(batch.keeps_out("web_fetch", &json!({ "url": "b" })), None);
    }

    #[test]
    fn an_interruption_ends_the_batch_and_marks_every_later_call() {
        let mut batch = Batch::default();
        batch.note("type", &json!({ "text": "a" }), &json!({ "ok": false, "interrupted": true }));
        for tool in ["key", "screen", "web_fetch"] {
            let reason = batch.keeps_out(tool, &json!({})).unwrap();
            let receipt = batch.leave_out(tool, &json!({}), reason);
            assert_eq!(receipt["error"], INTERRUPTED);
            assert_eq!((receipt["interrupted"].as_bool(), receipt["skipped"].as_bool()), (Some(true), Some(true)));
        }
    }

    #[test]
    fn a_new_look_in_the_batch_makes_old_ids_useless() {
        let batch = Batch { renumbered: true, ..Batch::default() };
        assert_eq!(batch.keeps_out("click", &json!({ "id": 2 })), Some(RENUMBERED));
        assert_eq!(batch.keeps_out("click", &json!({ "x": 0.1, "y": 0.1 })), None);
    }

    #[test]
    fn blind_actions_are_limited_and_reads_are_not() {
        let batch = Batch { actions: MAX_BLIND, ..Batch::default() };
        assert_eq!(batch.keeps_out("key", &json!({ "keys": "tab" })), Some(TOO_MANY));
        assert_eq!(batch.keeps_out("read", &json!({ "path": "a" })), None);
    }

    #[test]
    fn a_page_without_a_picture_counts_as_changed() {
        let mut batch = Batch::default();
        batch.note_change(After::Press, &seen(true, 0.0, true));
        assert!(!batch.changed);
        batch.note_change(After::Page, &seen(false, 0.0, true));
        assert!(!batch.changed);
        batch.note_change(After::Page, &seen(true, 0.0, true));
        assert!(batch.changed);
    }

    #[test]
    fn a_stopped_run_answers_every_call() {
        let flag = Arc::new(AtomicBool::new(false));
        let mut run = Run::chat(flag.clone());
        assert!(run.keeps_out(&json!({ "tool": "click", "id": 1 })).is_none());
        flag.store(true, Ordering::Relaxed);
        for tool in ["click", "read"] {
            assert_eq!(run.keeps_out(&json!({ "tool": tool })).unwrap()["error"], STOPPED);
        }
        run.renew();
        assert_eq!(run.ended(), Some(&End::Cancelled));
    }

    #[test]
    fn more_from_the_user_lets_a_stuck_run_go_on() {
        let mut run = Run::job(Arc::new(AtomicBool::new(false)));
        run.end = Some(End::Stuck("nothing works".into()));
        assert_eq!(run.keeps_out(&json!({ "tool": "read" })).unwrap()["error"], "nothing works");
        run.renew();
        assert!(run.ended().is_none());
        assert!(run.keeps_out(&json!({ "tool": "read" })).is_none());
    }

    #[test]
    fn the_last_action_is_found_behind_reads() {
        let calls = [json!({ "tool": "click" }), json!({ "tool": "key" }), json!({ "tool": "read" })];
        assert_eq!(last_action(&calls), Some(1));
        assert_eq!(last_action(&calls[2..]), None);
    }

    #[test]
    fn the_note_names_the_action() {
        assert!(no_change_note("click", &json!({ "id": 5 })).starts_with("No visible screen change after clicking #5. Verify"));
        assert!(no_change_note("key", &json!({ "keys": "enter" })).contains("after pressing enter."));
    }

    #[tokio::test]
    async fn a_chat_turn_goes_before_a_job_that_waits_longer() {
        let screen = tokio::sync::Mutex::new(());
        let chats = AtomicUsize::new(0);
        let order = Mutex::new(Vec::new());
        let first = screen.lock().await;
        let job = async {
            let _held = take_screen(&screen, &chats, false).await;
            order.lock().push("job");
        };
        let chat = async {
            let _held = take_screen(&screen, &chats, true).await;
            order.lock().push("chat");
        };
        let release = async {
            while chats.load(Ordering::SeqCst) == 0 {
                tokio::task::yield_now().await;
            }
            drop(first);
        };
        // The job is in the queue before the chat turn starts.
        tokio::pin!(job);
        assert!(futures_util::poll!(&mut job).is_pending());
        tokio::join!(job, chat, release);
        assert_eq!(*order.lock(), ["chat", "job"]);
        assert_eq!(chats.load(Ordering::SeqCst), 0);
    }

    async fn until_logged(log: &Mutex<Vec<String>>, entry: &str) {
        while !log.lock().iter().any(|e| e == entry) {
            tokio::task::yield_now().await;
        }
    }

    /// Notes when each call starts and ends. One call may wait for an entry.
    struct Fake<'a> {
        log: &'a Mutex<Vec<String>>,
        slow: Option<(&'static str, &'static str)>,
    }
    impl Hands for Fake<'_> {
        fn run<'a>(&'a mut self, call: &'a ToolCall, last: &'a (dyn Fn() -> bool + Send + Sync)) -> BoxFuture<'a, Done> {
            Box::pin(async move {
                self.log.lock().push(format!("{} starts", call.id));
                match self.slow {
                    Some((id, entry)) if id == call.id => until_logged(self.log, entry).await,
                    _ => tokio::task::yield_now().await,
                }
                self.log.lock().push(format!("{} ends{}", call.id, if last() { ", last" } else { "" }));
                Done::only(json!({ "ok": true }))
            })
        }
    }

    #[tokio::test]
    async fn calls_start_while_the_answer_is_written_one_at_a_time_and_in_order() {
        let log = Mutex::new(Vec::new());
        let queue = Queue::new(&["screen"]);
        let said = Mutex::new(String::new());
        let stream = async {
            queue.offer(&call("a", "click"));
            queue.offer(&call("b", "key"));
            until_logged(&log, "b starts").await;
            log.lock().push("written".to_string());
            Ok(ToolTurn { text: "x".into(), calls: vec![call("a", "click"), call("b", "key")], carry: None })
        };
        let answer = follow(&queue, stream, &said, &mut Fake { log: &log, slow: Some(("b", "written")) }).await.unwrap();
        assert_eq!(*log.lock(), ["a starts", "a ends", "b starts", "written", "b ends, last"]);
        assert_eq!(due(&answer.turn.calls, &answer.ran, false, &[]), [Due::Ran(0), Due::Ran(1)]);
    }

    #[tokio::test]
    async fn a_call_of_the_loop_holds_back_everything_after_it() {
        let log = Mutex::new(Vec::new());
        let queue = Queue::new(&["screen"]);
        let said = Mutex::new(String::new());
        let calls = vec![call("a", "click"), call("b", "screen"), call("c", "click")];
        let stream = async {
            calls.iter().for_each(|c| queue.offer(c));
            Ok(ToolTurn { text: String::new(), calls: calls.clone(), carry: None })
        };
        let answer = follow(&queue, stream, &said, &mut Fake { log: &log, slow: None }).await.unwrap();
        // More follows, so the first click is not the last call either.
        assert_eq!(*log.lock(), ["a starts", "a ends"]);
        assert_eq!(due(&answer.turn.calls, &answer.ran, false, &["screen"]), [Due::Ran(0), Due::Now, Due::Now]);
    }

    #[tokio::test]
    async fn a_broken_answer_keeps_what_ran_and_starts_nothing_more() {
        let log = Mutex::new(Vec::new());
        let queue = Queue::new(&[]);
        let said = Mutex::new("Opening it".to_string());
        let stream = async {
            queue.offer(&call("a", "open"));
            queue.offer(&call("b", "key"));
            until_logged(&log, "a starts").await;
            log.lock().push("broken".to_string());
            Err("connection reset".to_string())
        };
        let answer = follow(&queue, stream, &said, &mut Fake { log: &log, slow: Some(("a", "broken")) }).await.unwrap();
        assert_eq!(*log.lock(), ["a starts", "broken", "a ends"]);
        assert_eq!(answer.broke.as_deref(), Some("connection reset"));
        assert_eq!(answer.turn.text, "Opening it");
        assert_eq!(due(&answer.turn.calls, &answer.ran, true, &["key"]), [Due::Ran(0), Due::Never(BROKE_OFF)]);
    }

    #[tokio::test]
    async fn a_failure_before_any_call_may_go_to_another_provider() {
        let log = Mutex::new(Vec::new());
        let queue = Queue::new(&[]);
        let said = Mutex::new(String::new());
        let result = follow(&queue, async { Err("503".to_string()) }, &said, &mut Fake { log: &log, slow: None }).await;
        assert_eq!(result.err().as_deref(), Some("503"));
        assert!(log.lock().is_empty());
    }

    #[test]
    fn a_call_that_was_readable_too_late_does_not_run_after_later_ones() {
        let calls = [call("a", "type"), call("b", "windows"), call("c", "key"), call("d", "key")];
        let list = due(&calls, &[ran("c", "key")], false, &["windows"]);
        assert_eq!(list, [Due::Never(OUT_OF_ORDER), Due::Now, Due::Ran(0), Due::Now]);
    }

    #[test]
    fn equal_ids_are_matched_one_by_one() {
        let calls = [call("x", "key"), call("x", "key")];
        assert_eq!(due(&calls, &[ran("x", "key"), ran("x", "key")], false, &[]), [Due::Ran(0), Due::Ran(1)]);
        assert_eq!(due(&calls, &[ran("x", "key")], false, &[]), [Due::Ran(0), Due::Now]);
    }

    #[test]
    fn after_a_stop_every_call_still_has_exactly_one_result() {
        let calls = [call("a", "click"), call("b", "type"), call("c", "screen")];
        let turn = ToolTurn { text: "On it".into(), calls: calls.to_vec(), carry: None };
        let messages = answer_messages(&turn, vec![Some("done".into())]);
        assert_eq!(messages.len(), 4);
        assert_eq!(messages[0]["tool_calls"].as_array().unwrap().len(), 3);
        for (call, message) in calls.iter().zip(&messages[1..]) {
            assert_eq!((message["role"].as_str(), message["tool_call_id"].as_str()), (Some("tool"), Some(call.id.as_str())));
        }
        assert_eq!(messages[1]["content"], "done");
        assert!(messages[3]["content"].as_str().unwrap().contains(STOPPED));
    }

    fn look(title: &str, table: &str) -> Look {
        Look {
            obs: SomObservation {
                image_data_url: format!("data:image/jpeg;base64,{}", title),
                img_w: 10,
                img_h: 10,
                window_title: title.into(),
                process: "app".into(),
                browser_url: String::new(),
                elements_table: table.into(),
                words: Vec::new(),
                closeup: None,
            },
            layout: String::new(),
            interrupted: false,
            news: String::new(),
        }
    }

    #[test]
    fn only_the_newest_looks_stay_in_the_history() {
        let mut convo = vec![
            json!({ "role": "system", "content": format!("Read {}x)", TABLE_MARK) }),
            json!({ "role": "user", "content": [
                { "type": "text", "text": format!("Click save\n{}", table_text("#1 Save")) },
                { "type": "image_url", "image_url": { "url": "first" } }
            ]}),
            json!({ "role": "tool", "tool_call_id": "a", "content": format!("shot {}pass id:N)]:\n#2 Old", TABLE_MARK) }),
            look_message("After your actions.", &look("One", "#1 One")),
            look_message("After your actions.", &look("Two", "#1 Two")),
        ];
        forget_old_looks(&mut convo);
        assert!(convo[0]["content"].as_str().unwrap().contains(TABLE_MARK));
        assert_eq!(convo[1]["content"][0]["text"], format!("Click save\n{}", OLD_TABLE));
        assert_eq!(convo[1]["content"][1]["text"], OLD_IMAGE);
        assert_eq!(convo[2]["content"], format!("shot {}", OLD_TABLE));
        assert_eq!(convo[3]["content"][0]["text"], LAST_LOOK);
        assert!(convo[4]["content"][0]["text"].as_str().unwrap().contains("#1 Two"));
        assert!(is_image(&convo[4]["content"][1]));
        let once = convo.clone();
        forget_old_looks(&mut convo);
        assert_eq!(convo, once);
    }

    #[test]
    fn a_newer_picture_without_a_list_leaves_the_list() {
        let mut convo = vec![
            look_message("Now.", &look("One", "#1 One")),
            crate::game::image_message(&["zoomed".into()], "Zoom"),
        ];
        forget_old_looks(&mut convo);
        assert!(convo[0]["content"][0]["text"].as_str().unwrap().contains("#1 One"));
        assert!(has_image(&convo[0]), "two pictures stay");
        convo.push(crate::game::image_message(&["closer".into()], "Zoom"));
        forget_old_looks(&mut convo);
        assert!(convo[0]["content"][0]["text"].as_str().unwrap().contains("#1 One"));
        assert_eq!(convo[0]["content"][1]["text"], OLD_IMAGE);
        assert!(convo[1]["content"].as_array().unwrap().iter().any(is_image));
    }

    #[test]
    fn the_last_request_has_no_calls_and_no_pictures() {
        let mut convo = vec![json!({ "role": "system", "content": "You are pip." }), json!({ "role": "user", "content": "Save it" })];
        let turn = ToolTurn { calls: vec![call("a", "click")], ..Default::default() };
        convo.extend(answer_messages(&turn, vec![Some("{\"ok\":true}".into())]));
        convo.push(look_message("Now.", &look("One", "#1 One")));
        let plain = last_request(&convo, "Nothing changes.");
        let roles: Vec<&str> = plain.iter().filter_map(|m| m["role"].as_str()).collect();
        assert_eq!(roles, ["system", "user", "assistant", "user"]);
        assert!(plain.iter().all(|m| m["content"].is_string() && m.get("tool_calls").is_none()));
        assert!(plain[3]["content"].as_str().unwrap().contains("Nothing changes."));
    }

    #[test]
    fn the_model_can_compare_two_looks() {
        let mut convo: Vec<Value> = ["A", "B", "C"].iter().map(|n| look_message("Now.", &look(n, "#1 Go"))).collect();
        forget_old_looks(&mut convo);
        assert_eq!(convo[0]["content"], OLD_LOOK);
        assert_eq!(convo[1]["content"][0]["text"], LAST_LOOK);
        assert!(has_image(&convo[1]) && has_image(&convo[2]));
        convo.push(look_message("Now.", &look("D", "#1 Go")));
        forget_old_looks(&mut convo);
        assert_eq!(convo.iter().filter(|m| has_image(m)).count(), 2);
        assert_eq!(convo[2]["content"][0]["text"], LAST_LOOK);
    }

    #[test]
    fn a_run_ends_only_on_a_clear_word() {
        assert_eq!(verdict("DONE"), Verdict::Done(""));
        assert_eq!(verdict("**DONE.** The file is saved."), Verdict::Done("The file is saved."));
        assert_eq!(verdict("ASK: Which account?"), Verdict::Ask("Which account?"));
        for text in ["", "The button is disabled, please press it yourself.", "Done!", "Dugme je sivo.", "ASKING"] {
            assert_eq!(verdict(text), Verdict::Unfinished, "{text}");
        }
    }

    #[test]
    fn only_an_unnamed_target_is_held_back() {
        let ask = "open the map";
        assert!(leaves_unasked(ask, "open", &json!({ "target": "Google Maps" })));
        assert!(leaves_unasked(ask, "browser", &json!({ "action": "open", "url": "https://maps.google.com" })));
        assert!(!leaves_unasked(ask, "browser", &json!({ "action": "tabs" })));
        assert!(!leaves_unasked(ask, "click", &json!({ "x": 0.5, "y": 0.5 })));
        assert!(!leaves_unasked("open youtube", "open", &json!({ "target": "YouTube" })));
    }

    #[test]
    fn a_look_after_a_takeover_says_so() {
        let mut after = look("One", "");
        assert!(!look_text("Now.", &after).contains(INTERRUPTED));
        after.interrupted = true;
        assert!(look_text("Now.", &after).contains(INTERRUPTED));
    }

    #[test]
    fn stale_screen_blocks_focus_calls_only_after_the_run_used_the_screen() {
        let cases = [
            // Not stale: nothing is held back.
            (false, false, "click", json!({ "id": 3 }), false),
            (false, true, "type", json!({ "text": "hi" }), false),
            (false, true, "key", json!({ "keys": "enter" }), false),
            // Fresh run after another run: direct focus commands still run, old ids do not.
            (true, false, "scroll", json!({ "amount": -3 }), false),
            (true, false, "type", json!({ "text": "hello" }), false),
            (true, false, "key", json!({ "keys": "ctrl+z" }), false),
            (true, false, "open", json!({ "target": "Notepad" }), false),
            (true, false, "click", json!({ "id": 3 }), true),
            (true, false, "click", json!({ "x": 0.5, "y": 0.5 }), true),
            // Run that already acted or looked: focus and position calls wait for a new look.
            (true, true, "type", json!({ "text": "hello" }), true),
            (true, true, "key", json!({ "keys": "enter" }), true),
            (true, true, "scroll", json!({ "amount": -3 }), true),
            (true, true, "rewrite", json!({ "paste": true }), true),
            (true, true, "click", json!({ "id": 3 }), true),
            (true, true, "open", json!({ "target": "Notepad" }), false),
            (true, true, "focus", json!({ "app": "Notepad" }), false),
            (true, true, "ui_click", json!({ "name": "Save", "app": "Notepad" }), false),
        ];
        for (stale, knew_screen, tool, args, blocked) in cases {
            assert_eq!(
                stale_keeps_out(stale, knew_screen, tool, &args),
                blocked,
                "stale={stale} knew={knew_screen} {tool} {args}"
            );
        }
        assert!(OTHER_RUN.contains("focus"));
    }

    #[test]
    fn takeover_pauses_only_after_the_run_has_acted() {
        for (acted, before, now, pause) in [
            (false, 5, 5, false),
            (false, 5, 6, false),
            (true, 5, 5, false),
            (true, 5, 6, true),
        ] {
            assert_eq!(should_give_way(acted, before, now), pause, "acted={acted} {before}->{now}");
        }
    }

    #[test]
    fn only_screen_calls_hold_the_screen_lock() {
        for (tool, args, needed) in [
            ("click", json!({ "id": 1 }), true),
            ("type", json!({ "text": "a" }), true),
            ("open", json!({ "target": "code" }), true),
            ("screen", json!({}), true),
            ("ui_list", json!({}), true),
            ("rewrite", json!({ "paste": true }), true),
            ("rewrite", json!({ "source": "selection" }), true),
            ("rewrite", json!({ "paste": false }), false),
            ("run", json!({ "cmd": "npm install" }), false),
            ("web_fetch", json!({ "url": "https://example.com" }), false),
            ("search_web", json!({ "query": "rust" }), false),
            ("read", json!({ "path": "a.txt" }), false),
            ("write", json!({ "path": "a.txt", "content": "x" }), false),
            ("browser", json!({ "action": "observe" }), false),
            ("wait", json!({ "seconds": 1 }), false),
        ] {
            assert_eq!(needs_screen(tool, &args), needed, "{tool} {args}");
        }
    }

    #[tokio::test]
    async fn releasing_the_screen_lets_another_run_mark_it_stale() {
        let mut run = Run::job(Arc::new(AtomicBool::new(false)));
        assert!(run.hold().await);
        assert!(run.held.is_some());
        run.acted = true;
        run.used_screen();
        run.stale = false;
        run.release_screen().await;
        assert!(run.held.is_none());

        // Another run uses the screen while this run executes a long non-screen call.
        USES.fetch_add(1, Ordering::SeqCst);
        assert!(run.hold().await);
        assert!(run.stale);
        assert!(stale_keeps_out(run.stale, run.acted || run.looked, "type", &json!({ "text": "hi" })));
        run.release_screen().await;
    }

    #[test]
    fn paused_chip_label_does_not_repeat_paused() {
        assert!(!PAUSED_LABEL.to_lowercase().contains("paused"));
    }

    #[test]
    fn an_offset_becomes_a_place() {
        let at = (0.5, 0.4);
        let go = |tool: &str, args: Value| from_offset(args, tool, at);
        assert_eq!(go("move", json!({ "dx": 0.25 })), Ok(json!({ "x": 0.75, "y": 0.4 })));
        assert_eq!(go("move", json!({ "dx": 0.9, "dy": -0.9 })), Ok(json!({ "x": 1.0, "y": 0.0 })));
        assert_eq!(go("move", json!({ "x": 0.1, "y": 0.2, "dx": 0.25 })), Ok(json!({ "x": 0.1, "y": 0.2 })));
        assert_eq!(go("drag", json!({ "dx": -0.25 })), Ok(json!({ "fromX": 0.5, "fromY": 0.4, "toX": 0.25, "toY": 0.4 })));
        assert_eq!(go("drag", json!({ "fromX": 0.25, "fromY": 0.5, "dy": 0.25 })), Ok(json!({ "fromX": 0.25, "fromY": 0.5, "toX": 0.25, "toY": 0.75 })));
        assert_eq!(go("click", json!({ "dx": 0.25 })), Ok(json!({ "dx": 0.25 })));
        for bad in [json!({ "dx": 200 }), json!({ "dx": "left" }), json!({ "fromX": 300, "dx": 0.1 }), json!({ "fromId": 3, "dx": 0.1 })] {
            assert_eq!(go("drag", bad), Err(NO_OFFSET));
        }
    }

    #[test]
    fn a_place_in_the_closeup_is_a_place_on_the_screen() {
        let area = Some([0.5, 0.25, 0.25, 0.25]);
        let placed = on_screen(&json!({ "tool": "click", "x": 0.5, "y": 1.0, "closeup": true }), area).unwrap();
        assert_eq!(placed, json!({ "tool": "click", "x": 0.625, "y": 0.5 }));
        let plain = json!({ "tool": "click", "x": 0.5, "y": 1.0 });
        assert_eq!(on_screen(&plain, area).unwrap(), plain);
        assert!(on_screen(&json!({ "tool": "click", "x": 0.5, "y": 0.5, "closeup": true }), None).is_err());
        assert!(on_screen(&json!({ "tool": "click", "x": 700, "y": 0.5, "closeup": true }), area).is_err());
    }
}
