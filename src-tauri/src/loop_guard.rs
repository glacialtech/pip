//! Notices when a model keeps trying the same thing on a screen that stays the same.
//! The rules and messages follow the repeat guard of
//! Freefall (MIT License, Copyright (c) 2026 Freefall contributors,
//! https://github.com/walidboulanouar/freefall).

use serde_json::Value;
use std::collections::VecDeque;

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Go,
    /// Run it, and add this note to the result.
    Warn(String),
    /// Do not run it; this is the result.
    Skip(String),
    /// Nothing helps any more: end the run with this explanation.
    Stuck(String),
}

/// Calls remembered since the screen last changed.
const REMEMBERED: usize = 24;
/// Two guesses at the same button differ by about this much: a fraction of the
/// screen, or pixels when the model writes those.
const NEAR_FRACTION: f64 = 0.008;
const NEAR_PIXELS: f64 = 6.0;

struct Past {
    tool: String,
    args: Value,
    times: usize,
}

#[derive(Default)]
pub struct LoopGuard {
    /// Every different call since the screen last changed. Counting all of them,
    /// not only the last one, also catches A, B, A, B.
    past: VecDeque<Past>,
    skipped: bool,
}

impl LoopGuard {
    pub fn check(&mut self, tool: &str, args: &Value) -> Step {
        // Looking and waiting may be repeated freely.
        if matches!(
            tool,
            "screen" | "screen_text" | "zoom" | "ui_list" | "windows" | "wait" | "move" | "game_observe"
        ) {
            return Step::Go;
        }
        let Some(past) = self.past.iter_mut().find(|p| p.tool == tool && same_args(&p.args, args)) else {
            if self.past.len() == REMEMBERED {
                self.past.pop_front();
            }
            self.past.push_back(Past { tool: tool.to_owned(), args: args.clone(), times: 1 });
            return Step::Go;
        };
        past.times += 1;
        let name = describe(tool, args);
        if past.times == 2 {
            return Step::Warn(format!(
                "You wrote exactly the same action as before: {name}. It changed nothing on the screen and did not \
                 finish the task. Do something different, or say what is blocking you. The same action again will \
                 be skipped."
            ));
        }
        if !self.skipped {
            self.skipped = true;
            return Step::Skip(format!(
                "Skipped {name}: the same action already ran twice and the screen did not change. Look at the \
                 screen and do something different, or say what is blocking you."
            ));
        }
        Step::Stuck(if matches!(tool, "type" | "ui_type") {
            "The same text was typed twice without finishing the task, so it was not typed a third time (the field \
             may now hold it twice). Check the field."
                .into()
        } else {
            format!("Skipped a third attempt at the same action: {name}. The screen does not react to it.")
        })
    }

    /// The screen is different now, so trying again is fair.
    pub fn screen_changed(&mut self) {
        self.past.clear();
        self.skipped = false;
    }
}

/// Short name of a call for the messages. Typed text is never repeated there.
pub(crate) fn describe(tool: &str, args: &Value) -> String {
    if matches!(tool, "type" | "ui_type") {
        return "type [redacted]".into();
    }
    if let Some(id) = number(args.get("id")) {
        return format!("{tool} #{id}");
    }
    for key in ["name", "text", "keys", "key", "target", "app"] {
        if let Some(text) = args.get(key).and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()) {
            return format!("{tool} {}", text.chars().take(60).collect::<String>());
        }
    }
    let point = |x: &str, y: &str| Some(format!("({:.3}, {:.3})", number(args.get(x))?, number(args.get(y))?));
    match (point("x", "y").or_else(|| point("fromX", "fromY")), number(args.get("amount"))) {
        (_, Some(amount)) => format!("{tool} {amount}"),
        (Some(at), None) => format!("{tool} {at}"),
        (None, None) => tool.to_owned(),
    }
}

/// Models write 1, 1.0 and "1" for the same thing, and "50%" for 0.5.
fn number(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Number(n) => n.as_f64(),
        Value::String(text) => match text.trim().strip_suffix('%') {
            Some(percent) => percent.trim().parse::<f64>().ok().map(|n| n / 100.0),
            None => text.trim().parse().ok(),
        },
        _ => None,
    }
    .filter(|n| n.is_finite())
}

fn is_coordinate(key: &str) -> bool {
    matches!(key, "x" | "y" | "x1" | "y1" | "x2" | "y2" | "fromX" | "fromY" | "toX" | "toY")
}

/// "clear": false or an empty app say the same as leaving the field out, and
/// the reason a model gives does not make a call new.
fn matters(key: &str, value: &Value) -> bool {
    let empty = match value {
        Value::Null | Value::Bool(false) => true,
        // Text is compared as it is, spaces too.
        Value::String(text) => text.is_empty(),
        _ => false,
    };
    !empty && !matches!(key, "tool" | "why" | "reason")
}

pub(crate) fn same_args(a: &Value, b: &Value) -> bool {
    let (Some(a), Some(b)) = (a.as_object(), b.as_object()) else { return a == b };
    let count = |map: &serde_json::Map<String, Value>| map.iter().filter(|(k, v)| matters(k, v)).count();
    count(a) == count(b)
        && a.iter()
            .filter(|(key, value)| matters(key, value))
            .all(|(key, value)| b.get(key).is_some_and(|other| same_value(key, value, other)))
}

