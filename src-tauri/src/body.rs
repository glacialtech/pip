//! Mascot body state, persona prompt, pip-body parser, and visible text filter.
//!
//! Port of src/main/body.js and src/renderer/shared/mascot.js.

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::HashMap;
use tauri::{AppHandle, Emitter};

const EXPRESSIONS: &[&str] = &[
    "neutral", "attentive", "happy", "excited", "curious", "confused", "proud", "surprised", "sad",
    "shy", "sleepy", "suspicious", "angry", "blaze", "frightened", "laughing",
];

const ANIMATIONS: &[&str] = &[
    "alert", "exclamation", "notification", "sleep", "thinking", "thinking-extra", "wide-eyes",
];

static BODY_STATE: Lazy<Mutex<Value>> = Lazy::new(|| {
    Mutex::new(json!({
        "state": "idle",
        "expression": "neutral",
        "animation": null,
        "source": "lifecycle",
        "updatedAt": 0,
        "expiresAt": null
    }))
});

static LIFECYCLE_MAP: Lazy<HashMap<&'static str, (&'static str, Option<&'static str>)>> =
    Lazy::new(|| {
        let mut m = HashMap::new();
        m.insert("idle", ("neutral", None));
        m.insert("listening", ("attentive", Some("wide-eyes")));
        m.insert("thinking", ("curious", Some("thinking")));
        m.insert("speaking", ("happy", None));
        m.insert("working", ("attentive", Some("thinking-extra")));
        m.insert("alert", ("surprised", Some("alert")));
        m.insert("needs", ("surprised", Some("exclamation")));
        m.insert("notify", ("excited", Some("notification")));
        m.insert("success", ("proud", Some("notification")));
        m.insert("error", ("confused", Some("exclamation")));
        m.insert("sleep", ("sleepy", Some("sleep")));
        m
    });

pub fn get_body_state() -> Value {
    BODY_STATE.lock().clone()
}

pub fn set_lifecycle(app: &AppHandle, state: &str) {
    let key = if LIFECYCLE_MAP.contains_key(state) { state } else { "idle" };
    let (expr, anim) = LIFECYCLE_MAP[key];
    let val = json!({
        "state": key,
        "expression": expr,
        "animation": anim,
        "source": "lifecycle",
        "updatedAt": crate::db::now(),
        "expiresAt": null
    });
    *BODY_STATE.lock() = val.clone();
    let _ = app.emit("body:changed", &val);
}

pub fn notice(app: &AppHandle, state: &str) {
    set_lifecycle(app, state);
    let h = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1800));
        let cur = BODY_STATE.lock().get("state").and_then(|v| v.as_str()).unwrap_or("idle").to_string();
        if ["success", "error", "notify"].contains(&cur.as_str()) {
            set_lifecycle(&h, "idle");
        }
    });
}

pub fn apply_action(app: &AppHandle, action: &Value) {
    let expr = action
        .get("expression")
        .and_then(|v| v.as_str())
        .filter(|s| EXPRESSIONS.contains(s))
        .unwrap_or("neutral");
    let anim = action
        .get("animation")
        .and_then(|v| v.as_str())
        .filter(|s| ANIMATIONS.contains(s));
    let dur = action
        .get("duration")
        .and_then(|v| v.as_i64())
        .unwrap_or(8000)
        .clamp(600, 10000);
    let now_ms = crate::db::now();
    let cur_state = BODY_STATE
        .lock()
        .get("state")
        .and_then(|v| v.as_str())
        .unwrap_or("idle")
        .to_string();
    let val = json!({
        "state": cur_state,
        "expression": expr,
        "animation": anim,
        "source": "model",
        "updatedAt": now_ms,
        "expiresAt": now_ms + dur
    });
    *BODY_STATE.lock() = val.clone();
    let _ = app.emit("body:changed", &val);
}

/// Strip complete ```pip-xxx ... ``` fenced blocks cleanly during streaming or final pass.
pub fn visible_text(value: &str, final_mode: bool) -> String {
    let mut result = String::new();
    let mut cursor = 0usize;
    let bytes = value.as_bytes();
    while cursor < bytes.len() {
        let rest = &value[cursor..];
        let Some(rel_open) = rest.find("```") else {
            result.push_str(rest);
            break;
        };
        result.push_str(&rest[..rel_open]);
        let tail = &rest[rel_open..];
        if tail.to_lowercase().starts_with("```pip-") {
            if let Some(rel_close) = tail[3..].find("```") {
                cursor += rel_open + 3 + rel_close + 3;
            } else {
                return result;
            }
        } else if !final_mode && "```pip-".starts_with(&tail.to_lowercase()) {
            return result;
        } else {
            result.push_str("```");
            cursor += rel_open + 3;
        }
    }
    if !final_mode {
        if result.ends_with("``") {
            result.truncate(result.len() - 2);
        } else if result.ends_with('`') {
            result.truncate(result.len() - 1);
        }
    }
    result
}

