//! Tauri command layer — the Rust side of the window.pip shim.
//!
//! Every command takes a single `payload` argument (any JSON value or null), matching
//! the shim's calling convention. Commands here are the port of the Electron IPC
//! handlers in src/main/ipc.js + feature-ipc.js.
#![allow(non_snake_case)]

use crate::state::AppState;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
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
// Audio / Attachments / Screen Walkthroughs / MCP Connections
// ---------------------------------------------------------------------------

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

#[tauri::command]
pub fn artifact_drag(payload: Value) -> R {
    let id = payload.as_str().unwrap_or("");
    if !id.is_empty() {
        let _ = crate::attachments::reveal_artifact(id);
    }
    Ok(json!(true))
}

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

fn read_json_vec(file: &Path) -> Vec<Value> {
    fs::read_to_string(file)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

fn write_json_vec(file: &Path, items: &[Value]) -> Result<(), String> {
    if let Some(par) = file.parent() {
        let _ = fs::create_dir_all(par);
    }
    let text = serde_json::to_string_pretty(items).map_err(|e| e.to_string())?;
    fs::write(file, text).map_err(|e| e.to_string())
}

async fn observe_walkthrough_step(app: &AppHandle, mut guide: Value, note: &str) -> Value {
    let state = app.state::<AppState>();
    let cfg = state.config.lock().raw();
    let app_c = app.clone();
    let shot_res = tokio::task::spawn_blocking(move || crate::desktop::capture_screen_base64(Some(&app_c)))
        .await
        .ok()
        .and_then(Result::ok);

    let Some(shot) = shot_res else {
        guide["status"] = json!("paused");
        guide["error"] = json!("Could not capture the screen.");
        guide["instruction"] = json!("Walkthrough paused: Could not capture the screen.");
        return guide;
    };

    let goal = guide.get("goal").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let prev_inst = guide.get("instruction").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let expected = guide.get("expected").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let history = guide.get("history").cloned().unwrap_or(json!([]));

    let system = "You guide a person through the visible desktop, one step at a time. Only use the supplied current screenshot. \
        Do not click or operate the PC. Return ONLY JSON {\"instruction\":\"...\",\"expected\":\"...\",\"target\":{\"x\":0.5,\"y\":0.5,\"label\":\"...\"}|null,\"completedPrevious\":boolean,\"done\":boolean,\"observation\":\"...\"}. \
        x/y are screen fractions (0..1). Point at the exact visible control the user should click or adjust next. If the app/page is not visible yet, target:null and explain what to open.";
    let user_msg = json!({
        "role": "user",
        "content": [
            { "type": "text", "text": format!("Goal: {}\nVerified steps: {}\nPrevious step: {}\nExpected: {}\nUser note: {}\nCurrent screenshot:", goal, history, prev_inst, expected, if note.is_empty() { "(none)" } else { note }) },
            { "type": "image_url", "image_url": { "url": shot } }
        ]
    });

    let mut raw = String::new();
    let cancel = AtomicBool::new(false);
    let _ = crate::llm::stream_chat(
        &cfg,
        &[json!({ "role": "system", "content": system }), user_msg],
        None,
        None,
        &cancel,
        &mut |d| raw.push_str(d),
    )
    .await;

    let parsed = regex::Regex::new(r"(?s)\{.*\}")
        .ok()
        .and_then(|re| re.find(&raw))
        .and_then(|m| serde_json::from_str::<Value>(m.as_str()).ok());

    if let Some(step_obj) = parsed {
        let inst = step_obj
            .get("instruction")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Look at the highlighted area on screen and perform the next step.")
            .to_string();
        let exp = step_obj.get("expected").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let done = step_obj.get("done").and_then(|v| v.as_bool()).unwrap_or(false);
        let completed_prev = step_obj.get("completedPrevious").and_then(|v| v.as_bool()).unwrap_or(false);
        let obs = step_obj.get("observation").and_then(|v| v.as_str()).unwrap_or(&inst).to_string();

        if !expected.is_empty() && completed_prev {
            if let Some(arr) = guide.get_mut("history").and_then(|v| v.as_array_mut()) {
                arr.push(json!({ "instruction": prev_inst, "observed": obs, "at": crate::db::now() }));
            }
            let cur_step = guide.get("step").and_then(|v| v.as_i64()).unwrap_or(0);
            guide["step"] = json!(cur_step + 1);
        }

        let mut valid_target = Value::Null;
        if let Some(t) = step_obj.get("target").and_then(|v| v.as_object()) {
            if let (Some(x), Some(y)) = (t.get("x").and_then(|v| v.as_f64()), t.get("y").and_then(|v| v.as_f64())) {
                if (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) {
                    let lbl = t.get("label").and_then(|v| v.as_str()).unwrap_or("Click here");
                    valid_target = json!({ "x": x, "y": y, "label": lbl });
                    if !done {
                        let from_x = if x > 0.75 { x - 0.12 } else { x + 0.12 };
                        let from_y = (y - 0.10).max(0.06);
                        let marks = json!([
                            { "op": "arrow", "from": [from_x, from_y], "to": [x, y] },
                            { "op": "ring", "at": [x, y], "r": 0.028, "label": lbl }
                        ]);
                        crate::windows::draw_desktop(app, &marks);
                    }
                }
            }
        }

        guide["instruction"] = json!(inst);
        guide["expected"] = json!(exp);
        guide["target"] = valid_target;
        guide["status"] = json!(if done { "complete" } else { "waiting" });
        guide["error"] = Value::Null;
    } else {
        guide["instruction"] = json!(format!("Step 1 for \"{}\": open the target window or control on screen, then click \"Look again\".", goal));
        guide["status"] = json!("waiting");
        guide["error"] = Value::Null;
    }
    guide["updatedAt"] = json!(crate::db::now());
    guide
}

#[tauri::command]
pub fn guide_get(payload: Value, state: State<AppState>) -> R {
    let tid = payload
        .as_str()
        .or_else(|| payload.get("threadId").and_then(|v| v.as_str()))
        .unwrap_or("");
    if tid.is_empty() {
        return Ok(Value::Null);
    }
    let file = state.user_data_dir.join("walkthroughs.json");
    let items = read_json_vec(&file);
    let found = items
        .into_iter()
        .rev()
        .find(|g| g.get("threadId").and_then(|v| v.as_str()) == Some(tid) && g.get("status").and_then(|v| v.as_str()) != Some("stopped"));
    Ok(found.unwrap_or(Value::Null))
}

#[tauri::command]
pub async fn guide_start(payload: Value, state: State<'_, AppState>, app: AppHandle) -> R {
    let goal = payload
        .get("goal")
        .and_then(|v| v.as_str())
        .or_else(|| payload.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let mut tid = payload
        .get("threadId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if goal.is_empty() {
        return Err("Describe what you want to learn.".into());
    }
    if tid.is_empty() {
        let title: String = goal.chars().take(48).collect();
        let thread = state.db.create_thread(Some(&title), None)?;
        tid = thread.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
    }
    let file = state.user_data_dir.join("walkthroughs.json");
    let mut items = read_json_vec(&file);
    for g in items.iter_mut() {
        if g.get("threadId").and_then(|v| v.as_str()) == Some(&tid) {
            g["status"] = json!("stopped");
        }
    }
    let id = crate::db::uid();
    let now_ts = crate::db::now();
    let initial = json!({
        "id": id,
        "threadId": tid,
        "goal": goal,
        "status": "observing",
        "step": 0,
        "instruction": "Looking at the screen…",
        "expected": "",
        "history": [],
        "target": Value::Null,
        "createdAt": now_ts,
        "updatedAt": now_ts
    });
    let updated = observe_walkthrough_step(&app, initial, "").await;
    items.push(updated.clone());
    if items.len() > 40 {
        let drain = items.len() - 40;
        items.drain(0..drain);
    }
    let _ = write_json_vec(&file, &items);
    let _ = app.emit("guide:changed", &updated);
    Ok(updated)
}

#[tauri::command]
pub async fn guide_continue(payload: Value, state: State<'_, AppState>, app: AppHandle) -> R {
    let id = payload.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let note = payload.get("note").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let file = state.user_data_dir.join("walkthroughs.json");
    let mut items = read_json_vec(&file);
    let Some(pos) = items.iter().position(|g| g.get("id").and_then(|v| v.as_str()) == Some(&id)) else {
        return Err("Walkthrough not found.".into());
    };
    let current = items[pos].clone();
    let updated = observe_walkthrough_step(&app, current, &note).await;
    items[pos] = updated.clone();
    let _ = write_json_vec(&file, &items);
    let _ = app.emit("guide:changed", &updated);
    Ok(updated)
}

#[tauri::command]
pub fn guide_stop(payload: Value, state: State<AppState>, app: AppHandle) -> R {
    let id = payload
        .as_str()
        .or_else(|| payload.get("id").and_then(|v| v.as_str()))
        .unwrap_or("");
    let file = state.user_data_dir.join("walkthroughs.json");
    let mut items = read_json_vec(&file);
    let mut stopped = Value::Null;
    for g in items.iter_mut() {
        if g.get("id").and_then(|v| v.as_str()) == Some(id) {
            g["status"] = json!("stopped");
            g["updatedAt"] = json!(crate::db::now());
            stopped = g.clone();
        }
    }
    let _ = write_json_vec(&file, &items);
    if !stopped.is_null() {
        let _ = app.emit("guide:changed", &stopped);
    }
    Ok(stopped)
}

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

// integrations.js — MCP HTTP connections persistence & discovery
fn sanitize_connection(c: &Value) -> Value {
    let has_token = c
        .get("token")
        .and_then(|v| v.as_str())
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    json!({
        "id": c.get("id").and_then(|v| v.as_str()).unwrap_or(""),
        "name": c.get("name").and_then(|v| v.as_str()).unwrap_or(""),
        "url": c.get("url").and_then(|v| v.as_str()).unwrap_or(""),
        "enabled": c.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true),
        "hasToken": has_token,
        "state": c.get("state").and_then(|v| v.as_str()).unwrap_or("disconnected"),
        "message": c.get("message").and_then(|v| v.as_str()).unwrap_or("Connect to load tools"),
        "toolCount": c.get("toolCount").and_then(|v| v.as_u64()).unwrap_or(0),
        "tools": c.get("tools").cloned().unwrap_or(json!([]))
    })
}

fn validate_mcp_url(raw: &str) -> Result<String, String> {
    let parsed = reqwest::Url::parse(raw.trim()).map_err(|_| "Use an HTTP(S) MCP endpoint URL.".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") || !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Use an HTTP(S) MCP endpoint without credentials in its URL.".into());
    }
    if parsed.scheme() == "http" {
        let host = parsed.host_str().unwrap_or("");
        if !matches!(host, "localhost" | "127.0.0.1" | "[::1]" | "::1") {
            return Err("Remote MCP connections require HTTPS. HTTP is supported for local servers.".into());
        }
    }
    Ok(parsed.to_string())
}

