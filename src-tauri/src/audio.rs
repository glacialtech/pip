use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub state: String,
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

fn user_voice_runtime_root() -> PathBuf {
    dirs::config_dir()
        .map(|p| p.join("pip").join("voice-runtime"))
        .unwrap_or_else(|| std::env::temp_dir().join("pip-voice-runtime"))
}

fn sync_runtime_scripts(source_root: &Path, runtime_root: &Path) {
    let files = [
        "scripts/audio/setup.py",
        "scripts/audio/tts_server.py",
        "scripts/audio/requirements.txt",
        "scripts/whisper-server/server.py",
        "scripts/whisper-server/requirements.txt",
    ];
    for rel in files {
        let src = source_root.join(rel);
        if !src.exists() {
            continue;
        }
        let dst = runtime_root.join(rel);
        if let Some(parent) = dst.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let need_copy = match (std::fs::metadata(&src), std::fs::metadata(&dst)) {
            (Ok(sm), Ok(dm)) => sm.len() != dm.len(),
            (Ok(_), Err(_)) => true,
            _ => false,
        };
        if need_copy {
            let _ = std::fs::copy(&src, &dst);
        }
    }
}

fn find_existing_venv(source_root: &Path, runtime_root: &Path) -> Option<(PathBuf, PathBuf)> {
    let mut roots: Vec<PathBuf> = vec![runtime_root.to_path_buf()];
    if let Some(cfg) = dirs::config_dir() {
        roots.push(cfg.join("pip").join("runtime"));
    }
    roots.push(source_root.to_path_buf());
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
        for (pyw, py) in [
            (
                "scripts/whisper-server/.venv/Scripts/pythonw.exe",
                "scripts/whisper-server/.venv/Scripts/python.exe",
            ),
            (
                "scripts/audio/.venv/Scripts/pythonw.exe",
                "scripts/audio/.venv/Scripts/python.exe",
            ),
        ] {
            let p_py = base.join(py);
            let p_pyw = base.join(pyw);
            if p_py.exists() || p_pyw.exists() {
                let chosen = if p_pyw.exists() { p_pyw } else { p_py };
                return Some((base.clone(), chosen));
            }
        }
    }
    None
}

