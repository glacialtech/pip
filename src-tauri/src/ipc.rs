//! Tauri command layer — the Rust side of the window.pip shim.
//!
//! Every command takes a single `payload` argument (any JSON value or null), matching
//! the shim's calling convention. Commands here are the port of the Electron IPC
//! handlers in src/main/ipc.js + feature-ipc.js. Handlers marked `// STUB(<module>)`
//! return safe defaults so the renderer boots unchanged; they are replaced as each
//! backend module is ported.
#![allow(non_snake_case)]

use crate::state::AppState;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, State};

type R = Result<Value, String>;

// ---------------------------------------------------------------------------
// Settings  (store.rs — real)
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn settings_get(state: State<AppState>) -> R {
    use std::sync::atomic::{AtomicBool, Ordering};
    static LOGGED: AtomicBool = AtomicBool::new(false);
    if !LOGGED.swap(true, Ordering::Relaxed) && std::env::var("PIP_SMOKE").is_ok() {
        eprintln!("[pip-bench] stage3_first_ipc_ms={}", crate::elapsed_ms());
    }
    eprintln!("[pip] settings_get (renderer reached backend via window.pip)");
    Ok(state.config.lock().get())
}

#[tauri::command]
pub async fn settings_set(payload: Value, state: State<'_, AppState>, app: AppHandle) -> R {
    let next = state.config.lock().set(payload);
    let _ = app.emit("settings:changed", &next);
    let raw = state.config.lock().raw();
    crate::ollama::sync_ollama(&raw).await;
    Ok(next)
}

// ---------------------------------------------------------------------------
// Runtime state  (main.js setState/getState — real)
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn state_get(state: State<AppState>) -> R {
    Ok(state.state_payload())
}

#[tauri::command]
pub fn state_set(payload: Value, state: State<AppState>, app: AppHandle) -> R {
    let next = payload.get("state").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if !["idle", "listening", "thinking", "speaking"].contains(&next.as_str()) {
        return Ok(state.state_payload());
    }
    {
        let mut rt = state.runtime.lock();
        rt.state = next;
        rt.detail = payload.get("detail").cloned().unwrap_or(Value::Null);
    }
    let out = state.state_payload();
    let _ = app.emit("state:changed", &out);
    Ok(out)
}

// ---------------------------------------------------------------------------
// Window / app control  (main.js — light real behaviour)
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn win_focusHome(app: AppHandle) -> R {
    crate::windows::open_island(&app);
    Ok(Value::Null)
}

#[tauri::command]
pub fn win_openSettings(app: AppHandle) -> R {
    crate::windows::open_island(&app);
    let _ = app.emit_to("home", "ui:openSettings", Value::Null);
    Ok(Value::Null)
}

#[tauri::command]
pub fn win_talk(app: AppHandle) -> R {
    let _ = app.emit_to("home", "hotkey:toggle-listen", Value::Null);
    Ok(Value::Null)
}

#[tauri::command]
pub fn win_askClipboard(app: AppHandle) -> R {
    let _ = app.emit_to("home", "hotkey:ask-clipboard", json!({ "text": "" }));
    Ok(Value::Null)
}

#[tauri::command]
pub fn win_close(app: AppHandle) -> R {
    if let Some(home) = app.get_webview_window("home") {
        let _ = home.hide();
    }
    Ok(Value::Null)
}

#[tauri::command]
pub fn win_minimize(app: AppHandle) -> R {
    if let Some(home) = app.get_webview_window("home") {
        let _ = home.minimize();
    }
    Ok(Value::Null)
}

#[tauri::command]
pub fn win_toggleMaximize(app: AppHandle) -> R {
    if let Some(home) = app.get_webview_window("home") {
        if home.is_maximized().unwrap_or(false) {
            let _ = home.unmaximize();
        } else {
            let _ = home.maximize();
        }
    }
    Ok(Value::Null)
}

