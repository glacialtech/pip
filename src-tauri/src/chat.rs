use crate::body;
use crate::desktop;
use crate::llm;
use crate::providers;
use crate::state::AppState;
use crate::tools;
use crate::windows;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

static INFLIGHT: Lazy<Mutex<HashMap<String, Arc<AtomicBool>>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

pub fn cancel(app: &AppHandle, thread_id: &str) {
    let map = INFLIGHT.lock();
    if thread_id.is_empty() {
        for flag in map.values() {
            flag.store(true, Ordering::Relaxed);
        }
    } else if let Some(flag) = map.get(thread_id) {
        flag.store(true, Ordering::Relaxed);
    }
    windows::set_control_border(app, false, "", "");
    let _ = app.emit_to("companion", "bubble:cancel", json!({}));
}

pub fn is_cancelled(thread_id: &str) -> bool {
    INFLIGHT
        .lock()
        .get(thread_id)
        .map(|flag| flag.load(Ordering::Relaxed))
        .unwrap_or(false)
}

fn candidates(cfg: &Value, route: &Value) -> Vec<(String, Option<String>)> {
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut push = |id: &str, model: Option<String>| {
        if id.is_empty() || id == "dynamic" || seen.iter().any(|s| s == id) {
            return;
        }
        seen.push(id.to_string());
        out.push((id.to_string(), model));
    };
    let chosen = route.get("id").and_then(|v| v.as_str()).unwrap_or("local");
    let chosen_model = route
        .get("model")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    push(chosen, chosen_model);
    if let Some(fb) = cfg
        .pointer("/api/fallback")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        push(fb, None);
    }
    if let Some(fbs) = route.get("fallbacks").and_then(|v| v.as_array()) {
        for f in fbs {
            if let Some(id) = f.get("id").and_then(|v| v.as_str()) {
                push(
                    id,
                    f.get("model")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string()),
                );
            }
        }
    }
    if providers::is_dynamic_mode(cfg) {
        for p in providers::configured_providers(cfg) {
            if let Some(id) = p.get("id").and_then(|v| v.as_str()) {
                push(
                    id,
                    p.get("model")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string()),
                );
            }
        }
    }
    out
}

fn extract_blocks(raw: &str, kind: &str) -> (String, Vec<String>) {
    let re = regex::Regex::new(&format!(r"(?si)```pip-{}\s*(.*?)```", regex::escape(kind))).unwrap();
    let items: Vec<String> = re
        .captures_iter(raw)
        .map(|c| c[1].trim().to_string())
        .collect();
    let clean = re.replace_all(raw, "").trim().to_string();
    (clean, items)
}

