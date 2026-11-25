//! Autonomous background agent runner and multi-step execution engine.
//!
//! Port of src/main/agent-runner.js and src/main/agents.js.
//! Manages multi-step background tasks with real LLM planning, native & fenced
//! tool execution (computer use, web fetch, file deliverables), live Nordic blob
//! updates (Fenrir, Baldr, Freya, Heimdall...), pause/resume/stop, and DB checkpoints.

use crate::body;
use crate::db::{now, uid};
use crate::desktop;
use crate::llm;
use crate::providers;
use crate::state::AppState;
use crate::tools;
use crate::windows;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

pub struct ActiveTask {
    pub id: String,
    pub name: String,
    pub role: String,
    pub blob_color: String,
    pub mascot_name: String,
    pub hex: String,
    pub provider_name: String,
    pub state: String,
    pub say: String,
    pub thread_id: Option<String>,
    pub cancel: Arc<AtomicBool>,
    pub paused: Arc<AtomicBool>,
}

static ACTIVE_TASKS: Lazy<Mutex<HashMap<String, ActiveTask>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));
static COLOR_CURSOR: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

const BLOB_PALETTE: &[(&str, &str, &str)] = &[
    ("red", "Fenrir", "#ff5c5c"),
    ("yellow", "Baldr", "#f5c542"),
    ("green", "Freya", "#38d26b"),
    ("orange", "Heimdall", "#ff9f43"),
    ("purple", "Skadi", "#a855f7"),
    ("cyan", "Mimir", "#06b6d4"),
    ("pink", "Idunn", "#ec4899"),
    ("blue", "Tyr", "#4c8dff"),
];

fn pick_blob(prompt: &str, name: &str, explicit_role: Option<&str>) -> (&'static str, &'static str, &'static str, &'static str) {
    let lower = format!(
        "{} {} {}",
        explicit_role.unwrap_or(""),
        prompt,
        name
    )
    .to_lowercase();

    let (role, pref_color) = if lower.contains("code") || lower.contains("fix") || lower.contains("refactor") || lower.contains("build") || lower.contains("green") {
        ("code", "green")
    } else if lower.contains("deploy") || lower.contains("ship") || lower.contains("publish") || lower.contains("yellow") {
        ("deploy", "yellow")
    } else if lower.contains("ops") || lower.contains("desktop") || lower.contains("open") || lower.contains("orange") {
        ("ops", "orange")
    } else if lower.contains("research") || lower.contains("search") || lower.contains("compare") || lower.contains("red") {
        ("research", "red")
    } else {
        ("research", "red")
    };

    let busy: HashSet<String> = ACTIVE_TASKS
        .lock()
        .values()
        .map(|t| t.blob_color.clone())
        .collect();

    if !busy.contains(pref_color) {
        if let Some(&(k, mn, hx)) = BLOB_PALETTE.iter().find(|&&(k, _, _)| k == pref_color) {
            return (role, k, mn, hx);
        }
    }
    let start = COLOR_CURSOR.fetch_add(1, Ordering::Relaxed);
    for i in 0..BLOB_PALETTE.len() {
        let (k, mn, hx) = BLOB_PALETTE[(start + i) % BLOB_PALETTE.len()];
        if !busy.contains(k) {
            return (role, k, mn, hx);
        }
    }
    let (k, mn, hx) = BLOB_PALETTE[start % BLOB_PALETTE.len()];
    (role, k, mn, hx)
}

pub fn list_skills() -> Value {
    crate::skills::list()
}

/// Return currently active running agents only (`[]` when idle), matching src/main/agents.js.
pub fn list_agents() -> Value {
    let tasks = ACTIVE_TASKS.lock();
    let list: Vec<Value> = tasks
        .values()
        .map(|t| {
            json!({
                "id": t.id,
                "taskId": t.id,
                "threadId": t.thread_id,
                "name": t.name,
                "role": t.role,
                "blobColor": t.blob_color,
                "mascotName": t.mascot_name,
                "color": t.hex,
                "providerName": t.provider_name,
                "state": t.state,
                "say": t.say,
            })
        })
        .collect();
    Value::Array(list)
}

