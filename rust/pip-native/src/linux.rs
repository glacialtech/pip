#![allow(dead_code)]

use std::env;
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::process::Command;
use std::thread;
use std::time::Duration;

pub fn run() {
    let args: Vec<String> = env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("--foreground");
    match mode {
        "--foreground" => println!("{}", foreground_json()),
        "--dictate" => {
            let mut raw = String::new();
            let _ = io::stdin().read_to_string(&mut raw);
            println!("{}", dictate(&raw));
        }
        "--watch" | "--bindings" => watch_loop(),
        "--windows" => {
            for line in list_windows() {
                println!("{}", line);
            }
        }
        "--focus" => println!("{}", focus(args.get(2).map(|s| s.as_str()).unwrap_or(""))),
        "--open" => println!("{}", open_target(args.get(2).map(|s| s.as_str()).unwrap_or(""))),
        "--input" => {
            let payload = args.get(2).cloned().unwrap_or_else(|| {
                let mut buf = String::new();
                let _ = io::stdin().read_to_string(&mut buf);
                buf
            });
            println!("{}", run_input(&payload));
        }
        "--locate" => println!("{}", locate(args.get(2).map(|s| s.as_str()).unwrap_or(""))),
        "--sysinfo" => println!("{}", sysinfo_json()),
        "--vocab" => println!("{}", vocab_json()),
        "--screen-text" => println!("{}", screen_text(args.get(2).map(|s| s.as_str()).unwrap_or("")).unwrap_or_else(|| "error: screen OCR needs tesseract + a screenshot tool (maim/scrot)".into())),
        "--click-text" => println!("{}", click_text(args.get(2).map(|s| s.as_str()).unwrap_or(""), 1, "left", false).unwrap_or_else(|| "error: screen OCR needs tesseract + a screenshot tool (maim/scrot)".into())),
        "--locate-text" => println!("{}", locate_text(args.get(2).map(|s| s.as_str()).unwrap_or("")).unwrap_or_else(|| "NOTFOUND".into())),
        "--ui-list" => println!("{}", ui_unsupported()),
        "--ui-click" => println!("{}", ui_unsupported()),
        "--daemon" => run_daemon(),
        _ => println!("{}", foreground_json()),
    }
}

fn run_daemon() {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines().flatten() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let id = extract_json_i64(trimmed, "id").unwrap_or(0);
        let cmd = extract_json_string(trimmed, "cmd").unwrap_or_default();
        let response = match cmd.as_str() {
            "foreground" => format!("{{\"id\":{},\"ok\":true,\"data\":{}}}", id, foreground_json()),
            "windows" => {
                let wins: Vec<String> = list_windows().into_iter().take(28).map(|w| format!("\"{}\"", json_escape(&w))).collect();
                format!("{{\"id\":{},\"ok\":true,\"data\":[{}]}}", id, wins.join(","))
            }
            "focus" => {
                let q = extract_json_string(trimmed, "query").unwrap_or_default();
                format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&focus(&q)))
            }
            "open" => {
                let target = extract_json_string(trimmed, "target").unwrap_or_default();
                format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&open_target(&target)))
            }
            "locate" => {
                let q = extract_json_string(trimmed, "query").unwrap_or_default();
                format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&locate(&q)))
            }
            "input" => {
                let _ = run_input(trimmed);
                format!("{{\"id\":{},\"ok\":true}}", id)
            }
            "dictate" => format!("{{\"id\":{},\"ok\":true,\"data\":{}}}", id, dictate(trimmed)),
            "sysinfo" => format!("{{\"id\":{},\"ok\":true,\"data\":{}}}", id, sysinfo_json()),
            "vocab" => format!("{{\"id\":{},\"ok\":true,\"data\":{}}}", id, vocab_json()),
            "screen_text" => {
                let filter = extract_json_string(trimmed, "filter").unwrap_or_default();
                match screen_text(&filter) {
                    Some(s) => format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&s)),
                    None => format!("{{\"id\":{},\"ok\":false,\"error\":\"screen OCR unavailable on linux\"}}", id),
                }
            }
            "click_text" => {
                let text = extract_json_string(trimmed, "text").unwrap_or_default();
                let nth = extract_json_i64(trimmed, "nth").unwrap_or(1);
                let button = extract_json_string(trimmed, "button").unwrap_or_else(|| "left".to_string());
                let double = trimmed.contains("\"double\":true");
                match click_text(&text, nth, &button, double) {
                    Some(s) => format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&s)),
                    None => format!("{{\"id\":{},\"ok\":false,\"error\":\"screen OCR unavailable on linux\"}}", id),
                }
            }
            "locate_text" => {
                let q = extract_json_string(trimmed, "query").unwrap_or_default();
                match locate_text(&q) {
                    Some(s) => format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&s)),
                    None => format!("{{\"id\":{},\"ok\":false,\"error\":\"screen OCR unavailable on linux\"}}", id),
                }
            }
            "ui_list" | "ui_click" => format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&ui_unsupported())),
            _ => format!("{{\"id\":{},\"ok\":false,\"error\":\"Unknown command\"}}", id),
        };
        let _ = writeln!(stdout, "{}", response);
        let _ = stdout.flush();
    }
}

fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

fn have(program: &str) -> bool {
    Command::new("sh").arg("-c").arg(format!("command -v {} >/dev/null 2>&1", program)).status().map(|s| s.success()).unwrap_or(false)
}

fn active_window_id() -> Option<String> {
    let out = command_output("xdotool", &["getactivewindow"])?;
    let id = out.trim().to_string();
    if id.is_empty() {
        None
    } else {
        Some(id)
    }
}

fn process_for_pid(pid: &str) -> String {
    fs::read_to_string(format!("/proc/{}/comm", pid)).map(|s| s.trim().to_string()).unwrap_or_default()
}

fn foreground_json() -> String {
    let id = match active_window_id() {
        Some(id) => id,
        None => return "{\"title\":\"\",\"process\":\"\",\"pid\":0}".to_string(),
    };
    let title = command_output("xdotool", &["getwindowname", &id]).unwrap_or_default().trim().to_string();
    let pid = command_output("xdotool", &["getwindowpid", &id]).unwrap_or_default().trim().to_string();
    let process = if pid.is_empty() { String::new() } else { process_for_pid(&pid) };
    let pid_num: i64 = pid.parse().unwrap_or(0);
    format!("{{\"title\":\"{}\",\"process\":\"{}\",\"pid\":{}}}", json_escape(&title), json_escape(&process), pid_num)
}

fn list_windows() -> Vec<String> {
    let mut out = Vec::new();
    if let Some(text) = command_output("wmctrl", &["-lp"]) {
        for line in text.lines() {
            let parts: Vec<&str> = line.splitn(5, char::is_whitespace).filter(|s| !s.is_empty()).collect();
            if parts.len() < 5 {
                continue;
            }
            let pid = parts[2];
            let title = parts[4].trim();
            let process = process_for_pid(pid);
            let name = if process.is_empty() { "app".to_string() } else { process };
            if title.is_empty() {
                continue;
            }
            out.push(format!("{}: {}", name, title));
        }
    }
    out
}

fn focus(query: &str) -> String {
    let q = query.trim();
    if q.is_empty() {
        return "error: say which window to focus".to_string();
    }
    if let Some(found) = command_output("xdotool", &["search", "--name", q]) {
        if let Some(id) = found.lines().next() {
            let id = id.trim();
            if !id.is_empty() {
                let _ = Command::new("xdotool").args(["windowactivate", id]).status();
                let title = command_output("xdotool", &["getwindowname", id]).unwrap_or_default().trim().to_string();
                return format!("focused {}", if title.is_empty() { q.to_string() } else { title });
            }
        }
    }
    format!("error: no window matching '{}'", q)
}

fn open_target(target: &str) -> String {
    let t = target.trim();
    if t.is_empty() {
        return "error: say what to open".to_string();
    }
    let looks_like_uri = t.contains("://") || t.starts_with('/') || t.starts_with('~') || t.starts_with("www.");
    if looks_like_uri {
        if Command::new("xdg-open").arg(t).spawn().is_ok() {
            return format!("opened {}", t);
        }
    }
    let slug = t.to_lowercase().replace(' ', "-");
    for candidate in [slug.clone(), format!("org.{}.desktop", slug)] {
        if Command::new("gtk-launch").arg(&candidate).spawn().is_ok() {
            return format!("launched {}", t);
        }
    }
    if let Some(desktop) = find_desktop_file(t) {
        if Command::new("gtk-launch").arg(&desktop).spawn().is_ok() {
            return format!("launched {}", t);
        }
    }
    if Command::new(t).spawn().is_ok() {
        return format!("launched {}", t);
    }
    if Command::new("xdg-open").arg(t).spawn().is_ok() {
        return format!("opened {}", t);
    }
    format!("error: couldn't open '{}'", t)
}

