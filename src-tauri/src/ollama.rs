//! Ollama lifecycle management.
//!
//! IMPORTANT (per user configuration):
//! Ollama is ONLY ever spawned if the user has explicitly enabled `manageOllama: true`
//! in settings. If `manageOllama` is false/unset, pip will NEVER start `ollama serve`;
//! it will only connect to an already-running Ollama instance or report that it is not running.

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

static STARTED_PID: Lazy<Mutex<Option<u32>>> = Lazy::new(|| Mutex::new(None));
static LAST_PROVIDER: Lazy<Mutex<Option<String>>> = Lazy::new(|| Mutex::new(None));

/// Locate the Ollama binary on disk (standard install paths + PATH) without spawning any process.
pub fn find_binary() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        for env_key in ["LOCALAPPDATA", "ProgramFiles"] {
            if let Ok(base) = std::env::var(env_key) {
                let candidate = if env_key == "LOCALAPPDATA" {
                    PathBuf::from(base).join("Programs").join("Ollama").join("ollama.exe")
                } else {
                    PathBuf::from(base).join("Ollama").join("ollama.exe")
                };
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
        if let Ok(path_var) = std::env::var("PATH") {
            for dir in std::env::split_paths(&path_var) {
                for name in ["ollama.exe", "ollama.cmd"] {
                    let p = dir.join(name);
                    if p.exists() {
                        return Some(p);
                    }
                }
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        for candidate in ["/usr/local/bin/ollama", "/usr/bin/ollama", "/opt/homebrew/bin/ollama"] {
            let p = PathBuf::from(candidate);
            if p.exists() {
                return Some(p);
            }
        }
        if let Ok(path_var) = std::env::var("PATH") {
            for dir in std::env::split_paths(&path_var) {
                let p = dir.join("ollama");
                if p.exists() {
                    return Some(p);
                }
            }
        }
        None
    }
}

pub fn is_binary_installed() -> bool {
    find_binary().is_some()
}

/// Returns false if the user installed pip without Ollama (`ollamaIncluded == false`)
/// OR if no Ollama binary is installed on the machine.
pub fn is_available(cfg: &Value) -> bool {
    if cfg.get("ollamaIncluded").and_then(|v| v.as_bool()) == Some(false) {
        return false;
    }
    is_binary_installed()
}

fn ollama_base(cfg: &Value) -> String {
    let b = cfg
        .pointer("/api/local/baseUrl")
        .and_then(|v| v.as_str())
        .unwrap_or("http://localhost:11434/v1");
    let trimmed = b.trim_end_matches('/');
    trimmed
        .strip_suffix("/v1")
        .unwrap_or(trimmed)
        .trim_end_matches('/')
        .to_string()
}

pub async fn is_running(base: &str) -> bool {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(1500))
        .build();
    if let Ok(c) = client {
        if let Ok(res) = c.get(format!("{}/api/tags", base)).send().await {
            return res.status().is_success();
        }
    }
    false
}

/// Spawns Ollama ONLY if Ollama is installed/included, the user explicitly enabled
/// `manageOllama: true` in settings, AND the current provider is "local".
pub async fn ensure_ollama(cfg: &Value) {
    if !is_available(cfg) {
        return;
    }

    let manage_ollama = cfg
        .pointer("/manageOllama")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    // If the user has not chosen to manage Ollama, NEVER spawn it.
    if !manage_ollama {
        return;
    }

    let provider = cfg
        .pointer("/api/provider")
        .and_then(|v| v.as_str())
        .unwrap_or("local");
    if provider != "local" {
        return;
    }

    let base = ollama_base(cfg);
    if is_running(&base).await {
        return;
    }

    // Spawn windowless ollama serve
    let bin = find_binary().unwrap_or_else(|| PathBuf::from("ollama"));
    let mut cmd = Command::new(bin);
    cmd.arg("serve");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    match cmd.spawn() {
        Ok(child) => {
            let pid = child.id();
            *STARTED_PID.lock() = Some(pid);
            log::info!("[pip] Started Ollama daemon (pid={})", pid);
        }
        Err(e) => {
            log::warn!("[pip] Could not start Ollama daemon (is it on PATH?): {}", e);
        }
    }
}

pub async fn ensure_ollama_ready(cfg: &Value) -> Result<(), String> {
    if !is_available(cfg) {
        return Err("Ollama is not installed. Re-run the pip bootstrapper and choose \"pip + Ollama included\" to use local models.".into());
    }

    let base = ollama_base(cfg);
    if is_running(&base).await {
        return Ok(());
    }

    let manage_ollama = cfg
        .pointer("/manageOllama")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    if !manage_ollama {
        return Err("Ollama is not running. Please start Ollama or enable 'Manage Ollama' in Settings.".into());
    }

    ensure_ollama(cfg).await;

    for _ in 0..40 {
        if is_running(&base).await {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    Err("Ollama did not start in time. Is it installed?".into())
}

/// Unload models to release GPU VRAM.
pub async fn unload_local_models(cfg: &Value) {
    let base = ollama_base(cfg);
    let client = match reqwest::Client::builder().timeout(Duration::from_millis(2500)).build() {
        Ok(c) => c,
        Err(_) => return,
    };

    let ps_url = format!("{}/api/ps", base);
    if let Ok(res) = client.get(&ps_url).send().await {
        if let Ok(json) = res.json::<Value>().await {
            if let Some(models) = json.get("models").and_then(|v| v.as_array()) {
                for m in models {
                    if let Some(name) = m.get("name").and_then(|v| v.as_str()) {
                        let _ = client
                            .post(format!("{}/api/generate", base))
                            .json(&serde_json::json!({
                                "model": name,
                                "keep_alive": 0
                            }))
                            .send()
                            .await;
                    }
                }
            }
        }
    }
}

/// Stop the Ollama process if Pip started it.
pub fn stop_started_ollama() {
    let mut pid_lock = STARTED_PID.lock();
    if let Some(pid) = pid_lock.take() {
        log::info!("[pip] Stopping Ollama daemon (pid={})", pid);
        #[cfg(windows)]
        {
            let _ = Command::new("taskkill")
                .args(["/pid", &pid.to_string(), "/t", "/f"])
                .output();
        }
        #[cfg(not(windows))]
        {
            let _ = Command::new("kill").arg(pid.to_string()).output();
        }
    }
}

/// Sync Ollama state when settings/provider changes.
pub async fn sync_ollama(cfg: &Value) {
    let provider = cfg
        .pointer("/api/provider")
        .and_then(|v| v.as_str())
        .unwrap_or("local")
        .to_string();
    let manage = cfg
        .pointer("/manageOllama")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let available = is_available(cfg);

    let prev = {
        let mut last = LAST_PROVIDER.lock();
        let p = last.clone();
        *last = Some(provider.clone());
        p
    };

    if provider == "local" && manage && available {
        ensure_ollama(cfg).await;
    } else if prev.as_deref() == Some("local") || !manage || !available {
        unload_local_models(cfg).await;
        stop_started_ollama();
    }
}
