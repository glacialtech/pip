//! Default-deny safety gate for tool calls — inspired by Jarvis's `decideTool()` +
//! PreToolUse hook. Every tool call is classified read-only / effectful / irreversible;
//! irreversible actions are refused unless the user turns on the single
//! `computerAccess.allowDangerous` toggle ("Let Pip run anything" in Settings → Computer).
//! This keeps Pip's full native power while gating the actions that can't be undone.

use serde_json::Value;

pub enum Class {
    ReadOnly,
    Effectful,
    /// Irreversible / high-stakes; the String explains why (shown to the model + user).
    Irreversible(String),
}

fn lower_arg(args: &Value, keys: &[&str]) -> String {
    for k in keys {
        if let Some(s) = args.get(k).and_then(|v| v.as_str()) {
            if !s.trim().is_empty() {
                return s.to_lowercase();
            }
        }
    }
    String::new()
}

/// A clicked/activated control label that implies a send / purchase / delete / publish.
fn is_risky_label(t: &str) -> bool {
    if t.is_empty() {
        return false;
    }
    static RE: once_cell::sync::Lazy<regex::Regex> = once_cell::sync::Lazy::new(|| {
        regex::Regex::new(r"(?i)\b(send|pay|buy|purchase|place\s+order|check\s*out|confirm\s+(payment|purchase|order|transfer)|delete|permanently\s+delete|remove|discard|empty\s+(the\s+)?(trash|bin|recycle)|unsubscribe|transfer|wire|withdraw|deposit|publish|post|tweet|uninstall|format|erase|wipe|factory\s+reset)\b").unwrap()
    });
    RE.is_match(t)
}

/// A write path that escapes the safe document/download areas into system locations.
fn is_dangerous_write_path(p: &str) -> bool {
    if p.is_empty() {
        return false;
    }
    let lp = p.replace('/', "\\").to_lowercase();
    lp.contains("..")
        || lp.contains("\\windows\\")
        || lp.contains("system32")
        || lp.contains("\\program files")
        || lp.starts_with("c:\\windows")
}

pub fn classify(tool: &str, args: &Value) -> Class {
    match tool {
        // Read-only / observational / visual-only (the mascot drawing overlays can't
        // change anything on the machine).
        "screen" | "game_observe" | "game_knowledge" | "screenshot" | "screen_text" | "ui_list" | "list" | "read" | "windows"
        | "move" | "wait" | "point" | "web_fetch" | "memory" | "routine" | "skill" | "board"
        | "draw" | "focus" => Class::ReadOnly,

        // Power state changes can't be undone.
        "power" => {
            let a = lower_arg(args, &["action"]);
            Class::Irreversible(format!("the power action '{}'", if a.is_empty() { "power".into() } else { a }))
        }

        // Destructive shell commands.
        "run" => {
            let cmd = lower_arg(args, &["cmd", "command"]);
            static RE: once_cell::sync::Lazy<regex::Regex> = once_cell::sync::Lazy::new(|| {
                regex::Regex::new(r"(?i)\brm\s+-rf?\b|\bdel\s+/[sqf]|\brd\s+/s|remove-item\b.*-recurse|format(-volume)?\s+[a-z]:|\bdiskpart\b|clear-disk|mkfs|\bshutdown\b|reg\s+delete|cipher\s+/w|rmdir\s+/s").unwrap()
            });
            if RE.is_match(&cmd) {
                Class::Irreversible("a destructive shell command".into())
            } else {
                Class::Effectful
            }
        }

        // Clicking a control whose label implies sending money/messages or deleting.
        "click_text" | "ui_click" => {
            let t = lower_arg(args, &["text", "name"]);
            if is_risky_label(&t) {
                Class::Irreversible(format!("clicking \"{}\"", t))
            } else {
                Class::Effectful
            }
        }

        // Overwriting something in a system location.
        "write" => {
            let path = lower_arg(args, &["path", "name"]);
            if is_dangerous_write_path(&path) {
                Class::Irreversible(format!("writing to \"{}\"", path))
            } else {
                Class::Effectful
            }
        }

        _ => Class::Effectful,
    }
}

/// Returns Ok to allow the call, or Err(reason) to refuse it. The single
/// `computerAccess.allowDangerous` toggle lets the user allow everything.
pub fn decide(tool: &str, args: &Value, cfg: &Value) -> Result<(), String> {
    let allow_dangerous = cfg
        .pointer("/computerAccess/allowDangerous")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if allow_dangerous {
        return Ok(());
    }
    match classify(tool, args) {
        Class::Irreversible(reason) => Err(format!(
            "Refused: {} looks irreversible. Turn on \"Let Pip run anything\" in Settings → Computer if you really want Pip to do this.",
            reason
        )),
        _ => Ok(()),
    }
}
