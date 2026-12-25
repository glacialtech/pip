//! The question before a risky action: a small pill on the companion overlay that
//! the user answers with a click, Escape, or a whole "yes" or "no" in the chat.
//!
//! The rules follow Freefall's confirm pill (MIT License, Copyright (c) 2026
//! Freefall contributors, https://github.com/walidboulanouar/freefall): a "no"
//! always counts, a "yes" only when it is surely the user's, and silence is a no.

use crate::policy::{self, Decision, Kind, Review, Target};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const LIFE: Duration = Duration::from_secs(15);
/// Hovering holds the countdown, but a pointer left on the pill must not keep a run
/// waiting forever.
const LONGEST: Duration = Duration::from_secs(60);
/// Input that was already on its way when the pill appeared cannot approve it.
const SETTLE: Duration = Duration::from_millis(500);
/// A yes this soon after pip's own click or key may be pip's.
const OWN_INPUT_MS: u64 = 1_000;
/// The hand that pressed the button still moves the mouse a little.
const EXCUSED_MS: u64 = 1_500;

type Area = (f64, f64, f64, f64);
/// Kind and app. The app comes from the screen, never from the model's arguments.
type Family = (Kind, String);

struct Pending {
    id: u64,
    /// The chat or job that asked.
    run: String,
    family: Family,
    summary: String,
    payload: Value,
    can_allow_all: bool,
    opened: Instant,
    /// When the page first drew it. The overlay may still be loading before that.
    shown: Option<Instant>,
    deadline: Instant,
    held_since: Option<Instant>,
    answer: Option<bool>,
    all: bool,
}

impl Pending {
    fn left(&self, now: Instant) -> Duration {
        let own = self.deadline.saturating_duration_since(self.held_since.unwrap_or(now));
        own.min((self.opened + LONGEST).saturating_duration_since(now))
    }

    fn is_open(&self, now: Instant) -> bool {
        self.answer.is_none() && !self.left(now).is_zero()
    }

    fn state(&self, now: Instant) -> Value {
        let mut payload = self.payload.clone();
        payload["timeoutMs"] = json!(self.left(now).as_millis() as u64);
        payload["longestMs"] = json!((self.opened + LONGEST).saturating_duration_since(now).as_millis() as u64);
        payload["held"] = json!(self.held_since.is_some());
        payload
    }
}

#[derive(Debug, PartialEq)]
enum Asked {
    Ask(u64),
    /// Covered by "Allow for this task".
    Allowed,
    /// The user already said no to exactly this.
    Refused,
    Busy,
}

#[derive(Debug, PartialEq)]
enum Status {
    Waiting,
    Yes,
    No,
    Nobody,
    /// The user started a new request.
    Gone,
}

/// What the user said within one request. A chat and a job never share this.
#[derive(Default)]
struct Answers {
    asked: Vec<Family>,
    allowed: Vec<Family>,
    refused: Vec<(Family, String)>,
}

#[derive(Default)]
struct Reviews {
    last_id: u64,
    pending: Option<Pending>,
    runs: HashMap<String, Answers>,
    area: Option<Area>,
    takes_clicks: bool,
}

impl Reviews {
    fn ask(&mut self, run: &str, review: &Review, app: &str, spot: Option<(f64, f64)>, now: Instant) -> Asked {
        let display_app = app.trim();
        let family = (review.kind, display_app.to_lowercase());
        let every_time = review.every_time || review.kind == Kind::Pay;
        let answers = self.runs.entry(run.to_string()).or_default();
        if answers.refused.iter().any(|(f, s)| *f == family && *s == review.summary.to_lowercase()) {
            return Asked::Refused;
        }
        if !every_time && answers.allowed.contains(&family) {
            return Asked::Allowed;
        }
        if self.pending.is_some() {
            return Asked::Busy;
        }
        let can_allow_all = !every_time && !family.1.is_empty() && answers.asked.contains(&family);
        if !every_time {
            answers.asked.push(family.clone());
        }
        self.last_id += 1;
        let mut payload = json!({
            "id": self.last_id,
            "open": true,
            "summary": review.summary,
            "kind": review.kind.as_str(),
            "app": display_app,
            "allowAll": can_allow_all,
            "timeoutMs": LIFE.as_millis() as u64,
            "totalMs": LIFE.as_millis() as u64,
            "longestMs": LONGEST.as_millis() as u64,
        });
        if let Some((x, y)) = spot {
            payload["x"] = json!(x);
            payload["y"] = json!(y);
        }
        self.area = None;
        self.pending = Some(Pending {
            id: self.last_id,
            run: run.to_string(),
            family,
            summary: review.summary.clone(),
            payload,
            can_allow_all,
            opened: now,
            shown: None,
            deadline: now + LIFE,
            held_since: None,
            answer: None,
            all: false,
        });
        Asked::Ask(self.last_id)
    }

