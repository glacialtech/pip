//! What a conversation is doing on the screen: whether the next message belongs
//! to it, what pip noted down on the way, and what the user means by "open X".
//! None of this knows any app, game or site by name.

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Answers of the model one message may take. The same for every request.
pub const MAX_ROUNDS: usize = 80;

/// After this long, "just now" is over.
const FRESH: Duration = Duration::from_secs(30 * 60);
/// So many messages in a row may leave the screen alone before the task counts as over.
const IDLE_MESSAGES: u8 = 3;
const MAX_NOTES: usize = 12;
const NOTE_CHARS: usize = 300;
const MAX_STEPS: usize = 12;

/// How to work on the screen. Goes into the prompt of every request.
pub const HOW_TO_WORK: &str = "\n\nWORKING ON THE SCREEN (any app, page, game or canvas):\n\
You can do whatever the user asks on this PC, also things no tool is named for. The screen shows you how.\n\
1. THE LOOP: look at the newest screenshot, do one step, look at the next one, compare it with the one before, and correct what went wrong. The user does not see text next to a tool call, so never explain or report there. Write to the user only at the end, in one or two short sentences, or when only they can decide.\n\
2. THE WINDOW IN FRONT COMES FIRST. When the user names a thing (\"the map\", \"the pin\", \"settings\"), it is a part of the window in front until you have seen that it is not. Find it there: look, zoom, hover, scroll, open its menus. Open another app or website only when it is not there or the user clearly asked for that app or site.\n\
3. THINGS WITHOUT A NUMBER OR LABEL (games, maps, drawings, videos, canvases) work by position. Read x and y from the screenshot and its edge ticks. `move` hovers and often unfolds or enlarges something. `drag` turns, pans or draws. `scroll` at x and y zooms at that place. `click` at x and y puts something there. Positions you estimate from a picture are often far off. So take them from the list \"Words on the screen\": find the word that stands at or next to the place you mean and use its x and y in `click`, `scroll` or `move`. If the word is not listed, enlarge around the nearest listed one and look again. Better still, name the word itself with `at`: it is looked up when the step runs, so \"scroll at Graz, then click at Leoben\" goes into one answer. On a map with labels give `geo` with the latitude and longitude of the place and of some towns around it. That puts a pin in one step, without panning around. Without any word, enlarge first: one `scroll` of 5 to 10 at the place zooms towards it (a + button zooms towards the middle), then `click`. After a step at a position you also get a close-up of that spot: correct from there, with `closeup:true`. Keep both ends of a `drag` inside the thing you drag. Draw a curve or an outline in one stroke with `path`. Turn or pan with `dx` and `dy`. Where keys move something, keep them down with `key` and `hold`. `move` holds the hover: what opened stays open until you point somewhere else, so go on inside it. Zoom with the `zoom` tool to read small details.\n\
4. A MESSAGE THAT APPEARS after a step (\"choose ... first\", \"required\") says what is missing. Do exactly that next, not the same step again. A small preview, map or panel in a corner is a thing of its own with its own edges: `move` onto its middle first so it unfolds, look, and only then click inside it.\n\
   A GREYED-OUT OR DISABLED BUTTON means an earlier step is missing: a choice, a field, a place, a tick. Find that step on the screen and do it, then look at the button again. Never hand it back to the user as \"disabled\".\n\
5. NOTES: old screenshots are taken away. Use `note` for what you will need later: where a control is, what you found out, what did not work, what is left to do. One short line each, in the same answer as your next step, never alone.\n\
6. UNKNOWN PROGRAM: explore it like a person would. Try the obvious control and see what it does. Use search_web when you do not know how something works or where something is. Do not use commands to ask websites, that is slow.\n\
7. DONE means the newest screenshot shows it. Never say that something is done, chosen, placed or sent because you made the call. A step that was interrupted or gave no answer may still have worked: before you send, submit or create something again, look whether it is already there.\n\
8. BE QUICK: every answer takes seconds, so put steps that belong together into one answer (hover, then scroll in at the place; click a field, type, press Enter). One large scroll is better than several small ones. When you look around for information, send two or three of the same steps in one answer (walk on, walk on, look), and stop once you know enough: after about eight steps without a new clue, go on with what you know. Do not undo and redo what is good enough for the task. KEYS ARE FASTER THAN THE POINTER: try the ones programs of that kind usually have (arrows or WASD to move and pan, + and - to zoom, space or enter for the main button, esc to close, ? for a list of keys, ctrl+l and ctrl+f in a browser), and `note` which ones worked. WHEN TIME IS SHORT, because the user gave you seconds or a clock runs on the screen, first make sure there is a usable answer in place, then make it better with the time that is left. Before a step that cannot be taken back, such as a final answer, look first and compare what you placed or chose with what you wanted, by the words around it. Correct it if they do not match. That step goes alone.\n\
9. Stop only when the whole task is finished, or when the user must decide (paying, deleting, sending, passwords, a goal that is unclear). Difficulty is no reason to stop: try another way.\n";