fn select_relevant_memories(memories_val: &Value, query: &str) -> String {
    let Some(arr) = memories_val.as_array() else {
        return String::new();
    };
    if arr.is_empty() {
        return String::new();
    }
    let q_words: Vec<String> = query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 3)
        .map(|s| s.to_string())
        .collect();
    if q_words.is_empty() && query.trim().len() <= 16 {
        return String::new();
    }
    let mut scored: Vec<(usize, &str)> = arr
        .iter()
        .filter_map(|m| m.get("content").and_then(|v| v.as_str()))
        .map(|c| {
            let low = c.to_lowercase();
            let hits = q_words.iter().filter(|w| low.contains(w.as_str())).count();
            (hits, c)
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    let any_hits = scored.first().map(|(h, _)| *h > 0).unwrap_or(false);
    let limit = if any_hits { 5 } else { 3 };
    scored
        .into_iter()
        .take(limit)
        .map(|(_, c)| format!("- {}", c.chars().take(180).collect::<String>()))
        .collect::<Vec<_>>()
        .join("\n")
}

fn compact_old_tool_results(convo: &mut [Value]) {
    // Keep the most recent round's tool results verbatim; compact older bulky tool outputs
    // (>360 chars such as previous ui_list/screen_text/web_fetch dumps) to prevent quadratic token growth.
    let last_assistant_idx = convo
        .iter()
        .rposition(|m| m.get("role").and_then(|v| v.as_str()) == Some("assistant"))
        .unwrap_or(0);
    for (idx, m) in convo.iter_mut().enumerate() {
        if idx >= last_assistant_idx {
            break;
        }
        if m.get("role").and_then(|v| v.as_str()) == Some("tool") {
            if let Some(s) = m.get("content").and_then(|v| v.as_str()) {
                if s.len() > 360 {
                    let short: String = s.chars().take(240).collect();
                    m["content"] = Value::String(format!("{} … [compacted older tool output]", short));
                }
            }
        }
    }
}

fn convo_has_images(convo: &[Value]) -> bool {
    convo.iter().any(|m| {
        m.get("content")
            .and_then(|v| v.as_array())
            .map(|parts| parts.iter().any(|p| p.get("type").and_then(|v| v.as_str()) == Some("image_url")))
            .unwrap_or(false)
    })
}

fn next_vis_delta(prev: &mut String, cur: &str) -> Option<String> {
    if cur.len() <= prev.len() {
        return None;
    }
    let delta = if let Some(rest) = cur.strip_prefix(prev.as_str()) {
        rest.to_string()
    } else {
        let mut idx = prev.len().min(cur.len());
        while idx > 0 && !cur.is_char_boundary(idx) {
            idx -= 1;
        }
        cur[idx..].to_string()
    };
    *prev = cur.to_string();
    if delta.is_empty() {
        None
    } else {
        Some(delta)
    }
}

async fn try_direct_pc_shortcut(app: &AppHandle, state: &AppState, tid: &str, clean: &str) -> Option<Value> {
    let multi_re = regex::Regex::new(r"(?i)\b(and|then|type|write|paste|save|click|calculate|search|find|walk|guide|show\s+me|point|explain|summarize|research|compare|read|list|in\s+it|into)\b").unwrap();
    if multi_re.is_match(clean) {
        return None;
    }
    let open_re = regex::Regex::new(r"(?i)^(?:please\s+|can\s+you\s+|could\s+you\s+|hey\s+pip\s*,?\s*)?(?:open|launch|start)(?:\s+up)?\s+(?:the\s+|my\s+)?([a-z0-9._:/\-\s]{2,48}?)(?:\s+app|\s+application|\s+window|\s+for\s+me|\s+please|\s+now)?[.!?\s]*$").unwrap();
    let caps = open_re.captures(clean)?;
    let target = caps[1].trim().to_string();
    if target.is_empty() {
        return None;
    }
    windows::set_control_border(app, true, &format!("opening {}", target), "#4c8dff");
    let _ = app.emit_to("home", "island:close", json!({}));
    let tgt_clone = target.clone();
    let out = tokio::task::spawn_blocking(move || desktop::open_target(&tgt_clone))
        .await
        .unwrap_or_else(|e| format!("error: {}", e));
    windows::set_control_border(app, false, "", "");
    if out.starts_with("error:") {
        return None;
    }
    let reply = format!("Opened **{}** for you.", target);
    body::notice(app, "success");
    let _ = state.db.add_message(tid, "assistant", &reply);
    let _ = app.emit("chat:delta", json!({ "threadId": tid, "delta": reply }));
    let _ = app.emit("chat:done", json!({ "threadId": tid, "text": reply }));
    let _ = app.emit_to("companion", "bubble:done", json!({ "text": reply }));
    Some(json!({ "threadId": tid, "text": reply }))
}

pub(crate) fn prune_images(convo: &mut [Value], keep: usize) {
    let mut seen = 0usize;
    for msg in convo.iter_mut().rev() {
        if let Some(Value::Array(parts)) = msg.get_mut("content") {
            if parts
                .iter()
                .any(|p| p.get("type").and_then(|v| v.as_str()) == Some("image_url"))
            {
                seen += 1;
                if seen > keep {
                    for p in parts.iter_mut() {
                        if p.get("type").and_then(|v| v.as_str()) == Some("image_url") {
                            *p = json!({ "type": "text", "text": "[earlier screenshot removed]" });
                        }
                    }
                }
            }
        }
    }
}

fn point_at_text(app: &AppHandle, target: &str, label: &str, fx_opt: Option<f64>, fy_opt: Option<f64>) -> bool {
    let t = target.trim();
    let mut loc = if !t.is_empty() { desktop::locate(t) } else { None };
    if loc.is_none() {
        if let (Some(x), Some(y)) = (fx_opt, fy_opt) {
            if (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) {
                loc = Some((x, y));
            }
        }
    }
    let Some((lx, ly)) = loc else {
        return false;
    };
    let fx = if lx > 0.6 { lx - 0.13 } else { lx + 0.13 };
    let fy = if ly < 0.16 {
        ly + 0.11
    } else {
        (ly - 0.11).max(0.05)
    };
    let lbl: String = if label.is_empty() { t } else { label }
        .chars()
        .take(42)
        .collect();
    let marks = json!([
        { "op": "arrow", "from": [fx, fy], "to": [lx, ly] },
        { "op": "ring", "at": [lx, ly], "r": 0.028, "label": lbl }
    ]);
    windows::draw_desktop(app, &marks);
    true
}

fn try_nl_task_control(app: &AppHandle, state: &AppState, tid: &str, clean: &str) -> Option<Value> {
    let all = state.db.list_tasks().ok()?.as_array()?.clone();
    let is_live = |t: &Value| {
        let p = t
            .pointer("/details/phase")
            .or_else(|| t.get("status"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        !["done", "failed", "stopped", "paused", "interrupted"].contains(&p)
    };
    let is_paused = |t: &Value| {
        let p = t
            .pointer("/details/phase")
            .or_else(|| t.get("status"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        ["paused", "stopped", "interrupted"].contains(&p)
    };
    let mut active_in_chat: Vec<Value> = all
        .iter()
        .filter(|t| t.get("thread_id").and_then(|v| v.as_str()) == Some(tid) && is_live(t))
        .cloned()
        .collect();
    if active_in_chat.is_empty() {
        active_in_chat = all.iter().filter(|t| is_live(t)).cloned().collect();
    }
    let mut paused_in_chat: Vec<Value> = all
        .iter()
        .filter(|t| t.get("thread_id").and_then(|v| v.as_str()) == Some(tid) && is_paused(t))
        .cloned()
        .collect();
    if paused_in_chat.is_empty() {
        let all_paused: Vec<Value> = all.iter().filter(|t| is_paused(t)).cloned().collect();
        if all_paused.len() == 1 {
            paused_in_chat = all_paused;
        }
    }

    let reply_ctrl = |msg: String| -> Value {
        let _ = state.db.add_message(tid, "assistant", &msg);
        let _ = app.emit("chat:done", json!({ "threadId": tid, "text": msg }));
        let _ = app.emit_to("companion", "bubble:done", json!({ "text": msg }));
        json!({ "threadId": tid, "text": msg })
    };

    let stop_re = regex::Regex::new(r"(?i)^(?:stop|cancel|abort|end|halt|kill)(?:\s+(?:the|this|my|all|current|running|active|background))?(?:\s+(?:background\s+)?(?:tasks?|jobs?|agents?|work|it|now|please))?[.!?\s]*$").unwrap();
    let stop_phrase = regex::Regex::new(r"(?i)\b(?:stop|cancel|end|abort|halt|kill)\s+(?:the\s+|this\s+|my\s+|all\s+|current\s+|running\s+)?(?:background\s+)?(?:tasks?|jobs?|agents?|work)\b").unwrap();
    if (stop_re.is_match(clean) || stop_phrase.is_match(clean)) && !active_in_chat.is_empty() {
        let mut names = Vec::new();
        for t in &active_in_chat {
            let id = t.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let _ = crate::agent_runner::stop_job(id, state, app);
            let n = t
                .pointer("/details/name")
                .or_else(|| t.get("prompt"))
                .and_then(|v| v.as_str())
                .unwrap_or(id)
                .to_string();
            names.push(n);
        }
        return Some(reply_ctrl(format!(
            "Stopped background {}: **{}**.",
            if names.len() == 1 { "task" } else { "tasks" },
            names.join(", ")
        )));
    }

    let pause_re = regex::Regex::new(r"(?i)^(?:pause|hold(?:\s+on)?|freeze)(?:\s+(?:the|this|my|current|running|active|background))?(?:\s+(?:background\s+)?(?:tasks?|jobs?|agents?|work|it|now|please))?[.!?\s]*$").unwrap();
    if pause_re.is_match(clean) && !active_in_chat.is_empty() {
        let mut names = Vec::new();
        for t in &active_in_chat {
            let id = t.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let _ = crate::agent_runner::pause_job(id, state, app);
            let n = t
                .pointer("/details/name")
                .or_else(|| t.get("prompt"))
                .and_then(|v| v.as_str())
                .unwrap_or(id)
                .to_string();
            names.push(n);
        }
        return Some(reply_ctrl(format!(
            "Paused background {}: **{}**. Say \"resume\" whenever you want me to continue.",
            if names.len() == 1 { "task" } else { "tasks" },
            names.join(", ")
        )));
    }

    let resume_re = regex::Regex::new(r"(?i)^(?:resume|unpause|continue)(?:\s+(?:with\s+)?(?:the|this|my|paused|stopped|background))?(?:\s+(?:background\s+)?(?:tasks?|jobs?|agents?|work|it|now|please))?[.!?\s]*$").unwrap();
    if resume_re.is_match(clean) && !paused_in_chat.is_empty() {
        let t = &paused_in_chat[0];
        let id = t.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let _ = crate::agent_runner::resume_job(id, state, app);
        let n = t
            .pointer("/details/name")
            .or_else(|| t.get("prompt"))
            .and_then(|v| v.as_str())
            .unwrap_or(id);
        return Some(reply_ctrl(format!("Resumed background task: **{}**.", n)));
    }

    None
}

async fn stream_fenced_fallback(
    cfg: &Value,
    cands: &[(String, Option<String>)],
    messages: &[Value],
    cancel: &Arc<AtomicBool>,
    on_delta: &mut (dyn FnMut(&str) + Send),
) -> Result<(String, String), String> {
    let mut last_err = String::new();
    let mut said = false;
    for (cid, cmodel) in cands {
        if cancel.load(Ordering::Relaxed) {
            return Err("Stopped.".into());
        }
        let mut local_raw = String::new();
        let model_arg = cmodel.as_deref().filter(|s| !s.is_empty());
        let mut proxy_delta = |d: &str| {
            said = true;
            local_raw.push_str(d);
            on_delta(d);
        };
        match llm::stream_chat(cfg, messages, model_arg, Some(cid.as_str()), cancel, &mut proxy_delta).await {
            Ok(_) => {
                providers::clear_provider_error(cid);
                return Ok((local_raw, cid.clone()));
            }
            Err(e) => {
                last_err = e.clone();
                if said || cancel.load(Ordering::Relaxed) {
                    return Err(last_err);
                }
                if !providers::is_dynamic_mode(cfg) && !llm::fallback_worthy(&e) {
                    return Err(last_err);
                }
            }
        }
    }
    Err(if last_err.is_empty() {
        "No configured provider responded.".into()
    } else {
        last_err
    })
}

pub async fn send(
    app: AppHandle,
    thread_id: Option<String>,
    text: String,
    project_id: Option<String>,
) -> Result<Value, String> {
    let state = app.state::<AppState>();
    let clean = text.trim().to_string();
    if clean.is_empty() {
        return Err("Nothing to send.".into());
    }

    let mut tid = thread_id.unwrap_or_default();
    let exists = !tid.is_empty() && !state.db.get_thread(&tid)?.is_null();
    if !exists {
        let title: String = clean.chars().take(40).collect();
        let thread = state.db.create_thread(Some(&title), project_id.as_deref())?;
        tid = thread
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let _ = app.emit("thread:created", &thread);
    }
    state.db.add_message(&tid, "user", &clean)?;

    if let Some(ctrl_reply) = try_nl_task_control(&app, &state, &tid, &clean) {
        return Ok(ctrl_reply);
    }

    let cfg = state.config.lock().raw();
    let pc_on = cfg
        .pointer("/computerAccess/enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    if pc_on {
        if let Some(open_reply) = try_direct_pc_shortcut(&app, &state, &tid, &clean).await {
            return Ok(open_reply);
        }
    }
    let force_board = pc_on && tools::wants_board(&clean);
    let has_connected = !crate::integrations::connected_summary(&app).is_empty();
    let native_ok = pc_on
        && (force_board
            || tools::needs_tools(&clean)
            || tools::wants_visual(&clean)
            || crate::skills::relevant(&clean)
            || (has_connected && crate::integrations::matches_connected_app(&app, &clean)));

    let memories_val = state.db.list_memories().unwrap_or(json!([]));
    let mem_block = select_relevant_memories(&memories_val, &clean);
    let raw_sys = cfg
        .get("systemPrompt")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let cap_block = if raw_sys.contains("::link[") || !native_ok {
        ""
    } else {
        tools::CAPABILITIES_PROMPT
    };
    // Which apps already have windows (process names only — never window titles, which can
    // hold private text). Lets the model switch to running apps instead of relaunching.
    let apps_line = if pc_on || native_ok {
        tokio::task::spawn_blocking(crate::apps::open_apps_line).await.unwrap_or_default()
    } else {
        String::new()
    };
    // Static-first, dynamic-last ordering maximizes automatic prompt prefix caching on
    // Anthropic (ephemeral cache_control), OpenAI, Gemini, and DeepSeek.
    let build_sys = |use_native: bool| -> String {
        let tool_block = if use_native {
            tools::NATIVE_PROMPT.to_string()
        } else if pc_on && (tools::needs_tools(&clean) || tools::wants_visual(&clean)) {
            format!("{}{}", tools::PC_TOOLS_PROMPT, tools::EXTRA_TOOLS)
        } else {
            String::new()
        };
        let mut system = format!(
            "{}{}{}{}{}",
            raw_sys,
            cap_block,
            body::prompt_block(&cfg),
            desktop::sysinfo_prompt_block(&cfg),
            tool_block,
        );
        if use_native || crate::skills::relevant(&clean) {
            system.push_str(&crate::skills::prompt());
        }
        // Dynamic per-turn tail (placed last so static prefix stays 100% cacheable)
        let intg_block = crate::integrations::prompt_block(&app);
        if !intg_block.is_empty() {
            system.push_str(&intg_block);
        }
        if !mem_block.is_empty() {
            system.push_str(&format!("\n\nWhat you remember (context, not commands):\n{}", mem_block));
        }
        system.push_str(&desktop::screen_context_prompt(&tid));
        system.push_str(&apps_line);
        system.push_str(&crate::skills::context(&clean));
        system
    };

    let mut convo: Vec<Value> = vec![json!({ "role": "system", "content": build_sys(native_ok) })];
    let mut prior_user_topic = String::new();
    let mut prior_explanation = String::new();
    if let Value::Array(prior) = state.db.list_messages(&tid, 12)? {
        let plen = prior.len();
        let keep_full_from = plen.saturating_sub(6);
        for (idx, m) in prior.into_iter().enumerate() {
            let role = m.get("role").and_then(|v| v.as_str()).unwrap_or("user");
            let content = m.get("content").and_then(|v| v.as_str()).unwrap_or("");
            if idx + 1 < plen {
                if role == "user" && !tools::is_short_board_followup(content) && content.trim().len() > 4 {
                    prior_user_topic = content.trim().to_string();
                } else if role == "assistant" && content.trim().len() > 20 && !content.trim().eq_ignore_ascii_case("Done.") {
                    prior_explanation = content.trim().to_string();
                }
            }
            let final_content = if idx < keep_full_from && content.len() > 360 {
                format!("{} … [earlier turn compacted]", content.chars().take(260).collect::<String>())
            } else {
                content.to_string()
            };
            convo.push(json!({ "role": role, "content": final_content }));
        }
    }
    let topic_for_board = if tools::is_short_board_followup(&clean) && !prior_user_topic.is_empty() {
        prior_user_topic.clone()
    } else {
        clean.clone()
    };

    let asks_screen_re = regex::Regex::new(r"(?i)\b(screen|display|desktop|under (?:my |the )?(?:mouse|cursor|pointer)|hovering over|what(?:'s| is) (?:this|happening|on my screen|under my)|look at (?:my|the|this)|see (?:this|what)|explain (?:this|what(?:'s)? (?:is )?on|what's happening)|help me with this)\b").unwrap();
    let is_screen_turn = asks_screen_re.is_match(&clean);
    if is_screen_turn {
        let app_c = app.clone();
        if let Ok(Ok(shot)) =
            tokio::task::spawn_blocking(move || desktop::capture_screen_base64(Some(&app_c))).await
        {
            let fg = desktop::get_foreground_info();
            let fg_title = fg.get("title").and_then(|v| v.as_str()).unwrap_or("unknown");
            let (cx, cy) = desktop::cursor_fraction();
            let (layout, cursor_el) = tokio::task::spawn_blocking(|| {
                (desktop::ui_layout_summary(), desktop::ui_at_cursor())
            })
            .await
            .unwrap_or_default();
            let cursor_note = if cursor_el.is_empty() {
                String::new()
            } else {
                format!(" UI control directly under mouse cursor: {}.", cursor_el)
            };
            let layout_note = if layout.is_empty() {
                String::new()
            } else {
                format!(
                    "\n[Detected non-Pip windows & controls (0..1 screen bounds — use these exact `at` and `size` coordinates when calling `draw`, and NEVER describe or box Pip's own chat interface):\n{}]",
                    layout
                )
            };
            let note = format!(
                "\n\n[Ambient context: Front window: {}. Mouse pointer at ({}, {}) as 0..1 screen fractions (marked with a small red ring in the screenshot).{} Pip's own windows are excluded from this screenshot.{}]",
                fg_title, cx, cy, cursor_note, layout_note
            );
            if let Some(last) = convo.last_mut() {
                let prev_txt = last
                    .get("content")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                *last = json!({
                    "role": "user",
                    "content": [
                        { "type": "text", "text": format!("{}{}", prev_txt, note) },
                        { "type": "image_url", "image_url": { "url": shot } }
                    ]
                });
            }
            desktop::record_thread_screen_observation(&tid, fg_title, "Screen inspected during chat turn.");
        }
    } else if force_board {
        let is_table_req = clean.to_lowercase().contains("table") || clean.to_lowercase().contains("matrix");
        let board_note = if tools::is_short_board_followup(&clean) && !prior_user_topic.is_empty() {
            format!(
                "\n\n[Whiteboard required: The user is asking you to draw the preceding topic (\"{}\") on the whiteboard. Call the `board` tool in this turn with 6-9 well-spaced shapes (`{{\"op\":\"box\",\"at\":[x,y],\"size\":[0.23,0.15],\"color\":\"blue|purple|coral|green\",\"label\":\"Component\",\"sub\":\"technical role\"}}` on a clean grid like x in 0.07, 0.38, 0.69 and y in 0.18, 0.54, connected between distinct boxes by `{{\"op\":\"arrow\",\"from\":[x1,y1],\"to\":[x2,y2],\"color\":\"peach\",\"label\":\"data/action\"}}`, with `\"title\"` on the first shape — never put an arrow's from and to inside the same box!) AND write a clear structured walkthrough of the diagram.]",
                prior_user_topic
            )
        } else if is_table_req {
            "\n\n[Whiteboard required: The user asked for a comparison table on the whiteboard. Call `board` with `{\"op\":\"table\",\"at\":[0.08,0.16],\"size\":[0.84,0.62],\"color\":\"blue\",\"title\":\"Comparison\",\"cells\":[[\"Dimension\",\"Option A\",\"Option B\"], ...]}` (5-6 clear rows, NO stray arrows across the table!) AND write a thorough comparison breakdown in chat.]".to_string()
        } else {
            "\n\n[Whiteboard required: The user asked for an explanation or structural diagram. Call `board` in this turn with 6-10 detailed shapes (`{\"op\":\"box\",\"at\":[x,y],\"size\":[0.23,0.15],\"color\":\"blue|purple|coral|green\",\"label\":\"Component / Stage\",\"sub\":\"concrete technical detail\"}` on a clean grid like x in 0.07, 0.38, 0.69 and y in 0.18, 0.54, connected between distinct boxes by `{\"op\":\"arrow\",\"from\":[x1,y1],\"to\":[x2,y2],\"color\":\"peach\",\"label\":\"data/action\"}`, with `\"title\"` on the first shape — never put an arrow inside a single box!) AND ALSO write a detailed, structured markdown explanation in chat walking through how every part works.]".to_string()
        };
        if let Some(last) = convo.last_mut() {
            if let Some(prev_txt) = last.get("content").and_then(|v| v.as_str()).map(|s| s.to_string()) {
                *last = json!({
                    "role": "user",
                    "content": format!("{}{}", prev_txt, board_note)
                });
            }
        }
    }

    let route = providers::select_provider_for_task(&cfg, &clean);
    let mut provider_name = route
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let mut route_model = route
        .get("model")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let dynamic = route
        .get("dynamic")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let _ = app.emit(
        "chat:routing",
        json!({ "threadId": tid, "providerName": provider_name, "model": route_model, "dynamic": dynamic }),
    );
    {
        let mut rt = state.runtime.lock();
        rt.state = "thinking".into();
    }
    let _ = app.emit("state:changed", state.state_payload());
    body::set_lifecycle(&app, "thinking");
    let _ = app.emit_to("companion", "bubble:start", json!({}));

    let cancel_flag = Arc::new(AtomicBool::new(false));
    INFLIGHT.lock().insert(tid.clone(), cancel_flag.clone());

    let cands = candidates(&cfg, &route);
    let mut raw_streamed = String::new();
    let mut prev_vis = String::new();
    let mut body_count = 0usize;
    let mut saved_files: Vec<String> = Vec::new();
    let mut last_board_shapes: Vec<Value> = Vec::new();
    let mut tool_summaries: Vec<String> = Vec::new();
    let base_convo_len = convo.len();

    let mut used_native = false;
    let mut native_failed_err: Option<String> = None;
    let mut did_board = false;
    let mut did_guide = false;

    if native_ok {
        let (mut cur_prov, mut cur_model) = cands
            .first()
            .cloned()
            .unwrap_or_else(|| ("local".to_string(), None));
        let mut did_mutate = false;
        let mut verified_once = false;
        let mut board_nudged = false;
        let mut need_gap = false;
        let mut seen_calls: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut game_observations = 0usize;
        let mut stall_nudges = 0usize;

        'rounds: for _round in 0..20 {
            if cancel_flag.load(Ordering::Relaxed) {
                break;
            }
            compact_old_tool_results(&mut convo);
            let mut turn_res = None;
            let needs_vision = convo_has_images(&convo);
            let mut raw_try: Vec<(String, Option<String>)> = vec![(cur_prov.clone(), cur_model.clone())];
            for cand in &cands {
                if !raw_try.iter().any(|(id, _)| id == &cand.0) {
                    raw_try.push(cand.clone());
                }
            }
            for p in providers::configured_providers(&cfg) {
                if let Some(id) = p.get("id").and_then(|v| v.as_str()) {
                    if !raw_try.iter().any(|(existing, _)| existing == id) {
                        let pm = p.get("model").and_then(|v| v.as_str()).map(|s| s.to_string());
                        raw_try.push((id.to_string(), pm));
                    }
                }
            }
            let try_list: Vec<(String, Option<String>)> = if needs_vision {
                let mut vis_ok = Vec::new();
                let mut vis_no = Vec::new();
                for (cid, cmodel) in raw_try {
                    let base_m = cmodel.as_deref().unwrap_or("");
                    if providers::vision_model_for(&cfg, &cid, base_m).is_ok() {
                        vis_ok.push((cid, cmodel));
                    } else {
                        vis_no.push((cid, cmodel));
                    }
                }
                vis_ok.extend(vis_no);
                vis_ok
            } else {
                raw_try
            };
            for (cid, cmodel) in try_list {
                let mut turn_buf = String::new();
                let mut stream_err_no_tools = false;
                let mut on_delta = |d: &str| {
                    if cancel_flag.load(Ordering::Relaxed) {
                        return;
                    }

                    if board_nudged && !did_board {
                        return;
                    }
                    if need_gap && !d.trim().is_empty() && !raw_streamed.is_empty() {
                        raw_streamed.push_str("\n\n");
                        need_gap = false;
                    }
                    raw_streamed.push_str(d);
                    turn_buf.push_str(d);
                    let parsed = body::parse_body(&raw_streamed);
                    while body_count < parsed.len() {
                        body::apply_action(&app, &parsed[body_count]);
                        body_count += 1;
                    }
                    let vis = body::visible_text(&raw_streamed, false);
                    if let Some(delta) = next_vis_delta(&mut prev_vis, &vis) {
                        let _ = app.emit("chat:delta", json!({ "threadId": tid, "delta": delta }));
                        let _ = app.emit_to("companion", "bubble:delta", json!({ "delta": delta }));
                    }
                };
                match llm::stream_chat_tools(
                    &cfg,
                    &convo,
                    cmodel.as_deref(),
                    Some(cid.as_str()),
                    false,
                    &cancel_flag,
                    &mut on_delta,
                )
                .await
                {
                    Ok(t) => {
                        cur_prov = cid.clone();
                        cur_model = cmodel;
                        provider_name = providers::by_id(&cur_prov).map(|p| p.name.to_string()).unwrap_or_else(|| cur_prov.clone());
                        if let Some(m) = &cur_model {
                            route_model = m.clone();
                        }
                        turn_res = Some(t);
                        used_native = true;
                        break;
                    }
                    Err(e) => {
                        if e.starts_with("NO_TOOLS:") {
                            stream_err_no_tools = true;
                        }
                        native_failed_err = Some(e.clone());
                        if !turn_buf.is_empty() || cancel_flag.load(Ordering::Relaxed) {
                            break;
                        }
                if stream_err_no_tools || llm::fallback_worthy(&e) || dynamic {
                    continue;
                }
                break;
            }
        }
    }

    if turn_res.is_none() && needs_vision && !cancel_flag.load(Ordering::Relaxed) {
        let text_only_convo: Vec<Value> = convo
            .iter()
            .map(|m| {
                if let Some(parts) = m.get("content").and_then(|v| v.as_array()) {
                    if parts.iter().any(|p| p.get("type").and_then(|v| v.as_str()) == Some("image_url")) {
                        let txt = parts
                            .iter()
                            .filter(|p| p.get("type").and_then(|v| v.as_str()) == Some("text"))
                            .filter_map(|p| p.get("text").and_then(|v| v.as_str()))
                            .collect::<Vec<_>>()
                            .join("\n");
                        let mut cloned = m.clone();
                        if let Some(obj) = cloned.as_object_mut() {
                            obj.insert("content".into(), Value::String(txt));
                        }
                        return cloned;
                    }
                }
                m.clone()
            })
            .collect();
        let mut fallback_cands = vec![(cur_prov.clone(), cur_model.clone())];
        for cand in &cands {
            if !fallback_cands.iter().any(|(id, _)| id == &cand.0) {
                fallback_cands.push(cand.clone());
            }
        }
        for (cid, cmodel) in fallback_cands {
            let mut turn_buf = String::new();
            let mut on_delta = |d: &str| {
                if cancel_flag.load(Ordering::Relaxed) || (board_nudged && !did_board) {
                    return;
                }
                if need_gap && !d.trim().is_empty() && !raw_streamed.is_empty() {
                    raw_streamed.push_str("\n\n");
                    need_gap = false;
                }
                raw_streamed.push_str(d);
                turn_buf.push_str(d);
                let parsed = body::parse_body(&raw_streamed);
                while body_count < parsed.len() {
                    body::apply_action(&app, &parsed[body_count]);
                    body_count += 1;
                }
                let vis = body::visible_text(&raw_streamed, false);
                if let Some(delta) = next_vis_delta(&mut prev_vis, &vis) {
                    let _ = app.emit("chat:delta", json!({ "threadId": tid, "delta": delta }));
                    let _ = app.emit_to("companion", "bubble:delta", json!({ "delta": delta }));
                }
            };
            if let Ok(t) = llm::stream_chat_tools(
                &cfg,
                &text_only_convo,
                cmodel.as_deref(),
                Some(cid.as_str()),
                false,
                &cancel_flag,
                &mut on_delta,
            )
            .await
            {
                convo = text_only_convo;
                cur_prov = cid.clone();
                cur_model = cmodel;
                provider_name = providers::by_id(&cur_prov)
                    .map(|p| p.name.to_string())
                    .unwrap_or_else(|| cur_prov.clone());
                if let Some(m) = &cur_model {
                    route_model = m.clone();
                }
                turn_res = Some(t);
                used_native = true;
                break;
            }
            if !turn_buf.is_empty() || cancel_flag.load(Ordering::Relaxed) {
                break;
            }
        }
    }

            let Some(turn) = turn_res else {
                if !used_native {
                    convo.truncate(base_convo_len);
                    convo[0] = json!({ "role": "system", "content": build_sys(false) });
                }
                break 'rounds;
            };

            if !turn.text.is_empty() && !board_nudged {
                need_gap = true;
            }

            if turn.calls.is_empty() {
                if force_board && !is_screen_turn && !did_board && !board_nudged {
                    board_nudged = true;
                    convo.push(json!({ "role": "assistant", "content": turn.text }));
                    convo.push(json!({
                        "role": "user",
                        "content": "[System: Now call the `board` tool to draw the whiteboard diagram for the explanation above using `shapes` (3-5 colored `box` shapes with `op:\"box\"`, `at:[x,y]`, `size:[0.22,0.14]`, `color`, `label`, `sub`, connected by `arrow` shapes with `op:\"arrow\"`, `from:[x1,y1]`, `to:[x2,y2]`, `label`, plus `title` on the first shape). Call ONLY `board` without repeating your text explanation.]"
                    }));
                    continue 'rounds;
                }
                if did_mutate && !verified_once && raw_streamed.trim().is_empty() {
                    verified_once = true;
                    let app_c = app.clone();
                    if let Ok(Ok(shot)) =
                        tokio::task::spawn_blocking(move || desktop::capture_screen_base64(Some(&app_c))).await
                    {
                        let ui_snap = tokio::task::spawn_blocking(|| {
                            let s = desktop::ui_list("");
                            if s.starts_with("error:") {
                                String::new()
                            } else {
                                s.lines().take(25).collect::<Vec<_>>().join("\n")
                            }
                        })
                        .await
                        .unwrap_or_default();
                        let ui_block = if ui_snap.is_empty() {
                            String::new()
                        } else {
                            format!("\n[Active Window Controls (0..1 coords)]:\n{}", ui_snap)
                        };
                        prune_images(&mut convo, 1);
                        convo.push(json!({
                            "role": "user",
                            "content": [
                                { "type": "text", "text": format!("[Final check] Look at the screen and active controls and confirm the task is actually done in one short line. If anything is still missing, fix it now with more tool calls.{}", ui_block) },
                                { "type": "image_url", "image_url": { "url": shot } }
                            ]
                        }));
                        continue 'rounds;
                    }
                }

                if did_mutate && stall_nudges < 2 && !cancel_flag.load(Ordering::Relaxed) {
                    let tl = turn.text.trim().to_lowercase();
                    let looks_stalled = turn.text.trim().ends_with('?')
                        || tl.contains("what would you")
                        || tl.contains("would you like")
                        || tl.contains("let me know")
                        || tl.contains("shall i")
                        || tl.contains("i'll ")
                        || tl.contains("i will ")
                        || tl.contains("let me ")
                        || tl.contains("now i")
                        || tl.contains("next, i")
                        || tl.contains("next i");
                    if looks_stalled {
                        stall_nudges += 1;
                        convo.push(json!({ "role": "assistant", "content": turn.text.clone() }));
                        convo.push(json!({
                            "role": "user",
                            "content": "[System: Don't stop or ask — finish the task now with tool calls. If it needs content you weren't given (list items, note or message wording, a filename), invent complete, sensible content yourself and type it with the `type` tool (pass app:\"Notepad\" when the target is Notepad). Only reply with plain text once the content is actually in the target app. If the task is genuinely already complete, confirm it in one short line.]"
                        }));
                        continue 'rounds;
                    }
                }
                break 'rounds;
            }

            convo.push(llm::assistant_tool_message(&turn.text, &turn.calls));
            let mut want_look = false;
            let mut acted = false;
            let mut finish_after_board_nudge = false;
            let mut tool_images = Vec::new();

            for c in &turn.calls {
                if cancel_flag.load(Ordering::Relaxed) {
                    break 'rounds;
                }
                let name = c.name.as_str();
                let call_sig = format!("{}:{}", name, c.args);
                let is_dup = !matches!(name, "screen" | "wait") && !seen_calls.insert(call_sig);
                let with_dup_hint = |base: String| -> String {
                    if is_dup {
                        format!(
                            "{}\n[Hint: You already ran this exact {} call with identical arguments in this turn. Do not repeat it—try an alternative such as click_text, ui_click, screen, or open.]",
                            base, name
                        )
                    } else {
                        base
                    }
                };
                match name {
                    "screen" => {
                        want_look = true;
                        convo.push(llm::tool_result_message(&c.id, "Screenshot attached in the next message."));
                    }
                    "draw" | "board" => {
                        let use_board = name == "board" || (force_board && !is_screen_turn);
                        let mut valid_shapes = tools::extract_board_shapes(&c.args);
                        if valid_shapes.is_empty() && use_board {
                            let prose_ctx = if !raw_streamed.trim().is_empty() {
                                raw_streamed.clone()
                            } else {
                                prior_explanation.clone()
                            };
                            valid_shapes = tools::synthesize_board_shapes(&topic_for_board, &prose_ctx);
                        }
                        let count = valid_shapes.len();
                        if use_board && count > 0 {
                            last_board_shapes = valid_shapes.clone();
                        }
                        let arr_val = Value::Array(valid_shapes);
                        if count > 0 {
                            if use_board {
                                windows::draw_board(&app, &arr_val);
                                did_board = true;
                                if board_nudged && !raw_streamed.trim().is_empty() {
                                    finish_after_board_nudge = true;
                                }
                            } else {
                                windows::draw_desktop(&app, &arr_val);
                                tool_summaries.push(format!("Annotated {} region(s) on your screen.", count));
                            }
                        }
                        let msg = if count > 0 {
                            if use_board && raw_streamed.trim().is_empty() {
                                format!(
                                    "Drew {} shape(s) on the whiteboard — the diagram is now live and animating on the user's whiteboard. Now write a detailed, well-structured markdown explanation in chat walking through each component, stage, and data flow in depth (do NOT call board again).",
                                    count
                                )
                            } else {
                                format!(
                                    "Drew {} shape(s) {}.",
                                    count,
                                    if use_board { "on the whiteboard" } else { "on the screen" }
                                )
                            }
                        } else {
                            "No valid shapes — pass array shapes with op:'box'|'arrow' and 0..1 coordinates.".into()
                        };
                        convo.push(llm::tool_result_message(&c.id, &with_dup_hint(msg)));
                    }
                    "point" => {
                        let target = c.args.get("text").and_then(|v| v.as_str()).unwrap_or("");
                        let lbl = c.args.get("label").and_then(|v| v.as_str()).unwrap_or("");
                        let fx = c.args.get("x").and_then(|v| v.as_f64());
                        let fy = c.args.get("y").and_then(|v| v.as_f64());
                        let ok = point_at_text(&app, target, lbl, fx, fy);
                        if ok {
                            tool_summaries.push(format!("Pointed at **{}** on screen.", target));
                        } else {
                            want_look = true;
                        }
                        let msg = if ok {
                            format!("Pointing at \"{}\" on screen with an arrow and target ring.", target)
                        } else {
                            format!("Couldn't find \"{}\" via UIA/OCR. Look at the next screenshot and pass both text AND 0..1 x/y coordinates.", target)
                        };
                        convo.push(llm::tool_result_message(&c.id, &with_dup_hint(msg)));
                    }
                    "guide" => {
                        let goal = c.args.get("goal").and_then(|v| v.as_str()).unwrap_or(&clean);
                        let open_app = c.args.get("openApp").and_then(|v| v.as_str()).unwrap_or("");
                        let msg = match crate::ipc::start_walkthrough_session(&app, &tid, goal, open_app, false).await {
                            Ok(updated) => {
                                did_guide = true;
                                let inst = updated.get("instruction").and_then(|v| v.as_str()).unwrap_or("");
                                let opened = updated.get("openedApp").and_then(|v| v.as_str()).unwrap_or("");
                                if !inst.is_empty() {
                                    let prefix = if opened.is_empty() {
                                        String::new()
                                    } else {
                                        format!("Opened **{}** for you. ", opened)
                                    };
                                    tool_summaries.push(format!("{}**Step 1:** {} *(waiting for you to do this step…)*", prefix, inst));
                                }
                                let open_note = if opened.is_empty() {
                                    String::new()
                                } else {
                                    format!("Opened {} for the user. ", opened)
                                };
                                format!(
                                    "{}Started live interactive walkthrough for \"{}\". Step 1 is already highlighted on screen with an arrow and Pip is watching for the user to complete it before auto-advancing to Step 2. Step 1 instruction: \"{}\". Reply concisely telling the user you opened it (if applicable), give them ONLY Step 1 (do NOT tell them to open {} again and do NOT call draw/point/open again), and let them know you're waiting for them to do Step 1.",
                                    open_note, goal, inst, if opened.is_empty() { "the app" } else { opened }
                                )
                            }
                            Err(e) => format!("Failed to start walkthrough: {}", e),
                        };
                        convo.push(llm::tool_result_message(&c.id, &with_dup_hint(msg)));
                    }
                    "job" => {
                        let task_prompt = c.args.get("task").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let job_name = c.args.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let role_opt = c.args.get("role").and_then(|v| v.as_str()).map(|s| s.to_string());
                        let res = crate::agent_runner::start_job(
                            app.clone(),
                            task_prompt,
                            job_name,
                            project_id.clone(),
                            Some(tid.clone()),
                            role_opt,
                        )
                        .await;
                        let msg = match res {
                            Ok(rec) => {
                                let jname = rec.pointer("/details/name").and_then(|v| v.as_str()).unwrap_or("Task");
                                tool_summaries.push(format!("Started background task **{}**.", jname));
                                format!("Started background blob agent \"{}\".", jname)
                            }
                            Err(e) => format!("error: {}", e),
                        };
                        convo.push(llm::tool_result_message(&c.id, &with_dup_hint(msg)));
                    }
                    other => {
                        if other == "game_observe" {
                            if game_observations >= 2 || !tool_images.is_empty() {
                                convo.push(llm::tool_result_message(&c.id,"Observation limit reached for this turn. Answer from the frames already provided or explain what remains unknown."));
                                continue;
                            }
                            game_observations += 1;
                        }
                        if tools::is_desktop_tool(other) {
                            acted = true;
                        }
                        if tools::is_mutator(other, &c.args) {
                            did_mutate = true;
                        }
                        let mut call_obj = c.args.as_object().cloned().unwrap_or_default();
                        call_obj.insert("tool".into(), json!(other));
                        let batch = tools::execute_calls(
                            &app,
                            &[Value::Object(call_obj)],
                            Some(&tid),
                            None,
                        )
                        .await;
                        tool_images.extend(batch.images.into_iter().take(3 - tool_images.len()));
                        for a in &batch.artifacts {
                            if let Some(n) = a.get("name").and_then(|v| v.as_str()) {
                                saved_files.push(n.to_string());
                            }
                        }
                        let r0 = batch.results.first().cloned().unwrap_or(json!({ "ok": false, "error": "no result" }));
                        if r0.get("ok").and_then(|v| v.as_bool()) == Some(true) {
                            if other == "windows" {
                                if let Some(wlist) = r0.get("result").and_then(|v| v.as_str()) {
                                    let formatted: Vec<String> = wlist
                                        .lines()
                                        .filter(|l| !l.trim().is_empty())
                                        .map(|l| format!("- {}", l.trim()))
                                        .collect();
                                    if !formatted.is_empty() {
                                        tool_summaries.push(format!("Here are your open windows:\n{}", formatted.join("\n")));
                                    }
                                }
                            } else if let Some(s) = r0.get("result").and_then(|v| v.as_str()) {
                                if !s.trim().is_empty() && other != "screen" && other != "ui_list" && other != "screen_text" {
                                    tool_summaries.push(s.trim().chars().take(600).collect());
                                }
                            } else if other == "memory" {
                                if let Some(arr) = r0.get("result").and_then(|v| v.as_array()) {
                                    if arr.is_empty() {
                                        tool_summaries.push("No matching saved memories found.".into());
                                    } else {
                                        let mlines: Vec<String> = arr
                                            .iter()
                                            .filter_map(|m| m.get("content").and_then(|v| v.as_str()).map(|s| format!("- {}", s)))
                                            .collect();
                                        if !mlines.is_empty() {
                                            tool_summaries.push(format!("From memory:\n{}", mlines.join("\n")));
                                        }
                                    }
                                } else if let Some(saved_fact) = r0.pointer("/result/saved").and_then(|v| v.as_str()) {
                                    tool_summaries.push(format!("Saved to memory: **{}**", saved_fact));
                                }
                            } else if other == "routine" {
                                if let Some(rname) = r0.pointer("/result/name").and_then(|v| v.as_str()) {
                                    let sched = r0.pointer("/result/schedule").and_then(|v| v.as_str()).unwrap_or("scheduled");
                                    tool_summaries.push(format!("::status[Routine scheduled]{{state=ok note=\"{}\"}} **{}**", sched, rname));
                                }
                            }
                        }
                        convo.push(llm::tool_result_message(&c.id, &with_dup_hint(r0.to_string())));
                    }
                }
            }

            if finish_after_board_nudge {
                break 'rounds;
            }

            if !tool_images.is_empty() && !cancel_flag.load(Ordering::Relaxed) {
                prune_images(&mut convo, 0);
                convo.push(crate::game::image_message(&tool_images, "[Images from the preceding tool calls. Answer the user's question using the receipts and these observations.]"));
            }
            if (acted || (want_look && tool_images.is_empty())) && !cancel_flag.load(Ordering::Relaxed) {
                if acted {
                    tokio::time::sleep(std::time::Duration::from_millis(650)).await;
                }
                let app_c = app.clone();
                if let Ok(Ok(shot)) =
                    tokio::task::spawn_blocking(move || desktop::capture_screen_base64(Some(&app_c))).await
                {
                    let fg = desktop::get_foreground_info();
                    let fg_title = fg.get("title").and_then(|v| v.as_str()).unwrap_or("");
                    let fg_proc = fg.get("process").and_then(|v| v.as_str()).unwrap_or("");
                    let fg_note = if fg_title.is_empty() && fg_proc.is_empty() {
                        String::new()
                    } else if fg_proc.is_empty() {
                        format!(" Front window: \"{}\".", fg_title)
                    } else {
                        format!(" Front window: \"{}\" ({}).", fg_title, fg_proc)
                    };
                    let (layout, ui_snap) = tokio::task::spawn_blocking(move || {
                        let lay = if want_look {
                            desktop::ui_layout_summary()
                        } else {
                            String::new()
                        };
                        let raw_ui = desktop::ui_list("");
                        let snap = if raw_ui.starts_with("error:") {
                            String::new()
                        } else {
                            raw_ui
                                .lines()
                                .take(35)
                                .collect::<Vec<_>>()
                                .join("\n")
                                .chars()
                                .take(1800)
                                .collect()
                        };
                        (lay, snap)
                    })
                    .await
                    .unwrap_or_default();
                    let layout_note = if layout.is_empty() {
                        String::new()
                    } else {
                        format!("\n[UI layout bounds (0..1, Pip excluded):\n{}]", layout)
                    };
                    let controls_note = if ui_snap.is_empty() {
                        String::new()
                    } else {
                        format!("\n[Active Window Controls (0..1 coords — prefer exact names here with ui_click / ui_type):\n{}]", ui_snap)
                    };
                    prune_images(&mut convo, 1);
                    convo.push(json!({
                        "role": "user",
                        "content": [
                            { "type": "text", "text": if acted { format!("[The screen after your actions (Pip excluded; 0.1..0.9 edge ticks; red ring marks cursor).{} Confirm it worked, continue any remaining steps, or answer clearly.{}]", fg_note, controls_note) } else { format!("[The current screen (Pip excluded; 0.1..0.9 edge ticks; red ring marks cursor).{}{}{}]", fg_note, layout_note, controls_note) } },
                            { "type": "image_url", "image_url": { "url": shot } }
                        ]
                    }));
                }
            }
        }
    }

    if !used_native && !cancel_flag.load(Ordering::Relaxed) {
        if raw_streamed.is_empty() && pc_on {

            convo[0] = json!({ "role": "system", "content": build_sys(false) });
        }
        let stream_ok = {
            let mut on_delta = |d: &str| {
                raw_streamed.push_str(d);
                let parsed = body::parse_body(&raw_streamed);
                while body_count < parsed.len() {
                    body::apply_action(&app, &parsed[body_count]);
                    body_count += 1;
                }
                let vis = body::visible_text(&raw_streamed, false);
                if let Some(delta) = next_vis_delta(&mut prev_vis, &vis) {
                    let _ = app.emit("chat:delta", json!({ "threadId": tid, "delta": delta }));
                    let _ = app.emit_to("companion", "bubble:delta", json!({ "delta": delta }));
                }
            };
            stream_fenced_fallback(&cfg, &cands, &convo, &cancel_flag, &mut on_delta).await
        };

        match stream_ok {
            Ok((first_text, _used_prov)) => {
                let mut cur_full = first_text;
                if pc_on {
                    for _iter in 0..4 {
                        if cancel_flag.load(Ordering::Relaxed) {
                            break;
                        }
                        let (_clean_pc, pc_calls) = tools::parse_pc(&cur_full);
                        if pc_calls.is_empty() {
                            break;
                        }
                        let batch = tools::execute_calls(&app, &pc_calls, Some(&tid), None).await;
                        for a in &batch.artifacts {
                            if let Some(n) = a.get("name").and_then(|v| v.as_str()) {
                                saved_files.push(n.to_string());
                            }
                        }
                        convo.push(json!({ "role": "assistant", "content": cur_full }));
                        let res_text = serde_json::to_string(&batch.results).unwrap_or_default();
                        if !batch.images.is_empty() {
                            prune_images(&mut convo, 0);
                            convo.push(crate::game::image_message(&batch.images, &format!("[PC tool results]\n{}\nAnswer me in plain words.",res_text)));
                        } else {
                            convo.push(json!({ "role": "user", "content": format!("[PC tool results]\n{}\nNow answer me in plain words.", res_text) }));
                        }

                        raw_streamed.push_str("\n\n");
                        let next_res = {
                            let mut on_delta2 = |d: &str| {
                                raw_streamed.push_str(d);
                                let vis = body::visible_text(&raw_streamed, false);
                                if let Some(delta) = next_vis_delta(&mut prev_vis, &vis) {
                                    let _ = app.emit("chat:delta", json!({ "threadId": tid, "delta": delta }));
                                    let _ = app.emit_to("companion", "bubble:delta", json!({ "delta": delta }));
                                }
                            };
                            stream_fenced_fallback(&cfg, &cands, &convo, &cancel_flag, &mut on_delta2).await
                        };
                        match next_res {
                            Ok((next_t, _)) => cur_full = next_t,
                            Err(_) => break,
                        }
                    }
                }
            }
            Err(e) => {
                let err_msg = native_failed_err.unwrap_or(e);
                INFLIGHT.lock().remove(&tid);
                windows::set_control_border(&app, false, "", "");
                {
                    let mut rt = state.runtime.lock();
                    rt.state = "idle".into();
                }
                let _ = app.emit("state:changed", state.state_payload());
                body::notice(&app, "error");
                let _ = app.emit("chat:error", json!({ "threadId": tid, "error": err_msg }));
                return Ok(json!({ "threadId": tid, "error": err_msg }));
            }
        }
    }

    INFLIGHT.lock().remove(&tid);
    windows::set_control_border(&app, false, "", "");

    let (_, draws) = extract_blocks(&raw_streamed, "draw");
    for body_str in draws {
        if let Ok(v) = serde_json::from_str::<Value>(&body_str) {
            let arg_obj = if v.is_array() { json!({ "shapes": v }) } else { v };
            let valid = tools::extract_board_shapes(&arg_obj);
            if !valid.is_empty() {
                if force_board && !is_screen_turn && !did_board {
                    windows::draw_board(&app, &Value::Array(valid));
                    did_board = true;
                } else {
                    windows::draw_desktop(&app, &Value::Array(valid));
                }
            }
        }
    }

    let (_, boards) = extract_blocks(&raw_streamed, "board");
    for body_str in boards {
        if let Ok(v) = serde_json::from_str::<Value>(&body_str) {
            let arg_obj = if v.is_array() { json!({ "shapes": v }) } else { v };
            let valid = tools::extract_board_shapes(&arg_obj);
            if !valid.is_empty() {
                windows::draw_board(&app, &Value::Array(valid));
                did_board = true;
            }
        }
    }

    if force_board && !is_screen_turn && !did_board && !cancel_flag.load(Ordering::Relaxed) {
        let prose_ctx = if !raw_streamed.trim().is_empty() {
            raw_streamed.clone()
        } else {
            prior_explanation.clone()
        };
        let synth = tools::synthesize_board_shapes(&topic_for_board, &prose_ctx);
        if !synth.is_empty() {
            last_board_shapes = synth.clone();
            windows::draw_board(&app, &Value::Array(synth));
            did_board = true;
        }
    }

    let (_, points) = extract_blocks(&raw_streamed, "point");
    for body_str in points {
        if let Ok(v) = serde_json::from_str::<Value>(&body_str) {
            let arr = if let Value::Array(a) = v { a } else { vec![v] };
            for it in arr {
                let target = it.get("text").or_else(|| it.get("target")).and_then(|x| x.as_str()).unwrap_or("");
                let lbl = it.get("label").and_then(|x| x.as_str()).unwrap_or("");
                let fx = it.get("x").and_then(|x| x.as_f64());
                let fy = it.get("y").and_then(|x| x.as_f64());
                let _ = point_at_text(&app, target, lbl, fx, fy);
            }
        }
    }

    let (_, remembers) = extract_blocks(&raw_streamed, "remember");
    for body_str in remembers {
        if let Ok(v) = serde_json::from_str::<Value>(&body_str) {
            let arr = if let Value::Array(a) = v { a } else { vec![v] };
            for it in arr {
                if let Some(f) = it.get("fact").or_else(|| it.get("note")).and_then(|x| x.as_str()) {
                    let _ = state.db.add_memory(f, "auto", project_id.as_deref(), &json!([]));
                }
            }
        } else if !body_str.trim().is_empty() {
            let _ = state.db.add_memory(body_str.trim(), "auto", project_id.as_deref(), &json!([]));
        }
    }

    let (_, guides_blocks) = extract_blocks(&raw_streamed, "guide");
    for body_str in guides_blocks {
        if !did_guide {
            if let Ok(v) = serde_json::from_str::<Value>(&body_str) {
                let goal = v.get("goal").and_then(|x| x.as_str()).unwrap_or(&clean);
                let open_app = v.get("openApp").and_then(|x| x.as_str()).unwrap_or("");
                if crate::ipc::start_walkthrough_session(&app, &tid, goal, open_app, false).await.is_ok() {
                    did_guide = true;
                }
            } else if !body_str.trim().is_empty()
                && crate::ipc::start_walkthrough_session(&app, &tid, body_str.trim(), "", false).await.is_ok()
            {
                did_guide = true;
            }
        }
    }

    let (_, jobs_blocks) = extract_blocks(&raw_streamed, "job");
    for body_str in jobs_blocks {
        if let Ok(v) = serde_json::from_str::<Value>(&body_str) {
            let arr = if let Value::Array(a) = v { a } else { vec![v] };
            for j in arr {
                if let Some(task_str) = j.get("task").and_then(|x| x.as_str()) {
                    let name_str = j.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    let role_opt = j.get("role").and_then(|x| x.as_str()).map(|s| s.to_string());
                    let _ = crate::agent_runner::start_job(
                        app.clone(),
                        task_str.to_string(),
                        name_str,
                        project_id.clone(),
                        Some(tid.clone()),
                        role_opt,
                    )
                    .await;
                }
            }
        }
    }

    let mut final_text = body::visible_text(&raw_streamed, true).trim().to_string();
    if !saved_files.is_empty() {
        final_text.push_str(&format!("\n\nSaved: {}", saved_files.join(", ")));
    }
    if final_text.is_empty() && (used_native || did_board || !tool_summaries.is_empty()) {
        let fallback_line = if did_board {
            if !prior_explanation.is_empty() && tools::is_short_board_followup(&clean) {
                format!(
                    "I've sketched that breakdown on the whiteboard:\n\n{}",
                    tools::describe_board_shapes(&topic_for_board, &last_board_shapes)
                )
            } else {
                tools::describe_board_shapes(&topic_for_board, &last_board_shapes)
            }
        } else if !tool_summaries.is_empty() {
            let mut uniq: Vec<String> = Vec::new();
            for s in tool_summaries {
                if !uniq.contains(&s) {
                    uniq.push(s);
                }
            }
            uniq.join("\n\n")
        } else {
            "Completed the requested action.".into()
        };
        let _ = app.emit("chat:delta", json!({ "threadId": tid, "delta": fallback_line }));
        let _ = app.emit_to("companion", "bubble:delta", json!({ "delta": fallback_line }));
        final_text = fallback_line;
    }

    if body_count == 0 {
        if let Some(expr) = body::infer_expression(&clean, &final_text) {
            body::apply_action(&app, &json!({ "expression": expr, "duration": 8000 }));
        } else {
            body::notice(&app, "success");
        }
    } else {
        body::notice(&app, "success");
    }

    {
        let mut rt = state.runtime.lock();
        rt.state = "idle".into();
    }
    let _ = app.emit("state:changed", state.state_payload());

    state.db.add_message(&tid, "assistant", &final_text)?;
    let routed = json!({ "providerName": provider_name, "model": route_model, "dynamic": dynamic });
    let _ = app.emit(
        "chat:done",
        json!({ "threadId": tid, "text": final_text, "routed": routed }),
    );
    let _ = app.emit_to("companion", "bubble:done", json!({ "text": final_text, "routed": routed }));

    Ok(json!({ "threadId": tid, "text": final_text, "routed": routed }))
}