    fn open(&self, now: Instant) -> Option<&Pending> {
        self.pending.as_ref().filter(|p| p.is_open(now))
    }

    fn answer(&mut self, id: u64, yes: bool, all: bool, own_input: bool, now: Instant) -> bool {
        let Some(p) = self.pending.as_mut().filter(|p| p.id == id) else {
            return false;
        };
        if yes {
            let since = now.saturating_duration_since(p.shown.unwrap_or(p.opened));
            if !p.is_open(now) || own_input || since < SETTLE {
                return false;
            }
        } else if p.answer == Some(false) {
            return false;
        }
        // A no still wins over a yes that nobody has acted on yet.
        p.answer = Some(yes);
        p.all = yes && all && p.can_allow_all;
        self.area = None;
        true
    }

    fn answer_in_words(&mut self, run: &str, text: &str, own_input: bool, now: Instant) -> Option<bool> {
        let p = self.open(now).filter(|p| p.run == run)?;
        let (id, yes) = (p.id, words(text, p.family.0)?);
        self.answer(id, yes, false, own_input, now).then_some(yes)
    }

    fn hover(&mut self, id: u64, on: bool, now: Instant) {
        let Some(p) = self.pending.as_mut().filter(|p| p.id == id && p.is_open(now)) else {
            return;
        };
        if on {
            p.held_since.get_or_insert(now);
        } else if let Some(since) = p.held_since.take() {
            p.deadline += now.saturating_duration_since(since);
        }
    }

    fn place(&mut self, area: Option<Area>, now: Instant) {
        self.area = area.filter(|&(x, y, w, h)| {
            self.open(now).is_some() && [x, y, w, h].iter().all(|v| v.is_finite()) && w > 0.0 && h > 0.0
        });
        if self.area.is_some() {
            if let Some(p) = self.pending.as_mut() {
                p.shown.get_or_insert(now);
            }
        }
    }

    fn on_pill(&self, x: f64, y: f64, now: Instant) -> bool {
        self.open(now).is_some()
            && self.area.is_some_and(|(left, top, w, h)| x >= left && x < left + w && y >= top && y < top + h)
    }

    /// What the run waiting for this question should do. An answer is written down
    /// here, so it counts for the rest of the request.
    fn status(&mut self, id: u64, now: Instant) -> Status {
        let Some(p) = self.pending.as_ref().filter(|p| p.id == id) else {
            return Status::Gone;
        };
        let answers = self.runs.entry(p.run.clone()).or_default();
        match p.answer {
            Some(true) => {
                if p.all && !answers.allowed.contains(&p.family) {
                    answers.allowed.push(p.family.clone());
                }
                Status::Yes
            }
            None if p.is_open(now) => Status::Waiting,
            other => {
                answers.refused.push((p.family.clone(), p.summary.to_lowercase()));
                if other.is_some() { Status::No } else { Status::Nobody }
            }
        }
    }

    fn new_request(&mut self, run: &str) {
        self.runs.remove(run);
        if self.pending.as_ref().is_some_and(|p| p.run == run) {
            self.pending = None;
            self.area = None;
        }
    }

    fn new_words(&mut self, run: &str) {
        if let Some(answers) = self.runs.get_mut(run) {
            answers.refused.clear();
        }
    }
}

static REVIEWS: Lazy<Mutex<Reviews>> = Lazy::new(|| Mutex::new(Reviews::default()));

/// Reads a whole message as yes or no. Anything longer is a new instruction, not an
/// answer. People leave out Bosnian letters, so "moze" is "može".
fn words(text: &str, kind: Kind) -> Option<bool> {
    let plain: String = text
        .to_lowercase()
        .chars()
        .filter(|c| *c != '\u{30c}')
        .map(|c| match c {
            'š' => 's',
            'ž' => 'z',
            '’' => '\'',
            c => c,
        })
        .collect();
    let plain = plain.trim_matches(|c: char| c.is_whitespace() || matches!(c, '.' | '!' | ','));
    match plain {
        "yes" | "y" | "yeah" | "yep" | "yup" | "yes please" | "ok" | "okay" | "sure" | "go ahead" | "do it"
        | "da" | "da moze" | "moze" | "vazi" | "u redu" | "uredu" => Some(true),
        "no" | "n" | "nope" | "no thanks" | "don't" | "dont" | "cancel" | "stop" | "ne" | "ne hvala" | "nemoj"
        | "odustani" | "otkazi" | "stani" => Some(false),
        "send" | "send it" | "posalji" if kind == Kind::Send => Some(true),
        _ => None,
    }
}

/// True while a question is on screen.
pub fn is_open() -> bool {
    REVIEWS.lock().open(Instant::now()).is_some()
}

/// Escape answers no. True when a question was open.
pub fn escape() -> bool {
    let mut state = REVIEWS.lock();
    let Some(id) = state.pending.as_ref().map(|p| p.id) else {
        return false;
    };
    state.answer(id, false, false, false, Instant::now())
}