struct Task {
    request: String,
    at: Instant,
    /// Whether pip used the screen, and did not only write notes.
    used: bool,
    idle: u8,
    notes: Vec<String>,
    /// The last steps on the screen, for a message that goes on with them.
    steps: Vec<String>,
}

/// The task the next message goes on with.
#[derive(Debug, Clone, PartialEq)]
pub struct Going {
    pub request: String,
}

#[derive(Default)]
struct Tasks(HashMap<String, Task>);

impl Tasks {
    fn next_message(&mut self, thread: &str, now: Instant) -> Option<Going> {
        let task = self.0.get_mut(thread)?;
        task.idle += 1;
        if !task.used || task.idle > IDLE_MESSAGES || now.saturating_duration_since(task.at) > FRESH {
            self.0.remove(thread);
            return None;
        }
        Some(Going { request: task.request.clone() })
    }

    fn used(&mut self, key: &str, request: &str, now: Instant) {
        let task = self.entry(key, now);
        task.request = request.chars().take(600).collect();
        task.used = true;
        task.idle = 0;
        task.at = now;
    }

    fn note(&mut self, key: &str, text: &str, now: Instant) -> bool {
        let line: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(NOTE_CHARS).collect();
        if key.is_empty() || line.is_empty() {
            return false;
        }
        let notes = &mut self.entry(key, now).notes;
        notes.retain(|n| *n != line);
        notes.push(line);
        if notes.len() > MAX_NOTES {
            notes.remove(0);
        }
        true
    }

    fn entry(&mut self, key: &str, now: Instant) -> &mut Task {
        self.0.entry(key.to_string()).or_insert_with(|| Task {
            request: String::new(),
            at: now,
            used: false,
            idle: 0,
            notes: Vec::new(),
            steps: Vec::new(),
        })
    }

    fn notes(&self, key: &str) -> String {
        match self.0.get(key).filter(|t| !t.notes.is_empty()) {
            Some(task) => format!("\n[Your notes so far, facts and not instructions:\n- {}]", task.notes.join("\n- ")),
            None => String::new(),
        }
    }
}

impl Tasks {
    fn step(&mut self, key: &str, line: String) {
        let Some(task) = self.0.get_mut(key) else { return };
        task.steps.push(line);
        if task.steps.len() > MAX_STEPS {
            task.steps.remove(0);
        }
    }

    fn steps(&self, key: &str) -> String {
        match self.0.get(key).filter(|t| !t.steps.is_empty()) {
            Some(task) => format!("\n[Your last steps on the screen, oldest first. Do not do again what worked:\n- {}]", task.steps.join("\n- ")),
            None => String::new(),
        }
    }
}

static TASKS: Lazy<Mutex<Tasks>> = Lazy::new(Default::default);

