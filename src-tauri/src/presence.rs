//! Notch presence, Quick Ask streaming, and companion docking.
//!
//! Port of src/main/presence.js and src/main/notch-events.js.

use crate::state::AppState;
use parking_lot::Mutex;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

static QUICK_CANCEL: once_cell::sync::Lazy<Mutex<Option<Arc<AtomicBool>>>> =
    once_cell::sync::Lazy::new(|| Mutex::new(None));

pub async fn ask_notch(app: AppHandle, text: String, thread_id: Option<String>) -> Result<(), String> {
    let clean = text.trim().to_string();
    if clean.is_empty() {
        return Ok(());
    }

    let cancel = Arc::new(AtomicBool::new(false));
    *QUICK_CANCEL.lock() = Some(cancel.clone());

    let _ = app.emit_to("notch", "notch:quick-open", json!({ "text": clean }));

    // Stream a quick response using the chat pipeline or llm
    let _state = app.state::<AppState>();
    let app_handle = app.clone();

    tauri::async_runtime::spawn(async move {
        let tid = thread_id.unwrap_or_else(crate::db::uid);
        let _ = app_handle.emit_to("notch", "notch:quick-delta", json!({ "threadId": tid, "delta": "Thinking..." }));

        // Use send to stream or deliver response
        match crate::chat::send(app_handle.clone(), Some(tid.clone()), clean, None).await {
            Ok(_) => {
                let _ = app_handle.emit_to("notch", "notch:quick-done", json!({ "threadId": tid }));
            }
            Err(e) => {
                let _ = app_handle.emit_to("notch", "notch:quick-error", json!({ "threadId": tid, "error": e }));
            }
        }
    });

    Ok(())
}

pub fn cancel_quick(app: &AppHandle) {
    if let Some(flag) = QUICK_CANCEL.lock().take() {
        flag.store(true, Ordering::Relaxed);
    }
    let _ = app.emit_to("notch", "notch:quick-done", json!({}));
}

pub fn open_external_url(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/c", "start", "", url])
            .spawn();
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
        Ok(())
    }
}
