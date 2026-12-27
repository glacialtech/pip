// Ported from Freefall (MIT, Copyright (c) 2026 Freefall contributors).
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const REPEAT_WINDOW: Duration = Duration::from_secs(15);
const NOTCH: i64 = 1;
const MAX_NOTCHES: i64 = 30;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LastScroll {
    pub at: Instant,
    pub amount: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Matched {
    pub calls: Vec<Value>,
    pub scroll: Option<LastScroll>,
    pub label: String,
}

fn simple_name(text: &str) -> bool {
    !text.is_empty()
        && text.chars().count() <= 60
        && text.split_whitespace().count() <= 4
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || " .'&+~/-_".contains(c))
        && !text.to_lowercase().split_whitespace().any(|w| {
            matches!(
                w,
                "and"
                    | "then"
                    | "in"
                    | "into"
                    | "on"
                    | "to"
                    | "with"
                    | "for"
                    | "from"
                    | "about"
                    | "after"
                    | "before"
                    | "und"
                    | "dann"
                    | "u"
                    | "zatim"
                    | "i"
                    | "na"
                    | "sa"
                    | "do"
                    | "za"
                    | "posle"
                    | "prije"
            )
        })
}

fn is_browser(app: &str) -> bool {
    let name = app.trim().trim_end_matches(".exe").to_lowercase();
    [
        "chrome", "chromium", "edge", "msedge", "firefox", "brave", "opera", "vivaldi",
    ]
    .iter()
    .any(|family| name == *family || name.starts_with(&format!("{} ", family)))
        || name.starts_with("google chrome")
        || name.starts_with("microsoft edge")
        || name.starts_with("mozilla firefox")
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    if !head.eq_ignore_ascii_case(prefix) {
        return None;
    }
    let rest = &s[prefix.len()..];
    let rest = rest.strip_prefix(',').unwrap_or(rest);
    if !rest.is_empty() && rest.starts_with(char::is_whitespace) {
        Some(rest.trim_start())
    } else {
        None
    }
}

fn strip_suffix_ci<'a>(s: &'a str, suffix: &str) -> Option<&'a str> {
    let cut = s.len().checked_sub(suffix.len())?;
    let tail = s.get(cut..)?;
    if !tail.eq_ignore_ascii_case(suffix) {
        return None;
    }
    let head = &s[..cut];
    if !head.is_empty() && (head.ends_with(char::is_whitespace) || head.ends_with(',')) {
        Some(head.trim_end_matches(|c: char| c.is_whitespace() || c == ','))
    } else {
        None
    }
}

fn is_open_filler(s: &str) -> bool {
    [
        "molim te",
        "please",
        "molim",
        "for me",
        "za mene",
        "now",
        "sada",
        "sad",
        "mi",
        "the",
        "a",
        "my",
        "moj",
        "moju",
        "moje",
        "application",
        "aplikaciju",
        "window",
        "prozor",
        "app",
    ]
    .iter()
    .any(|f| s.eq_ignore_ascii_case(f))
}

/// Extracts the target from an English or Bosnian "open X" / "otvori X" command,
/// removing polite words and generic app fillers at both ends.
fn extract_open_target(input: &str) -> Option<&str> {
    let mut rest = input.trim();
    loop {
        let next = ["molim te", "please", "molim"]
            .iter()
            .find_map(|p| strip_prefix_ci(rest, p));
        match next {
            Some(r) => rest = r,
            None => break,
        }
    }
    rest = strip_prefix_ci(rest, "open").or_else(|| strip_prefix_ci(rest, "otvori"))?;
    loop {
        if is_open_filler(rest) {
            return None;
        }
        let next = [
            "molim te",
            "please",
            "molim",
            "for me",
            "za mene",
            "now",
            "sada",
            "sad",
            "application",
            "aplikaciju",
            "window",
            "prozor",
            "app",
        ]
        .iter()
        .find_map(|s| strip_suffix_ci(rest, s));
        match next {
            Some(r) => rest = r,
            None => break,
        }
    }
    loop {
        if is_open_filler(rest) {
            return None;
        }
        let next = [
            "molim te",
            "please",
            "molim",
            "mi",
            "the",
            "a",
            "my",
            "moj",
            "moju",
            "moje",
            "application",
            "aplikaciju",
            "app",
        ]
        .iter()
        .find_map(|p| strip_prefix_ci(rest, p));
        match next {
            Some(r) => rest = r,
            None => break,
        }
    }
    let target = rest.trim().trim_matches(['"', '\'']).trim();
    if target.is_empty() || is_open_filler(target) {
        None
    } else {
        Some(target)
    }
}

