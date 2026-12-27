//! Places a call names by what is written on the screen, looked up at the moment
//! the call runs. So several steps on a map or a page that moves fit into one
//! answer: zoom in on a word, then again, then click it.

use crate::desktop::Word;
use serde_json::{json, Value};

/// Letters in pictures are often read with one mistake.
const FORGIVE_FROM: usize = 5;
/// Two words closer than this say nothing exact about the scale of a map.
const SPAN_MIN: f64 = 60.0;

fn text_at(call: &Value) -> Option<&str> {
    call.get("at").and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty())
}

/// Whether the place of this call is looked up on the live screen.
pub fn is_live(tool: &str, call: &Value) -> bool {
    matches!(tool, "click" | "move" | "scroll")
        && (text_at(call).is_some() || call.get("geo").is_some_and(Value::is_object))
        && call.get("id").is_none_or(Value::is_null)
}

fn plain(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// At most one letter wrong, missing or too many.
fn nearly(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().min(b.len()) < FORGIVE_FROM || a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[same..], &b[same..]);
    match a.len().cmp(&b.len()) {
        std::cmp::Ordering::Equal => a.is_empty() || a[1..] == b[1..],
        std::cmp::Ordering::Greater => a[1..] == *b,
        std::cmp::Ordering::Less => *a == b[1..],
    }
}

/// The spots where a text stands, only the best kind of match.
fn spots(words: &[Word], wanted: &str) -> Vec<(f64, f64)> {
    let wanted = plain(wanted);
    if wanted.is_empty() {
        return Vec::new();
    }
    let kinds: [&dyn Fn(&str) -> bool; 3] = [
        &|w| w == wanted,
        &|w| nearly(w, &wanted),
        &|w| wanted.chars().count() >= 3 && w.contains(&wanted),
    ];
    kinds
        .iter()
        .map(|fits| words.iter().filter(|w| fits(&plain(&w.text))).map(|w| (w.x, w.y)).collect::<Vec<_>>())
        .find(|found| !found.is_empty())
        .unwrap_or_default()
}

/// Web maps show the earth this way: a straight line up and right for every zoom.
fn on_map(lat: f64, lon: f64) -> (f64, f64) {
    let lat = lat.clamp(-85.0, 85.0).to_radians();
    (lon.to_radians(), -(std::f64::consts::FRAC_PI_4 + lat / 2.0).tan().ln())
}

fn number(value: &Value, key: &str, most: f64) -> Option<f64> {
    let v = value.get(key)?;
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).filter(|v| v.abs() <= most)
}

struct Fit {
    scale: f64,
    shift: (f64, f64),
    /// How far the words lie from where the map has them, in pixels.
    off: f64,
    used: Vec<(f64, f64)>,
}

fn fit(pairs: &[((f64, f64), (f64, f64))]) -> Option<Fit> {
    let n = pairs.len() as f64;
    let middle = |of: &dyn Fn(&((f64, f64), (f64, f64))) -> (f64, f64)| {
        let sum = pairs.iter().map(of).fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
        (sum.0 / n, sum.1 / n)
    };
    let (m, p) = (middle(&|x| x.0), middle(&|x| x.1));
    let (mut both, mut own) = (0.0, 0.0);
    for (a, b) in pairs {
        let (da, db) = ((a.0 - m.0, a.1 - m.1), (b.0 - p.0, b.1 - p.1));
        both += da.0 * db.0 + da.1 * db.1;
        own += da.0 * da.0 + da.1 * da.1;
    }
    let scale = both / own;
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let shift = (p.0 - scale * m.0, p.1 - scale * m.1);
    let off = pairs
        .iter()
        .map(|(a, b)| (scale * a.0 + shift.0 - b.0).hypot(scale * a.1 + shift.1 - b.1))
        .fold(0.0, f64::max);
    Some(Fit { scale, shift, off, used: pairs.iter().map(|x| x.1).collect() })
}

