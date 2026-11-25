//! Audio services: manages local Python voice sidecars (Kokoro TTS and Whisper STT).
//!
//! Spawns scripts/audio/tts_server.py at 127.0.0.1:8124 and scripts/whisper-server/server.py at 127.0.0.1:8123.
//! Exposes status, voice catalogs, speech synthesis, and transcription.

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub state: String, // "idle", "starting", "ready", "error", "disabled", "external"
    pub message: String,
    pub endpoint: String,
    pub owned: bool,
}

impl Default for ServiceStatus {
    fn default() -> Self {
        Self {
            state: "idle".into(),
            message: "Waiting to start".into(),
            endpoint: String::new(),
            owned: false,
        }
    }
}

pub struct AudioState {
    pub stt: ServiceStatus,
    pub tts: ServiceStatus,
    stt_child: Option<u32>,
    tts_child: Option<u32>,
}

impl Default for AudioState {
    fn default() -> Self {
        Self {
            stt: ServiceStatus::default(),
            tts: ServiceStatus::default(),
            stt_child: None,
            tts_child: None,
        }
    }
}

static AUDIO_STATE: Lazy<Arc<Mutex<AudioState>>> = Lazy::new(|| Arc::new(Mutex::new(AudioState::default())));

fn find_project_root() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for cand in [
                dir.to_path_buf(),
                dir.join("resources").join("runtime"),
                dir.join("resources"),
            ] {
                if cand.join("scripts").exists() {
                    return cand;
                }
            }
            let mut anc = dir.parent();
            for _ in 0..4 {
                if let Some(p) = anc {
                    if p.join("scripts").exists() {
                        return p.to_path_buf();
                    }
                    anc = p.parent();
                }
            }
        }
    }
    let cur = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if cur.join("scripts").exists() {
        return cur;
    }
    if let Some(parent) = cur.parent() {
        if parent.join("scripts").exists() {
            return parent.to_path_buf();
        }
    }
    if let Some(manifest_root) = Path::new(env!("CARGO_MANIFEST_DIR")).parent() {
        if manifest_root.join("scripts").exists() {
            return manifest_root.to_path_buf();
        }
    }
    cur
}

fn python_executable(root: &Path) -> PathBuf {
    let venv_py = root.join("scripts/whisper-server/.venv/Scripts/pythonw.exe");
    if venv_py.exists() {
        return venv_py;
    }
    let venv_py2 = root.join("scripts/whisper-server/.venv/Scripts/python.exe");
    if venv_py2.exists() {
        return venv_py2;
    }
    PathBuf::from("python")
}

pub fn get_status() -> Value {
    let s = AUDIO_STATE.lock();
    json!({
        "stt": s.stt,
        "tts": s.tts
    })
}

async fn probe_health(url: &str) -> Option<Value> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(1500))
        .build()
        .ok()?;
    let res = client.get(url).send().await.ok()?;
    res.json::<Value>().await.ok()
}

