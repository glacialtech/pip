//! Wispr-Flow-style rewriting: turn rough words into a better AI prompt, make a sentence
//! sound sharper but still human, polish, shorten, change tone. The result always lands
//! on the clipboard and can optionally be pasted over the user's selection.
//!
//! Used three ways:
//! - the `rewrite` chat tool ("make my prompt better: …", "make this sound smarter"),
//! - the dictation / copy-transcript hotkeys, when the spoken words start with a command
//!   ("make my prompt better, write me a script that …"),
//! - `run` from IPC for any UI button that wants it.

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;

/// Rules shared by every style. They target the tells people (and detectors) notice in
/// machine-written text: stock vocabulary, em dashes, tidy triplets, summary endings,
/// uniform sentence rhythm, and padding.
const HUMAN_RULES: &str = "Write like a sharp person typing, not like an AI assistant:\n\
- Keep the writer's meaning, facts, names, and language. Never add claims, details, greetings, or sign-offs they didn't imply.\n\
- Plain, specific words over fancy ones. Do NOT use: delve, tapestry, testament, pivotal, crucial, vital, landscape, realm, robust, seamless, leverage, foster, elevate, unlock, embark, intricate, multifaceted, nuanced, boast, showcase, underscore, navigate (figuratively), moreover, furthermore, additionally, ultimately, in conclusion, it's worth noting, in today's world.\n\
- No em dashes (—). Use a comma, a period, or parentheses instead.\n\
- Mix short and longer sentences. Use contractions where a person would.\n\
- No \"not only X but also Y\", no forced lists of three, no closing line that restates the point.\n\
- Don't hedge or pad. Don't add exclamation marks or emoji that weren't there.\n\
- Output ONLY the rewritten text. No quotes around it, no label, no explanation, no alternatives.";

fn style_brief(style: &str) -> &'static str {
    match style {
        "prompt" => "You turn a rough request into a clear, effective prompt for an AI model (ChatGPT, Claude, Midjourney-style tools, coding agents). You do NOT answer or carry out the request, you only rewrite it as a prompt.\n\
            - Open with the goal in one direct sentence, written to the AI (\"Write…\", \"Build…\", \"Explain…\").\n\
            - Add only the context, constraints, audience, tone, and output format the user stated or clearly implied. If something important is unknown, add a short line asking the AI to state its assumptions or ask first, instead of inventing details.\n\
            - Simple asks stay a few sentences of plain prose. Bigger asks may use short labeled sections or bullets (Goal, Context, Requirements, Output).\n\
            - Keep every specific the user gave (names, numbers, tech, examples).\n\
            - Fix dictation slips and filler. Write in the user's language.",
        "smarter" => "You make the user's sentence or message sound sharper, clearer, and more articulate while still sounding like a real person wrote it. Upgrade vague words to precise ones and tighten the structure, but don't make it stiff, corporate, or longer than needed. Match the original's level of formality unless it was sloppy.",
        "humanize" => "You rewrite text that sounds AI-generated so it reads like a person wrote it. Keep the content and roughly the length. Break up the uniform rhythm, cut stock phrases and filler transitions, prefer concrete wording, and let it sound a bit conversational where that fits.",
        "polish" => "You polish the user's text: fix grammar, spelling, punctuation, and awkward phrasing, and remove filler words and false starts. Keep their voice, word choice, and length as much as possible. Change as little as you can.",
        "shorter" => "You make the user's text shorter and punchier. Keep every point that matters, drop repetition and filler, aim for about half the length.",
        "formal" => "You rewrite the user's text in a professional, polished tone suitable for work email or documents, while staying natural and direct rather than stiff.",
        "casual" => "You rewrite the user's text so it sounds relaxed and friendly, like a message to a coworker or friend. Keep it natural, not slangy unless the original was.",
        "friendly" => "You rewrite the user's text to sound warm and kind without being gushing. Soften anything blunt while keeping the point clear.",
        "email" => "You turn the user's words into a ready-to-send email body. Short greeting line if fitting, clear purpose up front, short paragraphs, a simple sign-off line without a name. Keep it as brief as the content allows.",
        _ => "You improve the user's text so it reads clearly and naturally. Keep their meaning and voice.",
    }
}