#[tauri::command]
pub fn app_quit(app: AppHandle) -> R {
    crate::audio::stop_sidecars();
    crate::ollama::stop_started_ollama();
    app.exit(0);
    Ok(Value::Null)
}

// island choreography (main.js ipc.on handlers)
#[tauri::command]
pub fn island_hit(payload: Value, state: State<AppState>, app: AppHandle) -> R {
    let inside = payload.as_bool().unwrap_or(false);
    if state.runtime.lock().island_open {
        if let Some(home) = app.get_webview_window("home") {
            let _ = home.set_ignore_cursor_events(!inside);
        }
    }
    Ok(Value::Null)
}

#[tauri::command]
pub fn island_collapsing() -> R {
    Ok(Value::Null)
}

#[tauri::command]
pub fn island_collapsed(state: State<AppState>, app: AppHandle) -> R {
    state.runtime.lock().island_open = false;
    if let Some(home) = app.get_webview_window("home") {
        let _ = home.hide();
    }
    Ok(Value::Null)
}

#[tauri::command]
pub fn home_ready(state: State<AppState>, app: AppHandle) -> R {
    use std::sync::atomic::{AtomicBool, Ordering};
    static READY: AtomicBool = AtomicBool::new(false);
    // Boot to the notch pill, exactly as the original app did. No forced island.
    state.runtime.lock().booted_open = true;
    if !READY.swap(true, Ordering::Relaxed) && std::env::var("PIP_SMOKE").is_ok() {
        eprintln!("[pip-bench] stage4_home_ready_ms={}", crate::elapsed_ms());
        eprintln!("[pip] smoke ok: config + db + windows started");
        let h = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(50));
            crate::audio::stop_sidecars();
            h.exit(0);
        });
    }
    Ok(Value::Null)
}

/// Renderer-side error sink: the shim forwards window.onerror / unhandledrejection
/// here so we can see what breaks the UI inside the webview.
#[tauri::command]
pub fn pip_log(payload: Value) -> R {
    let kind = payload.get("kind").and_then(|v| v.as_str()).unwrap_or("log");
    let msg = payload.get("msg").and_then(|v| v.as_str()).unwrap_or("");
    eprintln!("[renderer:{}] {}", kind, msg);
    Ok(Value::Null)
}

#[tauri::command]
pub fn onboarding_done(state: State<AppState>) -> R {
    let _ = state.config.lock().set(json!({ "onboardingDone": true }));
    Ok(Value::Null)
}

#[tauri::command]
pub fn board_idle(app: AppHandle) -> R {
    if let Some(board) = app.get_webview_window("board") {
        let _ = board.hide();
    }
    Ok(Value::Null)
}

// ---------------------------------------------------------------------------
// Stubs — replaced as each backend module is ported. Safe defaults only.
// ---------------------------------------------------------------------------

macro_rules! stub {
    ($name:ident, $module:literal, $ret:expr) => {
        /// STUB — port from main/$module
        #[tauri::command]
        pub fn $name(_payload: Value) -> R {
            Ok($ret)
        }
    };
}

// providers.js / audio-services.js
#[tauri::command]
pub async fn audio_models(payload: Value) -> R {
    let kind = payload.get("kind").and_then(|v| v.as_str()).unwrap_or("tts");
    Ok(crate::audio::list_models(kind).await)
}

#[tauri::command]
pub async fn audio_voices(_payload: Value) -> R {
    Ok(crate::audio::list_voices().await)
}

#[tauri::command]
pub fn audio_status(_payload: Value) -> R {
    Ok(crate::audio::get_status())
}

// account (providers.js / integrations.js)
stub!(account_auth, "providers.js", json!({ "ok": false }));
stub!(account_status, "providers.js", json!({ "signedIn": false }));
stub!(account_logout, "providers.js", Value::Null);
stub!(account_checkout, "providers.js", json!({ "ok": false }));