fn update_active_say(app: &AppHandle, id: &str, state: &str, say: &str) {
    {
        let mut map = ACTIVE_TASKS.lock();
        if let Some(t) = map.get_mut(id) {
            t.state = state.to_string();
            t.say = say.chars().take(120).collect();
        }
    }
    let _ = app.emit("agents:changed", list_agents());
}

pub async fn start_job(
    app: AppHandle,
    task_prompt: String,
    name: String,
    project_id: Option<String>,
    thread_id: Option<String>,
    explicit_role: Option<String>,
) -> Result<Value, String> {
    let prompt_clean = task_prompt.trim().to_string();
    if prompt_clean.is_empty() {
        return Err("A job needs a task.".into());
    }
    let state = app.state::<AppState>();

    // Resolve or create thread
    let mut tid = thread_id.unwrap_or_default();
    let exists = !tid.is_empty() && !state.db.get_thread(&tid)?.is_null();
    if !exists {
        let t_title: String = prompt_clean.chars().take(50).collect();
        let thread = state.db.create_thread(Some(&t_title), project_id.as_deref())?;
        tid = thread
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
    }

    let cfg = state.config.lock().raw();
    let route = providers::select_provider_for_task(&cfg, &prompt_clean);
    let prov_id = route.get("id").and_then(|v| v.as_str()).unwrap_or("local").to_string();
    let prov_name = route
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(&prov_id)
        .to_string();
    let prov_model = route.get("model").and_then(|v| v.as_str()).map(|s| s.to_string());
    let mut job_cands: Vec<(String, Option<String>)> = vec![(prov_id.clone(), prov_model.clone())];
    if let Some(fbs) = route.get("fallbacks").and_then(|v| v.as_array()) {
        for f in fbs {
            if let Some(fid) = f.get("id").and_then(|v| v.as_str()) {
                if !job_cands.iter().any(|(x, _)| x == fid) {
                    job_cands.push((fid.to_string(), f.get("model").and_then(|v| v.as_str()).map(|s| s.to_string())));
                }
            }
        }
    }
    for p in providers::configured_providers(&cfg) {
        if let Some(pid) = p.get("id").and_then(|v| v.as_str()) {
            if !job_cands.iter().any(|(x, _)| x == pid) {
                job_cands.push((pid.to_string(), p.get("model").and_then(|v| v.as_str()).map(|s| s.to_string())));
            }
        }
    }

    let id = uid();
    let t = now();
    let (role, blob_color, mascot_name, hex) = pick_blob(&prompt_clean, &name, explicit_role.as_deref());
    let title: String = if name.trim().is_empty() {
        prompt_clean.chars().take(48).collect()
    } else {
        name.trim().chars().take(60).collect()
    };

    let mut details = json!({
        "role": role,
        "blobColor": blob_color,
        "mascotName": mascot_name,
        "color": hex,
        "name": title,
        "providerId": prov_id,
        "providerName": prov_name,
        "activeProviderName": prov_name,
        "phase": "queued",
        "plan": [],
        "step": 0,
        "notes": [],
        "artifacts": [],
        "completedToolCalls": 0,
        "requiresTools": tools::needs_tools(&prompt_clean),
        "mood": "working",
        "currentAction": "Planning…",
        "message": format!("Starting {} ({})…", mascot_name, title)
    });

    let db_record = json!({
        "id": id,
        "thread_id": tid,
        "project_id": project_id,
        "prompt": prompt_clean,
        "status": "queued",
        "result": null,
        "details": details.to_string(),
        "created_at": t,
        "updated_at": t,
    });
    let ui_record = json!({
        "id": id,
        "thread_id": tid,
        "project_id": project_id,
        "prompt": prompt_clean,
        "status": "queued",
        "result": null,
        "details": details,
        "created_at": t,
        "updated_at": t,
    });

    state.db.save_task(&db_record)?;

    let cancel = Arc::new(AtomicBool::new(false));
    let paused = Arc::new(AtomicBool::new(false));

    ACTIVE_TASKS.lock().insert(
        id.clone(),
        ActiveTask {
            id: id.clone(),
            name: title.clone(),
            role: role.to_string(),
            blob_color: blob_color.to_string(),
            mascot_name: mascot_name.to_string(),
            hex: hex.to_string(),
            provider_name: prov_name.clone(),
            state: "working".to_string(),
            say: "planning…".to_string(),
            thread_id: Some(tid.clone()),
            cancel: cancel.clone(),
            paused: paused.clone(),
        },
    );

    let _ = app.emit("agents:changed", list_agents());
    let _ = app.emit("jobs:spawned", json!({ "count": 1, "tasks": [&ui_record] }));
    let _ = app.emit(
        "job:updated",
        json!({ "id": id, "thread_id": tid, "prompt": prompt_clean, "status": "queued", "details": details }),
    );

    // Spawn autonomous agent loop
    let task_id = id.clone();
    let app_handle = app.clone();

    tauri::async_runtime::spawn(async move {
        let st = app_handle.state::<AppState>();

        // 1. Plan 1..5 steps using LLM
        update_active_say(&app_handle, &task_id, "thinking", "planning steps…");
        details["phase"] = json!("planning");
        let _ = st.db.update_task_details(&task_id, &details.to_string(), "running");
        let _ = app_handle.emit(
            "job:updated",
            json!({ "id": task_id, "thread_id": tid, "prompt": prompt_clean, "status": "running", "details": details }),
        );

        let mut active_prov = prov_id.clone();
        let mut active_model = prov_model.clone();
        let mut active_prov_name = prov_name.clone();

        let plan_sys = "Return ONLY a JSON array of 1 to 4 concrete steps for this background task. For web research, comparisons, and reports, plan headless steps using `search_web`, `web_fetch`, and `write` (do NOT pop open desktop browser windows with `open` unless the user explicitly asked to open an app or website). Do NOT invent unrequested delete/close steps.";
        let plan_msgs = vec![
            json!({ "role": "system", "content": plan_sys }),
            json!({ "role": "user", "content": &prompt_clean }),
        ];
        let mut plan_raw = String::new();
        for (cid, cmodel) in &job_cands {
            plan_raw.clear();
            if llm::stream_chat(
                &cfg,
                &plan_msgs,
                cmodel.as_deref(),
                Some(cid.as_str()),
                &cancel,
                &mut |d| plan_raw.push_str(d),
            )
            .await
            .is_ok()
            {
                active_prov = cid.clone();
                active_model = cmodel.clone();
                active_prov_name = providers::by_id(&active_prov).map(|p| p.name.to_string()).unwrap_or_else(|| active_prov.clone());
                details["activeProviderName"] = json!(&active_prov_name);
                break;
            }
        }

        let mut plan: Vec<String> = Vec::new();
        if let Some(m) = regex::Regex::new(r"(?s)\[.*\]").unwrap().find(&plan_raw) {
            if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(m.as_str()) {
                for s in arr.into_iter().take(5) {
                    if let Some(txt) = s.as_str().or_else(|| {
                        s.get("step")
                            .or_else(|| s.get("title"))
                            .or_else(|| s.get("description"))
                            .and_then(|v| v.as_str())
                    }) {
                        let clean_s: String = txt.trim().chars().take(240).collect();
                        if !clean_s.is_empty() {
                            plan.push(clean_s);
                        }
                    }
                }
            }
        }
        if plan.is_empty() {
            plan.push(prompt_clean.chars().take(200).collect());
        }

        details["phase"] = json!("working");
        details["plan"] = json!(plan);
        details["step"] = json!(0);
        let _ = st.db.update_task_details(&task_id, &details.to_string(), "running");
        let _ = app_handle.emit(
            "job:updated",
            json!({ "id": task_id, "thread_id": tid, "prompt": prompt_clean, "status": "running", "details": details }),
        );

        let mut notes: Vec<Value> = Vec::new();
        let mut artifacts: Vec<Value> = Vec::new();
        let mut tool_count: usize = 0;

        for (step_idx, step_title) in plan.iter().enumerate() {
            while paused.load(Ordering::Relaxed) {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            }
            if cancel.load(Ordering::Relaxed) {
                break;
            }

            let step_say = format!("{}/{} · {}", step_idx + 1, plan.len(), step_title);
            details["step"] = json!(step_idx);
            details["currentAction"] = json!(step_title);
            update_active_say(&app_handle, &task_id, "working", &step_say);
            let _ = st.db.update_task_details(&task_id, &details.to_string(), "running");
            let _ = app_handle.emit(
                "job:updated",
                json!({ "id": task_id, "thread_id": tid, "prompt": prompt_clean, "status": "running", "details": details }),
            );

            let zones = [[0.48, 0.24], [0.68, 0.36], [0.32, 0.42], [0.64, 0.62], [0.36, 0.64]];
            let [zx, zy] = zones[step_idx % zones.len()];
            let _ = app_handle.emit_to(
                "companion",
                "agent:step",
                json!({
                    "taskId": task_id,
                    "usingComputer": false,
                    "name": title,
                    "mascotName": mascot_name,
                    "providerName": active_prov_name,
                    "blobColor": blob_color,
                    "color": hex,
                    "say": step_say,
                    "x": zx,
                    "y": zy
                }),
            );

            let raw_sys = cfg.get("systemPrompt").and_then(|v| v.as_str()).unwrap_or("");
            let mut sys_native = format!(
                "{}\nUse your native tools directly to perform and verify work.\n{}\n{}\nYou are executing one background-job step. Rules:\n- For web research and data gathering, use `search_web` and `web_fetch` silently in the background (only call `open` if the user explicitly asked to launch a desktop app or open a browser window).\n- Use `write` to save requested deliverable files (e.g. `~/Downloads/<filename>.md` or requested path) and verify results.\n- Never report an action completed without a successful tool result.",
                raw_sys,
                desktop::sysinfo_prompt_block(&cfg),
                tools::NATIVE_PROMPT
            );
            let mut sys_fenced = format!(
                "{}\n{}{}\n{}\nYou are executing one background-job step. Emit ```pip-pc``` JSON tool calls (`search_web`, `web_fetch`, `write`, `run`, etc.) to act and verify.",
                raw_sys,
                tools::PC_TOOLS_PROMPT,
                tools::EXTRA_TOOLS,
                desktop::sysinfo_prompt_block(&cfg)
            );
            sys_native.push_str(&crate::skills::prompt());
            sys_fenced.push_str(&crate::skills::prompt());
            sys_native.push_str(&crate::skills::context(&prompt_clean));
            sys_fenced.push_str(&crate::skills::context(&prompt_clean));
            let user_init = json!({
                "role": "user",
                "content": format!("Task: {}\nCurrent step: {}\nPrior results: {}", prompt_clean, step_title, json!(notes))
            });

            let mut use_native = cfg.pointer("/computerAccess/enabled").and_then(|v| v.as_bool()).unwrap_or(true);
            let mut step_msgs = vec![
                json!({ "role": "system", "content": if use_native { &sys_native } else { &sys_fenced } }),
                user_init.clone(),
            ];
            let mut step_final = String::new();
            let mut nudges = 0;
            let mut seen_step_calls: std::collections::HashSet<String> = std::collections::HashSet::new();

            for _round in 0..8 {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let mut text = String::new();
                let mut native_calls: Vec<llm::ToolCall> = Vec::new();

                let mut try_cands: Vec<(String, Option<String>)> = vec![(active_prov.clone(), active_model.clone())];
                for cand in &job_cands {
                    if !try_cands.iter().any(|(x, _)| x == &cand.0) {
                        try_cands.push(cand.clone());
                    }
                }

                if use_native {
                    let mut got_turn = false;
                    let mut all_no_tools = true;
                    let mut last_err = String::new();
                    for (cid, cmodel) in &try_cands {
                        match llm::stream_chat_tools(
                            &cfg,
                            &step_msgs,
                            cmodel.as_deref(),
                            Some(cid.as_str()),
                            true,
                            &cancel,
                            &mut |_| {},
                        )
                        .await
                        {
                            Ok(turn) => {
                                active_prov = cid.clone();
                                active_model = cmodel.clone();
                                active_prov_name = providers::by_id(&active_prov).map(|p| p.name.to_string()).unwrap_or_else(|| active_prov.clone());
                                details["activeProviderName"] = json!(&active_prov_name);
                                text = turn.text;
                                native_calls = turn.calls;
                                got_turn = true;
                                break;
                            }
                            Err(e) => {
                                if !e.starts_with("NO_TOOLS:") {
                                    all_no_tools = false;
                                }
                                last_err = e;
                            }
                        }
                    }
                    if !got_turn {
                        if all_no_tools || last_err.starts_with("NO_TOOLS:") {
                            use_native = false;
                            step_msgs = vec![json!({ "role": "system", "content": &sys_fenced }), user_init.clone()];
                        } else {
                            step_final = format!("Error: {}", last_err);
                            break;
                        }
                    }
                }

                let calls_val: Vec<Value> = if use_native {
                    native_calls
                        .iter()
                        .take(8)
                        .map(|c| {
                            let mut obj = c.args.as_object().cloned().unwrap_or_default();
                            obj.insert("tool".into(), json!(c.name));
                            Value::Object(obj)
                        })
                        .collect()
                } else {
                    for (cid, cmodel) in &try_cands {
                        text.clear();
                        if llm::stream_chat(
                            &cfg,
                            &step_msgs,
                            cmodel.as_deref(),
                            Some(cid.as_str()),
                            &cancel,
                            &mut |d| text.push_str(d),
                        )
                        .await
                        .is_ok()
                        {
                            active_prov = cid.clone();
                            active_model = cmodel.clone();
                            break;
                        }
                    }
                    tools::parse_pc(&text).1
                };

                if calls_val.is_empty() {
                    let needs_t = details.get("requiresTools").and_then(|v| v.as_bool()).unwrap_or(false);
                    if needs_t && tool_count == 0 && nudges < 2 {
                        nudges += 1;
                        step_msgs.push(json!({ "role": "assistant", "content": text }));
                        step_msgs.push(json!({
                            "role": "user",
                            "content": "You have not called any tool yet, so nothing happened. Call the appropriate tool now (search_web, web_fetch, write, run, open, etc.) instead of describing it."
                        }));
                        continue;
                    }
                    step_final = body::visible_text(&text, true).trim().to_string();
                    break;
                }

                // Cancel can land during the (slow) model call above; bail before emitting
                // another agent:step or running any tool, so a stopped task shows no mascot.
                if cancel.load(Ordering::Relaxed) {
                    break;
                }

                let action_sum = calls_val
                    .first()
                    .and_then(|c| c.get("tool").and_then(|v| v.as_str()))
                    .unwrap_or("working");
                update_active_say(&app_handle, &task_id, "working", action_sum);
                let _ = app_handle.emit_to(
                    "companion",
                    "agent:step",
                    json!({
                        "taskId": task_id,
                        "usingComputer": tools::is_desktop_tool(action_sum),
                        "name": title,
                        "mascotName": mascot_name,
                        "providerName": active_prov_name,
                        "blobColor": blob_color,
                        "color": hex,
                        "say": action_sum,
                        "x": zx,
                        "y": zy
                    }),
                );

                let dup_flags: Vec<bool> = calls_val
                    .iter()
                    .take(8)
                    .map(|c| {
                        let tname = c.get("tool").and_then(|v| v.as_str()).unwrap_or("");
                        !matches!(tname, "screen" | "wait") && !seen_step_calls.insert(c.to_string())
                    })
                    .collect();

                let batch = tools::execute_calls(&app_handle, &calls_val, Some(&tid), Some(&task_id)).await;
                tool_count += batch
                    .results
                    .iter()
                    .filter(|r| r.get("ok").and_then(|v| v.as_bool()) == Some(true))
                    .count();
                for a in batch.artifacts {
                    artifacts.push(a);
                }

                if use_native {
                    step_msgs.push(llm::assistant_tool_message(&text, &native_calls));
                    for (idx, nc) in native_calls.iter().take(8).enumerate() {
                        let r = batch.results.get(idx).cloned().unwrap_or(json!({ "ok": false }));
                        let mut msg = r.to_string();
                        if dup_flags.get(idx).copied().unwrap_or(false) {
                            msg.push_str("\n[Hint: Identical tool call already ran in this step. Do not repeat it—try click_text, ui_click, screen, open, or move to the next step.]");
                        }
                        step_msgs.push(llm::tool_result_message(&nc.id, &msg));
                    }
                } else {
                    let annotated: Vec<Value> = batch
                        .results
                        .iter()
                        .enumerate()
                        .map(|(idx, r)| {
                            if dup_flags.get(idx).copied().unwrap_or(false) {
                                let mut obj = r.as_object().cloned().unwrap_or_default();
                                obj.insert(
                                    "hint".into(),
                                    json!("Identical tool call already ran in this step. Do not repeat it; try click_text, ui_click, screen, open, or move on."),
                                );
                                Value::Object(obj)
                            } else {
                                r.clone()
                            }
                        })
                        .collect();
                    step_msgs.push(json!({ "role": "assistant", "content": text }));
                    step_msgs.push(json!({
                        "role": "user",
                        "content": format!("[Verified tool receipts]\n{}\nChoose next action or summarize the verified result.", serde_json::to_string(&annotated).unwrap_or_default())
                    }));
                }
                if !batch.images.is_empty() {
                    crate::chat::prune_images(&mut step_msgs, 0);
                    step_msgs.push(crate::game::image_message(&batch.images, "[Images for the preceding verified tool receipts.]"));
                }
            }

            notes.push(json!({ "step": step_title, "result": step_final }));
            details["notes"] = json!(notes);
            details["artifacts"] = json!(artifacts);
            details["completedToolCalls"] = json!(tool_count);
            details["step"] = json!(step_idx + 1);
            // Don't write "running" back if we were cancelled — it would resurrect the
            // task card (the UI filters on details.phase).
            if !cancel.load(Ordering::Relaxed) {
                let _ = st.db.update_task_details(&task_id, &details.to_string(), "running");
            }
        }

        ACTIVE_TASKS.lock().remove(&task_id);
        windows::set_control_border(&app_handle, false, "", "");
        let _ = app_handle.emit_to("companion", "agent:step", json!({ "taskId": task_id, "done": true, "usingComputer": false }));

        if cancel.load(Ordering::Relaxed) {
            // Persist a real "stopped" phase so the task list drops the card. The UI
            // filters by details.phase first, so status alone is not enough.
            details["phase"] = json!("stopped");
            details["mood"] = json!("stopped");
            details["currentAction"] = json!("");
            details["message"] = json!("Stopped.");
            let _ = st.db.update_task_details(&task_id, &details.to_string(), "stopped");
            let _ = app_handle.emit("agents:changed", list_agents());
            let _ = app_handle.emit("job:updated", json!({ "id": task_id, "status": "stopped", "details": details }));
            return;
        }
        let _ = app_handle.emit("agents:changed", list_agents());

        // Summarize final verified result
        details["phase"] = json!("verifying");
        details["currentAction"] = json!("Summarizing verified results");
        let _ = app_handle.emit(
            "job:updated",
            json!({ "id": task_id, "thread_id": tid, "status": "running", "details": details }),
        );

        let mut summary = String::new();
        let sum_msgs = vec![
            json!({ "role": "system", "content": "Summarize ONLY the supplied actual task results and created files clearly and concisely using markdown. Include file names/paths of any saved deliverables. Do not invent actions." }),
            json!({ "role": "user", "content": json!({ "task": prompt_clean, "results": notes, "artifacts": artifacts }).to_string() }),
        ];
        let mut sum_cands: Vec<(String, Option<String>)> = vec![(active_prov.clone(), active_model.clone())];
        for cand in &job_cands {
            if !sum_cands.iter().any(|(x, _)| x == &cand.0) {
                sum_cands.push(cand.clone());
            }
        }
        for (cid, cmodel) in &sum_cands {
            summary.clear();
            if llm::stream_chat(
                &cfg,
                &sum_msgs,
                cmodel.as_deref(),
                Some(cid.as_str()),
                &cancel,
                &mut |d| summary.push_str(d),
            )
            .await
            .is_ok()
                && !summary.trim().is_empty()
            {
                break;
            }
        }
        let mut final_result = if summary.trim().is_empty() {
            format!("Completed task: {}", prompt_clean)
        } else {
            body::visible_text(&summary, true).trim().to_string()
        };
        let saved_names: Vec<String> = artifacts
            .iter()
            .filter_map(|a| a.get("name").or_else(|| a.get("path")).and_then(|v| v.as_str()).map(|s| s.to_string()))
            .collect();
        if !saved_names.is_empty() && !saved_names.iter().any(|n| final_result.contains(n)) {
            final_result.push_str(&format!("\n\n**Saved:** {}", saved_names.join(", ")));
        }

        details["phase"] = json!("done");
        details["currentAction"] = json!("");
        details["mood"] = json!("done");
        details["message"] = json!(&final_result);

        let _ = st.db.add_message(&tid, "assistant", &final_result);
        let _ = st.db.finish_task(&task_id, "done", &final_result, &details.to_string());

        let final_record = json!({
            "id": task_id,
            "thread_id": tid,
            "status": "done",
            "result": final_result,
            "details": details
        });
        let _ = app_handle.emit("job:updated", &final_record);
        let _ = app_handle.emit("job:done", &final_record);
    });

    Ok(ui_record)
}