/// The answer from the pill. A yes that may not be the user's is ignored and the
/// question stays open.
pub fn answer(id: u64, yes: bool, all: bool) -> bool {
    let own = crate::takeover::own_button_within(OWN_INPUT_MS);
    let taken = REVIEWS.lock().answer(id, yes, all, own, Instant::now());
    if taken && yes {
        crate::takeover::excuse_moves(EXCUSED_MS);
    }
    taken
}

/// Answers the open question when the whole message is a yes or a no. It counts only
/// in the chat that asked: elsewhere "yes" answers something else.
pub fn answer_in_words(run: &str, text: &str) -> Option<bool> {
    let own = crate::takeover::own_button_within(OWN_INPUT_MS);
    let answer = REVIEWS.lock().answer_in_words(run, text, own, Instant::now());
    if answer == Some(true) {
        crate::takeover::excuse_moves(EXCUSED_MS);
    }
    answer
}

/// The user asked this chat for something new, or the job is over: its open question
/// ends unanswered, and what was allowed or refused before no longer counts.
pub fn new_request(run: &str) {
    REVIEWS.lock().new_request(run);
}

/// The user added something to the running request. They may have changed their mind
/// about a refused action, so it can be asked again. Allowances stay.
pub fn new_words(run: &str) {
    REVIEWS.lock().new_words(run);
}

/// The open question, for a companion page that loaded after it was asked.
pub fn current() -> Option<Value> {
    let now = Instant::now();
    REVIEWS.lock().open(now).map(|p| p.state(now))
}

/// The pointer is on the pill or has left it. Returns the question with the time it
/// has left, so the page never counts on its own clock.
pub fn hover(id: u64, on: bool) -> Option<Value> {
    REVIEWS.lock().hover(id, on, Instant::now());
    current()
}

/// Where the pill is drawn, in CSS pixels of the overlay, or None.
pub fn set_area(app: &AppHandle, area: Option<Area>) {
    let mut state = REVIEWS.lock();
    state.place(area, Instant::now());
    if state.area.is_none() {
        let_clicks_through(app, &mut state, true);
    }
}

/// Runtime's pointer loop calls this on every tick, so only the pill takes clicks
/// and the rest of the overlay never does.
pub fn cursor(app: &AppHandle, x: f64, y: f64) {
    let mut state = REVIEWS.lock();
    let on_pill = state.on_pill(x, y, Instant::now());
    if on_pill || state.takes_clicks {
        let_clicks_through(app, &mut state, !on_pill);
    }
}

/// Takes the locked state, so a late tick cannot leave the overlay catching clicks
/// after the question closed.
fn let_clicks_through(app: &AppHandle, state: &mut Reviews, through: bool) {
    state.takes_clicks = !through;
    if let Some(win) = app.get_webview_window("companion") {
        crate::windows::set_click_through(&win, through);
    }
}

/// Closes the question on every way out, also when the caller drops the future.
struct Closing<'a> {
    app: &'a AppHandle,
    id: u64,
}

impl Drop for Closing<'_> {
    fn drop(&mut self) {
        {
            let mut state = REVIEWS.lock();
            if state.pending.as_ref().is_some_and(|p| p.id == self.id) {
                state.pending = None;
                state.area = None;
            }
            if state.pending.is_none() {
                let_clicks_through(self.app, &mut state, true);
            }
        }
        let _ = self.app.emit_to("companion", "review:state", json!({ "id": self.id, "open": false }));
        crate::windows::set_control_phase(self.app, "working", "");
        crate::runtime::stop_esc_watch_if_idle(self.app);
    }
}

fn said_no(summary: &str) -> String {
    format!(
        "The user did not approve this: {}. Do not try another way to do it. Tell them it is ready and waiting for their OK, or continue with other parts of the task.",
        summary
    )
}

fn nobody_answered(summary: &str) -> String {
    format!(
        "Nobody answered in time, so this was not done: {}. Do not try another way to do it. Tell the user it is ready and waiting for their OK, or continue with other parts of the task.",
        summary
    )
}

fn declined(tool: &str, why: String) -> Value {
    json!({ "tool": tool, "ok": false, "error": why, "result": why, "refused": true, "declined": true })
}

fn stopped(tool: &str) -> Value {
    crate::tools::tool_failure(tool, "Stopped by the user.".into())
}

/// A pixel as a share of the monitor, or None when it lies on another one.
fn share_of(at: (i32, i32), pos: (i32, i32), size: (u32, u32)) -> Option<(f64, f64)> {
    let x = (at.0 as f64 - pos.0 as f64) / size.0 as f64;
    let y = (at.1 as f64 - pos.1 as f64) / size.1 as f64;
    ((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)).then_some((x, y))
}

fn spot_on_overlay(app: &AppHandle, at: (i32, i32)) -> Option<(f64, f64)> {
    let mon = app.primary_monitor().ok().flatten()?;
    let (pos, size) = (mon.position(), mon.size());
    share_of(at, (pos.x, pos.y), (size.width, size.height))
}

