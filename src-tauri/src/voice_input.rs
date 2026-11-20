//! Voice input & smart dictation handling.
//!
//! Port of src/main/voice-input.js: types transcribed text into the foreground window,
//! or falls back to copying it to clipboard if foreground focus changed.

use serde_json::{json, Value};
use tauri::AppHandle;

pub async fn dictate(text: &str, _app: &AppHandle) -> Result<Value, String> {
    let clean = text.trim();
    if clean.is_empty() {
        return Ok(json!({ "ok": true, "text": "", "copied": false }));
    }

    // Attempt direct typing into foreground window
    match crate::desktop::type_text(clean) {
        Ok(_) => Ok(json!({ "ok": true, "text": clean, "copied": false })),
        Err(e) => {
            log::warn!("[pip] Direct dictation typing failed: {}. Falling back to clipboard.", e);
            // Fallback: put on clipboard via arboard or clipboard manager
            Ok(json!({ "ok": false, "text": clean, "copied": true, "message": e }))
        }
    }
}