// attachments.js
#[tauri::command]
pub fn attachments_pick(payload: Value) -> R {
    let thread_id = payload.as_str();
    let picked = crate::attachments::pick_files()?;
    crate::attachments::import_files(&picked, thread_id)
}

#[tauri::command]
pub fn attachments_add(payload: Value) -> R {
    let thread_id = payload.get("threadId").and_then(|v| v.as_str());
    let paths: Vec<String> = payload
        .get("paths")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
        .unwrap_or_default();
    crate::attachments::import_files(&paths, thread_id)
}

#[tauri::command]
pub fn attachments_list(_payload: Value) -> R {
    crate::attachments::list_attachments()
}

#[tauri::command]
pub fn artifact_open(payload: Value) -> R {
    let id = payload.as_str().unwrap_or("");
    crate::attachments::open_artifact(id)?;
    Ok(json!(true))
}

#[tauri::command]
pub fn artifact_reveal(payload: Value) -> R {
    let id = payload.as_str().unwrap_or("");
    crate::attachments::reveal_artifact(id)?;
    Ok(json!(true))
}

stub!(artifact_drag, "attachments.js", Value::Null);

// screen-context.js / guidance.js
#[tauri::command]
pub fn screen_context(_payload: Value) -> R {
    Ok(crate::desktop::get_last_screen_context())
}

#[tauri::command]
pub fn screen_clear(_payload: Value) -> R {
    crate::desktop::clear_screen_context();
    Ok(Value::Null)
}

#[tauri::command]
pub fn screen_precapture(_payload: Value) -> R {
    crate::desktop::save_screen_context();
    Ok(json!(true))
}

stub!(guide_get, "guidance.js", Value::Null);
stub!(guide_start, "guidance.js", Value::Null);
stub!(guide_continue, "guidance.js", Value::Null);
stub!(guide_stop, "guidance.js", Value::Null);

// browser-bridge.js
#[tauri::command]
pub fn browser_status(_payload: Value) -> R {
    Ok(crate::browser_bridge::get_status())
}

#[tauri::command]
pub fn browser_pairing(_payload: Value) -> R {
    Ok(crate::browser_bridge::get_pairing())
}

#[tauri::command]
pub fn browser_extensionFolder(_payload: Value) -> R {
    let p = crate::browser_bridge::get_extension_path();
    crate::attachments::open_artifact(&p.to_string_lossy())?;
    Ok(Value::Null)
}

// integrations.js
stub!(connections_list, "integrations.js", json!([]));
stub!(connections_save, "integrations.js", Value::Null);
stub!(connections_remove, "integrations.js", Value::Null);
stub!(connections_connect, "integrations.js", json!({ "ok": false }));

// voice-input.js
#[tauri::command]
pub async fn voice_dictate(payload: Value, app: AppHandle) -> R {
    let text = payload.as_str().unwrap_or("");
    crate::voice_input::dictate(text, &app).await
}

// body.js
#[tauri::command]
pub fn body_get(_payload: Value) -> R {
    Ok(crate::body::get_body_state())
}

// agents.js / agent-runner.js
#[tauri::command]
pub fn agents_list(_payload: Value) -> R {
    Ok(crate::agent_runner::list_agents())
}

#[tauri::command]
pub fn skills_list(_payload: Value) -> R {
    Ok(crate::agent_runner::list_skills())
}

#[tauri::command]
pub async fn job_start(payload: Value, app: AppHandle) -> R {
    let task = payload.get("task").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let name = payload.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let project_id = payload.get("projectId").and_then(|v| v.as_str()).map(|s| s.to_string());
    let thread_id = payload.get("threadId").and_then(|v| v.as_str()).map(|s| s.to_string());
    let role = payload.get("role").and_then(|v| v.as_str()).map(|s| s.to_string());
    crate::agent_runner::start_job(app, task, name, project_id, thread_id, role).await
}

#[tauri::command]
pub fn job_stop(payload: Value, state: State<AppState>, app: AppHandle) -> R {
    let id = payload.as_str().unwrap_or("");
    crate::agent_runner::stop_job(id, &state, &app)?;
    Ok(Value::Null)
}