fn desktop_dirs() -> Vec<String> {
    let mut dirs = vec!["/usr/share/applications".to_string(), "/usr/local/share/applications".to_string()];
    if let Ok(home) = env::var("HOME") {
        dirs.push(format!("{}/.local/share/applications", home));
    }
    dirs
}

fn find_desktop_file(name: &str) -> Option<String> {
    let needle = name.to_lowercase();
    for dir in desktop_dirs() {
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let contents = fs::read_to_string(&path).unwrap_or_default();
            for line in contents.lines() {
                if let Some(value) = line.strip_prefix("Name=") {
                    if value.trim().to_lowercase().contains(&needle) {
                        return path.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string());
                    }
                }
            }
        }
    }
    None
}

fn run_input(raw: &str) -> String {
    let action = extract_json_string(raw, "action").unwrap_or_default();
    let x = extract_json_i64(raw, "x").unwrap_or(0);
    let y = extract_json_i64(raw, "y").unwrap_or(0);
    match action.as_str() {
        "move" => {
            let _ = Command::new("xdotool").args(["mousemove", &x.to_string(), &y.to_string()]).status();
        }
        "click" => {
            let button = extract_json_string(raw, "button").unwrap_or_else(|| "left".to_string());
            let _ = Command::new("xdotool").args(["mousemove", &x.to_string(), &y.to_string()]).status();
            let code = match button.as_str() {
                "right" => "3",
                _ => "1",
            };
            if button == "double" {
                let _ = Command::new("xdotool").args(["click", "--repeat", "2", code]).status();
            } else {
                let _ = Command::new("xdotool").args(["click", code]).status();
            }
        }
        "scroll" => {
            let delta = extract_json_i64(raw, "delta").unwrap_or(-3);
            let _ = Command::new("xdotool").args(["mousemove", &x.to_string(), &y.to_string()]).status();
            let code = if delta < 0 { "5" } else { "4" };
            let times = delta.unsigned_abs().min(20).to_string();
            let _ = Command::new("xdotool").args(["click", "--repeat", &times, code]).status();
        }
        "type" => {
            let text = extract_json_string(raw, "text").unwrap_or_default();
            let _ = Command::new("xdotool").args(["type", "--clearmodifiers", "--", &text]).status();
        }
        "key" => {
            let key = extract_json_string(raw, "key").unwrap_or_default();
            let combo = translate_key(&key);
            let _ = Command::new("xdotool").args(["key", "--clearmodifiers", &combo]).status();
        }
        _ => {}
    }
    "{\"ok\":true}".to_string()
}