#[tauri::command]
pub fn connections_list(_payload: Value, state: State<AppState>) -> R {
    let file = state.user_data_dir.join("connections.json");
    let list: Vec<Value> = read_json_vec(&file).iter().map(sanitize_connection).collect();
    Ok(Value::Array(list))
}

#[tauri::command]
pub fn connections_save(payload: Value, state: State<AppState>, app: AppHandle) -> R {
    let file = state.user_data_dir.join("connections.json");
    let mut items = read_json_vec(&file);
    let id = payload
        .get("id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(crate::db::uid);
    let prev = items.iter().find(|c| c.get("id").and_then(|v| v.as_str()) == Some(&id)).cloned();
    let name = payload
        .get("name")
        .and_then(|v| v.as_str())
        .or_else(|| prev.as_ref().and_then(|p| p.get("name").and_then(|v| v.as_str())))
        .unwrap_or("")
        .trim()
        .chars()
        .take(80)
        .collect::<String>();
    if name.is_empty() {
        return Err("Name this connection.".into());
    }
    let raw_url = payload
        .get("url")
        .and_then(|v| v.as_str())
        .or_else(|| prev.as_ref().and_then(|p| p.get("url").and_then(|v| v.as_str())))
        .unwrap_or("");
    let url = validate_mcp_url(raw_url)?;
    let enabled = payload
        .get("enabled")
        .and_then(|v| v.as_bool())
        .or_else(|| prev.as_ref().and_then(|p| p.get("enabled").and_then(|v| v.as_bool())))
        .unwrap_or(true);
    let token = match payload.get("token").and_then(|v| v.as_str()) {
        Some(t) if !t.trim().is_empty() => t.trim().to_string(),
        _ => prev
            .as_ref()
            .and_then(|p| p.get("token").and_then(|v| v.as_str()))
            .unwrap_or("")
            .to_string(),
    };
    if token.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
        return Err("Paste only the bearer token, without spaces.".into());
    }
    let entry = json!({
        "id": id,
        "name": name,
        "url": url,
        "enabled": enabled,
        "token": token,
        "state": "disconnected",
        "message": "Connect to load tools",
        "toolCount": 0,
        "tools": []
    });
    items.retain(|c| c.get("id").and_then(|v| v.as_str()) != Some(&id));
    items.push(entry.clone());
    write_json_vec(&file, &items)?;
    let sanitized: Vec<Value> = items.iter().map(sanitize_connection).collect();
    let _ = app.emit("connections:changed", &sanitized);
    Ok(sanitize_connection(&entry))
}