#[tauri::command]
pub fn job_pause(payload: Value, state: State<AppState>, app: AppHandle) -> R {
    let id = payload.as_str().unwrap_or("");
    crate::agent_runner::pause_job(id, &state, &app)?;
    Ok(Value::Null)
}

#[tauri::command]
pub fn job_resume(payload: Value, state: State<AppState>, app: AppHandle) -> R {
    let id = payload.as_str().unwrap_or("");
    crate::agent_runner::resume_job(id, &state, &app)?;
    Ok(Value::Null)
}

#[tauri::command]
pub fn job_delete(payload: Value, state: State<AppState>, app: AppHandle) -> R {
    let id = payload.as_str().unwrap_or("");
    crate::agent_runner::delete_job(id, &state, &app)?;
    Ok(Value::Null)
}

#[tauri::command]
pub fn job_approve(payload: Value, app: AppHandle) -> R {
    let id = payload.as_str().unwrap_or("");
    crate::agent_runner::approve_job(id, true, &app)?;
    Ok(Value::Null)
}

#[tauri::command]
pub fn job_deny(payload: Value, app: AppHandle) -> R {
    let id = payload.as_str().unwrap_or("");
    crate::agent_runner::approve_job(id, false, &app)?;
    Ok(Value::Null)
}

#[tauri::command]
pub fn job_followup(payload: Value, app: AppHandle) -> R {
    let id = payload.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let text = payload.get("text").and_then(|v| v.as_str()).unwrap_or("");
    crate::agent_runner::followup_job(id, text, &app)?;
    Ok(Value::Null)
}

#[tauri::command]
pub fn job_list(_payload: Value, state: State<AppState>) -> R {
    state.db.list_tasks()
}

// notch-events.js / presence.js
#[tauri::command]
pub fn notch_hit_region(payload: Value, app: AppHandle) -> R {
    // The renderer reports the bounding rect (CSS px) of the notch's visible content so we
    // clip the window to it — the empty area around the pill stops eating clicks.
    let g = |k: &str| payload.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
    crate::windows::set_notch_region(&app, g("x"), g("y"), g("w"), g("h"));
    Ok(Value::Null)
}

#[tauri::command]
pub fn notch_setInteractive(payload: Value, app: AppHandle) -> R {
    // The renderer calls this true on expand, false on collapse. We never toggle
    // click-through (that blanks the transparent window); instead we resize the window
    // to the pill (collapsed) or the panel (expanded) so it only captures the mouse there.
    crate::windows::set_notch_expanded(&app, payload.as_bool().unwrap_or(false));
    Ok(Value::Null)
}

#[tauri::command]
pub fn notch_focus(payload: Value, app: AppHandle) -> R {
    if let Some(notch) = app.get_webview_window("notch") {
        if payload.as_bool().unwrap_or(false) {
            let _ = notch.set_focus();
        }
    }
    Ok(Value::Null)
}

#[tauri::command]
pub async fn notch_ask(payload: Value, app: AppHandle) -> R {
    let text = payload.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let thread_id = payload.get("threadId").and_then(|v| v.as_str()).map(|s| s.to_string());
    crate::presence::ask_notch(app, text, thread_id).await?;
    Ok(Value::Null)
}

#[tauri::command]
pub fn notch_cancelQuick(_payload: Value, app: AppHandle) -> R {
    crate::presence::cancel_quick(&app);
    Ok(Value::Null)
}

#[tauri::command]
pub fn notch_openUrl(payload: Value) -> R {
    let url = payload.as_str().unwrap_or("");
    crate::presence::open_external_url(url)?;
    Ok(Value::Null)
}

#[tauri::command]
pub fn companion_docked(payload: Value, app: AppHandle) -> R {
    let docked = payload.as_bool().unwrap_or(false);
    let _ = app.emit_to("companion", "companion:docked", json!({ "docked": docked }));
    Ok(Value::Null)
}

