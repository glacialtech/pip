//! Developer tools: the debug terminal's command interpreter, the diagnostics snapshot,
//! and a UI reload that brings the island back to Developer settings afterwards.

use parking_lot::Mutex;
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Manager};

/// Settings category to reopen once the reloaded home window reports ready.
static REOPEN_AFTER_RELOAD: Mutex<Option<String>> = Mutex::new(None);

pub fn take_reopen() -> Option<String> {
    REOPEN_AFTER_RELOAD.lock().take()
}

/// Reload the webviews. `scope`: "all" (every window) or "home". The home window comes back
/// open on `reopen` (a settings category) because a bare `location.reload()` left the island
/// closed while the backend still thought it was open, so the button looked dead.
pub fn reload_ui(app: &AppHandle, scope: &str, reopen: Option<String>) -> Result<Value, String> {
    *REOPEN_AFTER_RELOAD.lock() = reopen;
    crate::windows::mark_home_unready();
    if let Some(s) = app.try_state::<crate::state::AppState>() {
        s.runtime.lock().island_open = false;
    }
    let mut done = Vec::new();
    let labels: &[&str] = if scope == "home" { &["home"] } else { &["notch", "companion", "board", "home"] };
    for label in labels {
        if let Some(w) = app.get_webview_window(label) {
            if *label == "home" {
                let _ = w.hide();
            }
            if w.eval("location.reload()").is_ok() {
                done.push(*label);
            }
        }
    }
    crate::debug_log::push("info", "dev", &format!("reloaded UI: {}", done.join(", ")));
    Ok(json!({ "ok": true, "reloaded": done }))
}

fn redact(v: &Value) -> Value {
    let secret = regex::Regex::new(r"(?i)key|token|pass|secret|auth|cookie|bundle|refresh|verifier|credential").unwrap();
    fn walk(v: &Value, re: &regex::Regex) -> Value {
        match v {
            Value::Object(o) => {
                let mut out = Map::new();
                for (k, val) in o {
                    let hide = re.is_match(k) && !k.to_lowercase().ends_with("hotkey") && !matches!(val, Value::Null | Value::Bool(_)) && val.as_str().map(|s| !s.is_empty()).unwrap_or(true);
                    out.insert(k.clone(), if hide { json!("«redacted»") } else { walk(val, re) });
                }
                Value::Object(out)
            }
            Value::Array(a) => Value::Array(a.iter().map(|x| walk(x, re)).collect()),
            _ => v.clone(),
        }
    }
    walk(v, &secret)
}

#[cfg(windows)]
fn memory_mb() -> Option<f64> {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        let mut pmc = PROCESS_MEMORY_COUNTERS::default();
        let cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, cb).ok()?;
        Some(pmc.WorkingSetSize as f64 / 1_048_576.0)
    }
}
#[cfg(not(windows))]
fn memory_mb() -> Option<f64> {
    None
}

fn fmt_uptime(ms: u128) -> String {
    let s = (ms / 1000) as u64;
    if s >= 3600 {
        format!("{}h {}m", s / 3600, (s % 3600) / 60)
    } else if s >= 60 {
        format!("{}m {}s", s / 60, s % 60)
    } else {
        format!("{}s", s)
    }
}

/// Everything the Diagnostics card shows (no secrets).
pub fn snapshot(app: &AppHandle) -> Value {
    let st = app.state::<crate::state::AppState>();
    let cfg = st.config.lock().raw();
    let rt = st.runtime.lock();
    let api = cfg.get("api").cloned().unwrap_or(json!({}));
    let provider = api.get("provider").and_then(|v| v.as_str()).unwrap_or("local").to_string();
    let model = api.pointer(&format!("/{}/model", provider)).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let windows: Map<String, Value> = ["home", "notch", "companion", "board"]
        .iter()
        .map(|l| {
            let vis = app.get_webview_window(l).and_then(|w| w.is_visible().ok());
            (l.to_string(), json!(match vis { Some(true) => "visible", Some(false) => "hidden", None => "missing" }))
        })
        .collect();
    let (lines, warns, errors) = crate::debug_log::counts();
    let intg = crate::integrations::connected_summary(app);
    let sp = crate::spotify::status(app);
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "build": if cfg!(debug_assertions) { "debug (npm run dev)" } else { "release" },
        "pid": std::process::id(),
        "uptime": fmt_uptime(crate::elapsed_ms()),
        "memoryMb": memory_mb().map(|m| (m * 10.0).round() / 10.0),
        "state": rt.state,
        "islandOpen": rt.island_open,
        "controlOn": rt.control_on,
        "provider": provider,
        "model": model,
        "stt": cfg.pointer("/stt/mode").or_else(|| cfg.pointer("/transcription/mode")).cloned().unwrap_or(Value::Null),
        "tts": cfg.pointer("/tts/mode").cloned().unwrap_or(Value::Null),
        "hotkeys": {
            "talk": cfg.get("hotkey").cloned().unwrap_or(Value::Null),
            "dictation": cfg.get("dictationHotkey").cloned().unwrap_or(Value::Null),
            "clipboard": cfg.get("clipboardHotkey").cloned().unwrap_or(Value::Null),
        },
        "integrations": intg,
        "spotify": { "connected": sp.get("connected").cloned().unwrap_or(json!(false)), "mode": sp.get("mode").cloned().unwrap_or(Value::Null) },
        "windows": Value::Object(windows),
        "dataDir": st.user_data_dir.to_string_lossy(),
        "exe": std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
        "logs": { "lines": lines, "warnings": warns, "errors": errors },
    })
}