/// The target of a message that is nothing but "open X".
pub fn open_request(text: &str) -> Option<String> {
    let matched = match_command(text, None, Instant::now(), "")?;
    let call = matched.calls.first()?;
    (call["tool"] == "open").then(|| call["target"].as_str().map(str::to_string))?
}

fn is_bare_placeholder(target: &str) -> bool {
    matches!(
        target.to_lowercase().as_str(),
        "it" | "this" | "that" | "to" | "ovo" | "ono"
    )
}

fn key(keys: &str, label: &str) -> Matched {
    Matched {
        calls: vec![json!({"tool":"key", "keys":keys})],
        scroll: None,
        label: label.into(),
    }
}

pub fn match_command(
    text: &str,
    last_scroll: Option<&LastScroll>,
    now: Instant,
    app: &str,
) -> Option<Matched> {
    let raw = text.trim();
    let low_raw = raw.to_lowercase();
    let literal = low_raw.starts_with("type ")
        || low_raw.contains("https://")
        || low_raw.contains("http://");
    let input = if literal { raw } else { raw.trim_end_matches(['.', '!', '?']).trim() };
    if input.is_empty() || input.len() > 200 || input.lines().count() != 1 {
        return None;
    }
    let lower = input.to_lowercase();
    let normalized = lower
        .replace('đ', "d")
        .replace('š', "s")
        .replace('č', "c")
        .replace('ć', "c")
        .replace('ž', "z");
    let words: Vec<&str> = normalized.split_whitespace().collect();

    // A one-step application or URL request. Multi-part instructions stay with the model.
    if let Some(target) = extract_open_target(input) {
        if target.eq_ignore_ascii_case("new tab")
            || target.eq_ignore_ascii_case("novu karticu")
            || target.eq_ignore_ascii_case("nova kartica")
        {
            return is_browser(app).then(|| key("ctrl+t", "New tab"));
        }
        if !is_bare_placeholder(target)
            && (simple_name(target)
                || (target.starts_with("https://") && !target.contains(char::is_whitespace)))
        {
            return Some(Matched {
                calls: vec![json!({"tool":"open", "target":target})],
                scroll: None,
                label: format!("Open {}", target),
            });
        }
    }

    if words.len() >= 2 && (words[0] == "scroll" || words[0] == "skrolaj" || words[0] == "pomeraj")
    {
        let direction = match words[1] {
            "down" | "dolje" | "dole" => 1,
            "up" | "gore" => -1,
            _ => 0,
        };
        if direction != 0 && words.len() <= 5 {
            // Extra instructions must go to the model, never be silently dropped.
            if words[2..].iter().any(|w| w.parse::<i64>().is_err() && !matches!(*w,
                "a" | "bit" | "lot" | "malo" | "puno" | "half" | "pola" |
                "page" | "pages" | "screen" | "screens" | "stranica" | "stranice"))
                || words[2..].iter().filter(|w| w.parse::<i64>().is_ok()).count() > 1 {
                return None;
            }
            let page_words = words.iter().any(|w| {
                matches!(
                    *w,
                    "page" | "pages" | "screen" | "screens" | "stranica" | "stranice"
                )
            });
            let amount = if page_words {
                let half = words.contains(&"half") || words.contains(&"pola");
                let pages = words
                    .iter()
                    .find_map(|w| w.parse::<i64>().ok())
                    .unwrap_or(1);
                if !(1..=10).contains(&pages) {
                    return None;
                }
                -direction * NOTCH * if half { 3 } else { pages * 7 }
            } else {
                let count = words
                    .iter()
                    .find_map(|w| w.parse::<i64>().ok())
                    .unwrap_or_else(|| {
                        if words.contains(&"lot") || words.contains(&"puno") {
                            8
                        } else if words.contains(&"bit") || words.contains(&"malo") {
                            1
                        } else {
                            3
                        }
                    });
                if !(1..=MAX_NOTCHES).contains(&count) {
                    return None;
                }
                -direction * count * NOTCH
            };
            return Some(Matched {
                calls: vec![json!({"tool":"scroll", "amount":amount})],
                scroll: Some(LastScroll { at: now, amount }),
                label: format!("Scroll {}", if direction > 0 { "down" } else { "up" }),
            });
        }
    }

    if words.len() == 2
        && ((words[0] == "page" && matches!(words[1], "down" | "up"))
            || (words[0] == "stranica" && matches!(words[1], "dolje" | "dole" | "gore")))
    {
        let down = matches!(words[1], "down" | "dolje" | "dole");
        let amount = if down { -NOTCH * 7 } else { NOTCH * 7 };
        return Some(Matched {
            calls: vec![json!({"tool":"scroll", "amount":amount})],
            scroll: Some(LastScroll { at: now, amount }),
            label: if down {
                "Page down".into()
            } else {
                "Page up".into()
            },
        });
    }

    if matches!(
        normalized.as_str(),
        "again"
            | "once more"
            | "one more time"
            | "another page"
            | "one more page"
            | "jos jednom"
            | "još jednom"
            | "jos malo"
            | "još malo"
            | "opet"
    ) {
        let previous = last_scroll?;
        if now.checked_duration_since(previous.at)? > REPEAT_WINDOW {
            return None;
        }
        let amount = if normalized.contains("malo")
            || normalized.contains("more") && normalized != "once more"
        {
            previous.amount.signum() * (previous.amount.abs() / 2).max(1)
        } else {
            previous.amount
        };
        return Some(Matched {
            calls: vec![json!({"tool":"scroll", "amount":amount})],
            scroll: Some(LastScroll { at: now, amount }),
            label: "Scroll again".into(),
        });
    }

    if words.len() == 2
        && matches!(words[0], "next" | "sljedeca" | "sledeca" | "prethodna")
        && matches!(words[1], "tab" | "kartica")
    {
        return Some(if words[0] == "prethodna" {
            key("ctrl+shift+tab", "Previous tab")
        } else {
            key("ctrl+tab", "Next tab")
        });
    }
    if matches!(normalized.as_str(), "previous tab" | "prev tab") {
        return Some(key("ctrl+shift+tab", "Previous tab"));
    }

    let undo = matches!(
        normalized.as_str(),
        "undo"
            | "undo that"
            | "deshacer"
            | "deshace"
            | "ponisti"
            | "poništi"
            | "vrati"
            | "vrati to"
    );
    if undo {
        return Some(key("ctrl+z", "Undo"));
    }
    if is_browser(app) {
        let shortcut = match normalized.as_str() {
            "find"
            | "find on this page"
            | "find on the page"
            | "buscar en esta pagina"
            | "trazi na ovoj stranici"
            | "traži na ovoj stranici" => Some(("ctrl+f", "Find on page")),
            "back" | "go back" | "atras" | "atrag" | "nazad" => Some(("alt+left", "Go back")),
            "forward" | "go forward" | "adelante" | "naprijed" => Some(("alt+right", "Go forward")),
            "reload" | "refresh" | "recargar" | "osvjezi" | "osvježi" => {
                Some(("ctrl+r", "Reload page"))
            }
            "new tab" | "open new tab" | "nueva pestana" | "nova kartica" => {
                Some(("ctrl+t", "New tab"))
            }
            "zoom in" | "zum in" | "povecaj" | "povećaj" => Some(("ctrl+=", "Zoom in")),
            "zoom out" | "smanji" => Some(("ctrl+-", "Zoom out")),
            _ => None,
        };
        if let Some((keys, label)) = shortcut {
            return Some(key(keys, label));
        }
    }

    if let Some(body) = input
        .strip_prefix("type ")
        .or_else(|| input.strip_prefix("Type "))
    {
        let body = body.trim();
        let quoted = body.len() >= 2
            && ((body.starts_with('"') && body.ends_with('"'))
                || (body.starts_with('\'') && body.ends_with('\'')));
        let text = if quoted {
            &body[1..body.len() - 1]
        } else {
            body
        };
        let task_words = [
            " and ", " then ", " in ", " into ", " on ", " to ", " with ", " za ", " pa ",
            " i onda ",
        ];
        if !text.is_empty()
            && text.len() <= 2000
            && !text.contains('\n')
            && text.chars().all(|c| !c.is_control())
            && (quoted
                || (!task_words.iter().any(|w| text.to_lowercase().contains(w))
                    && !text.to_lowercase().starts_with("a ")
                    && !text.to_lowercase().starts_with("the ")))
        {
            return Some(Matched {
                calls: vec![json!({"tool":"type", "text":text})],
                scroll: None,
                label: "Type text".into(),
            });
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_text_and_urls_keep_punctuation_and_compound_scrolls_fall_through() {
        let now = Instant::now();
        assert_eq!(match_command("type hello!", None, now, "notepad").unwrap().calls[0]["text"], "hello!");
        assert_eq!(match_command("open https://example.com/?", None, now, "chrome").unwrap().calls[0]["target"], "https://example.com/?");
        assert!(match_command("scroll down and click", None, now, "chrome").is_none());
        assert!(match_command("scroll down 2 3", None, now, "chrome").is_none());
        assert_eq!(match_command("open new tab", None, now, "chrome").unwrap().calls[0]["keys"], "ctrl+t");
        assert!(match_command("open new tab", None, now, "notepad").is_none());
    }

    #[test]
    fn simple_commands_match_and_compounds_stay_with_model() {
        let now = Instant::now();
        assert_eq!(
            match_command("open notepad", None, now, "").unwrap().calls[0]["target"],
            "notepad"
        );
        assert!(match_command("Open olx.ba find my saved listings", None, now, "chrome").is_none());
        assert!(match_command("open settings and enable dark mode", None, now, "").is_none());
        assert_eq!(
            match_command("type \"hello there\"", None, now, "")
                .unwrap()
                .calls[0]["text"],
            "hello there"
        );
        assert!(match_command("type a reply to Anna", None, now, "").is_none());
    }

    #[test]
    fn scroll_repeat_and_language_shortcuts_are_bounded() {
        let now = Instant::now();
        let down = match_command("scroll down 2", None, now, "").unwrap();
        assert_eq!(down.calls[0]["amount"], -2);
        assert_eq!(
            match_command("scroll dolje 2", None, now, "")
                .unwrap()
                .calls[0]["amount"],
            -2
        );
        assert_eq!(match_command("scroll down", None, now, "").unwrap().calls[0]["amount"], -3);
        assert_eq!(match_command("scroll down a bit", None, now, "").unwrap().calls[0]["amount"], -1);
        assert_eq!(match_command("scroll down a lot", None, now, "").unwrap().calls[0]["amount"], -8);
        assert_eq!(match_command("page down", None, now, "").unwrap().calls[0]["amount"], -7);
        assert_eq!(match_command("page up", None, now, "").unwrap().calls[0]["amount"], 7);
        let repeated = match_command(
            "jo\u{0161} malo",
            down.scroll.as_ref(),
            now + Duration::from_secs(2),
            "",
        )
        .unwrap();
        assert_eq!(repeated.calls[0]["amount"], -1);
        assert!(match_command(
            "again",
            down.scroll.as_ref(),
            now + Duration::from_secs(16),
            ""
        )
        .is_none());
        assert_eq!(
            match_command("naprijed", None, now, "chrome")
                .unwrap()
                .calls[0]["keys"],
            "alt+right"
        );
        assert!(match_command("naprijed", None, now, "notepad").is_none());
    }

    #[test]
    fn open_strips_polite_words_and_supports_bosnian() {
        let now = Instant::now();
        for (input, want) in [
            ("open the calculator", "calculator"),
            ("open my downloads", "downloads"),
            ("open spotify please", "spotify"),
            ("please open spotify", "spotify"),
            ("please open the Spotify app for me now", "Spotify"),
            ("otvori spotify", "spotify"),
            ("Otvori Spotify molim te", "Spotify"),
            ("molim te otvori Spotify", "Spotify"),
            ("molim te, otvori aplikaciju Spotify", "Spotify"),
            ("otvori Spotify aplikaciju molim te", "Spotify"),
            ("otvori mi kalkulator", "kalkulator"),
            ("otvori https://olx.ba/?", "https://olx.ba/?"),
        ] {
            let matched = match_command(input, None, now, "").unwrap_or_else(|| panic!("missed: {}", input));
            assert_eq!(matched.calls[0]["tool"], "open", "{}", input);
            assert_eq!(matched.calls[0]["target"], want, "{}", input);
        }
        assert_eq!(
            match_command("otvori novu karticu", None, now, "chrome").unwrap().calls[0]["keys"],
            "ctrl+t"
        );
        assert!(match_command("open it", None, now, "").is_none());
        assert!(match_command("otvori to", None, now, "").is_none());
        assert!(match_command("open please", None, now, "").is_none());
        assert!(match_command("otvori molim te", None, now, "").is_none());
        assert!(match_command("otvori settings i ukljuci dark mode", None, now, "").is_none());
    }
}