// ---------------------------------------------------------------------------
// DB-backed — threads / messages / projects / memory / routines
// (db.js + feature-ipc.js). MemoryService semantic search and the RoutineScheduler
// land in later phases; projects/memory are backed directly by the DB for now.
// ---------------------------------------------------------------------------

fn as_str(v: &Value) -> Option<&str> {
    v.as_str()
}

#[tauri::command]
pub fn threads_list(state: State<AppState>) -> R {
    state.db.list_threads()
}

#[tauri::command]
pub fn threads_create(payload: Value, state: State<AppState>) -> R {
    state.db.create_thread(as_str(&payload), None)
}

#[tauri::command]
pub fn threads_rename(payload: Value, state: State<AppState>) -> R {
    let id = payload.get("id").and_then(as_str).unwrap_or("");
    let title = payload.get("title").and_then(as_str).unwrap_or("");
    state.db.rename_thread(id, title)?;
    state.db.get_thread(id)
}

#[tauri::command]
pub fn threads_delete(payload: Value, state: State<AppState>) -> R {
    state.db.delete_thread(as_str(&payload).unwrap_or(""))?;
    Ok(json!(true))
}

#[tauri::command]
pub fn messages_list(payload: Value, state: State<AppState>) -> R {
    state.db.list_messages(as_str(&payload).unwrap_or(""), 100)
}

#[tauri::command]
pub fn thread_open(payload: Value, state: State<AppState>, app: AppHandle) -> R {
    let id = as_str(&payload).unwrap_or("");
    if state.db.get_thread(id)?.is_null() {
        return Err("Conversation not found.".into());
    }
    crate::windows::open_island(&app);
    let _ = app.emit_to("home", "ui:openThread", json!({ "threadId": id }));
    Ok(json!(true))
}

#[tauri::command]
pub fn threads_project(payload: Value, state: State<AppState>) -> R {
    let thread_id = payload.get("threadId").and_then(as_str).unwrap_or("");
    let project_id = payload.get("projectId").and_then(as_str);
    if state.db.get_thread(thread_id)?.is_null() {
        return Err("Conversation not found.".into());
    }
    if let Some(pid) = project_id {
        if !pid.is_empty() && state.db.get_project(pid)?.is_null() {
            return Err("Project not found.".into());
        }
    }
    state.db.assign_thread(thread_id, project_id.filter(|s| !s.is_empty()))
}

#[tauri::command]
pub fn projects_list(state: State<AppState>) -> R {
    state.db.list_projects()
}

#[tauri::command]
pub fn projects_create(payload: Value, state: State<AppState>, app: AppHandle) -> R {
    let name = payload.get("name").and_then(as_str).unwrap_or("");
    let description = payload.get("description").and_then(as_str).unwrap_or("");
    let result = state.db.create_project(name, description)?;
    let _ = app.emit("projects:changed", state.db.list_projects().unwrap_or(json!([])));
    Ok(result)
}

#[tauri::command]
pub fn memory_add(payload: Value, state: State<AppState>) -> R {
    let content = payload.get("content").and_then(as_str).unwrap_or("");
    let kind = payload.get("kind").and_then(as_str).unwrap_or("note");
    let project_id = payload.get("projectId").and_then(as_str);
    state.db.add_memory(content, kind, project_id, &json!([]))
}

#[tauri::command]
pub fn memory_list(state: State<AppState>) -> R {
    state.db.list_memories()
}

#[tauri::command]
pub fn memory_search(payload: Value, state: State<AppState>) -> R {
    // Substring match for now; MemoryService semantic/embedding search ports later.
    let query = payload.get("query").and_then(as_str).unwrap_or("").to_lowercase();
    let project_id = payload.get("projectId").and_then(as_str);
    let all = state.db.list_memories()?;
    let filtered: Vec<Value> = all
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|m| {
            let content = m.get("content").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let pid = m.get("project_id").and_then(|v| v.as_str());
            let q_ok = query.is_empty() || content.contains(&query);
            let p_ok = project_id.is_none() || project_id == pid;
            q_ok && p_ok
        })
        .collect();
    Ok(Value::Array(filtered))
}