#[tauri::command]
pub fn connections_remove(payload: Value, state: State<AppState>, app: AppHandle) -> R {
    let id = payload
        .as_str()
        .or_else(|| payload.get("id").and_then(|v| v.as_str()))
        .unwrap_or("");
    let file = state.user_data_dir.join("connections.json");
    let mut items = read_json_vec(&file);
    items.retain(|c| c.get("id").and_then(|v| v.as_str()) != Some(id));
    write_json_vec(&file, &items)?;
    let sanitized: Vec<Value> = items.iter().map(sanitize_connection).collect();
    let _ = app.emit("connections:changed", &sanitized);
    Ok(json!(true))
}

#[tauri::command]
pub async fn connections_connect(payload: Value, state: State<'_, AppState>, app: AppHandle) -> R {
    let id = payload
        .as_str()
        .or_else(|| payload.get("id").and_then(|v| v.as_str()))
        .unwrap_or("")
        .to_string();
    let file = state.user_data_dir.join("connections.json");
    let mut items = read_json_vec(&file);
    let Some(pos) = items.iter().position(|c| c.get("id").and_then(|v| v.as_str()) == Some(&id)) else {
        return Err("Connection not found.".into());
    };
    if !items[pos].get("enabled").and_then(|v| v.as_bool()).unwrap_or(true) {
        return Err("This connection is disabled.".into());
    }
    let url = items[pos].get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let token = items[pos].get("token").and_then(|v| v.as_str()).unwrap_or("").to_string();

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?;

    let mut req = client
        .post(&url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .header("MCP-Protocol-Version", "2025-11-25")
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/list",
            "params": {}
        }));
    if !token.is_empty() {
        req = req.header("Authorization", format!("Bearer {}", token));
    }

    match req.send().await {
        Ok(res) => {
            let status = res.status().as_u16();
            if status == 401 || status == 403 {
                let err_msg = "This MCP connection needs authorization. Add its bearer token or finish authorization with the service.";
                items[pos]["state"] = json!("error");
                items[pos]["message"] = json!(err_msg);
                let _ = write_json_vec(&file, &items);
                return Err(err_msg.into());
            }
            let body: Value = res.json().await.unwrap_or(json!({}));
            let tools = body
                .pointer("/result/tools")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            items[pos]["state"] = json!("connected");
            items[pos]["message"] = json!(format!("{} tools available", tools.len()));
            items[pos]["toolCount"] = json!(tools.len());
            items[pos]["tools"] = Value::Array(tools);
            let _ = write_json_vec(&file, &items);
            let sanitized: Vec<Value> = items.iter().map(sanitize_connection).collect();
            let _ = app.emit("connections:changed", &sanitized);
            Ok(sanitize_connection(&items[pos]))
        }
        Err(e) => {
            let err_msg = format!("Could not reach this MCP endpoint: {}", e);
            items[pos]["state"] = json!("error");
            items[pos]["message"] = json!(&err_msg);
            let _ = write_json_vec(&file, &items);
            Err(err_msg)
        }
    }
}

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

    if id == "local" {
        if let Err(e) = crate::ollama::ensure_ollama_ready(&cfg).await {
            out["message"] = json!(e);
            return Ok(out);
        }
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
