//! App awareness: know what is already running before launching anything, bring an
//! existing (or tray-hidden) window back instead of relaunching, and drive Discord's
//! desktop client with its real keyboard model (quick switcher, composer, shortcuts).

use serde_json::{json, Value};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Win {
    pub hwnd: isize,
    pub process: String,
    pub title: String,
    pub visible: bool,
}

/// Process-name aliases for apps people ask for by their everyday name.
fn process_aliases(target: &str) -> Vec<&'static str> {
    let t = target
        .trim()
        .to_lowercase()
        .replace(" app", "")
        .replace("microsoft ", "")
        .replace("ms ", "");
    match t.trim() {
        "discord" => vec!["discord", "discordptb", "discordcanary"],
        "spotify" => vec!["spotify"],
        "word" | "winword" => vec!["winword"],
        "excel" => vec!["excel"],
        "powerpoint" | "power point" | "ppt" => vec!["powerpnt"],
        "outlook" => vec!["outlook", "olk"],
        "onenote" | "one note" => vec!["onenote"],
        "teams" => vec!["ms-teams", "teams"],
        "chrome" | "google chrome" => vec!["chrome"],
        "edge" => vec!["msedge"],
        "firefox" => vec!["firefox"],
        "brave" => vec!["brave"],
        "opera" | "opera gx" => vec!["opera"],
        "vscode" | "vs code" | "visual studio code" | "code" => vec!["code"],
        "cursor" => vec!["cursor"],
        "slack" => vec!["slack"],
        "whatsapp" => vec!["whatsapp", "whatsapp.root"],
        "telegram" => vec!["telegram"],
        "steam" => vec!["steamwebhelper", "steam"],
        "obs" | "obs studio" => vec!["obs64"],
        "zoom" => vec!["zoom"],
        "notion" => vec!["notion"],
        "obsidian" => vec!["obsidian"],
        "figma" => vec!["figma"],
        "photoshop" => vec!["photoshop"],
        "premiere" | "premiere pro" => vec!["adobe premiere pro"],
        "vlc" => vec!["vlc"],
        "epic" | "epic games" => vec!["epicgameslauncher"],
        "signal" => vec!["signal"],
        "postman" => vec!["postman"],
        _ => vec![],
    }
}

/// Whether this is the name of an app pip knows.
pub fn is_known(target: &str) -> bool {
    !process_aliases(target).is_empty()
}

/// Whether the Start menu has a shortcut with this name, also with a version behind it.
pub fn in_start_menu(target: &str) -> bool {
    let wanted = target.trim().to_lowercase();
    if wanted.is_empty() {
        return false;
    }
    let mut folders: Vec<std::path::PathBuf> = ["ProgramData", "APPDATA"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|base| std::path::Path::new(&base).join("Microsoft\\Windows\\Start Menu\\Programs"))
        .collect();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk") || e.eq_ignore_ascii_case("url"))
                && path.file_stem().is_some_and(|s| is_shortcut_name(&s.to_string_lossy().to_lowercase(), &wanted))
            {
                return true;
            }
        }
    }
    false
}

fn is_shortcut_name(name: &str, wanted: &str) -> bool {
    name.strip_prefix(wanted)
        .is_some_and(|rest| rest.is_empty() || rest.strip_prefix(' ').is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit() || c == '(')))
}

/// Apps where "open" must keep its own launch behavior (always running, or have
/// special new-document logic) and must never be short-circuited by a focus.
fn never_shortcut(target: &str) -> bool {
    let t = target.trim().to_lowercase();
    t.starts_with("http://")
        || t.starts_with("https://")
        || t.starts_with("ms-")
        || t.contains('\\')
        || t.contains('/')
        || ["notepad", "explorer", "file explorer", "settings", "calculator", "calc", "task manager"]
            .iter()
            .any(|x| t == *x || t.ends_with(&format!("{}.exe", x)))
}