fn translate_key(key: &str) -> String {
    key.split('+')
        .map(|part| match part.to_lowercase().as_str() {
            "ctrl" | "control" => "ctrl".to_string(),
            "alt" => "alt".to_string(),
            "shift" => "shift".to_string(),
            "win" | "super" | "meta" => "super".to_string(),
            "esc" | "escape" => "Escape".to_string(),
            "enter" | "return" => "Return".to_string(),
            "tab" => "Tab".to_string(),
            "space" => "space".to_string(),
            "backspace" => "BackSpace".to_string(),
            "delete" | "del" => "Delete".to_string(),
            "up" => "Up".to_string(),
            "down" => "Down".to_string(),
            "left" => "Left".to_string(),
            "right" => "Right".to_string(),
            "home" => "Home".to_string(),
            "end" => "End".to_string(),
            "pageup" | "pgup" => "Prior".to_string(),
            "pagedown" | "pgdn" => "Next".to_string(),
            other => other.to_string(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

fn dictate(raw: &str) -> String {
    let text = extract_json_string(raw, "text").unwrap_or_default();
    if text.is_empty() {
        return "{\"ok\":false,\"message\":\"nothing to type\"}".to_string();
    }
    let status = Command::new("xdotool").args(["type", "--clearmodifiers", "--", &text]).status();
    match status {
        Ok(s) if s.success() => format!("{{\"ok\":true,\"characters\":{}}}", text.chars().count()),
        _ => "{\"ok\":false,\"message\":\"xdotool not available\",\"error\":\"xdotool\"}".to_string(),
    }
}

fn locate(query: &str) -> String {
    let q = query.trim();
    if q.is_empty() {
        return "NOTFOUND".to_string();
    }
    if let Some(found) = command_output("xdotool", &["search", "--name", q]) {
        if let Some(id) = found.lines().next() {
            let id = id.trim();
            if let Some(geo) = command_output("xdotool", &["getwindowgeometry", "--shell", id]) {
                let mut gx = 0i64;
                let mut gy = 0i64;
                let mut gw = 0i64;
                let mut gh = 0i64;
                for line in geo.lines() {
                    if let Some(v) = line.strip_prefix("X=") {
                        gx = v.trim().parse().unwrap_or(0);
                    } else if let Some(v) = line.strip_prefix("Y=") {
                        gy = v.trim().parse().unwrap_or(0);
                    } else if let Some(v) = line.strip_prefix("WIDTH=") {
                        gw = v.trim().parse().unwrap_or(0);
                    } else if let Some(v) = line.strip_prefix("HEIGHT=") {
                        gh = v.trim().parse().unwrap_or(0);
                    }
                }
                let (sw, sh) = display_geometry();
                let cx = (gx + gw / 2) as f64 / sw as f64;
                let cy = (gy + gh / 2) as f64 / sh as f64;
                return format!("{:.4} {:.4}", cx, cy);
            }
        }
    }
    "NOTFOUND".to_string()
}

fn sysinfo_json() -> String {
    let meminfo = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let read_kb = |key: &str| -> f64 {
        for line in meminfo.lines() {
            if let Some(rest) = line.strip_prefix(key) {
                let n: f64 = rest.trim().trim_end_matches(" kB").trim().parse().unwrap_or(0.0);
                return n;
            }
        }
        0.0
    };
    let total = read_kb("MemTotal:") / 1_048_576.0;
    let avail = read_kb("MemAvailable:") / 1_048_576.0;
    let gpu = command_output("sh", &["-c", "lspci 2>/dev/null | grep -i 'vga\\|3d\\|display' | head -n1 | cut -d: -f3"])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string());
    format!("{{\"gpu\":\"{}\",\"totalRamGb\":{:.1},\"freeRamGb\":{:.1}}}", json_escape(&gpu), total, avail)
}

fn vocab_json() -> String {
    let mut installed: Vec<String> = Vec::new();
    for dir in desktop_dirs() {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                    continue;
                }
                let contents = fs::read_to_string(&path).unwrap_or_default();
                let no_display = contents.lines().any(|l| l.trim() == "NoDisplay=true");
                if no_display {
                    continue;
                }
                for line in contents.lines() {
                    if let Some(value) = line.strip_prefix("Name=") {
                        let name = value.trim();
                        if !name.is_empty() && name.len() <= 32 {
                            installed.push(name.to_string());
                        }
                        break;
                    }
                }
            }
        }
    }
    installed.sort();
    installed.dedup();
    let open: Vec<String> = list_windows()
        .into_iter()
        .filter_map(|w| w.split(':').next().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .collect();
    let inst_json: Vec<String> = installed.iter().take(200).map(|s| format!("\"{}\"", json_escape(s))).collect();
    let open_json: Vec<String> = open.iter().take(40).map(|s| format!("\"{}\"", json_escape(s))).collect();
    format!("{{\"installedApps\":[{}],\"openApps\":[{}]}}", inst_json.join(","), open_json.join(","))
}

fn ui_unsupported() -> String {
    "error: UI element control isn't available on Linux yet - use screen_text to read the screen and click_text to click.".to_string()
}

fn watch_loop() {
    println!("{{\"phase\":\"ready\"}}");
    let _ = io::stdout().flush();
    loop {
        thread::sleep(Duration::from_millis(500));
    }
}

fn display_geometry() -> (i64, i64) {
    if let Some(out) = command_output("xdotool", &["getdisplaygeometry"]) {
        let parts: Vec<i64> = out.split_whitespace().filter_map(|s| s.parse().ok()).collect();
        if parts.len() == 2 && parts[0] > 0 && parts[1] > 0 {
            return (parts[0], parts[1]);
        }
    }
    (1920, 1080)
}

struct OcrWord {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    text: String,
}

struct OcrLine {
    text: String,
    words: Vec<OcrWord>,
}

fn capture_and_read() -> Option<(Vec<OcrLine>, i64, i64)> {
    if !have("tesseract") {
        return None;
    }
    let shot = "/tmp/pip-ocr.png";
    let captured = if have("maim") {
        Command::new("maim").args(["-u", shot]).status().map(|s| s.success()).unwrap_or(false)
    } else if have("scrot") {
        Command::new("scrot").args(["-o", shot]).status().map(|s| s.success()).unwrap_or(false)
    } else if have("import") {
        Command::new("import").args(["-window", "root", shot]).status().map(|s| s.success()).unwrap_or(false)
    } else {
        false
    };
    if !captured {
        return None;
    }
    let tsv = command_output("tesseract", &[shot, "stdout", "--psm", "11", "tsv"])?;
    let _ = fs::remove_file(shot);
    let (w, h) = display_geometry();
    Some((parse_tsv(&tsv), w, h))
}

fn parse_tsv(tsv: &str) -> Vec<OcrLine> {
    let mut lines: Vec<OcrLine> = Vec::new();
    let mut current_key = (String::new(), String::new(), String::new());
    for row in tsv.lines().skip(1) {
        let cols: Vec<&str> = row.split('\t').collect();
        if cols.len() < 12 || cols[0] != "5" {
            continue;
        }
        let text = cols[11].trim();
        if text.is_empty() {
            continue;
        }
        let left: f64 = cols[6].parse().unwrap_or(0.0);
        let top: f64 = cols[7].parse().unwrap_or(0.0);
        let width: f64 = cols[8].parse().unwrap_or(0.0);
        let height: f64 = cols[9].parse().unwrap_or(0.0);
        let key = (cols[2].to_string(), cols[3].to_string(), cols[4].to_string());
        let word = OcrWord { x: left, y: top, w: width, h: height, text: text.to_string() };
        if key != current_key || lines.is_empty() {
            current_key = key;
            lines.push(OcrLine { text: text.to_string(), words: vec![word] });
        } else {
            let line = lines.last_mut().unwrap();
            line.text.push(' ');
            line.text.push_str(text);
            line.words.push(word);
        }
    }
    lines
}

fn box_center(words: &[OcrWord]) -> (f64, f64) {
    let (mut x1, mut y1, mut x2, mut y2) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut any = false;
    for w in words {
        any = true;
        x1 = x1.min(w.x);
        y1 = y1.min(w.y);
        x2 = x2.max(w.x + w.w);
        y2 = y2.max(w.y + w.h);
    }
    if !any {
        return (0.0, 0.0);
    }
    ((x1 + x2) / 2.0, (y1 + y2) / 2.0)
}

fn clean_word(s: &str) -> String {
    s.to_lowercase().trim_matches(|c: char| ".,:;!?()[]{}\"'\u{2026}".contains(c)).to_string()
}

fn word_boundary_contains(hay: &str, q: &str) -> bool {
    if q.is_empty() {
        return false;
    }
    let bytes = hay.as_bytes();
    let mut start = 0usize;
    while let Some(rel) = hay[start..].find(q) {
        let pos = start + rel;
        if pos == 0 || !bytes[pos - 1].is_ascii_alphanumeric() {
            return true;
        }
        start = pos + 1;
        if start >= hay.len() {
            break;
        }
    }
    false
}

fn score_phrase(joined: &str, q: &str) -> i32 {
    if joined == q {
        0
    } else if joined.starts_with(q) || (q.starts_with(joined) && joined.len() >= 3.max(q.len().saturating_sub(2))) {
        1
    } else if word_boundary_contains(joined, q) {
        2
    } else {
        9
    }
}

struct Hit {
    s: i32,
    x: f64,
    y: f64,
    t: String,
}

fn find_hits(lines: &[OcrLine], q: &str) -> Vec<Hit> {
    let qw: Vec<&str> = q.split_whitespace().collect();
    let m = qw.len();
    let mut hits = Vec::new();
    if m == 0 {
        return hits;
    }
    for l in lines {
        let ws = &l.words;
        if ws.len() < m {
            continue;
        }
        for i in 0..=(ws.len() - m) {
            let joined = (0..m).map(|k| clean_word(&ws[i + k].text)).collect::<Vec<_>>().join(" ");
            let s = score_phrase(&joined, q);
            if s < 9 {
                let (mut x1, mut y1, mut x2, mut y2) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
                for k in 0..m {
                    let w = &ws[i + k];
                    x1 = x1.min(w.x);
                    y1 = y1.min(w.y);
                    x2 = x2.max(w.x + w.w);
                    y2 = y2.max(w.y + w.h);
                }
                if x2 > x1 && y2 > y1 {
                    hits.push(Hit { s, x: (x1 + x2) / 2.0, y: (y1 + y2) / 2.0, t: l.text.clone() });
                }
            }
        }
    }
    hits
}

fn sort_hits(hits: &mut [Hit]) {
    hits.sort_by(|a, b| {
        a.s.cmp(&b.s)
            .then(a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal))
            .then(a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
    });
}

fn screen_text(filter: &str) -> Option<String> {
    let (lines, w, h) = capture_and_read()?;
    let f = filter.to_lowercase();
    let mut out: Vec<String> = Vec::new();
    for l in &lines {
        if !f.is_empty() && !l.text.to_lowercase().contains(&f) {
            continue;
        }
        let (cx, cy) = box_center(&l.words);
        let txt: String = l.text.chars().take(90).collect();
        out.push(format!("{} @ ({:.3}, {:.3})", txt, cx / w as f64, cy / h as f64));
        if out.len() >= 120 {
            break;
        }
    }
    let mut s = format!("{} text lines on screen", out.len());
    for line in out {
        s.push('\n');
        s.push_str(&line);
    }
    Some(s)
}

fn locate_text(query: &str) -> Option<String> {
    let q = query.trim().to_lowercase();
    if q.split_whitespace().count() == 0 {
        return Some("NOTFOUND".to_string());
    }
    let (lines, w, h) = capture_and_read()?;
    let mut hits = find_hits(&lines, &q);
    if hits.is_empty() {
        return Some("NOTFOUND".to_string());
    }
    sort_hits(&mut hits);
    let hit = &hits[0];
    Some(format!("{:.4} {:.4}", hit.x / w as f64, hit.y / h as f64))
}

fn click_text(text: &str, nth: i64, button: &str, double: bool) -> Option<String> {
    let q = text.trim().to_lowercase();
    let (lines, w, h) = capture_and_read()?;
    let mut hits = find_hits(&lines, &q);
    if hits.is_empty() {
        return Some(format!("error: '{}' isn't visible on screen right now. Use screen_text to see what's there.", q));
    }
    sort_hits(&mut hits);
    let best = hits[0].s;
    let pool: Vec<&Hit> = hits.iter().filter(|h| h.s == best).collect();
    let n = (nth.max(1) as usize).min(pool.len());
    let hit = pool[n - 1];
    let _ = Command::new("xdotool").args(["mousemove", &(hit.x.round() as i64).to_string(), &(hit.y.round() as i64).to_string()]).status();
    let code = if button == "right" { "3" } else { "1" };
    if double {
        let _ = Command::new("xdotool").args(["click", "--repeat", "2", code]).status();
    } else {
        let _ = Command::new("xdotool").args(["click", code]).status();
    }
    let kind = ["exact", "starts with", "contains"][hit.s.min(2) as usize];
    let mut msg = format!("clicked '{}' ({} match) at ({:.3}, {:.3})", hit.t, kind, hit.x / w as f64, hit.y / h as f64);
    if pool.len() > 1 {
        msg.push_str(&format!(" - {} equally good matches, used #{} (top to bottom)", pool.len(), n));
    }
    Some(msg)
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn extract_json_string(raw: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let start = raw.find(&needle)? + needle.len();
    let rest = &raw[start..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    if !after.starts_with('"') {
        return None;
    }
    let body = &after[1..];
    let mut result = String::new();
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n') => result.push('\n'),
                Some('r') => result.push('\r'),
                Some('t') => result.push('\t'),
                Some('"') => result.push('"'),
                Some('\\') => result.push('\\'),
                Some('/') => result.push('/'),
                Some(other) => result.push(other),
                None => break,
            },
            '"' => return Some(result),
            c => result.push(c),
        }
    }
    Some(result)
}

fn extract_json_i64(raw: &str, key: &str) -> Option<i64> {
    let needle = format!("\"{}\"", key);
    let start = raw.find(&needle)? + needle.len();
    let rest = &raw[start..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    let end = after.find(|c: char| !c.is_ascii_digit() && c != '-').unwrap_or(after.len());
    after[..end].parse().ok()
}