/// Readable app or site name for "Allow for this task". For browsers this is the
/// site from the window title, never the browser itself.
fn app_name(review: &Review, target: Option<&Target>) -> String {
    if !review.app.trim().is_empty() {
        return review.app.trim().to_string();
    }
    let Some(t) = target else {
        return String::new();
    };
    let proc = t.process.trim();
    if proc.is_empty() || crate::desktop::is_browser_process_name(proc) {
        return policy::site_from_title(&t.window);
    }
    let base = proc.strip_suffix(".exe").or_else(|| proc.strip_suffix(".EXE")).unwrap_or(proc);
    match base.to_lowercase().as_str() {
        "" => String::new(),
        "applicationframehost" => policy::site_from_title(&t.window),
        "olk" | "outlook" => "Outlook".into(),
        "ms-teams" | "teams" => "Teams".into(),
        "whatsapp" | "whatsapp.root" => "WhatsApp".into(),
        "discord" | "discordptb" | "discordcanary" => "Discord".into(),
        "winword" => "Word".into(),
        "excel" => "Excel".into(),
        "powerpnt" => "PowerPoint".into(),
        "slack" => "Slack".into(),
        "telegram" => "Telegram".into(),
        "thunderbird" => "Thunderbird".into(),
        "explorer" => "Explorer".into(),
        _ => {
            if base.chars().all(|c| !c.is_uppercase()) {
                let mut chars = base.chars();
                chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
            } else {
                base.to_string()
            }
        }
    }
}