#[tauri::command]
pub fn memory_update(payload: Value, state: State<AppState>) -> R {
    let id = payload.get("id").and_then(as_str).unwrap_or("");
    let patch = payload.get("patch").cloned().unwrap_or(json!({}));
    state.db.update_memory(id, &patch)
}

#[tauri::command]
pub fn memory_delete(payload: Value, state: State<AppState>) -> R {
    state.db.delete_memory(as_str(&payload).unwrap_or(""))?;
    Ok(json!(true))
}

#[tauri::command]
pub fn memory_clear(state: State<AppState>) -> R {
    state.db.clear_memories()?;
    Ok(json!(true))
}

#[tauri::command]
pub fn routines_list(state: State<AppState>) -> R {
    state.db.list_routines()
}

#[tauri::command]
pub fn routines_save(payload: Value, state: State<AppState>, app: AppHandle) -> R {
    let saved = state.db.save_routine(&payload)?;
    let _ = app.emit("routines:changed", state.db.list_routines().unwrap_or(json!([])));
    Ok(saved)
}

#[tauri::command]
pub fn routines_remove(payload: Value, state: State<AppState>, app: AppHandle) -> R {
    state.db.delete_routine(as_str(&payload).unwrap_or(""))?;
    let _ = app.emit("routines:changed", state.db.list_routines().unwrap_or(json!([])));
    Ok(json!(true))
}

#[tauri::command]
pub fn routines_pause(payload: Value, state: State<AppState>, app: AppHandle) -> R {
    let id = payload.get("id").and_then(as_str).unwrap_or("").to_string();
    let paused = payload.get("paused").and_then(|v| v.as_bool()).unwrap_or(false);
    let saved = state.db.save_routine(&json!({ "id": id, "enabled": !paused }))?;
    let _ = app.emit("routines:changed", state.db.list_routines().unwrap_or(json!([])));
    Ok(saved)
}

#[tauri::command]
pub async fn routines_run(payload: Value, app: AppHandle) -> R {
    let id = payload.as_str().unwrap_or("");
    crate::routines::run_now(app, id).await
}

// ---------------------------------------------------------------------------
// providers.js — catalog / usage / models / health
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn providers_list() -> R {
    Ok(crate::providers::public_catalog())
}

#[tauri::command]
pub fn providers_usage() -> R {
    Ok(crate::providers::get_provider_usage())
}

#[tauri::command]
pub fn providers_resetUsage(app: AppHandle) -> R {
    let snap = crate::providers::reset_provider_usage();
    let _ = app.emit("usage:updated", &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn providers_models(payload: Value, state: State<'_, AppState>) -> R {
    let id = payload.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let slot_in = payload.get("slot").cloned().unwrap_or(json!({}));
    // saved config slot (with secrets) overlaid by non-empty passed values.
    let mut slot = state.config.lock().raw().pointer(&format!("/api/{}", id)).cloned().unwrap_or(json!({}));
    if let (Some(dst), Some(src)) = (slot.as_object_mut(), slot_in.as_object()) {
        for (k, v) in src {
            let truthy = !matches!(v, Value::Null)
                && v.as_str().map(|s| !s.is_empty()).unwrap_or(true)
                && !(v.as_bool() == Some(false));
            if truthy {
                dst.insert(k.clone(), v.clone());
            }
        }
    }
    let models = crate::providers::list_models(&id, &slot).await?;
    Ok(json!(models))
}

// ---------------------------------------------------------------------------
// llm.js — chat streaming + STT/TTS
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn chat_send(payload: Value, app: AppHandle) -> R {
    let thread_id = payload.get("threadId").and_then(|v| v.as_str()).map(|s| s.to_string()).filter(|s| !s.is_empty());
    let text = payload.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let project_id = payload.get("projectId").and_then(|v| v.as_str()).map(|s| s.to_string());
    crate::chat::send(app, thread_id, text, project_id).await
}

#[tauri::command]
pub fn chat_cancel(payload: Value, app: AppHandle) -> R {
    crate::chat::cancel(&app, payload.as_str().unwrap_or(""));
    Ok(json!(true))
}

#[tauri::command]
pub async fn stt_transcribe(payload: Value, state: State<'_, AppState>) -> R {
    let cfg = state.config.lock().raw();
    let data: Vec<u8> = payload
        .get("data")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u8)).collect())
        .unwrap_or_default();
    let mime = payload.get("mime").and_then(|v| v.as_str()).unwrap_or("");
    let text = crate::llm::transcribe(&cfg, &data, mime, "").await?;
    Ok(Value::String(text))
}