pub fn parse_body(text: &str) -> Vec<Value> {
    let re = regex::Regex::new(r"(?si)```pip-body\s*(.*?)```").unwrap();
    let mut actions = Vec::new();
    for cap in re.captures_iter(text) {
        if let Ok(val) = serde_json::from_str::<Value>(cap[1].trim()) {
            if let Value::Array(arr) = val {
                for item in arr.into_iter().take(4) {
                    actions.push(item);
                }
            } else if val.is_object() {
                actions.push(val);
            }
        }
    }
    actions
}

pub fn infer_expression(user_text: &str, reply_text: &str) -> Option<&'static str> {
    let u = user_text.to_lowercase();
    let ask_re = regex::Regex::new(r"\b(expression|face|emotion|look|mood|act|be|do|show|make|go|try|change|switch)\b").unwrap();
    let sym = [
        ("angry", r"\b(angry|anger|mad|furious|rage|grumpy)\b"),
        ("happy", r"\b(happy|smil\w*|glad|joy\w*|cheerful)\b"),
        ("surprised", r"\b(surprised?|shock\w*|astonish\w*|wow)\b"),
        ("laughing", r"\b(laugh\w*|lol|haha\w*)\b"),
        ("sad", r"\b(sad|upset|cry\w*|unhappy|down)\b"),
        ("excited", r"\b(excited|hyped|thrilled|pumped)\b"),
        ("confused", r"\b(confused|puzzled|baffled)\b"),
        ("curious", r"\b(curious|intrigued|wondering)\b"),
        ("sleepy", r"\b(sleepy|tired|drowsy)\b"),
        ("proud", r"\b(proud)\b"),
    ];
    if ask_re.is_match(&u) {
        for (name, pat) in &sym {
            if regex::Regex::new(pat).unwrap().is_match(&u) {
                return Some(name);
            }
        }
    }
    let r = reply_text.to_lowercase();
    if r.len() < 400 && regex::Regex::new(r"\b(expression|face|mode|changed|feeling)\b").unwrap().is_match(&r) {
        for (name, pat) in &sym {
            if regex::Regex::new(pat).unwrap().is_match(&r) {
                return Some(name);
            }
        }
    }
    None
}

pub fn prompt_block(cfg: &Value) -> String {
    let prov = cfg.pointer("/api/provider").and_then(|v| v.as_str()).unwrap_or("local");
    let model = cfg
        .pointer(&format!("/api/{}/model", prov))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("configured model");
    let body = get_body_state();
    let bstate = body.get("state").and_then(|v| v.as_str()).unwrap_or("idle");
    let bexpr = body.get("expression").and_then(|v| v.as_str()).unwrap_or("neutral");
    let prov_label = if prov == "local" {
        "local Ollama".to_string()
    } else {
        prov.to_string()
    };

    format!(
        "\n\n[pip body and runtime]\n\
         You are pip running in a desktop app. Your language model is {} through {}. \
         The visible pip mascot IS your body. You follow the pointer, look attentive while listening, think while reasoning, and move toward your drawings. \
         You can express yourself through this body; lifecycle animations happen automatically. Do not claim to be disembodied. \
         You can see the screen when a frame of it is attached to the user message or after using the screen tool; never pretend to see it otherwise. \
         The auto-captured frame is ambient context only — never open with it or describe what is on screen unless the user is actually asking about the screen; otherwise just answer what they asked.\n\
         Your body is currently {}, expression {}.\n\
         Expressions: {}. Animations: {}.\n\
         To express a feeling, put one hidden fenced pip-body JSON block BEFORE your natural reply:\n\
         ```pip-body\n{{\"expression\":\"curious\",\"duration\":4000}}\n```\n\
         Keep actions out of spoken prose. Never print asset paths.",
        model,
        prov_label,
        bstate,
        bexpr,
        EXPRESSIONS.join(", "),
        ANIMATIONS.join(", ")
    )
}
