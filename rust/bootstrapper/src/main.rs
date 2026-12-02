#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tauri::{AppHandle, Emitter};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// `CREATE_NO_WINDOW` — stops child console processes from flashing a terminal window.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A `Command` that never pops a visible console window on Windows. Use this for
/// every spawned helper (`where`, `tar`, `taskkill`, version probes, the pip launch)
/// so the installer stays fully windowless.
fn quiet_command<S: AsRef<std::ffi::OsStr>>(program: S) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

const REPO: &str = "glacialtech/pip";
const ASSET: &str = "Pip-windows-x64.zip";
const VERSION_MARKER: &str = ".pip-version";

fn download_url() -> String {
    format!(
        "https://github.com/{}/releases/latest/download/{}",
        REPO, ASSET
    )
}

fn env_path(key: &str, fallback_suffix: &str) -> PathBuf {
    if let Ok(v) = env::var(key) {
        if !v.trim().is_empty() {
            return PathBuf::from(v);
        }
    }
    let home = env::var("USERPROFILE").unwrap_or_default();
    PathBuf::from(home).join(fallback_suffix)
}
fn local_appdata() -> PathBuf {
    env_path("LOCALAPPDATA", r"AppData\Local")
}
fn appdata() -> PathBuf {
    env_path("APPDATA", r"AppData\Roaming")
}
fn start_menu_programs() -> PathBuf {
    appdata().join(r"Microsoft\Windows\Start Menu\Programs")
}
fn desktop_dir() -> PathBuf {
    let home = env::var("USERPROFILE").unwrap_or_default();
    PathBuf::from(home).join("Desktop")
}
fn install_dir() -> PathBuf {
    if let Ok(d) = env::var("PIP_INSTALL_DIR") {
        if !d.trim().is_empty() {
            return PathBuf::from(d);
        }
    }
    local_appdata().join("Programs").join("Pip")
}
fn installed_exe() -> PathBuf {
    install_dir().join("pip.exe")
}