pub fn normalize_style(raw: &str) -> &'static str {
    let s = raw.trim().to_lowercase();
    match s.as_str() {
        "prompt" | "prompt_engineer" | "ai_prompt" | "enhance" | "enhance_prompt" => "prompt",
        "smarter" | "smart" | "articulate" | "professional_smart" | "elevate" => "smarter",
        "humanize" | "human" | "humanise" | "natural" => "humanize",
        "polish" | "fix" | "grammar" | "proofread" | "clean" | "cleanup" => "polish",
        "shorter" | "short" | "concise" | "shorten" | "tldr" => "shorter",
        "formal" | "professional" => "formal",
        "casual" | "relaxed" => "casual",
        "friendly" | "warm" | "kind" | "nicer" => "friendly",
        "email" | "mail" => "email",
        _ => "polish",
    }
}

fn style_label(style: &str) -> &'static str {
    match style {
        "prompt" => "Improved prompt",
        "smarter" => "Sharper version",
        "humanize" => "Humanized text",
        "shorter" => "Shorter version",
        "formal" => "Formal version",
        "casual" => "Casual version",
        "friendly" => "Friendlier version",
        "email" => "Email draft",
        _ => "Polished text",
    }
}

/// Spot a rewrite command at the start of spoken/typed words, e.g.
/// "make my prompt better, build me a todo app" -> ("prompt", "build me a todo app").
pub fn detect_command(text: &str) -> Option<(&'static str, String)> {
    let t = text.trim();
    let re = regex::Regex::new(
        r"(?ix)^\s*(?:hey\s+)?(?:pip[\s,]+)?(?:please\s+|can\s+you\s+|could\s+you\s+)?
        (?P<cmd>
            (?:make|turn)\s+(?:this|my|the)\s+(?:ai\s+)?prompt\s+(?:better|good|great|stronger|clearer)(?:\s+for\s+(?:ai|chat\s*gpt|claude|gpt))?
          | (?:improve|enhance|fix|upgrade|rewrite)\s+(?:this|my|the)\s+(?:ai\s+)?prompt(?:\s+for\s+(?:ai|chat\s*gpt|claude|gpt))?
          | (?:turn|make)\s+(?:this|it)\s+(?:into\s+)?(?:a\s+)?(?:good|better|great)?\s*prompt
          | prompt\s+mode
          | make\s+(?:this|it|my\s+(?:sentence|message|text|reply))\s+sound\s+(?:smarter|better|more\s+(?:intelligent|professional|articulate))
          | make\s+(?:me|this|it)\s+sound\s+smart(?:er)?
          | (?:make\s+(?:this|it|my\s+(?:text|message))\s+sound\s+)?(?:more\s+)?human(?:ize|ise)?(?:\s+(?:this|it))?
          | (?:polish|proofread|clean\s+up|fix\s+(?:the\s+)?grammar\s+(?:in|of|on))\s+(?:this|it|my\s+(?:sentence|message|text))
          | make\s+(?:this|it)\s+(?:shorter|more\s+concise)|shorten\s+(?:this|it)
          | make\s+(?:this|it)\s+(?:more\s+)?(?:formal|professional)
          | make\s+(?:this|it)\s+(?:more\s+)?(?:casual|chill|relaxed)
          | make\s+(?:this|it)\s+(?:more\s+)?(?:friendly|friendlier|nicer|warmer)
          | turn\s+(?:this|it)\s+into\s+an?\s+e-?mail
        )
        \s*(?:[:,.\-]+|\s+)\s*(?P<rest>.+)$",
    )
    .ok()?;
    let caps = re.captures(t)?;
    let cmd = caps.name("cmd")?.as_str().to_lowercase();
    let rest = caps.name("rest")?.as_str().trim().to_string();
    if rest.split_whitespace().count() < 2 {
        return None;
    }
    let style = if cmd.contains("prompt") {
        "prompt"
    } else if cmd.contains("smart") || cmd.contains("intelligent") || cmd.contains("articulate") || (cmd.contains("sound") && cmd.contains("better")) {
        "smarter"
    } else if cmd.contains("human") {
        "humanize"
    } else if cmd.contains("short") || cmd.contains("concise") {
        "shorter"
    } else if cmd.contains("formal") || cmd.contains("professional") {
        "formal"
    } else if cmd.contains("casual") || cmd.contains("chill") || cmd.contains("relaxed") {
        "casual"
    } else if cmd.contains("friend") || cmd.contains("nicer") || cmd.contains("warm") {
        "friendly"
    } else if cmd.contains("mail") {
        "email"
    } else {
        "polish"
    };
    Some((style, rest))
}