const HELP: &str = "pip debug terminal — commands:
  help                     this list
  status                   version, uptime, memory, state, model, windows
  logs [n] | errors        recent log lines (default 40) / only warnings + errors
  config [path]            settings JSON with secrets removed (path like api/provider)
  tools <message>          which tools pip would send to the model for that message
  tool <name> <json>       run one pip tool directly, e.g. tool windows {}
  fg                       the foreground window pip sees
  windows                  open top-level windows
  apps                     apps pip knows are open + Office/Discord detection
  ui [filter]              UI Automation controls in the foreground window
  integrations             connected apps and their health
  spotify                  Spotify connection + what's playing
  rewrite <style> <text>   test the rewriter (prompt|smarter|humanize|polish|…), no clipboard
  ps <command>             run a PowerShell command (also: !<command>)
  reload [home]            reload the UI windows
  clear                    clear the terminal (clear logs: clear-logs)";

fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_else(|_| v.to_string())
}

/// Run one terminal line. Returns { ok, out } (out is plain text).
pub async fn exec(app: &AppHandle, line: &str) -> Value {
    let line = line.trim();
    if line.is_empty() {
        return json!({ "ok": true, "out": "" });
    }
    crate::debug_log::push("debug", "terminal", &format!("> {}", line.chars().take(300).collect::<String>()));
    let (cmd, rest) = match line.strip_prefix('!') {
        Some(r) => ("ps", r.trim()),
        None => {
            let mut it = line.splitn(2, char::is_whitespace);
            (it.next().unwrap_or(""), it.next().unwrap_or("").trim())
        }
    };
    let out: Result<String, String> = match cmd.to_lowercase().as_str() {
        "help" | "?" => Ok(HELP.to_string()),
        "status" | "diag" => Ok(pretty(&snapshot(app))),
        "logs" | "log" => {
            let n: usize = rest.parse().unwrap_or(40);
            Ok(fmt_lines(&crate::debug_log::since(0, false, n.min(2000))))
        }
        "errors" | "warnings" => Ok(fmt_lines(&crate::debug_log::since(0, true, 200))),
        "clear-logs" => {
            crate::debug_log::clear();
            Ok("Log buffer cleared.".into())
        }
        "config" | "settings" => {
            let cfg = redact(&app.state::<crate::state::AppState>().config.lock().raw());
            if rest.is_empty() {
                Ok(pretty(&cfg))
            } else {
                let ptr = format!("/{}", rest.trim_matches('/').replace('.', "/"));
                cfg.pointer(&ptr).map(pretty).ok_or_else(|| format!("No setting at {}", rest))
            }
        }
        "tools" => {
            if rest.is_empty() {
                Err("Usage: tools <a message you'd send pip>".into())
            } else {
                let names: Vec<String> = crate::tools::openai_tools_for(false, Some(rest))
                    .as_array()
                    .map(|a| a.iter().filter_map(|t| t.pointer("/function/name").and_then(|v| v.as_str()).map(String::from)).collect())
                    .unwrap_or_default();
                Ok(format!(
                    "needs tools: {}\nrewrite intent: {}\n{} tools: {}",
                    crate::tools::needs_tools(rest),
                    crate::tools::wants_rewrite(rest),
                    names.len(),
                    names.join(", ")
                ))
            }
        }
        "tool" => {
            let mut it = rest.splitn(2, char::is_whitespace);
            let name = it.next().unwrap_or("").trim();
            let args_raw = it.next().unwrap_or("{}").trim();
            if name.is_empty() {
                Err("Usage: tool <name> <json args>".into())
            } else {
                match serde_json::from_str::<Value>(if args_raw.is_empty() { "{}" } else { args_raw }) {
                    Ok(Value::Object(mut o)) => {
                        o.insert("tool".into(), json!(name));
                        let r = crate::tools::execute_calls(app, &[Value::Object(o)], None, None).await;
                        Ok(pretty(&json!(r.results)))
                    }
                    Ok(_) => Err("Tool args must be a JSON object.".into()),
                    Err(e) => Err(format!("Bad JSON: {}", e)),
                }
            }
        }
        "fg" | "foreground" => Ok(pretty(&tokio::task::spawn_blocking(crate::desktop::get_foreground_info).await.unwrap_or(Value::Null))),
        "windows" => Ok(tokio::task::spawn_blocking(crate::desktop::list_windows).await.unwrap_or_default()),
        "apps" => {
            let (line, builtin) = tokio::task::spawn_blocking(|| (crate::apps::open_apps_line(), crate::apps::builtin_status()))
                .await
                .unwrap_or_default();
            Ok(format!("{}\n\n{}", line.trim(), pretty(&builtin)))
        }
        "ui" => {
            let f = rest.to_string();
            Ok(tokio::task::spawn_blocking(move || crate::desktop::ui_list(&f)).await.unwrap_or_default())
        }
        "integrations" | "intg" => Ok(pretty(&redact(&crate::integrations::status(app)))),
        "spotify" => {
            let st = crate::spotify::status(app);
            let now = crate::spotify::now_playing(app).await.unwrap_or_else(|e| json!({ "error": e }));
            Ok(pretty(&json!({ "status": redact(&st), "now": now })))
        }
        "rewrite" => {
            let mut it = rest.splitn(2, char::is_whitespace);
            let style = crate::rewrite::normalize_style(it.next().unwrap_or(""));
            let text = it.next().unwrap_or("").trim();
            if text.is_empty() {
                Err("Usage: rewrite <style> <text>".into())
            } else {
                crate::rewrite::rewrite_text(app, style, text, "").await.map(|o| format!("[{}]\n{}", style, o))
            }
        }
        "ps" | "powershell" | "run" => {
            if rest.is_empty() {
                Err("Usage: ps <command>".into())
            } else {
                let script = rest.to_string();
                Ok(tokio::task::spawn_blocking(move || crate::desktop::run_powershell(&script, 30_000)).await.unwrap_or_default())
            }
        }
        "reload" => reload_ui(app, if rest == "home" { "home" } else { "all" }, Some("developer".into())).map(|_| "Reloading…".into()),
        other => Err(format!("Unknown command '{}'. Type help.", other)),
    };
    match out {
        Ok(o) => {
            let o = if o.chars().count() > 60_000 { format!("{}\n… (truncated)", o.chars().take(60_000).collect::<String>()) } else { o };
            json!({ "ok": true, "out": o })
        }
        Err(e) => {
            crate::debug_log::push("warn", "terminal", &e);
            json!({ "ok": false, "out": e })
        }
    }
}

