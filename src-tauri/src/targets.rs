//! What a call is about to touch, read from the screen before it happens. The
//! policy judges this and never the model's own description, because a page can
//! talk a model into describing "Pay now" as "Next".

use crate::desktop::{self, NativeError, PipHidden};
use crate::policy::Target;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// pip typed within this time, so a "Reply" button is likely the send.
const TYPED_RECENTLY: Duration = Duration::from_secs(120);

static LAST_TYPED: Lazy<Mutex<Option<Instant>>> = Lazy::new(|| Mutex::new(None));

pub fn note_typed() {
    *LAST_TYPED.lock() = Some(Instant::now());
}

/// pip went somewhere else, so what it typed earlier is not waiting here.
pub fn note_moved_on() {
    *LAST_TYPED.lock() = None;
}

fn just_typed() -> bool {
    LAST_TYPED.lock().map(|at| at.elapsed() < TYPED_RECENTLY).unwrap_or(false)
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").trim().to_string()
}

fn yes(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn pixel(v: &Value) -> (i32, i32) {
    let at = |key: &str| v.get(key).and_then(Value::as_i64).unwrap_or(0) as i32;
    (at("x"), at("y"))
}

fn read(v: &Value) -> Target {
    let role = text(v, "role");
    Target {
        name: text(v, "name"),
        secure: yes(v, "secure") || role == "password",
        role,
        process: text(v, "process"),
        window: text(v, "window"),
        just_typed: just_typed(),
    }
}

/// True when a control does not say what it is, as in games, drawing apps and
/// pages with their labels painted on.
fn says_nothing(t: &Target) -> bool {
    if t.secure || matches!(t.role.as_str(), "Edit" | "ComboBox") {
        return false;
    }
    t.name.is_empty() || matches!(t.role.as_str(), "Pane" | "Window" | "Document" | "Group" | "Custom" | "Control" | "Image")
}

/// The words drawn at a pixel.
fn words_at(x: i32, y: i32) -> Option<String> {
    let _hidden = PipHidden::new();
    desktop::native_request("text_at", json!({ "x": x, "y": y }), 4000)
        .ok()
        .and_then(|v| v.as_str().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
}

pub fn at_point(x: i32, y: i32) -> Option<Target> {
    let control = desktop::native_request("ui_at_point", json!({ "x": x, "y": y }), 3000)
        .ok()
        .map(|v| read(&v));
    if control.as_ref().map(says_nothing).unwrap_or(true) {
        if let Some(words) = words_at(x, y) {
            let known = control.unwrap_or_default();
            return Some(Target { name: words, role: "Text".into(), just_typed: just_typed(), ..known });
        }
    }
    control
}

/// Where an input call goes: the control, or None when nothing can tell what it
/// is, and the pixels it uses.
#[derive(Debug, Clone, Default)]
pub struct Aim {
    pub target: Option<Target>,
    pub spots: Vec<(i32, i32)>,
}

/// All that is known about a window that does not say what has the keyboard, so
/// Enter in an unreadable chat app still counts as sending.
fn front_app() -> Option<Target> {
    let front = desktop::get_foreground_info();
    let process = text(&front, "process");
    (!process.is_empty()).then(|| Target {
        process,
        window: text(&front, "title"),
        just_typed: just_typed(),
        ..Default::default()
    })
}

pub fn aim(tool: &str, args: &Value) -> Aim {
    let numbered = || {
        desktop::som_target(args).map(|(el, process, window)| Target {
            name: el.name,
            role: el.role,
            secure: el.secure,
            process,
            window,
            just_typed: just_typed(),
        })
    };
    let spots = desktop::spots_of(tool, args);
    match (tool, numbered()) {
        ("click" | "type", Some(target)) => Aim { target: Some(target), spots },
        ("click", None) => Aim { target: spots.first().and_then(|&(x, y)| at_point(x, y)), spots },
        ("type" | "key", _) => {
            let reply = desktop::native_request("ui_focused", json!({}), 3000).ok();
            // A control without a size, as some apps report it, has no place.
            let spots = reply.as_ref().map(pixel).filter(|at| *at != (0, 0)).into_iter().collect();
            Aim { target: reply.as_ref().map(read).or_else(front_app), spots }
        }
        _ => Aim { target: None, spots },
    }
}

/// The control an input call will reach, or None when nothing can tell.
pub fn for_input(tool: &str, args: &Value) -> Option<Target> {
    aim(tool, args).target
}

/// A window title without the count of unread messages and the mark for unsaved
/// changes, which change on their own.
fn steady_title(title: &str) -> String {
    let words: String = title.chars().filter(|c| !c.is_ascii_digit() && !"()[]*●•+".contains(*c)).collect();
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether two looks at a target show the same control. Counters and typed text
/// change while the user decides, so only what identifies it is compared.
pub fn same(a: &Target, b: &Target) -> bool {
    a.name == b.name && a.role == b.role && a.process.eq_ignore_ascii_case(&b.process)
        && steady_title(&a.window) == steady_title(&b.window) && a.secure == b.secure
}

// ---- controls the model names in words ------------------------------------

#[derive(Debug, Clone)]
enum How {
    Control {
        query: String,
        kind: String,
        app: String,
        web: bool,
        multiline: bool,
        filled: bool,
    },
    /// Words read off the screen.
    Words { note: String },
}

/// A control the model asked for by name, located but not touched yet.
#[derive(Debug, Clone)]
pub struct Found {
    pub target: Target,
    how: How,
    x: i32,
    y: i32,
}

impl Found {
    /// The middle of the control, in pixels.
    pub fn spot(&self) -> (i32, i32) {
        (self.x, self.y)
    }
}

fn spellings(name: &str, most: usize) -> Vec<String> {
    let mut all = desktop::candidate_queries(name);
    all.truncate(most);
    all
}

fn plain(e: NativeError) -> String {
    let message = e.to_string();
    if message.starts_with("error:") {
        message
    } else {
        format!("error: {}", message)
    }
}

fn not_found(message: &str) -> bool {
    message.starts_with("error: nothing named '")
        || (message.starts_with("error: '") && message.contains("isn't visible on screen right now"))
}

/// Finds a control in the window's own list.
pub fn find_control(name: &str, kind: &str, app: &str, for_text: bool) -> Result<Found, String> {
    let mut last = String::from("error: provide a control name");
    for query in spellings(name, 5) {
        let payload = json!({ "name": query, "type": kind, "app": app, "forText": for_text });
        match desktop::native_call("ui_find", payload, 15000) {
            Ok(v) => {
                let (x, y) = pixel(&v);
                return Ok(Found {
                    target: read(&v),
                    how: How::Control {
                        query,
                        kind: kind.to_string(),
                        app: app.to_string(),
                        web: yes(&v, "web"),
                        multiline: yes(&v, "multiline"),
                        filled: yes(&v, "filled"),
                    },
                    x,
                    y,
                });
            }
            Err(e) => {
                last = plain(e);
                if !not_found(&last) { return Err(last); }
            }
        }
    }
    Err(last)
}

fn word_target(v: &Value, read_words: impl FnOnce(i32, i32) -> Option<String>) -> Found {
    let (x, y) = pixel(v);
    let mut target = v.get("control").filter(|c| c.is_object()).map(read).unwrap_or_default();
    if says_nothing(&target) {
        // Name the control the same way `at_point` does, so `revalidate` sees the
        // same word run instead of the whole OCR line.
        target.name = read_words(x, y).unwrap_or_else(|| text(v, "text"));
        target.role = "Text".into();
        target.just_typed = just_typed();
    }
    Found { target, how: How::Words { note: text(v, "note") }, x, y }
}

/// Finds words that are visible on screen.
pub fn find_words(wanted: &str, nth: i64, near: Option<(i32, i32)>) -> Result<Found, String> {
    let mut last = String::from("error: provide text to click");
    let _hidden = PipHidden::new();
    for query in spellings(wanted, 4) {
        let mut ask = json!({ "text": query, "nth": nth.max(1) });
        if let Some((x, y)) = near {
            ask["nearX"] = json!(x);
            ask["nearY"] = json!(y);
        }
        match desktop::native_call("text_find", ask, 25000) {
            Ok(v) => return Ok(word_target(&v, words_at)),
            Err(e) => {
                last = plain(e);
                if !not_found(&last) { return Err(last); }
            }
        }
    }
    Err(last)
}

/// `click_text`: the exact label from the window's own list when there is one,
/// which is quicker and hits the control itself, otherwise the words on screen.
pub fn find_text(wanted: &str, nth: i64, near: Option<(i32, i32)>, plain_click: bool) -> Result<Found, String> {
    if nth <= 1 && near.is_none() && plain_click {
        match find_control(wanted, "", "", false) {
            Ok(found) if found.target.name.eq_ignore_ascii_case(wanted.trim()) => return Ok(found),
            Err(e) if !not_found(&e) => return Err(e),
            _ => {}
        }
    }
    let by_words = find_words(wanted, nth, near);
    if by_words.as_ref().err().is_some_and(|e| not_found(e)) && nth <= 1 && plain_click {
        return find_control(wanted, "", "", false).or(by_words);
    }
    by_words
}

/// `ui_click` and `navigate`: the window's own list first, then the words.
pub fn find_named(name: &str, kind: &str, app: &str) -> Result<Found, String> {
    find_control(name, kind, app, false).or_else(|e| {
        if app.is_empty() && kind.is_empty() && not_found(&e) {
            find_words(name, 1, None)
        } else { Err(e) }
    })
}

/// `ui_type` requires an identified field so its secure state can be checked.
pub fn find_field(name: &str, app: &str) -> Result<Found, String> {
    find_control(name, "", app, true)
}

fn answer(reply: Result<Value, NativeError>) -> Result<String, String> {
    let said = reply.map_err(plain)?.as_str().unwrap_or("").to_string();
    if said.is_empty() {
        Err("error: the control did not answer".into())
    } else if said.starts_with("error:") {
        Err(said)
    } else {
        Ok(said)
    }
}

/// Refresh immediately before dispatch, also renewing the helper's cached
/// control so it cannot silently resolve an expired fuzzy match elsewhere.
fn revalidate(found: &Found, for_text: bool) -> Result<Found, String> {
    let fresh = match &found.how {
        How::Control { query, kind, app, .. } => find_control(query, kind, app, for_text)?,
        How::Words { .. } => {
            let target = at_point(found.x, found.y)
                .ok_or_else(|| "error: the control is no longer visible; observe it again".to_string())?;
            Found { target, ..found.clone() }
        }
    };
    if !same(&found.target, &fresh.target) {
        return Err("error: the control changed before input; observe it again".into());
    }
    Ok(fresh)
}

/// Presses what was found. `mouse` asks for a real click, for a control that
/// did not react to being pressed.
pub fn press(found: &Found, mouse: bool, button: &str, double: bool) -> Result<String, String> {
    let fresh = revalidate(found, false)?;
    desktop::may_act()?;
    let found = &fresh;
    let left = button.is_empty() || button.eq_ignore_ascii_case("left");
    match &found.how {
        How::Control { query, kind, app, .. } if left && !double && !mouse => {
            match answer(desktop::native_call(
                "ui_click",
                json!({ "name": query, "type": kind, "app": app, "background": true }),
                15000,
            )) {
                Ok(message) => Ok(message),
                Err(error) if error.contains("NO_PATTERN") => {
                    crate::pointer::click(found.x, found.y, "left", "")?;
                    Ok(format!("clicked [{}] {}", found.target.role, found.target.name))
                }
                Err(error) => Err(error),
            }
        }
        How::Control { .. } => {
            let button = if double { "double" } else { button };
            crate::pointer::click(found.x, found.y, button, "")?;
            Ok(format!("{}-clicked [{}] {}", button, found.target.role, found.target.name))
        }
        How::Words { note } => {
            let button = if double { "double" } else if left { "left" } else { button };
            crate::pointer::click(found.x, found.y, button, "")?;
            Ok(format!("clicked {}", note))
        }
    }
}

/// Writes into the field that was found. A one-line field is replaced; a note or
/// a mail body is added to unless `clear` says otherwise.
pub fn fill(found: &Found, words: &str, clear: bool, submit: bool) -> Result<String, String> {
    let fresh = revalidate(found, true)?;
    desktop::may_act()?;
    let found = &fresh;
    let mut said = match &found.how {
        How::Control { query, kind, app, web, multiline, filled } => {
            let replace = clear || !*multiline || !*filled;
            let said = answer(desktop::native_call(
                "ui_click",
                json!({ "name": query, "type": kind, "app": app, "text": words, "replace": replace, "background": true }),
                15000,
            ));
            let said = match said {
                Ok(message) => message,
                Err(error) if error.contains("NO_PATTERN") => {
                    crate::pointer::click(found.x, found.y, "left", "")?;
                    std::thread::sleep(Duration::from_millis(80));
                    String::new()
                }
                Err(error) => return Err(error),
            };
            if said.starts_with("set ") {
                said
            } else {
                if *filled && replace {
                    desktop::clear_focused_field()?;
                } else if *filled || *web {
                    desktop::tap_key("ctrl+end")?;
                }
                desktop::type_text(words)?;
                let mut said = format!("typed {} chars into [{}] \"{}\"", words.chars().count(), found.target.role, found.target.name);
                desktop::typed_well(words, &mut said);
                said
            }
        }
        How::Words { note } => {
            crate::pointer::click(found.x, found.y, "left", "")?;
            std::thread::sleep(Duration::from_millis(80));
            if clear {
                desktop::clear_focused_field()?;
            }
            desktop::type_text(words)?;
            let mut said = format!("clicked {} and typed {} chars", note, words.chars().count());
            desktop::typed_well(words, &mut said);
            said
        }
    };
    if submit {
        if said.contains("but the field now reads") {
            said.push_str(". Enter was not pressed; check the field first.");
            return Ok(said);
        }
        desktop::press_enter_after(&mut said)?;
    }
    Ok(said)
}

// ---- elements of the paired browser ---------------------------------------

struct Page {
    tab: Option<i64>,
    title: String,
    elements: HashMap<String, (String, String)>,
}

/// The newest page views the model was shown, newest last.
static PAGES: Lazy<Mutex<VecDeque<Page>>> = Lazy::new(|| Mutex::new(VecDeque::new()));
const PAGES_KEPT: usize = 8;

/// Remembers every element list inside a reply of the browser extension.
pub fn remember_page(reply: &Value, tab: Option<i64>) {
    match reply {
        Value::Object(map) => {
            let tab = map.get("tabId").and_then(Value::as_i64).or(tab);
            if let Some(list) = map.get("elements").and_then(Value::as_array) {
                let elements: HashMap<_, _> = list
                    .iter()
                    .filter_map(|el| Some((el.get("ref")?.as_str()?.to_string(), (text(el, "role"), text(el, "name")))))
                    .collect();
                {
                    let mut pages = PAGES.lock();
                    // An empty new view also invalidates the old controls.
                    pages.retain(|page| page.tab != tab);
                    pages.push_back(Page { tab, title: text(reply, "title"), elements });
                    while pages.len() > PAGES_KEPT {
                        pages.pop_front();
                    }
                }
            }
            for value in map.values().filter(|v| v.is_object() || v.is_array()) {
                remember_page(value, tab);
            }
        }
        Value::Array(items) => {
            for item in items.iter().filter(|v| v.is_object() || v.is_array()) {
                remember_page(item, tab);
            }
        }
        _ => {}
    }
}

/// The page's own role names, in the words the policy knows from Windows.
fn windows_role(role: &str) -> &'static str {
    match role {
        "password" => "password",
        "textbox" | "searchbox" | "input" | "textarea" | "spinbutton" => "Edit",
        "combobox" | "select" | "listbox" => "ComboBox",
        "checkbox" | "switch" => "CheckBox",
        "radio" => "RadioButton",
        "link" | "a" => "Hyperlink",
        "tab" => "TabItem",
        "option" => "ListItem",
        "row" | "gridcell" | "cell" => "DataItem",
        "treeitem" => "TreeItem",
        "menuitem" | "menuitemcheckbox" | "menuitemradio" => "MenuItem",
        _ => "Button",
    }
}

/// The element a browser call names. Err when the model was never shown it.
pub fn browser_element(args: &Value, tab: Option<i64>) -> Result<Option<Target>, String> {
    let wanted = text(args, "ref");
    if wanted.is_empty() {
        return Ok(None);
    }
    let pages = PAGES.lock();
    let page = pages
        .iter()
        .rev()
        .find(|p| tab.is_none() || p.tab == tab)
        .filter(|p| p.elements.contains_key(&wanted))
        .ok_or_else(|| format!("Element {} is from an older view of the page. Use observe and pick it again.", wanted))?;
    let (role, name) = &page.elements[&wanted];
    let role = windows_role(role);
    Ok(Some(Target {
        name: name.clone(),
        role: role.into(),
        secure: role == "password",
        process: String::new(),
        window: page.title.clone(),
        just_typed: just_typed(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helper_replies_become_targets() {
        let t = read(&json!({"role":"password","name":"","secure":true,"process":"chrome","window":"Bank"}));
        assert!(t.secure && t.name.is_empty());
        let t = read(&json!({"role":"Button","name":" Pay now ","secure":false,"process":"chrome","window":"Shop"}));
        assert_eq!((t.name.as_str(), t.role.as_str(), t.secure), ("Pay now", "Button", false));
        assert!(!says_nothing(&t));
    }

    #[test]
    fn unnamed_surfaces_are_read_by_their_words_but_fields_are_not() {
        let t = |role: &str, name: &str| Target { role: role.into(), name: name.into(), ..Default::default() };
        assert!(says_nothing(&t("Pane", "Chrome Legacy Window")));
        assert!(says_nothing(&t("Button", "")));
        assert!(!says_nothing(&t("Edit", "")));
        assert!(!says_nothing(&t("Hyperlink", "Next")));
    }

    #[test]
    fn a_target_is_the_same_only_with_the_same_name_role_and_app() {
        let a = Target { name: "Send".into(), role: "Button".into(), process: "Slack".into(), ..Default::default() };
        let mut b = Target { process: "slack".into(), just_typed: true, ..a.clone() };
        assert!(same(&a, &b));
        b.secure = true;
        assert!(!same(&a, &b));
        b.secure = false;
        b.window = "other title".into();
        assert!(!same(&a, &b));
        b.window = "(3) *".into();
        assert!(same(&a, &b));
        b.name = "Pay".into();
        assert!(!same(&a, &b));
    }

    #[test]
    fn only_missing_labels_allow_another_lookup() {
        assert!(not_found("error: nothing named 'Save' in window"));
        for error in ["error: secure field", "error: stale target", "error: timed out", "error: native UI Automation unavailable"] {
            assert!(!not_found(error));
        }
    }

    #[test]
    fn browser_elements_are_looked_up_in_the_newest_view_of_their_tab() {
        PAGES.lock().clear();
        remember_page(
            &json!({"tabId":7,"observation":{"title":"Shop","elements":[
                {"ref":"g1-1","role":"button","name":"Buy now"},
                {"ref":"g1-2","role":"password","name":""}
            ]}}),
            None,
        );
        remember_page(&json!({"title":"Mail","elements":[{"ref":"g1-1","role":"link","name":"Inbox"}]}), Some(9));

        let shop = browser_element(&json!({"ref":"g1-1"}), Some(7)).unwrap().unwrap();
        assert_eq!((shop.name.as_str(), shop.role.as_str(), shop.window.as_str()), ("Buy now", "Button", "Shop"));
        let mail = browser_element(&json!({"ref":"g1-1"}), Some(9)).unwrap().unwrap();
        assert_eq!((mail.name.as_str(), mail.role.as_str()), ("Inbox", "Hyperlink"));
        assert!(browser_element(&json!({"ref":"g1-2"}), Some(7)).unwrap().unwrap().secure);
        assert!(browser_element(&json!({"ref":"g9-9"}), Some(7)).is_err());
        assert!(browser_element(&json!({"action":"scroll"}), Some(7)).unwrap().is_none());
    }

    #[test]
    fn word_targets_on_unlabeled_surfaces_use_the_word_run_at_the_click_spot() {
        let reply = json!({
            "x": 640,
            "y": 420,
            "text": "Play   Settings   Quit",
            "note": "\"Settings\" at (640, 420)",
            "control": { "role": "Pane", "name": "Game Canvas", "secure": false, "process": "game.exe", "window": "Menu" }
        });
        let found = word_target(&reply, |x, y| {
            assert_eq!((x, y), (640, 420));
            Some("Settings".into())
        });
        assert_eq!((found.target.name.as_str(), found.target.role.as_str()), ("Settings", "Text"));
        assert_eq!(found.spot(), (640, 420));

        // Matches what revalidate's `at_point` builds, and rejects a changed label.
        let at_point_same = Target { name: "Settings".into(), role: "Text".into(), process: "game.exe".into(), window: "Menu".into(), ..Default::default() };
        let at_point_changed = Target { name: "Plati sada".into(), ..at_point_same.clone() };
        assert!(same(&found.target, &at_point_same));
        assert!(!same(&found.target, &at_point_changed));

        // Falls back to the full OCR text only when `words_at` returns nothing.
        let fallback = word_target(&reply, |_, _| None);
        assert_eq!(fallback.target.name, "Play   Settings   Quit");

        // A real named UIA control keeps its own label and never calls `words_at`.
        let button_reply = json!({
            "x": 100,
            "y": 200,
            "text": "Odustani   Plati sada",
            "note": "\"Plati sada\"",
            "control": { "role": "Button", "name": "Plati sada", "secure": false, "process": "chrome.exe", "window": "Shop" }
        });
        let button = word_target(&button_reply, |_, _| panic!("should not run OCR on a named Button"));
        assert_eq!((button.target.name.as_str(), button.target.role.as_str()), ("Plati sada", "Button"));
    }
}