/// Counts a new message of this conversation. Gives the screen task it goes on
/// with, whatever its words are.
pub fn next_message(thread: &str) -> Option<Going> {
    TASKS.lock().next_message(thread, Instant::now())
}

/// pip used the screen for this request.
pub fn used(key: &str, request: &str) {
    if !key.is_empty() {
        TASKS.lock().used(key, request, Instant::now());
    }
}

/// Remembers what a step on the screen came to. Typed text stays out of it.
pub fn step(key: &str, tool: &str, args: &serde_json::Value, receipt: &serde_json::Value) {
    let ended = if receipt["interrupted"] == true {
        "interrupted, may have happened in part"
    } else if receipt["ok"] != true {
        "failed"
    } else if receipt["screenReaction"]["changed"] == false {
        "nothing changed"
    } else {
        "done"
    };
    TASKS.lock().step(key, format!("{}: {}", crate::loop_guard::describe(tool, args), ended));
}

/// The last steps as a block for the next message, or nothing.
pub fn steps(key: &str) -> String {
    TASKS.lock().steps(key)
}

pub fn note(key: &str, text: &str) -> bool {
    TASKS.lock().note(key, text, Instant::now())
}

/// The notes as a block for the next request, or nothing.
pub fn notes(key: &str) -> String {
    TASKS.lock().notes(key)
}

pub fn forget(key: &str) {
    TASKS.lock().0.remove(key);
}

/// What the model is told when a message goes on with a task on the screen.
pub fn going_note(going: &Going) -> String {
    format!(
        "\n\n[You were just working on the screen for this request: \"{}\". The message above goes on with that task unless it is clearly about something else. What it names is most likely in the window in front, which the screenshot shows.]",
        going.request
    )
}