fn fmt_lines(v: &Value) -> String {
    let lines = v.get("lines").and_then(|l| l.as_array()).cloned().unwrap_or_default();
    if lines.is_empty() {
        return "(no log lines yet)".into();
    }
    lines
        .iter()
        .map(|l| {
            let ts = l.get("ts").and_then(|t| t.as_i64()).unwrap_or(0);
            let t = chrono::DateTime::from_timestamp_millis(ts)
                .map(|d| d.with_timezone(&chrono::Local).format("%H:%M:%S").to_string())
                .unwrap_or_default();
            format!(
                "{} {:<5} [{}] {}",
                t,
                l.get("level").and_then(|x| x.as_str()).unwrap_or(""),
                l.get("source").and_then(|x| x.as_str()).unwrap_or(""),
                l.get("msg").and_then(|x| x.as_str()).unwrap_or("")
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Save the whole log buffer to Downloads and return the path.
pub fn export_logs(app: &AppHandle) -> Result<String, String> {
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    let name = format!("pip-log-{}.txt", chrono::Local::now().format("%Y%m%d-%H%M%S"));
    let path = dir.join(name);
    let snap = pretty(&snapshot(app));
    std::fs::write(&path, format!("{}\n\n{}\n", snap, crate::debug_log::as_text())).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn redacts_secrets_but_keeps_shape() {
        let v = json!({ "api": { "anthropic": { "apiKey": "sk-123", "model": "x" } }, "integrations": { "composioApiKey": "", "apps": { "gh": { "token": "ghp" } } }, "hotkey": "ctrl+space" });
        let r = redact(&v);
        assert_eq!(r.pointer("/api/anthropic/apiKey").unwrap(), "«redacted»");
        assert_eq!(r.pointer("/api/anthropic/model").unwrap(), "x");
        assert_eq!(r.pointer("/integrations/composioApiKey").unwrap(), "");
        assert_eq!(r.pointer("/integrations/apps/gh/token").unwrap(), "«redacted»");
        assert_eq!(r.pointer("/hotkey").unwrap(), "ctrl+space");
    }
}