pub fn stop_job(id: &str, state: &AppState, app: &AppHandle) -> Result<(), String> {
    if let Some(t) = ACTIVE_TASKS.lock().remove(id) {
        t.cancel.store(true, Ordering::Relaxed);
    }
    windows::set_control_border(app, false, "", "");
    let _ = app.emit_to("companion", "agent:step", json!({ "taskId": id, "done": true, "usingComputer": false }));

    // Mark the task stopped in BOTH status and details.phase. The task list filters by
    // details.phase first, so updating only the status column leaves a "working" card.
    let mut details = state
        .db
        .get_task(id)
        .ok()
        .and_then(|t| t.get("details").cloned())
        .filter(|d| d.is_object())
        .unwrap_or_else(|| json!({}));
    details["phase"] = json!("stopped");
    details["mood"] = json!("stopped");
    details["currentAction"] = json!("");
    details["message"] = json!("Stopped.");
    let _ = state.db.update_task_details(id, &details.to_string(), "stopped");

    let _ = app.emit("agents:changed", list_agents());
    let _ = app.emit("job:updated", json!({ "id": id, "status": "stopped", "details": details }));
    Ok(())
}

pub fn pause_job(id: &str, state: &AppState, app: &AppHandle) -> Result<(), String> {
    if let Some(t) = ACTIVE_TASKS.lock().get(id) {
        t.paused.store(true, Ordering::Relaxed);
    }
    let mut details = state
        .db
        .get_task(id)
        .ok()
        .and_then(|t| t.get("details").cloned())
        .filter(|d| d.is_object())
        .unwrap_or_else(|| json!({}));
    details["phase"] = json!("paused");
    details["mood"] = json!("paused");
    let _ = state.db.update_task_details(id, &details.to_string(), "stopped");
    let _ = app.emit("agents:changed", list_agents());
    let _ = app.emit("job:updated", json!({ "id": id, "status": "stopped", "details": details }));
    Ok(())
}