fn friendly(process: &str, title: &str) -> Option<String> {
    let p = process.to_lowercase();
    let name = match p.as_str() {
        "winword" => "Word",
        "excel" => "Excel",
        "powerpnt" => "PowerPoint",
        "outlook" | "olk" => "Outlook",
        "onenote" => "OneNote",
        "ms-teams" | "teams" => "Teams",
        "msedge" => "Edge",
        "chrome" => "Chrome",
        "firefox" => "Firefox",
        "code" => "VS Code",
        "discord" | "discordptb" | "discordcanary" => "Discord",
        "spotify" => "Spotify",
        "explorer" => "File Explorer",
        "systemsettings" => "Settings",
        "steamwebhelper" | "steam" => "Steam",
        "obs64" => "OBS",
        "windowsterminal" => "Terminal",
        // UWP host: the app name is the last " - " segment (earlier ones can be document names).
        "applicationframehost" => return Some(title.rsplit(" - ").next().unwrap_or("").chars().take(30).collect()),
        "textinputhost" | "shellexperiencehost" | "searchhost" | "startmenuexperiencehost"
        | "lockapp" | "nvidia overlay" | "msedgewebview2" | "pip" | "pip-native" | "electron"
        | "shellhost" | "widgets" | "gamebar" => return None,
        _ => return Some(process.to_string()),
    };
    Some(name.to_string())
}

#[cfg(windows)]
mod sys {
    use super::Win;
    use std::collections::HashMap;
    use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, ShowWindow, GWL_EXSTYLE, GWL_STYLE,
        GW_OWNER, SW_RESTORE, SW_SHOW, WS_CAPTION, WS_EX_TOOLWINDOW,
    };

    pub fn process_names() -> HashMap<u32, String> {
        let mut map = HashMap::new();
        unsafe {
            let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return map;
            };
            let mut e = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            if Process32FirstW(snap, &mut e).is_ok() {
                loop {
                    let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                    let name = String::from_utf16_lossy(&e.szExeFile[..len]);
                    let name = name.strip_suffix(".exe").or_else(|| name.strip_suffix(".EXE")).unwrap_or(&name).to_string();
                    map.insert(e.th32ProcessID, name);
                    if Process32NextW(snap, &mut e).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }
        map
    }

    struct Ctx {
        names: HashMap<u32, String>,
        out: Vec<Win>,
    }

    unsafe extern "system" fn each(hwnd: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp.0 as *mut Ctx);
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return BOOL(1);
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if ex & WS_EX_TOOLWINDOW.0 != 0 {
            return BOOL(1);
        }
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        if style & WS_CAPTION.0 != WS_CAPTION.0 {
            return BOOL(1);
        }
        if GetWindow(hwnd, GW_OWNER).map(|h| !h.0.is_null()).unwrap_or(false) {
            return BOOL(1);
        }
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(hwnd, &mut buf);
        let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let process = ctx.names.get(&pid).cloned().unwrap_or_default();
        ctx.out.push(Win {
            hwnd: hwnd.0 as isize,
            process,
            title,
            visible: IsWindowVisible(hwnd).as_bool(),
        });
        BOOL(1)
    }

    pub fn top_windows() -> (Vec<Win>, HashMap<u32, String>) {
        let mut ctx = Ctx { names: process_names(), out: Vec::new() };
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&mut ctx as *mut Ctx as isize));
        }
        (ctx.out, ctx.names)
    }

    pub fn reveal(hwnd: isize) -> bool {
        let h = HWND(hwnd as *mut core::ffi::c_void);
        unsafe {
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            } else {
                let _ = ShowWindow(h, SW_SHOW);
            }
            IsWindowVisible(h).as_bool()
        }
    }
}

#[cfg(not(windows))]
mod sys {
    use super::Win;
    use std::collections::HashMap;
    pub fn top_windows() -> (Vec<Win>, HashMap<u32, String>) {
        (Vec::new(), HashMap::new())
    }
    pub fn reveal(_hwnd: isize) -> bool {
        false
    }
}