#[tauri::command]
pub async fn tts_speak(payload: Value, state: State<'_, AppState>) -> R {
    let cfg = state.config.lock().raw();
    let text = payload.as_str().unwrap_or("").to_string();
    if text.trim().is_empty() {
        return Err("Nothing to speak.".into());
    }
    let base = cfg.pointer("/tts/baseUrl").and_then(|v| v.as_str()).unwrap_or("");
    let voice = cfg.pointer("/tts/voice").and_then(|v| v.as_str()).unwrap_or("af_heart");
    let local = base.is_empty() || base.contains("localhost") || base.contains("127.0.0.1") || base.contains("[::1]");

    let (bytes, mime) = if local {
        // Try local Kokoro neural voice server first
        match crate::audio::speak_kokoro(&text, voice).await {
            Ok(res) => res,
            Err(_) => {
                // Graceful fallback to native Windows OS speech engine
                let t = text.clone();
                let wav = tokio::task::spawn_blocking(move || crate::tts::synthesize_wav(&t))
                    .await
                    .map_err(|e| e.to_string())??;
                (wav, "audio/wav".to_string())
            }
        }
    } else {
        crate::llm::speak(&cfg, &text).await?
    };

    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(json!({ "data": b64, "mime": mime }))
}

#[tauri::command]
pub async fn providers_health(payload: Value, state: State<'_, AppState>) -> R {
    // Reachability + key/credit probe. The full one-token streamChat probe lands with
    // llm.rs; for now we verify reachability via the models endpoint.
    let id = payload.as_str().unwrap_or("").to_string();
    let cfg = state.config.lock().raw();
    let p = crate::providers::by_id(&id);
    let name = p.map(|x| x.name.to_string()).unwrap_or_else(|| id.clone());
    let slot = cfg.pointer(&format!("/api/{}", id)).cloned().unwrap_or(json!({}));
    let model = slot.get("model").and_then(|v| v.as_str()).filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| p.map(|x| x.model.to_string()).unwrap_or_default());
    let key_saved = slot.get("apiKey").and_then(|v| v.as_str()).map(|s| !s.is_empty()).unwrap_or(false);
    let mut out = json!({ "id": id, "name": name, "model": model, "keySaved": key_saved, "vision": "", "ok": false, "message": "" });

    if id == "local" && !crate::ollama::is_available(&cfg) {
        out["message"] = json!("Ollama is not installed.");
        return Ok(out);
    }
    if crate::providers::needs_key(&id) && !key_saved {
        out["message"] = json!(format!("Add your {} API key first.", out["name"].as_str().unwrap_or("")));
        return Ok(out);
    }
    match crate::providers::list_models(&id, &slot).await {
        Ok(_) => {
            out["ok"] = json!(true);
            out["message"] = json!(format!("{} is reachable with {}.", out["name"].as_str().unwrap_or(""), out["model"].as_str().unwrap_or("")));
        }
        Err(e) => {
            out["message"] = json!(e);
        }
    }
    Ok(out)
}
