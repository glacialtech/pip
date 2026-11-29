//! pip bootstrapper — a tiny native installer (no PowerShell).
//!
//! Downloads the latest `Pip-windows-x64.zip` release, extracts it into
//! %LOCALAPPDATA%\Programs\Pip, records the Ollama choice in config.json,
//! drops a Start Menu shortcut, and launches pip. Download/extract use the
//! OS's own curl.exe / tar.exe (both ship with Windows 10/11), so there are
//! no TLS or C-compiler build dependencies.

use anyhow::{anyhow, Context, Result};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const REPO: &str = "rinfys/pip";
const ASSET: &str = "Pip-windows-x64.zip";

fn download_url() -> String {
    format!("https://github.com/{}/releases/latest/download/{}", REPO, ASSET)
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
fn install_dir() -> PathBuf {
    if let Ok(d) = env::var("PIP_INSTALL_DIR") {
        if !d.trim().is_empty() {
            return PathBuf::from(d);
        }
    }
    local_appdata().join("Programs").join("Pip")
}

fn have(cmd: &str) -> bool {
    Command::new("where")
        .arg(cmd)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn run(cmd: &str, args: &[&str]) -> Result<()> {
    let status = Command::new(cmd)
        .args(args)
        .status()
        .with_context(|| format!("could not run `{}` (is it on PATH?)", cmd))?;
    if !status.success() {
        return Err(anyhow!("`{}` exited with {}", cmd, status));
    }
    Ok(())
}

fn prompt_line(msg: &str) -> String {
    print!("{}", msg);
    let _ = io::stdout().flush();
    let mut s = String::new();
    let _ = io::stdin().read_line(&mut s);
    s.trim().to_string()
}

fn want_ollama() -> bool {
    if let Ok(v) = env::var("PIP_WITH_OLLAMA") {
        let v = v.to_lowercase();
        if ["1", "true", "yes", "y"].contains(&v.as_str()) {
            return true;
        }
        if ["0", "false", "no", "n"].contains(&v.as_str()) {
            return false;
        }
    }
    println!();
    println!("Choose your pip install option:");
    println!("  [1] pip without Ollama (lighter - Ollama is greyed out in Settings)");
    println!("  [2] pip with Ollama included (installs Ollama for local models)");
    prompt_line("Enter 1 or 2 [default: 1]: ") == "2"
}

fn write_config(include_ollama: bool) -> Result<()> {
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
    if !include_ollama {
        obj.insert("manageOllama".into(), serde_json::json!(false));
        let api = obj.entry("api").or_insert_with(|| serde_json::json!({}));
        if !api.is_object() {
            *api = serde_json::json!({});
        }
        let ap = api.as_object_mut().unwrap();
        let prov = ap.get("provider").and_then(|v| v.as_str()).unwrap_or("");
        if prov.is_empty() || prov == "local" {
            ap.insert("provider".into(), serde_json::json!("openai"));
        }
    } else if !obj.contains_key("manageOllama") {
        obj.insert("manageOllama".into(), serde_json::json!(false));
    }
    fs::write(&path, serde_json::to_string_pretty(&cfg)?)?;
    Ok(())
}

fn make_shortcut(exe: &Path) -> Result<()> {
    let programs = start_menu_programs();
    fs::create_dir_all(&programs)?;
    let lnk = programs.join("pip.lnk");
    let sl = mslnk::ShellLink::new(exe).map_err(|e| anyhow!("shortcut: {e}"))?;
    sl.create_lnk(&lnk).map_err(|e| anyhow!("shortcut: {e}"))?;
    Ok(())
}

fn pause() {
    let _ = prompt_line("\nPress Enter to close...");
}

fn install() -> Result<()> {
    println!("pip bootstrapper - glacial softworks");
    let include_ollama = want_ollama();

    let tmp = env::temp_dir().join(format!("pip-setup-{}", std::process::id()));
    fs::create_dir_all(&tmp)?;
    let zip = tmp.join("pip.zip");

    if include_ollama {
        let installed = have("ollama")
            || local_appdata().join(r"Programs\Ollama\ollama.exe").exists();
        if installed {
            println!("Ollama is already installed.");
        } else {
            println!("Downloading Ollama...");
            let setup = tmp.join("OllamaSetup.exe");
            run("curl", &["-fL", "-o", setup.to_str().unwrap(),
                "https://ollama.com/download/OllamaSetup.exe"])?;
            println!("Installing Ollama...");
            let _ = Command::new(&setup).args(["/VERYSILENT", "/NORESTART"]).status();
        }
    } else {
        println!("Installing pip without Ollama.");
    }

    println!("Downloading pip...");
    run("curl", &["-fL", "-o", zip.to_str().unwrap(), &download_url()])?;

    // Close any running pip before replacing files.
    let _ = Command::new("taskkill").args(["/IM", "pip.exe", "/F"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let _ = Command::new("taskkill").args(["/IM", "pip-native.exe", "/F"]).stdout(Stdio::null()).stderr(Stdio::null()).status();

    let dir = install_dir();
    if dir.exists() {
        let _ = fs::remove_dir_all(&dir);
    }
    fs::create_dir_all(&dir)?;

    println!("Installing to {}...", dir.display());
    // tar (bsdtar) on Windows 10/11 extracts .zip archives.
    run("tar", &["-xf", zip.to_str().unwrap(), "-C", dir.to_str().unwrap()])?;

    write_config(include_ollama)?;

    let exe = dir.join("pip.exe");
    if !exe.exists() {
        return Err(anyhow!("pip.exe not found after extracting - the archive layout changed"));
    }
    if let Err(e) = make_shortcut(&exe) {
        eprintln!("(couldn't create Start Menu shortcut: {e})");
    }

    let _ = fs::remove_dir_all(&tmp);

    println!("\npip installed to {}", dir.display());
    println!("Launching pip... (also in your Start Menu)");
    let _ = Command::new(&exe).current_dir(&dir).spawn();
    Ok(())
}

fn main() {
    match install() {
        Ok(()) => pause(),
        Err(e) => {
            eprintln!("\nInstall failed: {e:#}");
            pause();
            std::process::exit(1);
        }
    }
}