fn same_value(key: &str, a: &Value, b: &Value) -> bool {
    if a == b {
        return true;
    }
    // Typing "1" is not typing "1.0".
    if key != "text" {
        if let (Some(a), Some(b)) = (number(Some(a)), number(Some(b))) {
            let near = match is_coordinate(key) {
                true if a.abs() <= 1.0 && b.abs() <= 1.0 => NEAR_FRACTION,
                true => NEAR_PIXELS,
                false => 0.0,
            };
            return (a - b).abs() <= near;
        }
    }
    match (a, b) {
        (Value::String(a), Value::String(b)) if key != "text" => a.trim().to_lowercase() == b.trim().to_lowercase(),
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_value(key, a, b)),
        (Value::Object(_), Value::Object(_)) => same_args(a, b),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn steps(guard: &mut LoopGuard, calls: &[(&str, Value)]) -> String {
        calls
            .iter()
            .map(|(tool, args)| match guard.check(tool, args) {
                Step::Go => 'g',
                Step::Warn(_) => 'w',
                Step::Skip(_) => 's',
                Step::Stuck(_) => 'x',
            })
            .collect()
    }

    #[test]
    fn a_repeat_is_warned_about_then_skipped_then_stuck() {
        let mut guard = LoopGuard::default();
        let click = ("click", json!({"x": 0.5, "y": 0.2}));
        let look = ("screen", json!({}));
        let calls = [click.clone(), look.clone(), click.clone(), look, click.clone(), click.clone()];
        assert_eq!(steps(&mut guard, &calls), "ggwgsx");
        assert_eq!(steps(&mut guard, &[click.clone()]), "x");
        guard.screen_changed();
        assert_eq!(steps(&mut guard, &[click.clone(), click]), "gw");
    }

    #[test]
    fn taking_turns_between_dead_actions_is_caught() {
        let a = ("click", json!({"id": 4}));
        let b = ("key", json!({"keys": "enter"}));
        let c = ("click", json!({"id": 9}));
        let mut guard = LoopGuard::default();
        assert_eq!(steps(&mut guard, &[a.clone(), b.clone(), a.clone(), b.clone(), a.clone(), b.clone()]), "ggwwsx");
        let mut guard = LoopGuard::default();
        assert_eq!(steps(&mut guard, &[a.clone(), b.clone(), c.clone(), a.clone(), b, c, a]), "gggwwws");
    }

    #[test]
    fn repeating_is_fine_while_the_screen_reacts() {
        for call in [
            ("scroll", json!({"amount": -3})),
            ("key", json!({"keys": "tab"})),
            ("key", json!({"keys": "down"})),
            ("type", json!({"text": "again "})),
        ] {
            let mut guard = LoopGuard::default();
            for _ in 0..30 {
                assert_eq!(guard.check(call.0, &call.1), Step::Go);
                guard.screen_changed();
            }
        }
    }

    #[test]
    fn the_same_call_written_differently_is_still_the_same() {
        let same = [
            (r#"{"x":0.5,"y":0.25,"double":true}"#, r#"{"double":true,"y":0.2531,"x":0.4967}"#),
            (r#"{"x":700,"y":300}"#, r#"{"y":303,"x":"698"}"#),
            (r#"{"x":0.5,"y":0.25}"#, r#"{"tool":"click","x":"50%","y":0.25,"double":false,"why":"once more"}"#),
            (r#"{"keys":"Ctrl+S","app":""}"#, r#"{"keys":" ctrl+s"}"#),
            (r#"{"steps":[{"a":1,"b":2}]}"#, r#"{"steps":[{"b":2,"a":1.0}]}"#),
        ];
        for (a, b) in same {
            let (a, b): (Value, Value) = (serde_json::from_str(a).unwrap(), serde_json::from_str(b).unwrap());
            assert!(same_args(&a, &b) && same_args(&b, &a), "{a} {b}");
        }
        let other = [
            (json!({"x": 0.5, "y": 0.25}), json!({"x": 0.5, "y": 0.27})),
            (json!({"x": 700, "y": 300}), json!({"x": 700, "y": 320})),
            (json!({"id": 4}), json!({"id": 5})),
            (json!({"id": 4}), json!({"id": 4, "double": true})),
            (json!({"text": "Ana"}), json!({"text": "ana"})),
            (json!({"text": "1"}), json!({"text": "1.0"})),
            (json!({"text": " "}), json!({})),
        ];
        for (a, b) in other {
            assert!(!same_args(&a, &b) && !same_args(&b, &a), "{a} {b}");
        }
    }

    #[test]
    fn typed_text_stays_out_of_the_messages() {
        let mut guard = LoopGuard::default();
        let args = json!({"text": "my secret note", "id": 3});
        for _ in 0..4 {
            let step = format!("{:?}", guard.check("type", &args));
            assert!(!step.contains("secret"), "{step}");
        }
        assert!(matches!(guard.check("type", &args), Step::Stuck(why) if why.contains("Check the field")));
        guard.screen_changed();
        let args = json!({"tool": "click", "x": 0.5, "y": 0.25});
        guard.check("click", &args);
        assert!(matches!(guard.check("click", &args), Step::Warn(note) if note.contains("click (0.500, 0.250)")));
    }

    #[test]
    fn many_different_calls_are_not_repeats_and_memory_stays_small() {
        let mut guard = LoopGuard::default();
        for x in 0..100 {
            assert_eq!(guard.check("click", &json!({"x": x * 20, "y": 5})), Step::Go);
        }
        assert_eq!(guard.past.len(), REMEMBERED);
    }
}
