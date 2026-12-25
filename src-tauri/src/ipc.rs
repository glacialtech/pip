#![allow(non_snake_case)]

use crate::state::AppState;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use tauri::{AppHandle, Emitter, Manager, State};

type R = Result<Value, String>;

#[tauri::command]
pub fn settings_get(state: State<AppState>) -> R {
    use std::sync::atomic::{AtomicBool, Ordering};
    static LOGGED: AtomicBool = AtomicBool::new(false);
    if !LOGGED.swap(true, Ordering::Relaxed) && std::env::var("PIP_SMOKE").is_ok() {
        crate::dlog!("[pip-bench] stage3_first_ipc_ms={}", crate::elapsed_ms());
    }
    crate::dlog!("[pip] settings_get (renderer reached backend via window.pip)");
    Ok(state.config.lock().get())
}

#[tauri::command]
pub async fn settings_set(payload: Value, state: State<'_, AppState>, app: AppHandle) -> R {
    let next = state.config.lock().set(payload);
    let _ = app.emit("settings:changed", &next);
    let raw = state.config.lock().raw();
    crate::windows::apply_capture_protection(&app, &raw);
    crate::ollama::sync_ollama(&raw).await;
    Ok(next)
}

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

#[tauri::command]
pub fn win_focusHome(app: AppHandle) -> R {
    crate::windows::open_island(&app);
    Ok(Value::Null)
}

#[tauri::command]
pub fn win_openSettings(app: AppHandle) -> R {
    crate::windows::open_island(&app);
    crate::windows::emit_to_home(&app, "ui:openSettings", Value::Null);
    Ok(Value::Null)
}

#[tauri::command]
pub fn win_talk(app: AppHandle) -> R {
    crate::windows::emit_to_home(&app, "hotkey:toggle-listen", Value::Null);
    Ok(Value::Null)
}

#[tauri::command]
pub fn win_askClipboard(app: AppHandle) -> R {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    let text = app.clipboard().read_text().unwrap_or_default();
    crate::windows::open_island(&app);
    crate::windows::emit_to_home(&app, "hotkey:ask-clipboard", json!({ "text": text }));
    Ok(Value::Null)
}

#[tauri::command]
pub fn win_close(state: State<AppState>, app: AppHandle) -> R {
    state.runtime.lock().island_open = false;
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

pub fn quit_immediately(app: &AppHandle) {
    for label in ["notch", "home", "companion", "board"] {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.hide();
        }
    }

    stop_active_guide_watcher();
    crate::desktop::stop_native_daemon();
    crate::audio::stop_sidecars();
    crate::ollama::stop_started_ollama();

    std::process::exit(0);
}

#[tauri::command]
pub fn app_quit(app: AppHandle) -> R {
    quit_immediately(&app);
    Ok(Value::Null)
}

#[tauri::command]
pub fn island_hit(payload: Value, state: State<AppState>, app: AppHandle) -> R {
    let inside = payload.as_bool().unwrap_or(false);
    if state.runtime.lock().island_open {
        if let Some(home) = app.get_webview_window("home") {
            crate::windows::set_click_through(&home, !inside);
            crate::windows::strip_dwm_frame(&home);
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

    state.runtime.lock().booted_open = true;
    crate::windows::mark_home_ready(&app);
    if let Some(cat) = crate::dev::take_reopen() {
        crate::windows::open_island(&app);
        crate::windows::emit_to_home(&app, "ui:openSettings", json!({ "cat": cat }));
    }
    if !READY.swap(true, Ordering::Relaxed) && std::env::var("PIP_SMOKE").is_ok() {
        crate::dlog!("[pip-bench] stage4_home_ready_ms={}", crate::elapsed_ms());
        crate::dlog!("[pip] smoke ok: config + db + windows started");
        let h = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(50));
            crate::audio::stop_sidecars();
            h.exit(0);
        });
    }
    Ok(Value::Null)
}

#[tauri::command]
pub fn pip_log(payload: Value) -> R {
    let kind = payload.get("kind").and_then(|v| v.as_str()).unwrap_or("log");
    let msg = payload.get("msg").and_then(|v| v.as_str()).unwrap_or("");
    eprintln!("[renderer:{}] {}", kind, msg);
    let level = if kind == "error" || kind == "reject" { "error" } else if kind == "warn" { "warn" } else { "info" };
    let source = payload.get("source").and_then(|v| v.as_str()).unwrap_or("ui");
    crate::debug_log::push(level, &format!("ui:{}", source.chars().take(20).collect::<String>()), msg);
    Ok(Value::Null)
}

