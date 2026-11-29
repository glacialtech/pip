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
use tauri::{AppHandle, Emitter, Manager};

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
    let mut roots: Vec<PathBuf> = vec![root.to_path_buf()];
    if let Ok(exe) = std::env::current_exe() {
        let mut anc = exe.parent();
        for _ in 0..5 {
            if let Some(p) = anc {
                roots.push(p.to_path_buf());
                anc = p.parent();
            }
        }
    }
    if let Ok(cur) = std::env::current_dir() {
        roots.push(cur.clone());
        if let Some(p) = cur.parent() {
            roots.push(p.to_path_buf());
        }
    }
    if let Some(manifest_root) = Path::new(env!("CARGO_MANIFEST_DIR")).parent() {
        roots.push(manifest_root.to_path_buf());
    }

    for base in &roots {
        for rel in [
            "scripts/whisper-server/.venv/Scripts/pythonw.exe",
            "scripts/whisper-server/.venv/Scripts/python.exe",
            "scripts/audio/.venv/Scripts/pythonw.exe",
            "scripts/audio/.venv/Scripts/python.exe",
        ] {
            let cand = base.join(rel);
            if cand.exists() {
                return cand;
            }
        }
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
        // Brief delay so WebView2 boot stays snappy while Whisper loads promptly.
        tokio::time::sleep(Duration::from_millis(800)).await;
        let root = find_project_root();
        let py = python_executable(&root);
        let configured_stt_model = app
            .try_state::<crate::state::AppState>()
            .map(|st| {
                let raw = st.config.lock().raw();
                let m = raw
                    .pointer("/stt/model")
                    .and_then(|v| v.as_str())
                    .unwrap_or("small.en")
                    .trim();
                if m.is_empty() || m == "whisper-1" {
                    "small.en".to_string()
                } else {
                    m.to_string()
                }
            })
            .unwrap_or_else(|| "small.en".to_string());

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
                .env("PIP_WHISPER_MODEL", &configured_stt_model)
                .env("PYTHONUTF8", "1")
                .env("PYTHONUNBUFFERED", "1");
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x08000000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }

            if let Some(h) = probe_health("http://127.0.0.1:8123/health").await {
                let is_ok = h.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                let mut s = AUDIO_STATE.lock();
                s.stt = ServiceStatus {
                    state: if is_ok { "ready".into() } else { "starting".into() },
                    message: h
                        .get("message")
                        .and_then(|v| v.as_str())
                        .unwrap_or(if is_ok { "Local speech ready" } else { "Loading whisper model..." })
                        .to_string(),
                    endpoint: "http://127.0.0.1:8123".into(),
                    owned: false,
                };
            } else {
                match cmd.spawn() {
                    Ok(child) => {
                        let pid = child.id();
                        let mut s = AUDIO_STATE.lock();
                        s.stt_child = Some(pid);
                        s.stt = ServiceStatus {
                            state: "starting".into(),
                            message: format!("Starting Whisper ({})...", configured_stt_model),
                            endpoint: "http://127.0.0.1:8123".into(),
                            owned: true,
                        };
                    }
                    Err(e) => {
                        let mut s = AUDIO_STATE.lock();
                        s.stt = ServiceStatus {
                            state: "error".into(),
                            message: format!("Could not start Whisper: {}", e),
                            endpoint: "http://127.0.0.1:8123".into(),
                            owned: false,
                        };
                    }
                }
            }
        }

        let _ = app.emit("audio:status-changed", get_status());

        // Background monitor loop
        let mut stt_miss_ticks: u32 = 0;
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
                stt_miss_ticks = 0;
                let is_ok = h.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                let srv_state = h.get("state").and_then(|v| v.as_str()).unwrap_or("");
                let srv_msg = h.get("message").and_then(|v| v.as_str()).unwrap_or("");
                let mut s = AUDIO_STATE.lock();
                let new_state = if is_ok {
                    "ready"
                } else if srv_state == "error" {
                    "error"
                } else {
                    "starting"
                };
                let new_msg = if !srv_msg.is_empty() {
                    srv_msg.to_string()
                } else if is_ok {
                    "Speech recognition ready".into()
                } else {
                    "Loading whisper model...".into()
                };
                if s.stt.state != new_state || s.stt.message != new_msg {
                    s.stt.state = new_state.into();
                    s.stt.message = new_msg;
                    changed = true;
                }
            } else {
                stt_miss_ticks = stt_miss_ticks.saturating_add(1);
                if stt_miss_ticks == 8 {
                    let mut s = AUDIO_STATE.lock();
                    if s.stt.state == "starting" {
                        s.stt.state = "error".into();
                        s.stt.message = format!(
                            "Whisper server did not respond on 127.0.0.1:8123 (Python: {}).",
                            py.display()
                        );
                        changed = true;
                    }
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
        return json!([
            { "id": "kokoro", "label": "Kokoro 82M (Local Neural)", "language": "English" }
        ]);
    }
    if let Ok(client) = reqwest::Client::builder().timeout(Duration::from_millis(2000)).build() {
        if let Ok(res) = client.get("http://127.0.0.1:8123/v1/models").send().await {
            if let Ok(val) = res.json::<Value>().await {
                if let Some(arr) = val.get("data").and_then(|v| v.as_array()) {
                    let rows: Vec<Value> = arr
                        .iter()
                        .filter_map(|m| {
                            let id = m.get("id").and_then(|v| v.as_str())?;
                            let lang = m.get("language").and_then(|v| v.as_str()).unwrap_or("Multilingual");
                            Some(json!({ "id": id, "label": id, "language": lang }))
                        })
                        .collect();
                    if !rows.is_empty() {
                        return Value::Array(rows);
                    }
                }
            }
        }
    }
    json!([
        { "id": "tiny.en", "label": "tiny.en (Fastest)", "language": "English" },
        { "id": "base.en", "label": "base.en (Fast)", "language": "English" },
        { "id": "small.en", "label": "small.en (Balanced)", "language": "English" },
        { "id": "medium.en", "label": "medium.en (Accurate)", "language": "English" },
        { "id": "large-v3-turbo", "label": "large-v3-turbo (Multilingual)", "language": "Multilingual" }
    ])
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

#[cfg(windows)]
pub(crate) fn kill_pid_fast(pid: u32) {
    use std::os::windows::process::CommandExt;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(h, 0);
            let _ = CloseHandle(h);
        }
    }
    // Fire-and-forget tree cleanup for any child worker processes without blocking UI exit
    let _ = Command::new("taskkill")
        .args(["/pid", &pid.to_string(), "/t", "/f"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

pub fn stop_sidecars() {
    let mut s = AUDIO_STATE.lock();
    if let Some(pid) = s.tts_child.take() {
        #[cfg(windows)]
        kill_pid_fast(pid);
        #[cfg(not(windows))]
        {
            let _ = Command::new("kill").args(["-9", &pid.to_string()]).spawn();
        }
    }
    if let Some(pid) = s.stt_child.take() {
        #[cfg(windows)]
        kill_pid_fast(pid);
        #[cfg(not(windows))]
        {
            let _ = Command::new("kill").args(["-9", &pid.to_string()]).spawn();
        }
    }
}