/// Asks the user when the policy wants it. `Ok(false)`: nothing to ask. `Ok(true)`:
/// asked and allowed, so time has passed and the caller must look at the target
/// again. `Err` is the finished tool result. `run` is the chat or job that acts.
#[allow(clippy::too_many_arguments)]
pub async fn clear(
    app: &AppHandle,
    run: &str,
    tool: &str,
    args: &Value,
    target: Option<&Target>,
    cfg: &Value,
    at: Option<(i32, i32)>,
    cancelled: &(dyn Fn() -> bool + Send + Sync),
) -> Result<bool, Value> {
    let review = match policy::decide(tool, args, target, cfg) {
        Decision::Allow => return Ok(false),
        Decision::Review(review) => review,
        Decision::Refuse(why) => {
            return Err(json!({ "tool": tool, "ok": false, "error": why, "result": why, "refused": true }))
        }
    };
    if cancelled() {
        return Err(stopped(tool));
    }
    let scope = app_name(&review, target);
    let spot = at.and_then(|at| spot_on_overlay(app, at));
    let asked = REVIEWS.lock().ask(run, &review, &scope, spot, Instant::now());
    let id = match asked {
        Asked::Ask(id) => id,
        Asked::Allowed => return Ok(false),
        Asked::Refused => return Err(declined(tool, said_no(&review.summary))),
        Asked::Busy => {
            return Err(crate::tools::tool_failure(
                tool,
                "Another action is waiting for the user's answer. Try this again after it.".into(),
            ))
        }
    };
    let _closing = Closing { app, id };
    crate::windows::show_overlay(app);
    // A background job may have made the open chat window click-through before asking;
    // give it its clicks back while the question waits.
    if app.try_state::<crate::state::AppState>().map(|s| s.runtime.lock().island_open).unwrap_or(false) {
        if let Some(home) = app.get_webview_window("home") {
            crate::windows::set_click_through(&home, false);
        }
    }
    if app.get_webview_window("companion").is_none() {
        return Err(declined(tool, format!("The question to the user could not be shown, so this was not done: {}.", review.summary)));
    }
    crate::runtime::start_esc_watch(app);
    crate::windows::set_control_phase(app, "waiting", "Waiting for you");
    if let Some((x, y)) = at {
        crate::windows::show_act(app, x, y, None, 0, "review");
    }
    if let Some(question) = current() {
        let _ = app.emit_to("companion", "review:state", question);
    }
    loop {
        if cancelled() {
            return Err(stopped(tool));
        }
        let status = REVIEWS.lock().status(id, Instant::now());
        match status {
            Status::Waiting => tokio::time::sleep(Duration::from_millis(40)).await,
            Status::Yes => return Ok(true),
            Status::No => return Err(declined(tool, said_no(&review.summary))),
            Status::Nobody => return Err(declined(tool, nobody_answered(&review.summary))),
            Status::Gone => {
                return Err(declined(
                    tool,
                    format!("The user sent a new message instead of answering, so this was not done: {}.", review.summary),
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LATER: Duration = Duration::from_secs(1);
    const CHAT: &str = "chat";

    fn review(kind: Kind, summary: &str) -> Review {
        Review { kind, summary: summary.into(), app: String::new(), every_time: kind == Kind::Pay }
    }

    /// Asks and returns the question's id.
    fn ask(s: &mut Reviews, kind: Kind, summary: &str, app: &str, now: Instant) -> u64 {
        match s.ask(CHAT, &review(kind, summary), app, None, now) {
            Asked::Ask(id) => id,
            other => panic!("expected a question, got {other:?}"),
        }
    }

    fn close(s: &mut Reviews, id: u64, yes: bool, all: bool, now: Instant) -> Status {
        assert!(s.answer(id, yes, all, false, now));
        let status = s.status(id, now);
        s.pending = None;
        status
    }

    fn may_allow_all(s: &Reviews) -> bool {
        s.pending.as_ref().unwrap().payload["allowAll"].as_bool().unwrap()
    }

    #[test]
    fn silence_for_fifteen_seconds_is_a_no() {
        let (mut s, t) = (Reviews::default(), Instant::now());
        let id = ask(&mut s, Kind::Send, "Send it", "mail", t);
        assert_eq!(s.status(id, t + Duration::from_millis(14_900)), Status::Waiting);
        assert!(!s.answer(id, true, false, false, t + LIFE));
        assert_eq!(s.status(id, t + LIFE), Status::Nobody);
        s.pending = None;
        assert_eq!(s.ask(CHAT, &review(Kind::Send, "Send it"), "mail", None, t + LIFE), Asked::Refused);
        assert!(nobody_answered("Send it").starts_with("Nobody answered"));
    }

    #[test]
    fn hovering_holds_the_countdown_up_to_a_minute() {
        let (mut s, t) = (Reviews::default(), Instant::now());
        let sec = Duration::from_secs;
        let id = ask(&mut s, Kind::Send, "Send it", "mail", t);
        s.hover(id, true, t + sec(5));
        s.hover(id, true, t + sec(9));
        assert_eq!(s.pending.as_ref().unwrap().left(t + sec(30)), sec(10));
        s.hover(id, false, t + sec(30));
        assert_eq!(s.pending.as_ref().unwrap().left(t + sec(31)), sec(9));
        s.hover(id, true, t + sec(32));
        assert_eq!(s.status(id, t + sec(59)), Status::Waiting);
        assert_eq!(s.status(id, t + sec(60)), Status::Nobody);
    }

    #[test]
    fn a_hover_for_another_question_or_after_the_end_changes_nothing() {
        let (mut s, t) = (Reviews::default(), Instant::now());
        let id = ask(&mut s, Kind::Send, "Send it", "mail", t);
        s.hover(id + 1, true, t);
        assert!(s.pending.as_ref().unwrap().held_since.is_none());
        s.hover(id, true, t + LIFE);
        assert_eq!(s.status(id, t + LIFE), Status::Nobody);
    }

    #[test]
    fn a_yes_needs_half_a_second_and_the_users_own_hand() {
        let (mut s, t) = (Reviews::default(), Instant::now());
        let id = ask(&mut s, Kind::Delete, "Delete it", "files", t);
        assert!(!s.answer(id, true, false, false, t + Duration::from_millis(499)));
        assert!(!s.answer(id, true, false, true, t + LATER));
        // The overlay drew it late, so the half second starts there.
        s.place(Some((10.0, 10.0, 300.0, 44.0)), t + LATER);
        assert!(!s.answer(id, true, false, false, t + LATER + Duration::from_millis(400)));
        assert_eq!(s.status(id, t + LATER), Status::Waiting);
        assert!(s.answer(id, true, false, false, t + LATER + SETTLE));
        assert_eq!(s.status(id, t + LATER + SETTLE), Status::Yes);
    }

    #[test]
    fn a_no_always_counts() {
        let (mut s, t) = (Reviews::default(), Instant::now());
        let id = ask(&mut s, Kind::Delete, "Delete it", "files", t);
        assert!(!s.answer(id + 1, false, false, false, t));
        assert!(s.answer(id, false, true, true, t));
        assert!(!s.answer(id, true, true, false, t + LATER));
        assert_eq!(s.status(id, t + LATER), Status::No);

        let mut s = Reviews::default();
        let id = ask(&mut s, Kind::Delete, "Delete it", "files", t);
        assert!(s.answer(id, true, false, false, t + LATER));
        assert!(s.answer(id, false, false, false, t + LATER));
        assert_eq!(s.status(id, t + LATER), Status::No);
    }

    #[test]
    fn a_refused_action_is_not_asked_again_until_the_next_request() {
        let (mut s, t) = (Reviews::default(), Instant::now());
        let id = ask(&mut s, Kind::Delete, "Press \"Delete\"", "Files.exe", t);
        assert_eq!(close(&mut s, id, false, false, t), Status::No);
        assert_eq!(s.ask(CHAT, &review(Kind::Delete, "Press \"delete\""), "files.exe", None, t), Asked::Refused);
        // Something else in the same app is a new question.
        let id = ask(&mut s, Kind::Delete, "Press \"Empty trash\"", "files.exe", t);
        assert_eq!(close(&mut s, id, false, false, t), Status::No);
        s.new_request(CHAT);
        ask(&mut s, Kind::Delete, "Press \"Delete\"", "files.exe", t);
    }

    #[test]
    fn allow_for_this_task_comes_with_the_second_question_and_ends_with_the_request() {
        let (mut s, t) = (Reviews::default(), Instant::now());
        let later = t + LATER;
        let id = ask(&mut s, Kind::Send, "Send \"a\"", "mail", t);
        assert!(!may_allow_all(&s));
        // The page cannot take an allowance that was not offered.
        assert_eq!(close(&mut s, id, true, true, later), Status::Yes);
        ask(&mut s, Kind::Send, "Send \"b\"", "chat", t);
        assert!(!may_allow_all(&s));
        s.pending = None;
        ask(&mut s, Kind::Delete, "Delete \"b\"", "mail", t);
        assert!(!may_allow_all(&s));
        s.pending = None;
        let id = ask(&mut s, Kind::Send, "Send \"b\"", "mail", t);
        assert!(may_allow_all(&s));
        assert_eq!(close(&mut s, id, true, true, later), Status::Yes);
        assert_eq!(s.ask(CHAT, &review(Kind::Send, "Send \"c\""), "mail", None, t), Asked::Allowed);
        s.new_request(CHAT);
        ask(&mut s, Kind::Send, "Send \"c\"", "mail", t);
        assert!(!may_allow_all(&s));
    }

    #[test]
    fn a_chat_and_a_job_do_not_share_answers() {
        let (mut s, t) = (Reviews::default(), Instant::now());
        for n in 0..2 {
            let id = ask(&mut s, Kind::Send, &format!("Send {n}"), "mail", t);
            assert_eq!(close(&mut s, id, true, true, t + LATER), Status::Yes);
        }
        assert_eq!(s.ask(CHAT, &review(Kind::Send, "Send 3"), "mail", None, t), Asked::Allowed);
        assert!(matches!(s.ask("job", &review(Kind::Send, "Send 3"), "mail", None, t), Asked::Ask(_)));
        assert!(!may_allow_all(&s));
        // A "yes" in the chat is not about the job, and a new message there leaves its question open.
        assert_eq!(s.answer_in_words(CHAT, "yes", false, t + LATER), None);
        s.new_request(CHAT);
        assert!(s.open(t + LATER).is_some());
        assert_eq!(s.answer_in_words("job", "yes", false, t + LATER), Some(true));
    }

    #[test]
    fn an_addition_lets_a_refused_action_be_asked_again_and_keeps_allowances() {
        let (mut s, t) = (Reviews::default(), Instant::now());
        for n in 0..2 {
            let id = ask(&mut s, Kind::Send, &format!("Send {n}"), "mail", t);
            close(&mut s, id, true, true, t + LATER);
        }
        let id = ask(&mut s, Kind::Delete, "Delete it", "files", t);
        assert_eq!(close(&mut s, id, false, false, t), Status::No);
        s.new_words(CHAT);
        assert_eq!(s.ask(CHAT, &review(Kind::Send, "Send 3"), "mail", None, t), Asked::Allowed);
        ask(&mut s, Kind::Delete, "Delete it", "files", t);
    }

    #[test]
    fn payments_and_unknown_apps_are_asked_every_time() {
        for (kind, app) in [(Kind::Pay, "shop"), (Kind::Send, "")] {
            let (mut s, t) = (Reviews::default(), Instant::now());
            for n in 0..3 {
                let id = ask(&mut s, kind, &format!("Order {n}"), app, t);
                assert!(!may_allow_all(&s));
                assert_eq!(close(&mut s, id, true, true, t + LATER), Status::Yes);
            }
        }
    }

    #[test]
    fn one_question_at_a_time_and_a_new_request_ends_it() {
        let (mut s, t) = (Reviews::default(), Instant::now());
        let id = ask(&mut s, Kind::Send, "Send it", "mail", t);
        assert_eq!(s.ask(CHAT, &review(Kind::Close, "Close it"), "mail", None, t), Asked::Busy);
        s.new_request(CHAT);
        assert_eq!(s.status(id, t), Status::Gone);
        assert!(!s.answer(id, true, false, false, t + LATER));
        assert!(ask(&mut s, Kind::Send, "Send it", "mail", t) > id);
    }

    #[test]
    fn only_a_whole_message_is_an_answer() {
        for yes in ["yes", " Yes. ", "OK!", "da", "Da.", "može", "Moz\u{30c}e", "moze", "go ahead"] {
            assert_eq!(words(yes, Kind::Delete), Some(true), "{yes}");
        }
        for no in ["no", "Ne", "nemoj", "NEMOJ!", "don’t", "otkaži", "stop", "cancel"] {
            assert_eq!(words(no, Kind::Pay), Some(false), "{no}");
        }
        for text in [
            "", "yes?", "yes, and send it to everyone", "yesterday", "da li je poslano", "ne znam", "nemoj još, promijeni naslov",
            "not now please", "može sutra",
        ] {
            assert_eq!(words(text, Kind::Send), None, "{text}");
        }
        assert_eq!(words("Pošalji", Kind::Send), Some(true));
        assert_eq!(words("posalji", Kind::Send), Some(true));
        assert_eq!(words("pošalji", Kind::Delete), None);
        assert_eq!(words("send it", Kind::Pay), None);
    }

    #[test]
    fn words_answer_only_an_open_question_and_follow_the_same_rules() {
        let (mut s, t) = (Reviews::default(), Instant::now());
        assert_eq!(s.answer_in_words(CHAT, "da", false, t), None);
        let id = ask(&mut s, Kind::Send, "Send it", "mail", t);
        assert_eq!(s.answer_in_words(CHAT, "da", false, t), None);
        assert_eq!(s.answer_in_words(CHAT, "da", true, t + LATER), None);
        assert_eq!(s.answer_in_words(CHAT, "da, ali kasnije", false, t + LATER), None);
        assert_eq!(s.answer_in_words(CHAT, "Pošalji", false, t + LATER), Some(true));
        assert_eq!(s.status(id, t + LATER), Status::Yes);
        s.pending = None;
        ask(&mut s, Kind::Send, "Send that", "mail", t);
        assert_eq!(s.answer_in_words(CHAT, "ne", true, t), Some(false));
    }

    #[test]
    fn only_the_pill_takes_clicks_and_only_while_the_question_is_open() {
        let (mut s, t) = (Reviews::default(), Instant::now());
        s.place(Some((100.0, 100.0, 300.0, 44.0)), t);
        assert!(!s.on_pill(120.0, 120.0, t));
        let id = ask(&mut s, Kind::Send, "Send it", "mail", t);
        s.place(Some((f64::NAN, 0.0, 10.0, 10.0)), t);
        assert!(s.area.is_none() && s.pending.as_ref().unwrap().shown.is_none());
        s.place(Some((100.0, 100.0, 300.0, 44.0)), t);
        assert!(s.on_pill(100.0, 143.0, t));
        assert!(!s.on_pill(99.0, 120.0, t) && !s.on_pill(400.0, 120.0, t) && !s.on_pill(120.0, 144.0, t));
        assert!(!s.on_pill(120.0, 120.0, t + LIFE));
        assert!(s.answer(id, false, false, false, t));
        assert!(!s.on_pill(120.0, 120.0, t));
    }

    #[test]
    fn the_page_gets_the_spot_and_the_time_left() {
        assert_eq!(share_of((960, 540), (0, 0), (1920, 1080)), Some((0.5, 0.5)));
        assert_eq!(share_of((-10, 540), (0, 0), (1920, 1080)), None);
        assert_eq!(share_of((10, 10), (0, 0), (0, 0)), None);
        let (mut s, t) = (Reviews::default(), Instant::now());
        s.ask(CHAT, &review(Kind::Pay, "Press \"Pay\""), "Shop", Some((0.25, 0.75)), t);
        let v = s.pending.as_ref().unwrap().state(t + Duration::from_secs(5));
        assert_eq!((v["x"].as_f64(), v["y"].as_f64()), (Some(0.25), Some(0.75)));
        assert_eq!(v["timeoutMs"], 10_000);
        assert_eq!(v["longestMs"], 55_000);
        assert_eq!((v["kind"].as_str(), v["app"].as_str(), v["held"].as_bool()), (Some("pay"), Some("Shop"), Some(false)));
        s.pending = None;
        s.ask(CHAT, &review(Kind::Send, "Send it"), "mail", None, t);
        assert!(s.pending.as_ref().unwrap().payload.get("x").is_none());
    }

    #[test]
    fn a_declined_result_tells_the_model_to_leave_it_ready() {
        let v = declined("click", said_no("Press \"Pay\""));
        assert_eq!(
            v["error"],
            "The user did not approve this: Press \"Pay\". Do not try another way to do it. Tell them it is ready and waiting for their OK, or continue with other parts of the task."
        );
        assert_eq!((v["refused"].as_bool(), v["declined"].as_bool(), v["ok"].as_bool()), (Some(true), Some(true), Some(false)));
        assert!(stopped("click").get("declined").is_none());
    }

    #[test]
    fn browser_allowances_are_scoped_to_the_site_and_never_cover_every_time_actions() {
        let (mut s, t) = (Reviews::default(), Instant::now());
        let later = t + LATER;
        let gmail_target = Target {
            name: "Delete".into(),
            role: "Button".into(),
            process: "chrome.exe".into(),
            window: "Inbox (3) - me@x.com - Gmail - Google Chrome".into(),
            ..Default::default()
        };
        let facebook_target = Target {
            name: "Delete".into(),
            role: "Button".into(),
            process: "chrome.exe".into(),
            window: "Profile · Facebook - Google Chrome".into(),
            ..Default::default()
        };
        let untitled_chrome = Target {
            name: "Delete".into(),
            role: "Button".into(),
            process: "chrome.exe".into(),
            window: "Google Chrome".into(),
            ..Default::default()
        };

        let gmail_del = Review { kind: Kind::Delete, summary: "Press \"Delete\" in Chrome".into(), app: String::new(), every_time: false };
        let gmail_scope = app_name(&gmail_del, Some(&gmail_target));
        assert_eq!(gmail_scope, "Gmail");

        // First Gmail delete: no Allow-all yet. Second: Allow-all offered with readable "Gmail".
        let id = match s.ask(CHAT, &gmail_del, &gmail_scope, None, t) { Asked::Ask(id) => id, o => panic!("{o:?}") };
        assert!(!may_allow_all(&s));
        assert_eq!(s.pending.as_ref().unwrap().payload["app"], "Gmail");
        assert_eq!(close(&mut s, id, true, false, later), Status::Yes);

        let gmail_del2 = Review { summary: "Press \"Delete\" (2)".into(), ..gmail_del.clone() };
        let id = match s.ask(CHAT, &gmail_del2, &gmail_scope, None, t) { Asked::Ask(id) => id, o => panic!("{o:?}") };
        assert!(may_allow_all(&s));
        assert_eq!(close(&mut s, id, true, true, later), Status::Yes);

        // Third Gmail delete is allowed automatically.
        let gmail_del3 = Review { summary: "Press \"Delete\" (3)".into(), ..gmail_del.clone() };
        assert_eq!(s.ask(CHAT, &gmail_del3, &gmail_scope, None, t), Asked::Allowed);

        // Same Chrome process on Facebook still asks!
        let fb_scope = app_name(&gmail_del, Some(&facebook_target));
        assert_eq!(fb_scope, "Facebook");
        assert!(matches!(s.ask(CHAT, &gmail_del, &fb_scope, None, t), Asked::Ask(_)));
        assert!(!may_allow_all(&s));
        s.pending = None;

        // Browser with no site title gets no allowance even after repeated questions.
        let empty_scope = app_name(&gmail_del, Some(&untitled_chrome));
        assert_eq!(empty_scope, "");
        for n in 0..2 {
            let r = Review { summary: format!("Delete {n}"), ..gmail_del.clone() };
            let id = match s.ask(CHAT, &r, &empty_scope, None, t) { Asked::Ask(id) => id, o => panic!("{o:?}") };
            assert!(!may_allow_all(&s));
            assert_eq!(close(&mut s, id, true, true, later), Status::Yes);
        }

        // Losing an account in Gmail STILL asks despite the Gmail Delete allowance, and never offers allowAll.
        let lose_account = Review {
            kind: Kind::Delete,
            summary: "Press \"Delete my account\" in Chrome".into(),
            app: String::new(),
            every_time: true,
        };
        let id = match s.ask(CHAT, &lose_account, &gmail_scope, None, t) { Asked::Ask(id) => id, o => panic!("{o:?}") };
        assert!(!may_allow_all(&s));
        assert_eq!(close(&mut s, id, true, true, later), Status::Yes);
        assert!(matches!(s.ask(CHAT, &lose_account, &gmail_scope, None, t), Asked::Ask(_)));
        assert!(!may_allow_all(&s));
    }

    #[test]
    fn review_app_overrides_missing_target_for_tool_allowances() {
        let discord = Review { kind: Kind::Send, summary: "Send \"hi\" to Sam in Discord".into(), app: "Discord".into(), every_time: false };
        assert_eq!(app_name(&discord, None), "Discord");
        let cmd = Review { kind: Kind::Delete, summary: "Run \"del old.txt\"".into(), app: "commands".into(), every_time: false };
        assert_eq!(app_name(&cmd, None), "commands");
        let paired_browser = Target { name: "Delete".into(), role: "Button".into(), process: String::new(), window: "Primljeno (2) - Gmail".into(), ..Default::default() };
        let bare = Review { kind: Kind::Delete, summary: "Press \"Delete\"".into(), app: String::new(), every_time: false };
        assert_eq!(app_name(&bare, Some(&paired_browser)), "Gmail");
    }

    #[test]
    fn held_question_reports_remaining_longest_limit() {
        let (mut s, t) = (Reviews::default(), Instant::now());
        let sec = Duration::from_secs;
        let id = ask(&mut s, Kind::Send, "Send it", "Gmail", t);
        s.hover(id, true, t + sec(5));
        let v = s.pending.as_ref().unwrap().state(t + sec(30));
        assert_eq!(v["held"], true);
        assert_eq!(v["timeoutMs"], 10_000);
        assert_eq!(v["longestMs"], 30_000);
        let late = s.pending.as_ref().unwrap().state(t + sec(55));
        assert_eq!(late["timeoutMs"], 5_000);
        assert_eq!(late["longestMs"], 5_000);
    }
}