#[tauri::command]
pub fn tour_fullscreen(payload: Value, app: AppHandle) -> R {
    crate::windows::set_home_fullscreen(&app, payload.as_bool().unwrap_or(false));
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

static ACTIVE_GUIDE_WATCHER: once_cell::sync::Lazy<parking_lot::Mutex<Option<(String, std::sync::Arc<AtomicBool>)>>> =
    once_cell::sync::Lazy::new(|| parking_lot::Mutex::new(None));

fn infer_walkthrough_target(goal: &str, explicit_app: &str) -> Option<(String, String, String)> {
    let exp = explicit_app.trim();
    if !exp.is_empty() {
        return Some((exp.to_string(), exp.to_string(), exp.to_string()));
    }
    let g = goal.to_lowercase();
    if g.contains("night light") || g.contains("display scale") || g.contains("resolution") || g.contains("brightness") || g.contains("display setting") {
        return Some(("ms-settings:display".into(), "Settings".into(), "Display Settings".into()));
    }
    if g.contains("dark mode") || g.contains("light mode") || g.contains("wallpaper") || g.contains("theme") || g.contains("accent color") || g.contains("personalization") {
        return Some(("ms-settings:personalization-colors".into(), "Settings".into(), "Windows Personalization Settings".into()));
    }
    if g.contains("bluetooth") {
        return Some(("ms-settings:bluetooth".into(), "Settings".into(), "Bluetooth Settings".into()));
    }
    if g.contains("wi-fi") || g.contains("wifi") || g.contains("network setting") {
        return Some(("ms-settings:network".into(), "Settings".into(), "Network Settings".into()));
    }
    if g.contains("sound") || g.contains("microphone") || g.contains("audio") || g.contains("volume") {
        return Some(("ms-settings:sound".into(), "Settings".into(), "Sound Settings".into()));
    }
    if g.contains("windows update") {
        return Some(("ms-settings:windowsupdate".into(), "Settings".into(), "Windows Update".into()));
    }
    if g.contains("settings") || g.contains("windows setting") {
        return Some(("ms-settings:".into(), "Settings".into(), "Windows Settings".into()));
    }
    if g.contains("calculator") {
        return Some(("calc.exe".into(), "Calculator".into(), "Calculator".into()));
    }
    if g.contains("notepad") {
        return Some(("notepad.exe".into(), "Notepad".into(), "Notepad".into()));
    }
    if g.contains("task manager") {
        return Some(("taskmgr.exe".into(), "Task Manager".into(), "Task Manager".into()));
    }
    if g.contains("file explorer") || g.contains("explorer") {
        return Some(("explorer.exe".into(), "Explorer".into(), "File Explorer".into()));
    }
    None
}

async fn stream_vision_guide_json(cfg: &Value, system: &str, user_msg: Value) -> String {
    let cancel = AtomicBool::new(false);
    let mut cands: Vec<(String, Option<String>)> = Vec::new();
    for p in crate::providers::configured_providers(cfg) {
        let Some(id) = p.get("id").and_then(|v| v.as_str()) else { continue };
        let model = p.get("model").and_then(|v| v.as_str()).unwrap_or("");
        if crate::providers::vision_model_for(cfg, id, model).is_ok() {
            cands.push((id.to_string(), if model.is_empty() { None } else { Some(model.to_string()) }));
        }
    }
    if cands.is_empty() {
        cands.push(("openai".into(), None));
    }
    let msgs = [json!({ "role": "system", "content": system }), user_msg];
    for (cid, cmodel) in cands {
        let mut raw = String::new();
        if crate::llm::stream_chat(
            cfg,
            &msgs,
            cmodel.as_deref(),
            Some(cid.as_str()),
            &cancel,
            &mut |d| raw.push_str(d),
        )
        .await
        .is_ok()
            && !raw.trim().is_empty()
        {
            return raw;
        }
    }
    String::new()
}

async fn observe_walkthrough_step(app: &AppHandle, mut guide: Value, note: &str) -> Value {
    let state = app.state::<AppState>();
    let cfg = state.config.lock().raw();
    let app_c = app.clone();
    let (shot_opt, fg_info, ui_controls) = tokio::task::spawn_blocking(move || {
        let fg = crate::desktop::get_foreground_info();
        let ui = crate::desktop::ui_list("");
        let shot = crate::desktop::capture_screen_base64(Some(&app_c)).ok();
        (shot, fg, ui)
    })
    .await
    .unwrap_or((None, json!({}), String::new()));

    let Some(shot) = shot_opt else {
        guide["status"] = json!("paused");
        guide["error"] = json!("Could not capture the screen.");
        guide["instruction"] = json!("Walkthrough paused: Could not capture the screen.");
        return guide;
    };

    let goal = guide.get("goal").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let prev_inst = guide.get("instruction").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let expected = guide.get("expected").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let history = guide.get("history").cloned().unwrap_or(json!([]));
    let opened_label = guide.get("openedApp").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let cur_step = guide.get("step").and_then(|v| v.as_i64()).unwrap_or(0);
    let fg_title = fg_info.get("title").and_then(|v| v.as_str()).unwrap_or("");
    let fg_proc = fg_info.get("process").and_then(|v| v.as_str()).unwrap_or("");

    let opened_ctx = if cur_step == 0 && !opened_label.is_empty() {
        format!(
            "IMPORTANT: Pip ALREADY opened {} for the user and it is open on screen right now (foreground: \"{}\" / {}). Do NOT tell the user to open the Start menu or launch Settings! Start your instruction with \"Opened {} for you, \" and guide them directly to the first visible control inside this window.",
            opened_label, fg_title, fg_proc, opened_label
        )
    } else {
        format!("Foreground window right now: \"{}\" ({}).", fg_title, fg_proc)
    };

    let system = "You guide a user interactively through their live Windows desktop, ONE single action at a time, waiting for them after each step. \
        Do not click for them, tell them what single control to click/toggle next and point at it. \
        Return ONLY valid JSON: {\"instruction\":\"...\",\"expected\":\"...\",\"targetText\":\"exact control text from UI list\",\"target\":{\"x\":0.5,\"y\":0.5,\"label\":\"...\"}|null,\"completedPrevious\":boolean,\"done\":boolean,\"observation\":\"...\"}. \
        Rules:\n\
        - Never tell the user to open an app from the Start menu if that app/settings window is already open in the screenshot or UI list.\n\
        - Copy `targetText` verbatim from the supplied UI Automation controls list when possible so Pip snaps the arrow onto the exact button/toggle.\n\
        - If `Previous step` was already completed on screen, set `completedPrevious`: true and give the NEXT step (or `done`: true if the overall goal is achieved).";
    let ui_clip: String = ui_controls.chars().take(2800).collect();
    let user_msg = json!({
        "role": "user",
        "content": [
            { "type": "text", "text": format!("Goal: {}\n{}\nUI Automation controls in front window:\n{}\nVerified history: {}\nPrevious step: {}\nExpected change: {}\nUpdate note: {}\nCurrent screenshot:", goal, opened_ctx, ui_clip, history, prev_inst, expected, if note.is_empty() { "(initial)" } else { note }) },
            { "type": "image_url", "image_url": { "url": shot } }
        ]
    });

    let raw = stream_vision_guide_json(&cfg, system, user_msg).await;
    let parsed = regex::Regex::new(r"(?s)\{.*\}")
        .ok()
        .and_then(|re| re.find(&raw))
        .and_then(|m| serde_json::from_str::<Value>(m.as_str()).ok());

    if let Some(step_obj) = parsed {
        let mut inst = step_obj
            .get("instruction")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Click the highlighted control on screen, and I'll guide you to the next step.")
            .to_string();
        if cur_step == 0
            && !opened_label.is_empty()
            && !inst.to_lowercase().contains("opened ")
        {
            inst = format!("Opened {} for you! {}", opened_label, inst);
        }
        let exp = step_obj.get("expected").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let done = step_obj.get("done").and_then(|v| v.as_bool()).unwrap_or(false);
        let completed_prev = step_obj.get("completedPrevious").and_then(|v| v.as_bool()).unwrap_or(false);
        let obs = step_obj.get("observation").and_then(|v| v.as_str()).unwrap_or(&inst).to_string();
        let target_text = step_obj
            .get("targetText")
            .and_then(|v| v.as_str())
            .or_else(|| step_obj.pointer("/target/label").and_then(|v| v.as_str()))
            .unwrap_or("")
            .trim()
            .to_string();

        if !expected.is_empty() && completed_prev {
            if let Some(arr) = guide.get_mut("history").and_then(|v| v.as_array_mut()) {
                arr.push(json!({ "instruction": prev_inst, "observed": obs, "at": crate::db::now() }));
            }
            guide["step"] = json!(cur_step + 1);
        }

        let mut coords: Option<(f64, f64)> = None;
        if !target_text.is_empty() && !done {
            let tt = target_text.clone();
            coords = tokio::task::spawn_blocking(move || crate::desktop::locate(&tt))
                .await
                .ok()
                .flatten();
        }
        if coords.is_none() {
            if let Some(t) = step_obj.get("target").and_then(|v| v.as_object()) {
                if let (Some(x), Some(y)) = (t.get("x").and_then(|v| v.as_f64()), t.get("y").and_then(|v| v.as_f64())) {
                    if (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) {
                        coords = Some((x, y));
                    }
                }
            }
        }

        let mut valid_target = Value::Null;
        if done {
            crate::windows::draw_desktop(app, &json!([]));
        } else if let Some((x, y)) = coords {
            let lbl = step_obj
                .pointer("/target/label")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(if target_text.is_empty() { "Click here" } else { &target_text });
            valid_target = json!({ "x": x, "y": y, "label": lbl });
            let from_x = if x > 0.65 { x - 0.13 } else { x + 0.13 };
            let from_y = if y < 0.16 { y + 0.11 } else { (y - 0.10).max(0.05) };
            let marks = json!([
                { "op": "arrow", "from": [from_x, from_y], "to": [x, y], "color": "peach", "clear": true, "holdMs": 45000 },
                { "op": "ring", "at": [x, y], "r": 0.028, "color": "blue", "label": lbl, "holdMs": 45000 }
            ]);
            crate::windows::draw_desktop(app, &marks);
        }

        guide["instruction"] = json!(inst);
        guide["expected"] = json!(exp);
        guide["target"] = valid_target;
        guide["status"] = json!(if done { "complete" } else { "waiting" });
        guide["error"] = Value::Null;
    } else {
        let prefix = if !opened_label.is_empty() {
            format!("Opened {} for you! ", opened_label)
        } else {
            String::new()
        };
        guide["instruction"] = json!(format!("{}Look at the window on screen for \"{}\", perform the step, and I'll automatically follow along.", prefix, goal));
        guide["status"] = json!("waiting");
        guide["error"] = Value::Null;
    }
    guide["updatedAt"] = json!(crate::db::now());
    guide
}

fn stop_active_guide_watcher() {
    if let Some((_, flag)) = ACTIVE_GUIDE_WATCHER.lock().take() {
        flag.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

fn spawn_guide_watcher(app: AppHandle, guide_id: String) {
    stop_active_guide_watcher();
    let cancel = std::sync::Arc::new(AtomicBool::new(false));
    *ACTIVE_GUIDE_WATCHER.lock() = Some((guide_id.clone(), cancel.clone()));

    tauri::async_runtime::spawn(async move {
        let started = std::time::Instant::now();
        let mut baseline_sig = tokio::task::spawn_blocking(|| {
            let fg = crate::desktop::get_foreground_info();
            let ui = crate::desktop::ui_list("");
            format!("{}|{}", fg.get("title").and_then(|v| v.as_str()).unwrap_or(""), ui.chars().take(1200).collect::<String>())
        })
        .await
        .unwrap_or_default();

        let mut prev_mouse_down = false;
        let mut last_user_act: Option<std::time::Instant> = None;

        while !cancel.load(std::sync::atomic::Ordering::Relaxed) && started.elapsed().as_secs() < 240 {
            tokio::time::sleep(std::time::Duration::from_millis(160)).await;
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }

            #[cfg(windows)]
            let interacted = unsafe {
                use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
                let lbtn = (GetAsyncKeyState(0x01) as u16 & 0x8000) != 0;
                let enter = (GetAsyncKeyState(0x0D) as u16 & 0x8000) != 0;
                let space = (GetAsyncKeyState(0x20) as u16 & 0x8000) != 0;
                let edge = (lbtn && !prev_mouse_down) || enter || space;
                prev_mouse_down = lbtn;
                edge
            };
            #[cfg(not(windows))]
            let interacted = { let _ = &mut prev_mouse_down; false };

            if interacted {
                let fg = crate::desktop::get_foreground_info();
                if !fg.get("isPip").and_then(|v| v.as_bool()).unwrap_or(false) {
                    last_user_act = Some(std::time::Instant::now());
                }
            }

            let Some(act_t) = last_user_act else { continue };
            if act_t.elapsed().as_millis() < 950 {
                continue;
            }
            last_user_act = None;

            let cur_sig = tokio::task::spawn_blocking(|| {
                let fg = crate::desktop::get_foreground_info();
                if fg.get("isPip").and_then(|v| v.as_bool()).unwrap_or(false) {
                    return String::new();
                }
                let ui = crate::desktop::ui_list("");
                format!("{}|{}", fg.get("title").and_then(|v| v.as_str()).unwrap_or(""), ui.chars().take(1200).collect::<String>())
            })
            .await
            .unwrap_or_default();

            if cur_sig.is_empty() || cur_sig == baseline_sig {
                continue;
            }
            baseline_sig = cur_sig;

            let state = app.state::<AppState>();
            let file = state.user_data_dir.join("walkthroughs.json");
            let mut items = read_json_vec(&file);
            let Some(pos) = items.iter().position(|g| g.get("id").and_then(|v| v.as_str()) == Some(&guide_id)) else {
                break;
            };
            if items[pos].get("status").and_then(|v| v.as_str()) != Some("waiting") {
                break;
            }
            let prev_step_num = items[pos].get("step").and_then(|v| v.as_i64()).unwrap_or(0);
            let prev_inst = items[pos].get("instruction").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let tid = items[pos].get("threadId").and_then(|v| v.as_str()).unwrap_or("").to_string();

            let updated = observe_walkthrough_step(
                &app,
                items[pos].clone(),
                "The user just interacted with the window. Check if the previous step succeeded and advance to the next step (or finish if done).",
            )
            .await;

            let new_step_num = updated.get("step").and_then(|v| v.as_i64()).unwrap_or(0);
            let new_status = updated.get("status").and_then(|v| v.as_str()).unwrap_or("waiting").to_string();
            let new_inst = updated.get("instruction").and_then(|v| v.as_str()).unwrap_or("").to_string();

            items[pos] = updated.clone();
            let _ = write_json_vec(&file, &items);
            let _ = app.emit("guide:changed", &updated);

            if new_status == "complete" || new_step_num > prev_step_num || new_inst != prev_inst {
                let chat_line = if new_status == "complete" {
                    format!("**Walkthrough complete!** {}", new_inst)
                } else {
                    format!("**Step {}:** {} *(waiting for you…)*", new_step_num + 1, new_inst)
                };
                if !tid.is_empty() {
                    let _ = state.db.add_message(&tid, "assistant", &chat_line);
                    let _ = app.emit("thread:updated", json!({ "threadId": tid }));
                }
                let _ = app.emit_to("companion", "bubble:done", json!({ "text": chat_line }));
            }

            if new_status == "complete" || new_status == "stopped" {
                break;
            }
        }
    });
}

pub(crate) async fn start_walkthrough_session(
    app: &AppHandle,
    tid_in: &str,
    goal: &str,
    explicit_app: &str,
    post_to_thread: bool,
) -> Result<Value, String> {
    let clean_goal = goal.trim().to_string();
    if clean_goal.is_empty() {
        return Err("Describe what you want to learn.".into());
    }
    let state = app.state::<AppState>();
    let mut tid = tid_in.trim().to_string();
    if tid.is_empty() {
        let title: String = clean_goal.chars().take(48).collect();
        let thread = state.db.create_thread(Some(&title), None)?;
        tid = thread.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
    }

    stop_active_guide_watcher();

    let mut opened_label = String::new();
    if let Some((launch_target, focus_hint, nice_label)) = infer_walkthrough_target(&clean_goal, explicit_app) {
        let fh = focus_hint.clone();
        let lt = launch_target.clone();
        let did_open = tokio::task::spawn_blocking(move || {
            let fg = crate::desktop::get_foreground_info();
            let fg_title = fg.get("title").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let fg_proc = fg.get("process").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let already_front = !fh.is_empty()
                && (fg_title.contains(&fh.to_lowercase()) || fg_proc.contains(&fh.to_lowercase()))
                && !lt.starts_with("ms-settings:");
            if !already_front {
                let _ = crate::desktop::open_target(&lt);
                std::thread::sleep(std::time::Duration::from_millis(950));
                let _ = crate::desktop::focus_window(&fh);
                std::thread::sleep(std::time::Duration::from_millis(250));
                true
            } else {
                false
            }
        })
        .await
        .unwrap_or(false);
        if did_open {
            opened_label = nice_label;
        }
    }

    let _ = app.emit_to("home", "island:close", json!({}));

    let file = state.user_data_dir.join("walkthroughs.json");
    let mut items = read_json_vec(&file);
    for g in items.iter_mut() {
        if g.get("status").and_then(|v| v.as_str()) == Some("waiting") {
            g["status"] = json!("stopped");
        }
    }
    let id = crate::db::uid();
    let now_ts = crate::db::now();
    let initial = json!({
        "id": id,
        "threadId": tid,
        "goal": clean_goal,
        "openedApp": opened_label,
        "status": "observing",
        "step": 0,
        "instruction": "Looking at the screen…",
        "expected": "",
        "history": [],
        "target": Value::Null,
        "createdAt": now_ts,
        "updatedAt": now_ts
    });
    let updated = observe_walkthrough_step(app, initial, "").await;
    items.push(updated.clone());
    if items.len() > 40 {
        let drain = items.len() - 40;
        items.drain(0..drain);
    }
    let _ = write_json_vec(&file, &items);
    let _ = app.emit("guide:changed", &updated);

    let inst = updated.get("instruction").and_then(|v| v.as_str()).unwrap_or("");
    let status = updated.get("status").and_then(|v| v.as_str()).unwrap_or("waiting");
    let step_line = format!("**Step 1:** {} *(do this step and I'll automatically guide you to the next one)*", inst);
    let _ = app.emit_to("companion", "bubble:done", json!({ "text": step_line }));

    if post_to_thread && !tid.is_empty() {
        let _ = state.db.add_message(&tid, "assistant", &step_line);
        let _ = app.emit("thread:updated", json!({ "threadId": tid }));
    }

    if status == "waiting" {
        spawn_guide_watcher(app.clone(), id);
    }

    Ok(updated)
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
pub async fn guide_start(payload: Value, app: AppHandle) -> R {
    let goal = payload
        .get("goal")
        .and_then(|v| v.as_str())
        .or_else(|| payload.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let tid = payload
        .get("threadId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let open_app = payload
        .get("openApp")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if !tid.is_empty() && !goal.is_empty() {
        let state = app.state::<AppState>();
        let _ = state.db.add_message(&tid, "user", &format!("/guide {}", goal));
    }
    start_walkthrough_session(&app, &tid, &goal, &open_app, true).await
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
    let tid = current.get("threadId").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let updated = observe_walkthrough_step(&app, current, if note.is_empty() { "The user says they completed the previous step." } else { &note }).await;
    items[pos] = updated.clone();
    let _ = write_json_vec(&file, &items);
    let _ = app.emit("guide:changed", &updated);

    let inst = updated.get("instruction").and_then(|v| v.as_str()).unwrap_or("");
    let st_str = updated.get("status").and_then(|v| v.as_str()).unwrap_or("waiting");
    let step_n = updated.get("step").and_then(|v| v.as_i64()).unwrap_or(0) + 1;
    let line = if st_str == "complete" {
        format!("**Walkthrough complete!** {}", inst)
    } else {
        format!("**Step {}:** {} *(waiting for you…)*", step_n, inst)
    };
    let _ = app.emit_to("companion", "bubble:done", json!({ "text": line }));
    if !tid.is_empty() {
        let _ = state.db.add_message(&tid, "assistant", &line);
        let _ = app.emit("thread:updated", json!({ "threadId": tid }));
    }
    if st_str == "waiting" {
        spawn_guide_watcher(app, id);
    } else {
        stop_active_guide_watcher();
    }
    Ok(updated)
}

#[tauri::command]
pub fn guide_stop(payload: Value, state: State<AppState>, app: AppHandle) -> R {
    stop_active_guide_watcher();
    crate::windows::draw_desktop(&app, &json!([]));
    let id = payload
        .as_str()
        .or_else(|| payload.get("id").and_then(|v| v.as_str()))
        .unwrap_or("");
    let file = state.user_data_dir.join("walkthroughs.json");
    let mut items = read_json_vec(&file);
    let mut stopped = Value::Null;
    for g in items.iter_mut() {
        if id.is_empty() || g.get("id").and_then(|v| v.as_str()) == Some(id) {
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

#[tauri::command]
pub async fn voice_dictate(payload: Value, app: AppHandle) -> R {
    let text = payload.as_str().unwrap_or("");
    crate::voice_input::dictate(text, &app).await
}

#[tauri::command]
pub async fn voice_clip(payload: Value, app: AppHandle) -> R {
    let text = payload.as_str().unwrap_or("");
    crate::voice_input::to_clipboard(text, &app).await
}

#[tauri::command]
pub async fn spotify_connect(payload: Value, app: AppHandle) -> R {
    let mode = payload
        .as_str()
        .map(|s| s.to_string())
        .or_else(|| payload.get("mode").and_then(|v| v.as_str()).map(|s| s.to_string()))
        .unwrap_or_else(|| "desktop".to_string());
    crate::spotify::connect(&app, &mode).await
}

#[tauri::command]
pub fn spotify_status(app: AppHandle) -> R {
    Ok(crate::spotify::status(&app))
}

#[tauri::command]
pub fn spotify_disconnect(app: AppHandle) -> R {
    Ok(crate::spotify::disconnect(&app))
}

#[tauri::command]
pub async fn spotify_play(payload: Value, app: AppHandle) -> R {
    let q = payload
        .as_str()
        .map(|s| s.to_string())
        .or_else(|| payload.get("query").and_then(|v| v.as_str()).map(|s| s.to_string()))
        .unwrap_or_default();
    crate::spotify::play(&app, &q).await
}

#[tauri::command]
pub async fn spotify_pause(app: AppHandle) -> R {
    crate::spotify::pause(&app).await
}

#[tauri::command]
pub async fn spotify_next(app: AppHandle) -> R {
    crate::spotify::next(&app).await
}

#[tauri::command]
pub async fn spotify_prev(app: AppHandle) -> R {
    crate::spotify::previous(&app).await
}

#[tauri::command]
pub async fn spotify_now(app: AppHandle) -> R {
    crate::spotify::now_playing(&app).await
}

#[tauri::command]
pub async fn dev_exec(payload: Value, app: AppHandle) -> R {
    let line = payload.as_str().map(|s| s.to_string()).or_else(|| payload.get("line").and_then(|v| v.as_str()).map(|s| s.to_string())).unwrap_or_default();
    if line.len() > 20_000 {
        return Err("Command too long.".into());
    }
    Ok(crate::dev::exec(&app, &line).await)
}

#[tauri::command]
pub fn dev_logs(payload: Value) -> R {
    let since = payload.get("since").and_then(|v| v.as_u64()).unwrap_or(0);
    let errors = payload.get("errorsOnly").and_then(|v| v.as_bool()).unwrap_or(false);
    let limit = payload.get("limit").and_then(|v| v.as_u64()).unwrap_or(400).min(2000) as usize;
    Ok(crate::debug_log::since(since, errors, limit))
}

#[tauri::command]
pub fn dev_snapshot(app: AppHandle) -> R {
    Ok(crate::dev::snapshot(&app))
}

#[tauri::command]
pub fn dev_reload_ui(payload: Value, app: AppHandle) -> R {
    let scope = payload.get("scope").and_then(|v| v.as_str()).unwrap_or("all").to_string();
    let reopen = payload.get("reopen").and_then(|v| v.as_str()).filter(|s| s.len() < 40).map(|s| s.to_string());
    crate::dev::reload_ui(&app, &scope, reopen)
}

/// Open pip's data folder, or reveal an exported log file in Explorer.
#[tauri::command]
pub fn dev_open(payload: Value, state: State<AppState>, app: AppHandle) -> R {
    use tauri_plugin_opener::OpenerExt;
    if let Some(p) = payload.get("reveal").and_then(|v| v.as_str()) {
        let path = std::path::PathBuf::from(p);
        let ok_name = path.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with("pip-log-") && n.ends_with(".txt")).unwrap_or(false);
        if !ok_name || !path.exists() {
            return Err("Can only reveal exported pip logs.".into());
        }
        return app.opener().reveal_item_in_dir(path).map(|_| Value::Null).map_err(|e| e.to_string());
    }
    let dir = state.user_data_dir.clone();
    app.opener().open_path(dir.to_string_lossy().to_string(), None::<&str>).map(|_| Value::Null).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn dev_export_logs(app: AppHandle) -> R {
    crate::dev::export_logs(&app).map(|p| json!({ "path": p }))
}

#[tauri::command]
pub async fn integrations_check(payload: Value, app: AppHandle) -> R {
    let slug = payload.as_str().map(|s| s.to_string()).or_else(|| payload.get("slug").and_then(|v| v.as_str()).map(|s| s.to_string())).unwrap_or_default();
    if slug.trim().is_empty() || slug.len() > 80 {
        return Err("Missing integration slug.".into());
    }
    Ok(crate::integrations::check(&app, &slug).await)
}

#[tauri::command]
pub async fn apps_builtin_status() -> R {
    tokio::task::spawn_blocking(crate::apps::builtin_status).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn rewrite_text(payload: Value, app: AppHandle) -> R {
    if !payload.is_object() {
        return Err("rewrite expects { style, text | source }".into());
    }
    Ok(crate::rewrite::run(&app, &payload).await)
}

#[tauri::command]
pub async fn spotify_seek(payload: Value, app: AppHandle) -> R {
    let ms = payload
        .as_f64()
        .or_else(|| payload.get("ms").and_then(|v| v.as_f64()))
        .ok_or("seek needs a position in milliseconds")?;
    if !ms.is_finite() || ms < 0.0 || ms > 24.0 * 3_600_000.0 {
        return Err("seek position out of range".into());
    }
    crate::spotify::seek(&app, ms as u64).await
}

#[tauri::command]
pub async fn spotify_repeat(payload: Value, app: AppHandle) -> R {
    let state = payload
        .as_str()
        .map(|s| s.to_string())
        .or_else(|| payload.get("state").and_then(|v| v.as_str()).map(|s| s.to_string()))
        .unwrap_or_else(|| "off".to_string());
    crate::spotify::set_repeat(&app, &state).await
}

#[tauri::command]
pub fn integrations_status(app: AppHandle) -> R {
    Ok(crate::integrations::status(&app))
}

#[tauri::command]
pub async fn integrations_set_composio_key(payload: Value, app: AppHandle) -> R {
    let key = payload
        .as_str()
        .map(|s| s.to_string())
        .or_else(|| payload.get("key").and_then(|v| v.as_str()).map(|s| s.to_string()))
        .unwrap_or_default();
    crate::integrations::set_composio_key(&app, &key).await
}

#[tauri::command]
pub async fn integrations_sync(app: AppHandle) -> R {
    crate::integrations::sync_composio(&app).await
}

#[tauri::command]
pub async fn integrations_connect_oauth(payload: Value, app: AppHandle) -> R {
    let slug = payload
        .get("slug")
        .and_then(|v| v.as_str())
        .or_else(|| payload.as_str())
        .unwrap_or("")
        .to_string();
    let name = payload
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(&slug)
        .to_string();
    crate::integrations::connect_oauth(&app, &slug, &name).await
}

#[tauri::command]
pub async fn integrations_connect_direct(payload: Value, app: AppHandle) -> R {
    let slug = payload.get("slug").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let name = payload.get("name").and_then(|v| v.as_str()).unwrap_or(&slug).to_string();
    let secret = payload
        .get("secret")
        .or_else(|| payload.get("token"))
        .or_else(|| payload.get("path"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let extra = payload.get("extra").and_then(|v| v.as_str()).unwrap_or("").to_string();
    crate::integrations::connect_direct(&app, &slug, &name, &secret, &extra).await
}

#[tauri::command]
pub async fn integrations_disconnect(payload: Value, app: AppHandle) -> R {
    let slug = payload
        .as_str()
        .or_else(|| payload.get("slug").and_then(|v| v.as_str()))
        .unwrap_or("")
        .to_string();
    Ok(crate::integrations::disconnect(&app, &slug).await)
}

#[tauri::command]
pub async fn integrations_pick_folder(app: AppHandle) -> R {
    use tauri_plugin_dialog::DialogExt;
    let app_c = app.clone();
    let picked = tokio::task::spawn_blocking(move || {
        app_c
            .dialog()
            .file()
            .set_title("Choose Obsidian vault folder")
            .blocking_pick_folder()
            .map(|p| p.to_string())
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(json!({ "path": picked.unwrap_or_default() }))
}

#[tauri::command]
pub async fn media_control(payload: Value) -> R {
    let action = payload
        .as_str()
        .map(|s| s.to_string())
        .or_else(|| payload.get("action").and_then(|v| v.as_str()).map(|s| s.to_string()))
        .unwrap_or_default();
    let m = tokio::task::spawn_blocking(move || crate::desktop::media_key(&action))
        .await
        .unwrap_or_else(|e| Err(e.to_string()))?;
    Ok(json!({ "ok": true, "result": m }))
}

#[tauri::command]
pub fn voice_level(payload: Value, app: AppHandle) -> R {
    let level = payload.as_f64().unwrap_or(0.0).clamp(0.0, 1.0);
    let _ = app.emit_to("notch", "voice:level", level);
    Ok(Value::Null)
}

#[tauri::command]
pub fn body_get(_payload: Value) -> R {
    Ok(crate::body::get_body_state())
}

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

#[tauri::command]
pub fn notch_hit_region(payload: Value, app: AppHandle) -> R {

    let g = |k: &str| payload.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
    crate::windows::set_notch_region(&app, g("x"), g("y"), g("w"), g("h"));
    Ok(Value::Null)
}

/// The notch HWND is a rectangle, but only the pill / panel / mascot dock inside it are real
/// UI. The renderer hit-tests the live cursor and turns the window click-through everywhere
/// else, so apps right next to (or under) the pill stay clickable.
#[tauri::command]
pub fn notch_hit(payload: Value, app: AppHandle) -> R {
    let inside = payload.as_bool().unwrap_or(false);
    if let Some(notch) = app.get_webview_window("notch") {
        crate::windows::set_click_through(&notch, !inside);
    }
    Ok(Value::Null)
}

#[tauri::command]
pub fn notch_setInteractive(payload: Value, app: AppHandle) -> R {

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
    crate::windows::emit_to_home(&app, "ui:openThread", json!({ "threadId": id }));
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

/// Adds to the request pip is working on. False when that thread is not running.
#[tauri::command]
pub fn chat_steer(payload: Value) -> R {
    let get = |k: &str| payload.get(k).and_then(|v| v.as_str()).unwrap_or("");
    Ok(json!(crate::chat::steer(get("threadId"), get("text"))))
}

/// The answer to the open question: `{id, yes, all}`.
#[tauri::command]
pub fn review_answer(payload: Value) -> R {
    let on = |k: &str| payload.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
    let id = payload.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
    Ok(json!(crate::review::answer(id, on("yes"), on("all"))))
}

/// Where the question is drawn, in CSS pixels of the overlay, or null.
#[tauri::command]
pub fn review_area(payload: Value, app: AppHandle) -> R {
    let get = |k: &str| payload.get(k).and_then(|v| v.as_f64());
    let area = match (get("x"), get("y"), get("w"), get("h")) {
        (Some(x), Some(y), Some(w), Some(h)) => Some((x, y, w, h)),
        _ => None,
    };
    crate::review::set_area(&app, area);
    Ok(Value::Null)
}

/// The pointer is on the question or has left it: `{id, on}`. Answers with the
/// question and the time it has left.
#[tauri::command]
pub fn review_hover(payload: Value) -> R {
    let id = payload.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
    let on = payload.get("on").and_then(|v| v.as_bool()).unwrap_or(false);
    Ok(crate::review::hover(id, on).unwrap_or(Value::Null))
}

#[tauri::command]
pub fn review_current() -> R {
    Ok(crate::review::current().unwrap_or(Value::Null))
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

        match crate::audio::speak_kokoro(&text, voice).await {
            Ok(res) => res,
            Err(_) => {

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
