//! Routine scheduler daemon: executes scheduled prompts and recurring agent jobs.
//!
//! Port of src/main/routines.js.

use crate::db::{compute_next_run_ms, now};
use crate::state::AppState;
use serde_json::{json, Value};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

pub fn start_scheduler(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            let state = app.state::<AppState>();
            let routines = state.db.list_routines().unwrap_or(json!([]));
            let current_time = now();

            if let Some(arr) = routines.as_array() {
                for r in arr {
                    let enabled = r.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
                    if !enabled {
                        continue;
                    }

                    let next_run = r.get("next_run").and_then(|v| v.as_i64()).unwrap_or(0);
                    if next_run > 0 && current_time >= next_run {
                        let id = r.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let name = r.get("name").and_then(|v| v.as_str()).unwrap_or("Routine").to_string();
                        let prompt = r.get("prompt").and_then(|v| v.as_str()).unwrap_or("").to_string();

                        log::info!("[pip] Executing routine: {} ({})", name, id);

                        // Trigger execution via agent runner
                        let _ = crate::agent_runner::start_job(app.clone(), prompt, name, None, None, None).await;

                        // Reschedule based on routine schedule
                        let next = compute_next_run_ms(r.get("schedule").unwrap_or(&Value::Null), current_time);
                        let _ = state.db.save_routine(&json!({
                            "id": id,
                            "last_run": current_time,
                            "next_run": next
                        }));
                        let _ = app.emit("routines:changed", state.db.list_routines().unwrap_or(json!([])));
                    }
                }
            }
        }
    });
}

pub async fn run_now(app: AppHandle, id: &str) -> Result<Value, String> {
    let state = app.state::<AppState>();
    let r = state.db.get_routine(id)?;
    if r.is_null() {
        return Err("Routine not found".into());
    }

    let name = r.get("name").and_then(|v| v.as_str()).unwrap_or("Routine").to_string();
    let prompt = r.get("prompt").and_then(|v| v.as_str()).unwrap_or("").to_string();

    crate::agent_runner::start_job(app, prompt, name, None, None, None).await
}