fn have(cmd: &str) -> bool {
    quiet_command("where")
        .arg(cmd)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn probe(cmd: &str, args: &[&str]) -> Option<String> {
    let out = quiet_command(cmd)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout);
    let s = if s.trim().is_empty() {
        String::from_utf8_lossy(&out.stderr).to_string()
    } else {
        s.to_string()
    };
    let s = s.trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn normalize(v: &str) -> String {
    v.trim().trim_start_matches('v').to_string()
}

fn is_newer(latest: &str, current: &str) -> bool {
    let parse = |v: &str| -> Vec<i64> {
        normalize(v)
            .split('.')
            .map(|n| n.parse::<i64>().unwrap_or(0))
            .collect()
    };
    let a = parse(latest);
    let b = parse(current);
    for i in 0..3 {
        let av = *a.get(i).unwrap_or(&0);
        let bv = *b.get(i).unwrap_or(&0);
        if av != bv {
            return av > bv;
        }
    }
    false
}

fn installed_version() -> Option<String> {
    fs::read_to_string(install_dir().join(VERSION_MARKER))
        .ok()
        .map(|s| normalize(&s))
        .filter(|s| !s.is_empty())
}

async fn latest_version() -> Option<String> {
    let client = reqwest::Client::builder()
        .user_agent("Pip-bootstrapper")
        .build()
        .ok()?;
    let resp = client
        .get(format!(
            "https://api.github.com/repos/{}/releases/latest",
            REPO
        ))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let json: serde_json::Value = resp.json().await.ok()?;
    let tag = json.get("tag_name")?.as_str()?;
    let v = normalize(tag);
    if v.is_empty() {
        None
    } else {
        Some(v)
    }
}

#[derive(Serialize)]
struct Dep {
    ok: bool,
    version: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    installed: bool,
    install_path: String,
    install_dir: String,
    has_shortcut: bool,
    current: Option<String>,
    latest: Option<String>,
    checked: bool,
    update_available: bool,
    online: bool,
    python: Dep,
    ollama: Dep,
}

async fn build_status() -> Status {
    let exe = installed_exe();
    let installed = exe.exists();
    let current = installed_version();
    let latest = latest_version().await;
    let checked = latest.is_some();
    let online = checked;
    let update_available = match (&latest, &current) {
        (Some(l), Some(c)) => is_newer(l, c),
        _ => false,
    };

    let py = probe("python", &["--version"])
        .filter(|s| s.to_lowercase().contains("python"))
        .or_else(|| probe("py", &["--version"]));
    let ol = probe("ollama", &["--version"]);

    let lnk = start_menu_programs().join("pip.lnk");

    Status {
        installed,
        install_path: if installed {
            exe.display().to_string()
        } else {
            String::new()
        },
        install_dir: install_dir().display().to_string(),
        has_shortcut: lnk.exists(),
        current,
        latest,
        checked,
        update_available,
        online,
        python: Dep {
            ok: py.is_some(),
            version: py.unwrap_or_default(),
        },
        ollama: Dep {
            ok: ol.is_some(),
            version: ol
                .map(|s| {
                    s.lines()
                        .next()
                        .unwrap_or("")
                        .replace("ollama version is ", "Ollama ")
                })
                .unwrap_or_default(),
        },
    }
}

#[tauri::command]
async fn status() -> Status {
    build_status().await
}

fn emit(app: &AppHandle, payload: serde_json::Value) {
    let _ = app.emit("bootstrap:progress", payload);
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Opts {
    #[serde(default)]
    remove_data: bool,
}

#[derive(Serialize)]
struct ActionResult {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    subtitle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<Status>,
}

impl ActionResult {
    fn err(msg: impl Into<String>) -> Self {
        ActionResult {
            ok: false,
            title: None,
            subtitle: None,
            error: Some(msg.into()),
            status: None,
        }
    }
}

fn stop_running_pip() {
    for exe in ["pip.exe", "pip-native.exe"] {
        let _ = quiet_command("taskkill")
            .args(["/IM", exe, "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

async fn download_with_progress(
    app: &AppHandle,
    url: &str,
    dest: &Path,
    start: f64,
    end: f64,
) -> anyhow::Result<()> {
    use futures_util::StreamExt;
    let client = reqwest::Client::builder()
        .user_agent("Pip-bootstrapper")
        .build()?;
    let resp = client.get(url).send().await?.error_for_status()?;
    let total = resp.content_length();
    let mut file = fs::File::create(dest)?;
    let mut downloaded: u64 = 0;
    let mut last_pct = start;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        file.write_all(&chunk)?;
        downloaded += chunk.len() as u64;
        if let Some(total) = total.filter(|t| *t > 0) {
            let frac = (downloaded as f64 / total as f64).clamp(0.0, 1.0);
            let pct = start + (end - start) * frac;
            if pct - last_pct >= 1.0 {
                last_pct = pct;
                let mb = downloaded as f64 / 1_048_576.0;
                let total_mb = total as f64 / 1_048_576.0;
                emit(
                    app,
                    serde_json::json!({
                        "percent": pct,
                        "log": format!("Downloaded {mb:.1} MB / {total_mb:.1} MB")
                    }),
                );
            }
        }
    }
    file.flush()?;
    Ok(())
}

fn write_config(include_ollama: bool) -> anyhow::Result<()> {
    let dir = appdata().join("pip");
    fs::create_dir_all(&dir)?;
    let path = dir.join("config.json");
    let mut cfg: serde_json::Value = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    if !cfg.is_object() {
        cfg = serde_json::json!({});
    }
    let obj = cfg.as_object_mut().unwrap();
    obj.insert("ollamaIncluded".into(), serde_json::json!(include_ollama));
    if !obj.contains_key("manageOllama") {
        obj.insert("manageOllama".into(), serde_json::json!(false));
    }
    fs::write(&path, serde_json::to_string_pretty(&cfg)?)?;
    Ok(())
}

fn make_shortcut(exe: &Path) -> anyhow::Result<()> {
    let programs = start_menu_programs();
    fs::create_dir_all(&programs)?;
    let lnk = programs.join("pip.lnk");
    let sl = mslnk::ShellLink::new(exe).map_err(|e| anyhow::anyhow!("shortcut: {e}"))?;
    sl.create_lnk(&lnk)
        .map_err(|e| anyhow::anyhow!("shortcut: {e}"))?;
    Ok(())
}

async fn do_install(app: &AppHandle, repair: bool) -> anyhow::Result<()> {
    emit(
        app,
        serde_json::json!({
            "percent": 8,
            "title": if repair { "Repairing pip…" } else { "Preparing…" },
            "subtitle": "Closing any running pip windows.",
            "log": if repair { "Repair started." } else { "Install started." }
        }),
    );
    stop_running_pip();

    emit(
        app,
        serde_json::json!({
            "percent": 11,
            "title": "Checking the latest release…",
            "subtitle": "github.com/glacialtech/pip",
            "log": "> fetching latest release tag"
        }),
    );
    let tag = latest_version()
        .await
        .ok_or_else(|| anyhow::anyhow!("Couldn't reach GitHub to find the latest pip release."))?;
    emit(app, serde_json::json!({ "log": format!("Latest release: v{tag}") }));

    let tmp = env::temp_dir().join(format!("pip-setup-{}", std::process::id()));
    fs::create_dir_all(&tmp)?;
    let zip = tmp.join("pip.zip");

    emit(
        app,
        serde_json::json!({
            "percent": 14,
            "title": "Downloading pip…",
            "subtitle": ASSET,
            "log": format!("> downloading {ASSET}")
        }),
    );
    download_with_progress(app, &download_url(), &zip, 14.0, 70.0).await?;

    stop_running_pip();
    let dir = install_dir();
    emit(
        app,
        serde_json::json!({
            "percent": 74,
            "title": "Installing pip…",
            "subtitle": dir.display().to_string(),
            "log": format!("Installing to {}", dir.display())
        }),
    );
    if dir.exists() {
        let _ = fs::remove_dir_all(&dir);
    }
    fs::create_dir_all(&dir)?;

    let status = quiet_command("tar")
        .args(["-xf", zip.to_str().unwrap(), "-C", dir.to_str().unwrap()])
        .status()?;
    if !status.success() {
        anyhow::bail!("Extracting the archive failed (tar exited with {status}).");
    }

    let exe = dir.join("pip.exe");
    if !exe.exists() {
        anyhow::bail!("pip.exe not found after extracting — the archive layout changed.");
    }

    emit(
        app,
        serde_json::json!({ "percent": 92, "title": "Finishing up…", "log": "Writing config and shortcut." }),
    );
    let _ = fs::write(dir.join(VERSION_MARKER), &tag);
    let ollama_present = have("ollama")
        || local_appdata()
            .join(r"Programs\Ollama\ollama.exe")
            .exists();
    write_config(ollama_present)?;
    if let Err(e) = make_shortcut(&exe) {
        emit(
            app,
            serde_json::json!({ "log": format!("(couldn't create Start Menu shortcut: {e})") }),
        );
    }

    let _ = fs::remove_dir_all(&tmp);
    emit(app, serde_json::json!({ "percent": 100 }));
    Ok(())
}

async fn do_uninstall(app: &AppHandle, remove_data: bool) -> anyhow::Result<()> {
    emit(
        app,
        serde_json::json!({
            "percent": 15,
            "title": "Stopping running pip…",
            "subtitle": "Closing active companion windows.",
            "log": "Stopping running pip processes…"
        }),
    );
    stop_running_pip();

    emit(
        app,
        serde_json::json!({ "percent": 45, "title": "Removing shortcuts & build…", "log": "Removing shortcuts and installed files…" }),
    );
    for lnk in [
        start_menu_programs().join("pip.lnk"),
        desktop_dir().join("pip.lnk"),
        desktop_dir().join("Pip.lnk"),
    ] {
        let _ = fs::remove_file(&lnk);
    }
    let dir = install_dir();
    if dir.exists() {
        let _ = fs::remove_dir_all(&dir);
    }

    if remove_data {
        emit(
            app,
            serde_json::json!({ "percent": 75, "title": "Removing saved settings & memories…", "log": "Removing %APPDATA%\\pip…" }),
        );
        let data = appdata().join("pip");
        if data.exists() {
            let _ = fs::remove_dir_all(&data);
        }
    }
    emit(app, serde_json::json!({ "percent": 100 }));
    Ok(())
}

#[tauri::command]
async fn run_action(app: AppHandle, action: String, opts: Option<Opts>) -> ActionResult {
    let opts = opts.unwrap_or_default();
    let result = match action.as_str() {
        "install" => do_install(&app, false).await,
        "repair" => do_install(&app, true).await,
        "uninstall" => do_uninstall(&app, opts.remove_data).await,
        other => Err(anyhow::anyhow!("Unknown action: {other}")),
    };
    match result {
        Ok(()) => {
            let status = build_status().await;
            let (title, subtitle) = match action.as_str() {
                "uninstall" => (
                    "pip uninstalled",
                    if opts.remove_data {
                        "Installed files, shortcuts, and app data were removed."
                    } else {
                        "Installed files and shortcuts removed (your settings were kept)."
                    },
                ),
                "repair" => ("pip repaired", "Click Open pip to launch your companion."),
                _ => ("pip installed and ready", "Click Open pip to launch your companion."),
            };
            ActionResult {
                ok: true,
                title: Some(title.into()),
                subtitle: Some(subtitle.into()),
                error: None,
                status: Some(status),
            }
        }
        Err(e) => ActionResult::err(format!("{e:#}")),
    }
}

#[tauri::command]
fn launch_app(app: AppHandle) -> ActionResult {
    let exe = installed_exe();
    if !exe.exists() {
        return ActionResult::err("pip is not installed yet.");
    }
    let _ = quiet_command(&exe).current_dir(install_dir()).spawn();
    let app2 = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(400));
        app2.exit(0);
    });
    ActionResult {
        ok: true,
        title: Some("Launching pip".into()),
        subtitle: None,
        error: None,
        status: None,
    }
}

#[tauri::command]
fn win_minimize(window: tauri::Window) {
    let _ = window.minimize();
}

#[tauri::command]
fn win_close(app: AppHandle) {
    app.exit(0);
}

#[cfg(windows)]
fn round_window_corners(app: &AppHandle) {
    use tauri::Manager;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
        DWM_WINDOW_CORNER_PREFERENCE,
    };
    if let Some(win) = app.get_webview_window("main") {
        if let Ok(hwnd) = win.hwnd() {
            let pref: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
            unsafe {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    &pref as *const _ as *const core::ffi::c_void,
                    std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
                );
            }
        }
    }
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            #[cfg(windows)]
            round_window_corners(&app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            status,
            run_action,
            launch_app,
            win_minimize,
            win_close
        ])
        .run(tauri::generate_context!())
        .expect("error while running pip bootstrapper");
}