fn matches(win: &Win, aliases: &[&str], target_l: &str) -> bool {
    let p = win.process.to_lowercase();
    if !aliases.is_empty() {
        return aliases.iter().any(|a| p == *a);
    }
    let squashed = target_l.replace(' ', "");
    !squashed.is_empty() && (p == squashed || p == format!("{}64", squashed))
}

/// If the requested app is already running, bring its window forward (restoring it from
/// the tray when hidden) and return a description. None means "not running, launch it".
pub fn focus_if_running(target: &str) -> Option<String> {
    if never_shortcut(target) {
        return None;
    }
    let target_l = target.trim().to_lowercase();
    let aliases = process_aliases(&target_l);
    let (wins, _) = sys::top_windows();
    let mut cands: Vec<&Win> = wins.iter().filter(|w| matches(w, &aliases, &target_l)).collect();
    if cands.is_empty() {
        // Not running, or a pure tray icon with no window at all, relaunching is how the
        // app's own single-instance handler re-shows it, so let the caller launch.
        return None;
    }
    cands.sort_by_key(|w| !w.visible);
    let win = cands[0].clone();
    if !win.visible {
        sys::reveal(win.hwnd);
        std::thread::sleep(Duration::from_millis(250));
    }
    let f = crate::desktop::focus_window(&win.title);
    let how = if win.visible { "was already open" } else { "was running in the background" };
    if f.starts_with("error:") {
        Some(format!("{} {}, window \"{}\" (couldn't pull it to the front: {})", target, how, win.title, f))
    } else {
        Some(format!("{} {}, switched to it instead of relaunching (\"{}\")", target, how, win.title))
    }
}

/// Lowercased process name of the foreground window ("" if unknown).
fn foreground_process(names: Option<&std::collections::HashMap<u32, String>>) -> String {
    let fg = crate::desktop::get_foreground_info();
    let p = fg.get("process").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
    if !p.is_empty() {
        return p.trim_end_matches(".exe").to_string();
    }
    let pid = fg.get("pid").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
    let owned;
    let map = match names {
        Some(m) => m,
        None => {
            owned = sys::top_windows().1;
            &owned
        }
    };
    map.get(&pid).map(|s| s.to_lowercase()).unwrap_or_default()
}

/// One line for the system prompt: which apps have windows open right now.
pub fn open_apps_line() -> String {
    let (wins, names) = sys::top_windows();
    let fg_proc = foreground_process(Some(&names));
    let mut seen: Vec<String> = Vec::new();
    let mut front = String::new();
    for w in wins.iter().filter(|w| w.visible) {
        if let Some(name) = friendly(&w.process, &w.title) {
            if name.trim().is_empty() {
                continue;
            }
            if !fg_proc.is_empty() && w.process.to_lowercase() == fg_proc && front.is_empty() {
                front = name.clone();
            }
            if !seen.contains(&name) {
                seen.push(name);
            }
        }
        if seen.len() >= 18 {
            break;
        }
    }
    if seen.is_empty() {
        return String::new();
    }
    format!(
        "\n\n[Apps with windows open right now: {}{}. These are ALREADY RUNNING, use `focus` (or the app's own tool) to switch to them; `open` on one of them just switches to it, it never relaunches.]",
        seen.join(", "),
        if front.is_empty() { String::new() } else { format!(" (front: {})", front) }
    )
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn detect_live() {
        let (wins, _) = super::sys::top_windows();
        for w in wins.iter().filter(|w| super::matches(w, &super::process_aliases("discord"), "discord")) {
            println!("discord window: visible={} process={} title_len={}", w.visible, w.process, w.title.len());
        }
        println!("apps line: {}", super::open_apps_line());
        println!("never_shortcut(notepad)={} never_shortcut(https://x)={}", super::never_shortcut("notepad"), super::never_shortcut("https://x"));
    }
}

// ───────────────────────────── Discord ─────────────────────────────