/// Works out where a latitude and longitude lies on the map in view, from words
/// on it whose own latitude and longitude the model knows.
fn on_earth(geo: &Value, words: &[Word], (w, h): (f64, f64)) -> Result<((f64, f64), String), String> {
    let (Some(lat), Some(lon)) = (number(geo, "lat", 90.0), number(geo, "lon", 180.0)) else {
        return Err("`geo` needs `lat` and `lon` in degrees.".into());
    };
    let known = geo.get("known").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    // Longitudes count from the target, so a map across the date line works too.
    let near = |other: f64| lon + (other - lon + 540.0).rem_euclid(360.0) - 180.0;
    let mut seen = Vec::new();
    let mut missing = Vec::new();
    for item in known.iter().take(12) {
        let name = item.get("text").and_then(Value::as_str).unwrap_or("");
        let (Some(a), Some(b)) = (number(item, "lat", 90.0), number(item, "lon", 180.0)) else { continue };
        let at = spots(words, name);
        if at.is_empty() {
            missing.push(name.to_string());
        } else {
            seen.push((on_map(a, near(b)), at.into_iter().take(6).map(|(x, y)| (x * w, y * h)).collect::<Vec<_>>()));
        }
    }
    let lost = if missing.is_empty() { String::new() } else { format!(" Not on the screen: {}.", missing.join(", ")) };
    if seen.len() < 2 {
        return Err(format!("`geo` needs at least two words in `known` that stand on the map now.{lost}"));
    }
    // A name may stand in several places and a label may be misread, so every
    // pair of words proposes a map, and the one most words agree with wins.
    let mut best: Option<Fit> = None;
    for (i, (ma, aa)) in seen.iter().enumerate() {
        for (mb, bb) in &seen[i + 1..] {
            for a in aa {
                for b in bb {
                    let span = (a.0 - b.0).hypot(a.1 - b.1);
                    let Some(guess) = fit(&[(*ma, *a), (*mb, *b)]).filter(|_| span >= SPAN_MIN) else { continue };
                    let allow = (span * 0.12).max(16.0);
                    if guess.off > allow {
                        continue;
                    }
                    let agree: Vec<_> = seen
                        .iter()
                        .filter_map(|(m, at)| {
                            let p = (guess.scale * m.0 + guess.shift.0, guess.scale * m.1 + guess.shift.1);
                            let far = |q: &(f64, f64)| (q.0 - p.0).hypot(q.1 - p.1);
                            let q = at.iter().min_by(|x, y| far(x).total_cmp(&far(y)))?;
                            (far(q) <= allow).then_some((*m, *q))
                        })
                        .collect();
                    let Some(new) = fit(&agree) else { continue };
                    let better = best.as_ref().is_none_or(|old| {
                        (new.used.len(), -new.off) > (old.used.len(), -old.off)
                    });
                    if better {
                        best = Some(new);
                    }
                }
            }
        }
    }
    let Some(map) = best else {
        return Err(format!("The words in `known` do not fit one map. Check their coordinates, or take words that are farther apart.{lost}"));
    };
    let m = on_map(lat, lon);
    let (x, y) = (map.scale * m.0 + map.shift.0, map.scale * m.1 + map.shift.1);
    let edge = |of: fn(&(f64, f64)) -> f64| {
        let (lo, hi) = map.used.iter().map(of).fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
        (lo, hi)
    };
    let ((x0, x1), (y0, y1)) = (edge(|p| p.0), edge(|p| p.1));
    // Beyond the words the map may end and something else begin.
    let reach = (x1 - x0).max(y1 - y0) + 60.0;
    if x < (x0 - reach).max(0.0) || x > (x1 + reach).min(w - 1.0) || y < (y0 - reach).max(0.0) || y > (y1 + reach).min(h - 1.0) {
        let side = match ((x < x0, x > x1), (y < y0, y > y1)) {
            ((l, r), (u, d)) => format!("{}{}", if u { "above " } else if d { "below " } else { "" }, if l { "left of" } else if r { "right of" } else { "" }),
        };
        return Err(format!("That place lies far {} the words in view. Pan or zoom out first, then name words around it.", side.trim()));
    }
    let note = format!("placed from {} words, about {} px exact", map.used.len(), map.off.round().max(3.0));
    Ok(((x / w, y / h), note))
}

