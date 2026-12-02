use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;

const CLEANUP_SYSTEM: &str = "You clean up raw speech-to-text dictation. Fix capitalization, punctuation, and obvious transcription slips. Remove filler words (um, uh, er, \"like\", \"you know\") and false starts. Keep the speaker's exact wording, meaning, and language — never add, summarize, answer, explain, or translate. Output ONLY the cleaned text, with no quotes, labels, or commentary.";

// Mirrors stream_chat's mock condition: true only when a usable LLM provider is configured.
pub(crate) fn provider_ready(cfg: &Value) -> bool {
    let api = cfg.get("api").cloned().unwrap_or_else(|| json!({}));
    let pr = api.get("provider").and_then(|v| v.as_str()).unwrap_or("local");
    let provider = if pr != "dynamic" { pr } else { "local" };
    let slot = api.get(provider).cloned().unwrap_or_else(|| json!({}));
    let base_url = slot
        .get("baseUrl")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| crate::providers::by_id(provider).map(|p| p.base_url.to_string()).unwrap_or_default());
    let has_key = slot.get("apiKey").and_then(|v| v.as_str()).map(|s| !s.is_empty()).unwrap_or(false);
    !base_url.is_empty() && (!crate::providers::needs_key(provider) || has_key)
}

// Optional LLM cleanup of a raw transcript. Falls back to the raw text on any failure,
// when disabled (dictation.cleanup = false), or when no provider is configured.
async fn cleanup_text(text: &str, app: &AppHandle) -> String {
    let raw = text.trim().to_string();
    if raw.is_empty() {
        return raw;
    }
    let cfg = app.state::<crate::state::AppState>().config.lock().raw();
    let enabled = cfg
        .get("dictation")
        .and_then(|d| d.get("cleanup"))
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    if !enabled || !provider_ready(&cfg) {
        return raw;
    }
    let messages = [
        json!({ "role": "system", "content": CLEANUP_SYSTEM }),
        json!({ "role": "user", "content": raw }),
    ];
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let mut sink = |_: &str| {};
    match crate::llm::stream_chat(&cfg, &messages, None, None, &cancel, &mut sink).await {
        Ok(out) => {
            let o = out.trim();
            if o.is_empty() {
                raw
            } else {
                o.to_string()
            }
        }
        Err(_) => raw,
    }
}

/// "make my prompt better, …" / "make this sound smarter, …" at the start of a transcript
/// switches from plain cleanup to a full rewrite in that style.
async fn styled_or_clean(text: &str, app: &AppHandle) -> (String, Option<&'static str>) {
    if let Some((style, rest)) = crate::rewrite::detect_command(text) {
        if let Ok(out) = crate::rewrite::rewrite_text(app, style, &rest, "").await {
            return (out, Some(style));
        }
    }
    (cleanup_text(text, app).await, None)
}

fn styled_message(style: Option<&str>, copied: bool) -> String {
    let what = match style {
        Some("prompt") => "Improved prompt",
        Some("smarter") => "Sharper version",
        Some("humanize") => "Humanized text",
        Some(_) => "Rewritten text",
        None => "Transcript",
    };
    if copied { format!("{} copied to clipboard.", what) } else { "Could not write to clipboard.".into() }
}

pub async fn to_clipboard(text: &str, app: &AppHandle) -> Result<Value, String> {
    if text.trim().is_empty() {
        return Ok(json!({ "ok": true, "text": "", "copied": false }));
    }
    let (cleaned, style) = styled_or_clean(text, app).await;
    let clean = cleaned.as_str();
    let copied = app.clipboard().write_text(clean).is_ok();
    Ok(json!({
        "ok": copied,
        "text": clean,
        "copied": copied,
        "style": style,
        "message": styled_message(style, copied)
    }))
}

pub async fn dictate(text: &str, app: &AppHandle) -> Result<Value, String> {
    if text.trim().is_empty() {
        return Ok(json!({ "ok": true, "text": "", "copied": false }));
    }
    let (cleaned, style) = styled_or_clean(text, app).await;
    let clean = cleaned.as_str();

    let fg = crate::desktop::get_foreground_info();
    let fg_is_pip = fg.get("isPip").and_then(|v| v.as_bool()).unwrap_or(false);
    if fg_is_pip {
        let copied = app.clipboard().write_text(clean).is_ok();
        return Ok(json!({
            "ok": false,
            "text": clean,
            "copied": copied,
            "message": if copied { "Pip was focused — dictation copied to clipboard." } else { "Pip was focused — focus a target app before dictating." }
        }));
    }

    let text_owned = clean.to_string();
    let typed = tokio::task::spawn_blocking(move || crate::desktop::type_text(&text_owned))
        .await
        .unwrap_or_else(|e| Err(e.to_string()));

    match typed {
        Ok(_) => Ok(json!({ "ok": true, "text": clean, "copied": false, "style": style })),
        Err(e) => {
            log::warn!("[pip] Direct dictation typing failed: {}. Falling back to clipboard.", e);
            let copied = app.clipboard().write_text(clean).is_ok();
            Ok(json!({ "ok": false, "text": clean, "copied": copied, "message": e }))
        }
    }
}