fn sleep(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

fn ensure_discord() -> Result<String, String> {
    if let Some(s) = focus_if_running("discord") {
        sleep(250);
        return Ok(s);
    }
    let out = crate::desktop::open_target("Discord");
    if out.starts_with("error:") {
        return Err(out);
    }
    for _ in 0..30 {
        sleep(500);
        if let Some(s) = focus_if_running("discord") {
            sleep(1500);
            return Ok(format!("launched Discord ({})", s));
        }
    }
    Err("error: Discord didn't open a window in time, it may be updating; try again in a moment".into())
}

fn discord_front() -> bool {
    foreground_process(None).starts_with("discord")
}

/// Jump to a DM / channel / server with Discord's quick switcher (Ctrl+K).
/// Prefixes: `@` user, `#` text channel, `!` voice channel, `*` server. No prefix searches all.
fn discord_goto(to: &str, kind: &str) -> Result<String, String> {
    let to = to.trim();
    let prefix = match kind.to_lowercase().as_str() {
        "dm" | "user" | "person" | "friend" => "@",
        "channel" | "text" => "#",
        "voice" => "!",
        "server" | "guild" => "*",
        _ => "",
    };
    let query = if to.starts_with(['@', '#', '!', '*']) {
        to.to_string()
    } else {
        format!("{}{}", prefix, to)
    };
    crate::desktop::tap_key("ctrl+k")?;
    sleep(350);
    crate::desktop::type_text(&query)?;
    sleep(900);
    crate::desktop::tap_key("enter")?;
    sleep(900);
    let fg = crate::desktop::get_foreground_info();
    let title = fg.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
    Ok(format!("switched Discord to \"{}\" (window now: {})", query, title))
}

/// Type into the focused composer; newlines become Shift+Enter so they don't send early.
fn discord_compose(message: &str) -> Result<(), String> {
    let norm = message.replace("\r\n", "\n");
    let lines: Vec<&str> = norm.split('\n').collect();
    for (i, line) in lines.iter().enumerate() {
        if !line.is_empty() {
            crate::desktop::type_text(line)?;
        }
        if i + 1 < lines.len() {
            crate::desktop::tap_key("shift+enter")?;
            sleep(40);
        }
    }
    Ok(())
}

fn discord_read() -> String {
    let ui = crate::desktop::ui_list_for("", "Discord");
    if !ui.starts_with("error:") && ui.len() > 200 {
        return format!("Visible Discord UI (messages appear as list items, newest last):\n{}", ui);
    }
    let ocr = crate::desktop::screen_text("");
    format!("Visible text on screen (Discord is in front):\n{}", ocr.chars().take(5000).collect::<String>())
}

pub fn discord(args: &Value) -> Value {
    let s = |k: &str| args.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let action = s("action").to_lowercase();
    let to = {
        let t = s("to");
        if t.is_empty() { s("target") } else { t }
    };
    let kind = s("kind");
    let message = {
        let m = s("message");
        if m.is_empty() { s("text") } else { m }
    };
    let send = args.get("send").and_then(|v| v.as_bool()).unwrap_or(true);

    let run = || -> Result<String, String> {
        let opened = ensure_discord()?;
        if !discord_front() {
            return Err(format!("error: Discord is running but couldn't be brought to the front ({})", opened));
        }
        match action.as_str() {
            "open" | "focus" | "show" => Ok(opened),
            "goto" | "navigate" | "switch" => {
                if to.is_empty() {
                    return Err("error: goto needs `to` (a person, channel, or server name)".into());
                }
                discord_goto(&to, &kind)
            }
            "send" | "message" | "write" | "reply" | "draft" => {
                if message.trim().is_empty() {
                    return Err("error: send needs `message`".into());
                }
                let mut log = vec![opened];
                if !to.is_empty() {
                    log.push(discord_goto(&to, &kind)?);
                } else {
                    // Make sure no popout/modal steals the keystrokes; Esc in a chat is harmless.
                    crate::desktop::tap_key("esc")?;
                    sleep(150);
                }
                if action == "reply" {
                    log.push("reply: typed into the open conversation".into());
                }
                discord_compose(&message)?;
                sleep(120);
                let really_send = send && action != "draft";
                if really_send {
                    crate::desktop::tap_key("enter")?;
                    sleep(300);
                    log.push(format!("sent {} chars", message.chars().count()));
                } else {
                    log.push("left it typed in the message box as a draft (not sent)".into());
                }
                Ok(log.join(" · "))
            }
            "read" | "messages" | "check" => {
                if !to.is_empty() {
                    discord_goto(&to, &kind)?;
                    sleep(600);
                }
                Ok(discord_read())
            }
            "search" => {
                let q = if message.is_empty() { s("query") } else { message.clone() };
                if q.is_empty() {
                    return Err("error: search needs `query`".into());
                }
                crate::desktop::tap_key("ctrl+f")?;
                sleep(300);
                crate::desktop::type_text(&q)?;
                crate::desktop::tap_key("enter")?;
                sleep(1200);
                Ok(format!("searched this server/DM for \"{}\"\n{}", q, discord_read()))
            }
            "edit_last" => {
                crate::desktop::tap_key("esc")?;
                crate::desktop::tap_key("up")?;
                sleep(300);
                if !message.is_empty() {
                    crate::desktop::tap_key("ctrl+a")?;
                    discord_compose(&message)?;
                    crate::desktop::tap_key("enter")?;
                    return Ok("edited your last message".into());
                }
                Ok("opened your last message for editing".into())
            }
            "mute" => crate::desktop::tap_key("ctrl+shift+m").map(|_| "toggled mic mute".into()),
            "deafen" => crate::desktop::tap_key("ctrl+shift+d").map(|_| "toggled deafen".into()),
            "mark_read" => crate::desktop::tap_key("esc").map(|_| "marked this channel read".into()),
            "unread" => crate::desktop::tap_key("alt+shift+down").map(|_| "jumped to the next unread channel".into()),
            other => Err(format!(
                "error: unknown Discord action '{}' (use open, goto, send, draft, read, search, edit_last, mute, deafen, mark_read, unread)",
                other
            )),
        }
    };
    match run() {
        Ok(r) => json!({ "tool": "discord", "ok": true, "result": r }),
        Err(e) => json!({ "tool": "discord", "ok": false, "error": e, "result": e }),
    }
}

/// Desktop apps pip drives directly (no sign-in): are they installed / running right now?
/// Shown in Integrations under "On this PC".
pub fn builtin_status() -> Value {
    #[cfg(windows)]
    let running: Vec<String> = sys::process_names().into_values().map(|n| n.to_lowercase().trim_end_matches(".exe").to_string()).collect();
    #[cfg(not(windows))]
    let running: Vec<String> = Vec::new();
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let exists = |p: String| !p.is_empty() && std::path::Path::new(&p).exists();
    let office = |exe: &str| {
        let mut roots = Vec::new();
        for pf in [env("ProgramFiles"), env("ProgramFiles(x86)"), env("ProgramW6432")] {
            if pf.is_empty() { continue; }
            for v in ["root/Office16", "Office16", "root/Office15", "Office15"] {
                roots.push(format!("{}/Microsoft Office/{}/{}", pf, v, exe));
            }
        }
        roots.into_iter().any(|p| std::path::Path::new(&p).exists())
    };
    let local = env("LOCALAPPDATA");
    let discord_installed = ["Discord", "DiscordPTB", "DiscordCanary"].iter().any(|d| exists(format!("{}/{}/Update.exe", local, d)));
    let is_running = |names: &[&str]| running.iter().any(|r| names.contains(&r.as_str()));
    let row = |id: &str, name: &str, installed: bool, procs: &[&str]| {
        let run = is_running(procs);
        json!({ "id": id, "name": name, "installed": installed || run, "running": run })
    };
    json!([
        row("discord", "Discord", discord_installed, &["discord", "discordptb", "discordcanary"]),
        row("word", "Word", office("WINWORD.EXE"), &["winword"]),
        row("excel", "Excel", office("EXCEL.EXE"), &["excel"]),
        row("powerpoint", "PowerPoint", office("POWERPNT.EXE"), &["powerpnt"]),
        row("outlook", "Outlook", office("OUTLOOK.EXE"), &["outlook"]),
    ])
}