fn strip_wrapping(out: &str) -> String {
    let mut s = out.trim().to_string();
    // Models sometimes wrap the answer in a code fence or quotes, or prefix a label.
    if s.starts_with("```") {
        s = s.trim_start_matches(|c| c != '\n').trim_start().to_string();
        if let Some(end) = s.rfind("```") {
            s.truncate(end);
        }
        s = s.trim().to_string();
    }
    for label in ["Improved prompt:", "Rewritten text:", "Rewritten:", "Here's the rewritten text:", "Here is the rewritten text:"] {
        if s.to_lowercase().starts_with(&label.to_lowercase()) {
            s = s[label.len()..].trim().to_string();
        }
    }
    let quoted = (s.starts_with('"') && s.ends_with('"')) || (s.starts_with('“') && s.ends_with('”'));
    if quoted && s.chars().count() > 2 && !s[1..s.len() - 1].contains('"') {
        s = s.trim_matches(|c| c == '"' || c == '“' || c == '”').trim().to_string();
    }
    // Belt and braces for the one tell the rules ban outright.
    s.replace(" — ", ", ").replace('—', ", ")
}

/// Rewrite `text` in `style` with the user's configured model. Errors when no model is set up.
pub async fn rewrite_text(app: &AppHandle, style: &str, text: &str, extra: &str) -> Result<String, String> {
    let raw = text.trim();
    if raw.is_empty() {
        return Err("There's no text to rewrite.".into());
    }
    if raw.chars().count() > 12_000 {
        return Err("That text is too long to rewrite in one go (12k characters max).".into());
    }
    let cfg = app.state::<crate::state::AppState>().config.lock().raw();
    if !crate::voice_input::provider_ready(&cfg) {
        return Err("Set up a model in Settings → Model first, then I can rewrite text.".into());
    }
    let mut system = format!("{}\n\n{}", style_brief(style), HUMAN_RULES);
    let extra = extra.trim();
    if !extra.is_empty() {
        system.push_str(&format!("\n\nExtra instruction from the user: {}", extra.chars().take(400).collect::<String>()));
    }
    let messages = [
        json!({ "role": "system", "content": system }),
        json!({ "role": "user", "content": format!("<text>\n{}\n</text>", raw) }),
    ];
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let mut sink = |_: &str| {};
    let out = crate::llm::stream_chat(&cfg, &messages, None, None, &cancel, &mut sink).await?;
    let out = strip_wrapping(&out);
    if out.is_empty() {
        return Err("The model returned nothing. Try again.".into());
    }
    Ok(out)
}

#[cfg(windows)]
fn grab_selection(app: &AppHandle) -> Result<String, String> {
    let fg = crate::desktop::get_foreground_info();
    if fg.get("isPip").and_then(|v| v.as_bool()).unwrap_or(false) {
        return Err("Select the text in the other app first (pip is focused right now).".into());
    }
    let before = app.clipboard().read_text().unwrap_or_default();
    let _ = app.clipboard().write_text(String::new());
    crate::desktop::tap_key("ctrl+c")?;
    for _ in 0..12 {
        std::thread::sleep(std::time::Duration::from_millis(40));
        let now = app.clipboard().read_text().unwrap_or_default();
        if !now.trim().is_empty() {
            return Ok(now);
        }
    }
    let _ = app.clipboard().write_text(before);
    Err("Nothing was selected. Highlight the text, then ask again.".into())
}