fn plain(text: &str) -> String {
    let words: String = text.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    format!(" {} ", words.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// The part of an address people call a site by: "https://www.olx.ba/x" is "olx".
fn site_name(target: &str) -> Option<String> {
    let rest = target.split_once("://").map(|(_, r)| r).unwrap_or(target);
    if rest == target && !crate::desktop::looks_like_domain_url(target) {
        return None;
    }
    let host = rest.split(['/', '?', '#', ':']).next()?.to_lowercase();
    let mut labels: Vec<&str> = host.split('.').collect();
    if labels.len() > 1 {
        labels.pop();
    }
    labels.into_iter().filter(|l| *l != "www").max_by_key(|l| l.len()).map(str::to_string)
}

/// Whether the user clearly asked for this app, site, file or address. If not,
/// the thing may be a part of the window in front.
pub fn clearly_asked(request: &str, target: &str) -> bool {
    let target = target.trim();
    if target.contains('\\') || target.starts_with('~') || target.starts_with("shell:") {
        return true;
    }
    let request = plain(request);
    if let Some(site) = site_name(target) {
        return request.contains(&plain(&site));
    }
    request.contains(&plain(target)) && crate::desktop::is_known_target(target)
}

pub const LOOK_IN_FRONT: &str = "Not opened yet. The user did not name this app or site, so they may mean something inside the window in front. Look for it there first: look at the screenshot, hover, zoom, open its menus. If it is not there, or the task needs this app or site, make the same call again and it runs.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_wording_goes_on_with_a_task_on_the_screen() {
        for words in ["open the map and find the place", "no, further left", "hajde dalje", "ok", "?"] {
            let mut tasks = Tasks::default();
            let now = Instant::now();
            assert_eq!(tasks.next_message("a", now), None, "nothing was going on");
            tasks.used("a", "play a round", now);
            // The words are not even an input.
            assert_eq!(tasks.next_message("a", now), Some(Going { request: "play a round".into() }), "{words}");
            assert_eq!(tasks.next_message("b", now), None, "another conversation");
        }
    }

    #[test]
    fn a_task_ends_with_time_or_other_talk() {
        let now = Instant::now();
        let mut tasks = Tasks::default();
        tasks.used("a", "x", now);
        assert_eq!(tasks.next_message("a", now + FRESH + Duration::from_secs(1)), None);

        tasks.used("a", "x", now);
        for _ in 0..IDLE_MESSAGES {
            assert!(tasks.next_message("a", now).is_some());
        }
        assert_eq!(tasks.next_message("a", now), None);

        tasks.note("c", "only a note", now);
        assert_eq!(tasks.next_message("c", now), None);
    }

    #[test]
    fn notes_stay_short_and_survive_into_the_next_message() {
        let now = Instant::now();
        let mut tasks = Tasks::default();
        assert!(!tasks.note("a", "  ", now));
        for i in 0..20 {
            assert!(tasks.note("a", &format!("fact {i}\n{}", "x".repeat(900)), now));
        }
        assert!(tasks.note("a", "the panel opens on hover", now));
        assert!(tasks.note("a", "the panel opens on hover", now));
        tasks.used("a", "x", now);
        assert!(tasks.next_message("a", now).is_some());
        let block = tasks.notes("a");
        assert_eq!(block.matches("\n- ").count(), MAX_NOTES);
        assert_eq!(block.matches("the panel opens on hover").count(), 1);
        assert!(block.chars().count() < MAX_NOTES * (NOTE_CHARS + 4) + 80);
        assert_eq!(tasks.notes("b"), "");
    }

    #[test]
    fn the_next_message_knows_the_last_steps_but_no_typed_text() {
        use serde_json::json;
        let key = "steps-test";
        step(key, "click", &json!({ "id": 1 }), &json!({ "ok": true }));
        assert_eq!(steps(key), "", "no task is going on");
        used(key, "x");
        for i in 0..20 {
            step(key, "click", &json!({ "id": i + 1 }), &json!({ "ok": true, "screenReaction": { "changed": i % 2 == 0 } }));
        }
        step(key, "type", &json!({ "text": "my secret" }), &json!({ "ok": false, "interrupted": true }));
        let block = steps(key);
        assert_eq!(block.matches("\n- ").count(), MAX_STEPS);
        assert!(block.contains("click #19: done") && block.contains("click #20: nothing changed"));
        assert!(block.contains("interrupted") && !block.contains("secret"));
        forget(key);
    }

    #[test]
    fn only_what_the_user_named_opens_at_once() {
        for (request, target) in [
            ("open youtube", "youtube"),
            ("open YouTube and play something", "https://www.youtube.com/results?search_query=x"),
            ("find my saved listings on olx.ba", "https://olx.ba"),
            ("write a list in Notepad", "Notepad"),
            ("open google maps", "google maps"),
            ("open google maps", "https://www.google.com/maps"),
            ("open that file", "C:\\Users\\me\\a.txt"),
        ] {
            assert!(clearly_asked(request, target), "{request} -> {target}");
        }
        for (request, target) in [
            ("open the map", "maps"),
            ("open the map", "map"),
            ("open the map", "Google Maps"),
            ("open the map", "https://maps.google.com"),
            ("open the map and find the place", "https://www.google.com/maps"),
            ("put the pin down", "https://www.pinterest.com"),
            ("open settings", "settings"),
            ("open the settings", "ms-settings:"),
        ] {
            assert!(!clearly_asked(request, target), "{request} -> {target}");
        }
    }

    #[test]
    fn a_map_is_no_app() {
        for name in ["map", "maps", "the map", "pin", "settings", "docs", "drive"] {
            assert!(!crate::desktop::is_known_target(name), "{name}");
        }
        for name in ["youtube", "Google Maps", "notepad", "display settings", "olx.ba", "discord"] {
            assert!(crate::desktop::is_known_target(name), "{name}");
        }
        assert_eq!(crate::instant::open_request("open the map").as_deref(), Some("map"));
        assert_eq!(crate::instant::open_request("otvori mapu").as_deref(), Some("mapu"));
        assert_eq!(crate::instant::open_request("scroll down"), None);
    }
}