pub fn start_sidecars(app: AppHandle) {
    if std::env::var("PIP_SMOKE").is_ok() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        // Defer optional Python voice sidecar startup so UI + WebView initialization has full CPU/I/O.
        tokio::time::sleep(Duration::from_millis(2500)).await;
        let root = find_project_root();
        let py = python_executable(&root);

        // 1. Start Kokoro TTS (127.0.0.1:8124)
        let tts_script = root.join("scripts/audio/tts_server.py");
        if tts_script.exists() {
            let mut cmd = Command::new(&py);
            cmd.arg("-u")
                .arg(&tts_script)
                .current_dir(&root)
                .env("PIP_AUDIO_HOST", "127.0.0.1")
                .env("PIP_AUDIO_PORT", "8124")
                .env("PYTHONUTF8", "1")
                .env("PYTHONUNBUFFERED", "1")
                .env("HF_HUB_DISABLE_TELEMETRY", "1");
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x08000000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }

            // Check if already up first
            if let Some(h) = probe_health("http://127.0.0.1:8124/health").await {
                if h.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
                    let mut s = AUDIO_STATE.lock();
                    s.tts = ServiceStatus {
                        state: "ready".into(),
                        message: "Natural voice ready".into(),
                        endpoint: "http://127.0.0.1:8124".into(),
                        owned: false,
                    };
                }
            } else if let Ok(child) = cmd.spawn() {
                let pid = child.id();
                let mut s = AUDIO_STATE.lock();
                s.tts_child = Some(pid);
                s.tts = ServiceStatus {
                    state: "starting".into(),
                    message: "Starting the natural voice (Kokoro)...".into(),
                    endpoint: "http://127.0.0.1:8124".into(),
                    owned: true,
                };
            }
        }

        // 2. Start Whisper STT (127.0.0.1:8123)
        let stt_script = root.join("scripts/whisper-server/server.py");
        if stt_script.exists() {
            let mut cmd = Command::new(&py);
            cmd.arg("-u")
                .arg(&stt_script)
                .current_dir(&root)
                .env("PIP_WHISPER_HOST", "127.0.0.1")
                .env("PIP_WHISPER_PORT", "8123")
                .env("PYTHONUTF8", "1")
                .env("PYTHONUNBUFFERED", "1");
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x08000000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }

            if let Some(h) = probe_health("http://127.0.0.1:8123/health").await {
                if h.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
                    let mut s = AUDIO_STATE.lock();
                    s.stt = ServiceStatus {
                        state: "ready".into(),
                        message: "Local speech ready".into(),
                        endpoint: "http://127.0.0.1:8123".into(),
                        owned: false,
                    };
                }
            } else if let Ok(child) = cmd.spawn() {
                let pid = child.id();
                let mut s = AUDIO_STATE.lock();
                s.stt_child = Some(pid);
                s.stt = ServiceStatus {
                    state: "starting".into(),
                    message: "Starting the local transcriber (Whisper)...".into(),
                    endpoint: "http://127.0.0.1:8123".into(),
                    owned: true,
                };
            }
        }

        let _ = app.emit("audio:status-changed", get_status());

        // Background monitor loop
        loop {
            tokio::time::sleep(Duration::from_millis(2000)).await;
            let mut changed = false;

            // Check TTS health
            if let Some(h) = probe_health("http://127.0.0.1:8124/health").await {
                let is_ok = h.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                let mut s = AUDIO_STATE.lock();
                let new_state = if is_ok { "ready" } else { "starting" };
                if s.tts.state != new_state {
                    s.tts.state = new_state.into();
                    s.tts.message = if is_ok { "Natural voice ready".into() } else { "Loading voice model...".into() };
                    changed = true;
                }
            }

            // Check STT health
            if let Some(h) = probe_health("http://127.0.0.1:8123/health").await {
                let is_ok = h.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                let mut s = AUDIO_STATE.lock();
                let new_state = if is_ok { "ready" } else { "starting" };
                if s.stt.state != new_state {
                    s.stt.state = new_state.into();
                    s.stt.message = if is_ok { "Speech recognition ready".into() } else { "Loading whisper model...".into() };
                    changed = true;
                }
            }

            if changed {
                let _ = app.emit("audio:status-changed", get_status());
            }
        }
    });
}

pub async fn list_voices() -> Value {
    let client = match reqwest::Client::builder().timeout(Duration::from_millis(2000)).build() {
        Ok(c) => c,
        Err(_) => return json!([]),
    };
    if let Ok(res) = client.get("http://127.0.0.1:8124/v1/audio/voices").send().await {
        if let Ok(val) = res.json::<Value>().await {
            if let Some(voices) = val.get("voices") {
                return voices.clone();
            }
        }
    }
    // Return standard Kokoro default voice roster if server is still starting
    json!([
        { "id": "af_heart", "name": "Heart", "language": "English (US)", "gender": "Female" },
        { "id": "af_bella", "name": "Bella", "language": "English (US)", "gender": "Female" },
        { "id": "af_sarah", "name": "Sarah", "language": "English (US)", "gender": "Female" },
        { "id": "am_adam", "name": "Adam", "language": "English (US)", "gender": "Male" },
        { "id": "am_michael", "name": "Michael", "language": "English (US)", "gender": "Male" },
        { "id": "bf_emma", "name": "Emma", "language": "English (UK)", "gender": "Female" },
        { "id": "bm_george", "name": "George", "language": "English (UK)", "gender": "Male" }
    ])
}

pub async fn list_models(kind: &str) -> Value {
    if kind == "tts" {
        json!([
            { "id": "kokoro", "name": "Kokoro 82M (Local Neural)", "languages": ["en"] }
        ])
    } else {
        json!([
            { "id": "whisper-1", "name": "Whisper (Local)", "languages": ["en", "auto"] }
        ])
    }
}

pub async fn speak_kokoro(text: &str, voice: &str) -> Result<(Vec<u8>, String), String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;

    let payload = json!({
        "model": "kokoro",
        "input": text,
        "voice": if voice.is_empty() { "af_heart" } else { voice },
        "response_format": "wav"
    });

    let res = client
        .post("http://127.0.0.1:8124/v1/audio/speech")
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("Kokoro TTS request failed: {}", e))?;

    if !res.status().is_success() {
        return Err(format!("Kokoro returned status {}", res.status()));
    }

    let bytes = res.bytes().await.map_err(|e| e.to_string())?;
    Ok((bytes.to_vec(), "audio/wav".to_string()))
}

pub fn stop_sidecars() {
    let mut s = AUDIO_STATE.lock();
    if let Some(pid) = s.tts_child.take() {
        #[cfg(windows)]
        {
            let _ = Command::new("taskkill")
                .args(["/pid", &pid.to_string(), "/t", "/f"])
                .output();
        }
    }
    if let Some(pid) = s.stt_child.take() {
        #[cfg(windows)]
        {
            let _ = Command::new("taskkill")
                .args(["/pid", &pid.to_string(), "/t", "/f"])
                .output();
        }
    }
}