#[cfg(not(windows))]
fn grab_selection(_app: &AppHandle) -> Result<String, String> {
    Err("Reading the selection is only supported on Windows.".into())
}

/// Tool / IPC entry point.
/// args: { style, text?, source: "text"|"clipboard"|"selection", paste?: bool, instruction? }
pub async fn run(app: &AppHandle, args: &Value) -> Value {
    let s = |k: &str| args.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let style = normalize_style(&s("style"));
    let source = match s("source").to_lowercase().as_str() {
        "clipboard" => "clipboard",
        "selection" | "selected" | "highlighted" => "selection",
        _ => "text",
    };
    let paste = args.get("paste").and_then(|v| v.as_bool()).unwrap_or(false);
    let input = match source {
        "clipboard" => app.clipboard().read_text().unwrap_or_default(),
        "selection" => {
            let a = app.clone();
            match tokio::task::spawn_blocking(move || grab_selection(&a)).await {
                Ok(Ok(t)) => t,
                Ok(Err(e)) => return json!({ "ok": false, "error": e }),
                Err(e) => return json!({ "ok": false, "error": e.to_string() }),
            }
        }
        _ => s("text"),
    };
    if input.trim().is_empty() {
        let why = match source {
            "clipboard" => "The clipboard is empty.",
            _ => "Pass the words to rewrite in `text`.",
        };
        return json!({ "ok": false, "error": why });
    }
    let out = match rewrite_text(app, style, &input, &s("instruction")).await {
        Ok(o) => o,
        Err(e) => return json!({ "ok": false, "error": e }),
    };
    let copied = app.clipboard().write_text(out.clone()).is_ok();
    let mut pasted = false;
    if paste && copied {
        let fg = crate::desktop::get_foreground_info();
        if !fg.get("isPip").and_then(|v| v.as_bool()).unwrap_or(false) {
            pasted = tokio::task::spawn_blocking(|| crate::desktop::tap_key("ctrl+v")).await.map(|r| r.is_ok()).unwrap_or(false);
        }
    }
    let label = style_label(style);
    {
        use tauri::Emitter;
        let toast = if pasted { format!("{} pasted", label) } else if copied { format!("{} copied", label) } else { label.to_string() };
        let _ = app.emit_to("notch", "notch:toast", json!({ "text": toast }));
    }
    json!({
        "ok": true,
        "style": style,
        "label": label,
        "text": out,
        "copied": copied,
        "pasted": pasted,
        "note": "The result is already on the clipboard. Reply with ONE short line saying it's copied (and pasted, if pasted), then show the text in a quote block so the user can read it. Don't rewrite it again or add alternatives."
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_spoken_commands() {
        let (s, r) = detect_command("make my prompt better, write me a python script that renames my photos").unwrap();
        assert_eq!(s, "prompt");
        assert!(r.starts_with("write me"));
        let (s, _) = detect_command("Make this sound smarter: i think we should maybe push the launch").unwrap();
        assert_eq!(s, "smarter");
        let (s, _) = detect_command("improve my prompt for chatgpt draw a cat in space").unwrap();
        assert_eq!(s, "prompt");
        let (s, _) = detect_command("humanize this: Moreover, the landscape is pivotal").unwrap();
        assert_eq!(s, "humanize");
        let (s, _) = detect_command("make it more formal hey can u send the file").unwrap();
        assert_eq!(s, "formal");
        assert!(detect_command("what's the weather like today").is_none());
        assert!(detect_command("make my prompt better").is_none());
    }

    #[test]
    fn strips_wrappers_and_dashes() {
        assert_eq!(strip_wrapping("\"Hello there\""), "Hello there");
        assert_eq!(strip_wrapping("Improved prompt: Do X"), "Do X");
        assert_eq!(strip_wrapping("A — B"), "A, B");
        assert_eq!(strip_wrapping("```\ncode here\n```"), "code here");
    }
}