pub fn resume_job(id: &str, state: &AppState, app: &AppHandle) -> Result<(), String> {
    if let Some(t) = ACTIVE_TASKS.lock().get(id) {
        t.paused.store(false, Ordering::Relaxed);
    }
    let mut details = state
        .db
        .get_task(id)
        .ok()
        .and_then(|t| t.get("details").cloned())
        .filter(|d| d.is_object())
        .unwrap_or_else(|| json!({}));
    details["phase"] = json!("working");
    details["mood"] = json!("working");
    let _ = state.db.update_task_details(id, &details.to_string(), "running");
    let _ = app.emit("agents:changed", list_agents());
    let _ = app.emit("job:updated", json!({ "id": id, "status": "running", "details": details }));
    Ok(())
}

pub fn delete_job(id: &str, state: &AppState, app: &AppHandle) -> Result<(), String> {
    stop_job(id, state, app)?;
    state.db.delete_task(id)?;
    let _ = app.emit("job:deleted", json!({ "id": id }));
    Ok(())
}

pub fn approve_job(id: &str, approved: bool, app: &AppHandle) -> Result<(), String> {
    let _ = app.emit("job:approval-response", json!({ "id": id, "approved": approved }));
    Ok(())
}

pub fn followup_job(id: &str, text: &str, app: &AppHandle) -> Result<(), String> {
    let _ = app.emit("job:followup", json!({ "id": id, "text": text }));
    Ok(())
}
