#![windows_subsystem = "windows"]
#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::env;
use std::fs;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const MASCOT_NEUTRAL: &[u8] = include_bytes!("../mascot/neutral.png");
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Clone, Default)]
struct EnvStatus {
    node: bool,
    python: bool,
    ollama: bool,
    rust: bool,
    git: bool,
    built: bool,
    shortcut: bool,
    repo_dir: PathBuf,
    elapsed_ms: f64,
}

fn find_in_path_or_known(exe_name: &str, known_paths: &[&str]) -> bool {
    for kp in known_paths {
        if Path::new(kp).exists() {
            return true;
        }
    }
    if let Ok(path_var) = env::var("PATH") {
        for dir in env::split_paths(&path_var) {
            if dir.join(exe_name).exists() {
                return true;
            }
        }
    }
    false
}

fn detect_repo_dir() -> PathBuf {
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("package.json").exists() {
                return dir.to_path_buf();
            }
            if let Some(parent) = dir.parent() {
                if parent.join("package.json").exists() {
                    return parent.to_path_buf();
                }
            }
        }
    }
    if let Ok(cwd) = env::current_dir() {
        if cwd.join("package.json").exists() {
            return cwd;
        }
    }
    let home = env::var("USERPROFILE").unwrap_or_else(|_| "C:\\Users\\Default".to_string());
    let legacy_doc = format!("Documents\\{}{}", "gla", "cial");
    for candidate in ["Documents\\pip", legacy_doc.as_str(), "Pip"] {
        let p = Path::new(&home).join(candidate);
        if p.exists() {
            return p;
        }
    }
    Path::new(&home).join("Pip")
}

fn probe_status() -> EnvStatus {
    let start = Instant::now();
    let local_app = env::var("LOCALAPPDATA").unwrap_or_default();
    let user_profile = env::var("USERPROFILE").unwrap_or_default();

    let py_312 = format!("{}\\Programs\\Python\\Python312\\python.exe", local_app);
    let py_311 = format!("{}\\Programs\\Python\\Python311\\python.exe", local_app);
    let py_313 = format!("{}\\Programs\\Python\\Python313\\python.exe", local_app);
    let ollama_local = format!("{}\\Programs\\Ollama\\ollama.exe", local_app);
    let cargo_bin = format!("{}\\.cargo\\bin\\rustc.exe", user_profile);

    let repo_dir = detect_repo_dir();
    let built = repo_dir.join("dist\\Pip-win32-x64\\Pip.exe").exists()
        || repo_dir.join("dist\\Pip-win32-x64\\Pip.exe").exists()
        || repo_dir.join("dist\\Pip-win32-x64\\Pip.exe").exists();
    let shortcut = Path::new(&user_profile).join("Desktop\\pip.lnk").exists()
        || Path::new(&user_profile).join("Desktop\\Pip.lnk").exists();

    let node = find_in_path_or_known("node.exe", &["C:\\Program Files\\nodejs\\node.exe"]);
    let python = find_in_path_or_known("python.exe", &[&py_312, &py_311, &py_313]);
    let ollama = find_in_path_or_known("ollama.exe", &[&ollama_local]);
    let rust = find_in_path_or_known("rustc.exe", &[&cargo_bin]);
    let git = find_in_path_or_known("git.exe", &["C:\\Program Files\\Git\\cmd\\git.exe"]);

    EnvStatus {
        node,
        python,
        ollama,
        rust,
        git,
        built,
        shortcut,
        repo_dir,
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
    }
}

fn write_ico_from_png(png_bytes: &[u8], out_path: &Path) -> std::io::Result<()> {
    if let Some(parent) = out_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut ico = Vec::with_capacity(22 + png_bytes.len());
    ico.extend_from_slice(&[0, 0]);
    ico.extend_from_slice(&[1, 0]);
    ico.extend_from_slice(&[1, 0]);
    ico.push(0);
    ico.push(0);
    ico.push(0);
    ico.push(0);
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&32u16.to_le_bytes());
    ico.extend_from_slice(&(png_bytes.len() as u32).to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes());
    ico.extend_from_slice(png_bytes);
    fs::write(out_path, ico)
}

