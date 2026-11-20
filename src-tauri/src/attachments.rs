//! Attachments vault and artifact management.
//!
//! Port of src/main/attachments.js and artifact handlers.

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn vault_dir() -> PathBuf {
    let dir = dirs::config_dir()
        .map(|p| p.join("pip").join("attachments"))
        .unwrap_or_else(|| std::env::temp_dir().join("pip-attachments"));
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn pick_files() -> Result<Vec<String>, String> {
    #[cfg(windows)]
    {
        // Use PowerShell OpenFileDialog to ensure clean Windows picker without missing libs
        let ps_script = r#"
Add-Type -AssemblyName System.Windows.Forms
$f = New-Object System.Windows.Forms.OpenFileDialog
$f.Multiselect = $true
$f.Title = "Attach files to pip"
$f.Filter = "Documents and Images (*.txt;*.md;*.pdf;*.png;*.jpg)|*.txt;*.md;*.pdf;*.png;*.jpg|All files (*.*)|*.*"
if ($f.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
    $f.FileNames | ForEach-Object { Write-Output $_ }
}
"#;
        let output = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", ps_script])
            .output()
            .map_err(|e| format!("Dialog failed: {}", e))?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let files: Vec<String> = stdout
            .lines()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        Ok(files)
    }
    #[cfg(not(windows))]
    {
        Ok(Vec::new())
    }
}

pub fn import_files(paths: &[String], thread_id: Option<&str>) -> Result<Value, String> {
    let vault = vault_dir();
    let mut out = Vec::new();

    for p_str in paths {
        let p = Path::new(p_str);
        if !p.exists() {
            continue;
        }
        let fname = p.file_name().and_then(|v| v.to_str()).unwrap_or("file");
        let id = format!("{}_{}", crate::db::uid(), fname);
        let dst = vault.join(&id);

        if let Ok(_) = fs::copy(p, &dst) {
            let meta = fs::metadata(&dst).ok();
            let size = meta.map(|m| m.len()).unwrap_or(0);
            out.push(json!({
                "id": id,
                "name": fname,
                "path": dst.to_string_lossy(),
                "size": size,
                "threadId": thread_id,
                "createdAt": crate::db::now()
            }));
        }
    }

    Ok(Value::Array(out))
}

pub fn list_attachments() -> Result<Value, String> {
    let vault = vault_dir();
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(&vault) {
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let p = entry.path();
            let meta = fs::metadata(&p).ok();
            let size = meta.map(|m| m.len()).unwrap_or(0);
            out.push(json!({
                "id": name,
                "name": name,
                "path": p.to_string_lossy(),
                "size": size,
            }));
        }
    }
    Ok(Value::Array(out))
}

pub fn open_artifact(id_or_path: &str) -> Result<(), String> {
    let target = if Path::new(id_or_path).exists() {
        PathBuf::from(id_or_path)
    } else {
        vault_dir().join(id_or_path)
    };

    #[cfg(windows)]
    {
        let _ = Command::new("cmd")
            .args(["/c", "start", "", &target.to_string_lossy()])
            .spawn();
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("open").arg(&target).spawn();
        Ok(())
    }
}

pub fn reveal_artifact(id_or_path: &str) -> Result<(), String> {
    let target = if Path::new(id_or_path).exists() {
        PathBuf::from(id_or_path)
    } else {
        vault_dir().join(id_or_path)
    };

    #[cfg(windows)]
    {
        let _ = Command::new("explorer")
            .arg(format!("/select,{}", target.to_string_lossy()))
            .spawn();
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}
