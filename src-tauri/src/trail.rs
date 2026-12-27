//! What the steps of a run led to: which text is new on the screen, where a click
//! went, and whether the same steps lead back to the same screen again and again.
//! `loop_guard` starts over when anything on the screen moves. A message that
//! comes and goes, or a moving advert, is enough for that, but not here.

use crate::desktop::Word;
use crate::loop_guard::same_args;
use serde_json::Value;
use std::collections::HashSet;

/// How much of the text must be the same for the screen to count as the same.
const SAME: f64 = 0.6;
const NEW_TEXTS: usize = 8;
/// Text this close to a click counts as being at that place.
const NEAR: f64 = 0.05;

struct Pressed {
    tool: String,
    args: Value,
    texts: HashSet<String>,
    rounds: usize,
}

#[derive(Default)]
pub struct Trail {
    before: Option<HashSet<String>>,
    pressed: Vec<Pressed>,
    last: Option<(String, Value)>,
    /// The step of the look before. The same one twice in a row is no circle: a
    /// + button is pressed like that.
    previous: Option<usize>,
    rounds: usize,
}

fn plain(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn alike(a: &HashSet<String>, b: &HashSet<String>) -> bool {
    let all = a.union(b).count();
    all > 0 && a.intersection(b).count() as f64 >= SAME * all as f64
}

fn place(args: &Value) -> Option<(f64, f64)> {
    let at = |key: &str| args.get(key).and_then(Value::as_f64).filter(|v| (0.0..=1.0).contains(v));
    Some((at("x")?, at("y")?))
}

impl Trail {
    /// A step is about to run.
    pub fn step(&mut self, tool: &str, args: &Value) {
        self.last = Some((tool.to_string(), args.clone()));
    }

    /// How often in a row a step led back to a screen it had led to before.
    pub fn rounds(&self) -> usize {
        self.rounds
    }

    /// The screen after the steps. Gives what the model should know about it.
    pub fn look(&mut self, words: &[Word]) -> String {
        let texts: HashSet<String> = words.iter().map(|w| plain(&w.text)).filter(|t| t.chars().count() > 2).collect();
        let before = self.before.replace(texts.clone());
        let Some((tool, args)) = self.last.take() else { return String::new() };
        let mut out = String::new();

        if let Some(before) = before {
            let new: Vec<&str> = words
                .iter()
                .filter(|w| {
                    let bare = plain(&w.text);
                    bare.chars().count() > 3 && !before.iter().any(|old| old.contains(&bare) || bare.contains(old.as_str()) && old.len() * 2 > bare.len())
                })
                .map(|w| w.text.as_str())
                .take(NEW_TEXTS)
                .collect();
            if !new.is_empty() {
                out.push_str(&format!("\nNew text since the look before: \"{}\".", new.join("\", \"")));
            }
        }
        if let (true, Some((x, y))) = (tool == "click" && args.get("id").is_none(), place(&args)) {
            let far = |w: &Word| ((w.x - x).powi(2) + (w.y - y).powi(2)).sqrt();
            let near = words.iter().filter(|w| plain(&w.text).chars().count() > 2 && far(w) <= NEAR).min_by(|a, b| far(a).total_cmp(&far(b)));
            out.push_str(&match near {
                Some(w) => format!("\nYour click went to ({x:.3}, {y:.3}). The nearest text there is \"{}\" at ({:.3}, {:.3}).", w.text, w.x, w.y),
                None => format!("\nYour click went to ({x:.3}, {y:.3}). There is no text close to it; check that this is really inside the thing you meant."),
            });
        }

        let known = self.pressed.iter().position(|p| p.tool == tool && same_args(&p.args, &args));
        match known {
            Some(at) if self.previous != Some(at) => {
                let pressed = &mut self.pressed[at];
                if alike(&pressed.texts, &texts) {
                    pressed.rounds += 1;
                } else {
                    pressed.rounds = 0;
                }
                pressed.texts = texts;
                self.rounds = pressed.rounds;
                if pressed.rounds > 0 {
                    out.push_str(&format!(
                        "\nYOU ARE GOING ROUND IN CIRCLES: you did this same step {} times, with others in between, and the screen is the same as after the first time. Do not do it again now. An earlier step did not work. Say to yourself which one, and do that one in another way or at another place.",
                        pressed.rounds + 1
                    ));
                }
            }
            Some(_) => {}
            None => self.pressed.push(Pressed { tool, args, texts, rounds: 0 }),
        }
        self.previous = known.or(Some(self.pressed.len() - 1));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn words(texts: &[&str]) -> Vec<Word> {
        texts.iter().enumerate().map(|(i, t)| Word { x: 0.1 * i as f64, y: 0.5, text: t.to_string() }).collect()
    }

    #[test]
    fn different_tries_before_the_same_dead_button_are_a_circle() {
        let mut trail = Trail::default();
        let page = ["Settings", "Name", "Address", "Country", "Send", "Cancel"];
        trail.look(&words(&page));
        for n in 0..5 {
            trail.step("click", &json!({ "x": 0.3 + 0.05 * n as f64, "y": 0.2 }));
            trail.look(&words(&page));
            trail.step("click", &json!({ "x": 0.9, "y": 0.9 }));
            let mut now = page.to_vec();
            now.push("Choose a country first");
            let news = trail.look(&words(&now));
            assert!(news.contains("Choose a country first"), "{news}");
            assert_eq!(news.contains("CIRCLES"), n > 0, "{n} {news}");
            assert_eq!(trail.rounds(), n);
        }
    }

    #[test]
    fn repeating_one_step_or_moving_on_is_no_circle() {
        let mut trail = Trail::default();
        for _ in 0..9 {
            trail.step("click", &json!({ "id": 4 }));
            assert!(!trail.look(&words(&["Volume", "Quiet", "Loud"])).contains("CIRCLES"));
        }
        let mut trail = Trail::default();
        for n in 0..6 {
            let (a, b, c) = (format!("Question {n}00"), format!("Answer {n}11"), format!("Hint {n}22"));
            trail.step("click", &json!({ "id": n + 10 }));
            trail.look(&words(&[&a, &b]));
            trail.step("click", &json!({ "id": 5 }));
            assert!(!trail.look(&words(&[&a, &b, &c])).contains("CIRCLES"));
        }
        assert_eq!(trail.rounds(), 0);
    }

    #[test]
    fn a_click_is_told_where_it_went() {
        let mut trail = Trail::default();
        trail.step("click", &json!({ "x": 0.11, "y": 0.51 }));
        assert!(trail.look(&words(&["Zero", "Tenth"])).contains("\"Tenth\" at (0.100, 0.500)"));
        trail.step("click", &json!({ "x": 0.8, "y": 0.1 }));
        assert!(trail.look(&words(&["Zero", "Tenth"])).contains("no text close"));
    }
}