/// The call with its place as `x` and `y`, and how the place was found.
pub fn resolve(call: &Value, words: &[Word], size: (i32, i32), pointer: (f64, f64)) -> Result<(Value, String), String> {
    let (w, h) = (size.0.max(1) as f64, size.1.max(1) as f64);
    let ((mut x, mut y), note) = if let Some(geo) = call.get("geo").filter(|v| v.is_object()) {
        on_earth(geo, words, (w, h))?
    } else {
        let wanted = text_at(call).unwrap_or("");
        let from = (number(call, "x", 1.0).unwrap_or(pointer.0), number(call, "y", 1.0).unwrap_or(pointer.1));
        let far = |p: &(f64, f64)| ((p.0 - from.0) * w).hypot((p.1 - from.1) * h);
        let all = spots(words, wanted);
        let Some(&at) = all.iter().min_by(|a, b| far(a).total_cmp(&far(b))) else {
            return Err(format!("\"{wanted}\" does not stand on the screen now."));
        };
        let more = if all.len() > 1 { format!(", the nearest of {}", all.len()) } else { String::new() };
        (at, format!("at \"{wanted}\"{more}"))
    };
    x += number(call, "dx", 1.0).unwrap_or(0.0);
    y += number(call, "dy", 1.0).unwrap_or(0.0);
    let mut call = call.clone();
    if let Some(args) = call.as_object_mut() {
        for key in ["at", "geo", "dx", "dy", "closeup"] {
            args.remove(key);
        }
        args.insert("x".into(), json!(x.clamp(0.0, 1.0)));
        args.insert("y".into(), json!(y.clamp(0.0, 1.0)));
    }
    Ok((call, note))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (i32, i32) = (1920, 1080);

    fn word(x: f64, y: f64, text: &str) -> Word {
        Word { x, y, text: text.into() }
    }

    /// A map with a known scale, and where it shows a place.
    fn shown(lat: f64, lon: f64) -> (f64, f64) {
        let (m, zero) = (on_map(lat, lon), on_map(46.0, 14.0));
        ((1400.0 + (m.0 - zero.0) * 4000.0) / 1920.0, (700.0 + (m.1 - zero.1) * 4000.0) / 1080.0)
    }

    #[test]
    fn a_word_gives_the_place_and_the_nearest_one_wins() {
        let words = [word(0.2, 0.2, "Maribor"), word(0.7, 0.6, "Maribor"), word(0.5, 0.5, "Graz")];
        let go = |call: Value| resolve(&call, &words, SIZE, (0.7, 0.5)).unwrap().0;
        assert_eq!(go(json!({ "at": "maribor", "amount": 5 })), json!({ "x": 0.7, "y": 0.6, "amount": 5 }));
        assert_eq!(go(json!({ "at": "Maribor", "x": 0.1, "y": 0.1 }))["x"], 0.2);
        assert_eq!(go(json!({ "at": "Maribar" }))["x"], 0.7);
        assert_eq!(go(json!({ "at": "Graz", "dx": 0.1 }))["x"], 0.6);
        assert!(resolve(&json!({ "at": "Wien" }), &words, SIZE, (0.5, 0.5)).is_err());
        // Short words are not guessed.
        assert!(resolve(&json!({ "at": "Grax" }), &words, SIZE, (0.5, 0.5)).is_err());
    }

    #[test]
    fn a_place_on_earth_is_worked_out_from_words_on_the_map() {
        let at = |lat, lon, text| { let p = shown(lat, lon); word(p.0, p.1 + 0.006, text) };
        // One name stands somewhere else on the screen as well.
        let words = [at(48.21, 16.37, "Wien"), at(45.81, 15.98, "Zagreb"), at(45.44, 12.33, "Venezia"), word(0.1, 0.1, "Zagreb"), word(0.05, 0.9, "Guess")];
        let known = json!([{ "text": "Wien", "lat": 48.21, "lon": 16.37 }, { "text": "Zagreb", "lat": 45.81, "lon": 15.98 },
            { "text": "Venezia", "lat": 45.44, "lon": 12.33 }, { "text": "Praha", "lat": 50.08, "lon": 14.43 }]);
        let (call, note) = resolve(&json!({ "geo": { "lat": 46.05, "lon": 14.51, "known": known } }), &words, SIZE, (0.0, 0.0)).unwrap();
        let want = shown(46.05, 14.51);
        assert!((call["x"].as_f64().unwrap() - want.0).abs() * 1920.0 < 2.0, "{call}");
        assert!((call["y"].as_f64().unwrap() - want.1).abs() * 1080.0 < 9.0, "{call}");
        assert!(note.contains("3 words"), "{note}");
    }

    #[test]
    fn a_place_that_cannot_be_worked_out_is_refused() {
        let at = |lat, lon, text| { let p = shown(lat, lon); word(p.0, p.1, text) };
        let words = [at(48.21, 16.37, "Wien"), at(45.81, 15.98, "Zagreb")];
        let go = |lat: f64, lon: f64, known: Value| resolve(&json!({ "geo": { "lat": lat, "lon": lon, "known": known } }), &words, SIZE, (0.0, 0.0));
        let (wien, zagreb) = (json!({ "text": "Wien", "lat": 48.21, "lon": 16.37 }), json!({ "text": "Zagreb", "lat": 45.81, "lon": 15.98 }));
        assert!(go(46.0, 15.0, json!([wien])).unwrap_err().contains("at least two"));
        assert!(go(-33.0, 151.0, json!([wien, zagreb])).unwrap_err().contains("far"));
        // Wrong coordinates: Zagreb is not north of Vienna.
        assert!(go(46.0, 15.0, json!([wien, { "text": "Zagreb", "lat": 52.0, "lon": 16.0 }])).unwrap_err().contains("do not fit"));
        assert!(go(95.0, 15.0, json!([wien, zagreb])).is_err());
    }

    #[test]
    fn only_calls_without_a_number_are_looked_up() {
        assert!(is_live("scroll", &json!({ "at": "Wien", "amount": 5 })));
        assert!(is_live("click", &json!({ "geo": { "lat": 1, "lon": 2 } })));
        assert!(!is_live("click", &json!({ "at": "Wien", "id": 4 })));
        assert!(!is_live("type", &json!({ "at": "Wien" })));
        assert!(!is_live("click", &json!({ "x": 0.5, "y": 0.5, "at": "" })));
    }
}