fn is_supported_python_310_313(exe: &Path) -> bool {
    let s = exe.to_string_lossy().to_ascii_lowercase();
    if s.contains("windowsapps") {
        return false;
    }
    let mut cmd = Command::new(exe);
    cmd.args(["-c", "import sys; print(f'{sys.version_info.major}.{sys.version_info.minor}')"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let Ok(out) = cmd.output() else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let ver = String::from_utf8_lossy(&out.stdout).trim().to_string();
    matches!(ver.as_str(), "3.10" | "3.11" | "3.12" | "3.13")
}

fn find_system_python_310_313() -> Option<PathBuf> {
    let mut cands: Vec<PathBuf> = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        for v in ["Python313", "Python312", "Python311", "Python310"] {
            cands.push(PathBuf::from(&local).join("Programs").join("Python").join(v).join("python.exe"));
        }
    }
    for root in ["C:\\Program Files", "C:\\"] {
        for v in ["Python313", "Python312", "Python311", "Python310"] {
            cands.push(PathBuf::from(root).join(v).join("python.exe"));
        }
    }
    for c in cands {
        if c.exists() && is_supported_python_310_313(&c) {
            return Some(c);
        }
    }
    // Check Windows py launcher for 3.13..3.10
    for ver in ["-3.13", "-3.12", "-3.11", "-3.10"] {
        let mut cmd = Command::new("py");
        cmd.args([ver, "-c", "import sys; print(sys.executable)"]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        if let Ok(out) = cmd.output() {
            if out.status.success() {
                let p = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
                if p.exists() && is_supported_python_310_313(&p) {
                    return Some(p);
                }
            }
        }
    }
    let fallback = PathBuf::from("python");
    if is_supported_python_310_313(&fallback) {
        return Some(fallback);
    }
    None
}

fn venv_has_voice_deps(py: &Path, root: &Path) -> bool {
    let model_ok = root.join("scripts/audio/models/kokoro-v1.0.int8.onnx").exists()
        && root.join("scripts/audio/models/voices-v1.0.bin").exists();
    if !model_ok {
        return false;
    }
    // Use python.exe sibling when checking imports so exit code is reliable
    let check_py = if py
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.eq_ignore_ascii_case("pythonw.exe"))
        .unwrap_or(false)
    {
        let sibling = py.with_file_name("python.exe");
        if sibling.exists() { sibling } else { py.to_path_buf() }
    } else {
        py.to_path_buf()
    };
    let mut cmd = Command::new(&check_py);
    cmd.args(["-c", "import flask, faster_whisper, waitress, kokoro_onnx, soundfile"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

fn run_voice_setup_blocking(app: &AppHandle, sys_py: &Path, runtime_root: &Path) -> Result<(), String> {
    let setup_py = runtime_root.join("scripts/audio/setup.py");
    if !setup_py.exists() {
        return Err("Voice setup script is missing.".into());
    }
    {
        let mut s = AUDIO_STATE.lock();
        s.stt.state = "installing".into();
        s.stt.message = "Setting up local Whisper & Kokoro (first launch)...".into();
        s.tts.state = "installing".into();
        s.tts.message = "Setting up local Whisper & Kokoro (first launch)...".into();
    }
    let _ = app.emit("audio:status-changed", get_status());

    let mut cmd = Command::new(sys_py);
    cmd.arg("-u")
        .arg(&setup_py)
        .arg("--tts")
        .current_dir(runtime_root)
        .env("PYTHONUTF8", "1")
        .env("PYTHONUNBUFFERED", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Could not run voice setup: {}", e))?;

    let mut last_err = String::new();
    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if let Some(json_part) = line.strip_prefix("PIP_AUDIO ") {
                if let Ok(v) = serde_json::from_str::<Value>(json_part) {
                    let stage = v.get("stage").and_then(|x| x.as_str()).unwrap_or("installing");
                    let msg = v.get("message").and_then(|x| x.as_str()).unwrap_or("");
                    if stage == "error" && !msg.is_empty() {
                        last_err = msg.to_string();
                    }
                    let mut s = AUDIO_STATE.lock();
                    if stage != "error" && !msg.is_empty() {
                        s.stt.state = stage.into();
                        s.stt.message = msg.to_string();
                        s.tts.state = stage.into();
                        s.tts.message = msg.to_string();
                    }
                    drop(s);
                    let _ = app.emit("audio:status-changed", get_status());
                }
            }
        }
    }

    let status = child
        .wait()
        .map_err(|e| format!("Voice setup failed: {}", e))?;
    if !status.success() {
        return Err(if last_err.is_empty() {
            "Local voice setup failed. Check internet connection and Python 3.10–3.13.".into()
        } else {
            last_err
        });
    }
    Ok(())
}

pub fn get_status() -> Value {
    let s = AUDIO_STATE.lock();
    json!({
        "stt": s.stt,
        "tts": s.tts
    })
}

#[cfg(windows)]
fn kill_port_listener(port: u16) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let Ok(out) = Command::new("netstat")
        .args(["-ano", "-p", "tcp"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return;
    };
    let needle = format!("127.0.0.1:{}", port);
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if !line.contains(&needle) || !line.contains("LISTENING") {
            continue;
        }
        if let Some(pid) = line.split_whitespace().last().and_then(|s| s.parse::<u32>().ok()) {
            if pid > 0 {
                kill_pid_fast(pid);
            }
        }
    }
}

#[cfg(not(windows))]
fn kill_port_listener(_port: u16) {}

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

        tokio::time::sleep(Duration::from_millis(800)).await;
        let source_root = find_project_root();
        let runtime_root = user_voice_runtime_root();
        sync_runtime_scripts(&source_root, &runtime_root);

        // Reuse an already-provisioned venv (dev repo or %APPDATA%\pip\voice-runtime);
        // otherwise auto-provision in writable %APPDATA%\pip\voice-runtime on first launch!
        let app_for_setup = app.clone();
        let src_c = source_root.clone();
        let rt_c = runtime_root.clone();
        let resolved: Result<(PathBuf, PathBuf), String> = tokio::task::spawn_blocking(move || {
            if let Some((venv_root, venv_py)) = find_existing_venv(&src_c, &rt_c) {
                if venv_has_voice_deps(&venv_py, &venv_root) {
                    return Ok((venv_root, venv_py));
                }
            }
            let Some(sys_py) = find_system_python_310_313() else {
                return Err(
                    "Local Whisper needs Python 3.10–3.13 (install Python 3.12 from python.org, then restart Pip).".into(),
                );
            };
            run_voice_setup_blocking(&app_for_setup, &sys_py, &rt_c)?;
            find_existing_venv(&rt_c, &rt_c)
                .ok_or_else(|| "Voice environment was created but python executable was not found.".into())
        })
        .await
        .unwrap_or_else(|e| Err(e.to_string()));

        let (root, py) = match resolved {
            Ok(pair) => pair,
            Err(msg) => {
                {
                    let mut s = AUDIO_STATE.lock();
                    s.stt = ServiceStatus {
                        state: "error".into(),
                        message: msg,
                        endpoint: "http://127.0.0.1:8123".into(),
                        owned: false,
                    };
                    s.tts = ServiceStatus {
                        state: "ready".into(),
                        message: "Using Windows built-in voice (install Python 3.12 for Kokoro)".into(),
                        endpoint: "http://127.0.0.1:8124".into(),
                        owned: false,
                    };
                }
                let _ = app.emit("audio:status-changed", get_status());
                return;
            }
        };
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

        let tts_script = root.join("scripts/audio/tts_server.py");
        if tts_script.exists() {
            let mut cmd = Command::new(&py);
            cmd.arg("-u")
                .arg(&tts_script)
                .current_dir(&root)
                .env("PIP_AUDIO_HOST", "127.0.0.1")
                .env("PIP_AUDIO_PORT", "8124")
                .env("PIP_AUDIO_MODELS_DIR", root.join("scripts/audio/models"))
                .env("PYTHONUTF8", "1")
                .env("PYTHONUNBUFFERED", "1")
                .env("HF_HUB_DISABLE_TELEMETRY", "1");
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x08000000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }

            let mut need_spawn_tts = true;
            if let Some(h) = probe_health("http://127.0.0.1:8124/health").await {
                let is_ok = h.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                let srv_state = h.get("state").and_then(|v| v.as_str()).unwrap_or("");
                if is_ok {
                    need_spawn_tts = false;
                    let mut s = AUDIO_STATE.lock();
                    s.tts = ServiceStatus {
                        state: "ready".into(),
                        message: "Natural voice ready".into(),
                        endpoint: "http://127.0.0.1:8124".into(),
                        owned: false,
                    };
                } else if srv_state == "loading" || srv_state == "starting" {
                    need_spawn_tts = false;
                    let mut s = AUDIO_STATE.lock();
                    s.tts = ServiceStatus {
                        state: "starting".into(),
                        message: "Starting the natural voice (Kokoro)...".into(),
                        endpoint: "http://127.0.0.1:8124".into(),
                        owned: false,
                    };
                } else {
                    // Existing listener on 8124 is in an error state (e.g. stale broken process) — replace it!
                    kill_port_listener(8124);
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
            }
            if need_spawn_tts {
                if let Ok(child) = cmd.spawn() {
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
        }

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

            let mut need_spawn_stt = true;
            if let Some(h) = probe_health("http://127.0.0.1:8123/health").await {
                let is_ok = h.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                let srv_state = h.get("state").and_then(|v| v.as_str()).unwrap_or("");
                if is_ok || srv_state == "loading" || srv_state == "starting" {
                    need_spawn_stt = false;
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
                    kill_port_listener(8123);
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
            }
            if need_spawn_stt {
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

        let mut stt_miss_ticks: u32 = 0;
        loop {
            tokio::time::sleep(Duration::from_millis(2000)).await;
            let mut changed = false;

            if let Some(h) = probe_health("http://127.0.0.1:8124/health").await {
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
                    "Natural voice ready".into()
                } else {
                    "Loading voice model...".into()
                };
                if s.tts.state != new_state || s.tts.message != new_msg {
                    s.tts.state = new_state.into();
                    s.tts.message = new_msg;
                    changed = true;
                }
            }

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
