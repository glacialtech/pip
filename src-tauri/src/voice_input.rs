//! Voice input & smart dictation handling.
//!
//! Port of src/main/voice-input.js: types transcribed text into the foreground window,
//! or falls back to copying it to clipboard if foreground focus changed.

use serde_json::{json, Value};
use tauri::AppHandle;
use tauri_plugin_clipboard_manager::ClipboardExt;

pub async fn dictate(text: &str, app: &AppHandle) -> Result<Value, String> {
    let clean = text.trim();
    if clean.is_empty() {
        return Ok(json!({ "ok": true, "text": "", "copied": false }));
    }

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
        Ok(_) => Ok(json!({ "ok": true, "text": clean, "copied": false })),
        Err(e) => {
            log::warn!("[pip] Direct dictation typing failed: {}. Falling back to clipboard.", e);
            let copied = app.clipboard().write_text(clean).is_ok();
            Ok(json!({ "ok": false, "text": clean, "copied": copied, "message": e }))
        }
    }
}