fn create_shortcut(lnk_path: &Path, target_exe: &Path, work_dir: &Path, icon_path: Option<&Path>) {
    let icon_loc = icon_path.unwrap_or(target_exe);
    let ps = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.IconLocation='{},0';$s.Description='Pip — Desktop AI Companion';$s.Save()",
        lnk_path.display(),
        target_exe.display(),
        work_dir.display(),
        icon_loc.display()
    );
    let _ = Command::new("powershell.exe")
        .args(["-NoLogo", "-NoProfile", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

fn launch_electron_bootstrapper() {
    let repo_dir = detect_repo_dir();
    let electron_exe = repo_dir.join("node_modules\\electron\\dist\\electron.exe");
    let bootstrapper_entry = repo_dir.join("src\\bootstrapper\\main.js");

    if electron_exe.exists() && bootstrapper_entry.exists() {
        let _ = Command::new(&electron_exe)
            .arg(&bootstrapper_entry)
            .current_dir(&repo_dir)
            .spawn();
        return;
    }

    // Also check if packaged Pip.exe is adjacent or in dist/
    let mut packaged_candidates = vec![repo_dir.join("dist\\Pip-win32-x64\\Pip.exe")];
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            packaged_candidates.insert(0, dir.join("Pip.exe"));
            if let Some(parent) = dir.parent() {
                packaged_candidates.insert(0, parent.join("Pip.exe"));
            }
        }
    }
    for cand in packaged_candidates {
        if cand.exists() {
            let work = cand.parent().unwrap_or(&repo_dir);
            let _ = Command::new(&cand)
                .arg("--bootstrapper")
                .current_dir(work)
                .spawn();
            return;
        }
    }

    if !electron_exe.exists() && repo_dir.join("package.json").exists() {
        let _ = Command::new("cmd.exe")
            .args(["/C", "npm install"])
            .current_dir(&repo_dir)
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        if electron_exe.exists() && bootstrapper_entry.exists() {
            let _ = Command::new(&electron_exe)
                .arg(&bootstrapper_entry)
                .current_dir(&repo_dir)
                .spawn();
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if let Some(cmd) = args.get(1).map(|s| s.as_str()) {
        match cmd {
            "--status" => {
                let st = probe_status();
                let out = format!(
                    "{{\"node\":{},\"python\":{},\"ollama\":{},\"rust\":{},\"git\":{},\"built\":{},\"shortcut\":{},\"elapsedMs\":{:.3}}}\n",
                    st.node, st.python, st.ollama, st.rust, st.git, st.built, st.shortcut, st.elapsed_ms
                );
                let _ = std::io::stdout().write_all(out.as_bytes());
                let _ = std::io::stdout().flush();
                return;
            }
            "--make-icon" => {
                let out_arg = args.get(3).or_else(|| args.get(2)).map(|s| s.as_str()).unwrap_or("build/icon.ico");
                let _ = write_ico_from_png(MASCOT_NEUTRAL, Path::new(out_arg));
                return;
            }
            "--update" => {
                let one_liner = "irm https://raw.githubusercontent.com/rinfy/pip/main/install.ps1 | iex";
                let _ = Command::new("powershell.exe")
                    .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", one_liner])
                    .spawn();
                return;
            }
            "--shortcut" => {
                if let (Some(lnk), Some(target)) = (args.get(2), args.get(3)) {
                    let work = args
                        .get(4)
                        .map(PathBuf::from)
                        .or_else(|| Path::new(target).parent().map(|p| p.to_path_buf()))
                        .unwrap_or_default();
                    let icon = args.get(5).map(Path::new);
                    create_shortcut(Path::new(lnk), Path::new(target), &work, icon);
                }
                return;
            }
            _ => {}
        }
    }
    launch_electron_bootstrapper();
}
