#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::mem::{size_of, zeroed};
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::thread;
use std::time::Duration;


type HWND = isize;
type HANDLE = isize;
type HMONITOR = isize;
type HKEY = isize;
type DWORD = u32;
type WORD = u16;
type LONG = i32;
type BOOL = i32;
type UINT = u32;
type ULONG_PTR = usize;
type LONG_PTR = isize;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;

const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x1000;
const GWL_STYLE: i32 = -16;
const ES_PASSWORD: LONG = 0x0020;
const EM_GETPASSWORDCHAR: UINT = 0x00D2;
const INPUT_KEYBOARD: DWORD = 1;
const KEYEVENTF_KEYUP: DWORD = 0x0002;
const KEYEVENTF_UNICODE: DWORD = 0x0004;
const SW_SHOW: i32 = 5;
const SW_RESTORE: i32 = 9;
const MONITOR_DEFAULTTONEAREST: DWORD = 2;
const SM_XVIRTUALSCREEN: i32 = 76;
const SM_YVIRTUALSCREEN: i32 = 77;
const SM_CXVIRTUALSCREEN: i32 = 78;
const SM_CYVIRTUALSCREEN: i32 = 79;
const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;
const MOUSEEVENTF_LEFTDOWN: DWORD = 0x0002;
const MOUSEEVENTF_LEFTUP: DWORD = 0x0004;
const MOUSEEVENTF_RIGHTDOWN: DWORD = 0x0008;
const MOUSEEVENTF_RIGHTUP: DWORD = 0x0010;
const MOUSEEVENTF_WHEEL: DWORD = 0x0800;
const HKEY_LOCAL_MACHINE: HKEY = 0x80000002u32 as isize;
const KEY_READ: DWORD = 0x20019;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RECT {
    left: LONG,
    top: LONG,
    right: LONG,
    bottom: LONG,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINT {
    x: LONG,
    y: LONG,
}

#[repr(C)]
struct GUITHREADINFO {
    cbSize: DWORD,
    flags: DWORD,
    hwndActive: HWND,
    hwndFocus: HWND,
    hwndCapture: HWND,
    hwndMenuOwner: HWND,
    hwndMoveSize: HWND,
    hwndCaret: HWND,
    rcCaret: RECT,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct KEYBDINPUT {
    wVk: WORD,
    wScan: WORD,
    dwFlags: DWORD,
    time: DWORD,
    dwExtraInfo: ULONG_PTR,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MOUSEINPUT {
    dx: LONG,
    dy: LONG,
    mouseData: DWORD,
    dwFlags: DWORD,
    time: DWORD,
    dwExtraInfo: ULONG_PTR,
}

#[repr(C)]
#[derive(Clone, Copy)]
union INPUT_UNION {
    ki: KEYBDINPUT,
    mi: MOUSEINPUT,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct INPUT {
    r#type: DWORD,
    u: INPUT_UNION,
}

#[repr(C)]
struct MONITORINFO {
    cbSize: DWORD,
    rcMonitor: RECT,
    rcWork: RECT,
    dwFlags: DWORD,
}

#[repr(C)]
struct MEMORYSTATUSEX {
    dwLength: DWORD,
    dwMemoryLoad: DWORD,
    ullTotalPhys: u64,
    ullAvailPhys: u64,
    ullTotalPageFile: u64,
    ullAvailPageFile: u64,
    ullTotalVirtual: u64,
    ullAvailVirtual: u64,
    ullAvailExtendedVirtual: u64,
}

type WNDENUMPROC = extern "system" fn(HWND, LPARAM) -> BOOL;

#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> HWND;
    fn GetWindowTextW(hWnd: HWND, lpString: *mut u16, nMaxCount: i32) -> i32;
    fn GetClassNameW(hWnd: HWND, lpClassName: *mut u16, nMaxCount: i32) -> i32;
    fn GetWindowThreadProcessId(hWnd: HWND, lpdwProcessId: *mut DWORD) -> DWORD;
    fn IsWindowVisible(hWnd: HWND) -> BOOL;
    fn IsIconic(hWnd: HWND) -> BOOL;
    fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    fn BringWindowToTop(hWnd: HWND) -> BOOL;
    fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    fn EnumWindows(lpEnumFunc: WNDENUMPROC, lParam: LPARAM) -> BOOL;
    fn EnumChildWindows(hWndParent: HWND, lpEnumFunc: WNDENUMPROC, lParam: LPARAM) -> BOOL;
    fn FindWindowW(lpClassName: *const u16, lpWindowName: *const u16) -> HWND;
    fn FindWindowExW(hWndParent: HWND, hWndChildAfter: HWND, lpszClass: *const u16, lpszWindow: *const u16) -> HWND;
    fn GetWindowRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn GetGUIThreadInfo(idThread: DWORD, pgui: *mut GUITHREADINFO) -> BOOL;
    fn GetWindowLongW(hWnd: HWND, nIndex: i32) -> LONG;
    fn SendMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn SendInput(cInputs: UINT, pInputs: *const INPUT, cbSize: i32) -> UINT;
    fn GetAsyncKeyState(vKey: i32) -> i16;
    fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    fn SetCursorPos(X: i32, Y: i32) -> BOOL;
    fn mouse_event(dwFlags: DWORD, dx: DWORD, dy: DWORD, dwData: DWORD, dwExtraInfo: ULONG_PTR);
    fn keybd_event(bVk: u8, bScan: u8, dwFlags: DWORD, dwExtraInfo: ULONG_PTR);
    fn MapVirtualKeyW(uCode: UINT, uMapType: UINT) -> UINT;
    fn MonitorFromWindow(hwnd: HWND, dwFlags: DWORD) -> HMONITOR;
    fn GetMonitorInfoW(hMonitor: HMONITOR, lpmi: *mut MONITORINFO) -> BOOL;
    fn GetSystemMetrics(nIndex: i32) -> i32;
    fn SetProcessDpiAwarenessContext(value: isize) -> BOOL;
}

#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(dwDesiredAccess: DWORD, bInheritHandle: BOOL, dwProcessId: DWORD) -> HANDLE;
    fn CloseHandle(hObject: HANDLE) -> BOOL;
    fn QueryFullProcessImageNameW(hProcess: HANDLE, dwFlags: DWORD, lpExeName: *mut u16, lpdwSize: *mut DWORD) -> BOOL;
    fn GlobalMemoryStatusEx(lpBuffer: *mut MEMORYSTATUSEX) -> BOOL;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: HWND,
        lpOperation: *const u16,
        lpFile: *const u16,
        lpParameters: *const u16,
        lpDirectory: *const u16,
        nShowCmd: i32,
    ) -> isize;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(
        hKey: HKEY,
        lpSubKey: *const u16,
        ulOptions: DWORD,
        samDesired: DWORD,
        phkResult: *mut HKEY,
    ) -> LONG;
    fn RegQueryValueExW(
        hKey: HKEY,
        lpValueName: *const u16,
        lpReserved: *const DWORD,
        lpType: *mut DWORD,
        lpData: *mut u8,
        lpcbData: *mut DWORD,
    ) -> LONG;
    fn RegCloseKey(hKey: HKEY) -> LONG;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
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

fn window_title(hwnd: HWND) -> String {
    if hwnd == 0 {
        return String::new();
    }
    let mut buf = [0u16; 512];
    let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize]).trim().to_string()
}

fn window_class(hwnd: HWND) -> String {
    if hwnd == 0 {
        return String::new();
    }
    let mut buf = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize]).trim().to_string()
}

fn window_process_name(hwnd: HWND) -> String {
    if hwnd == 0 {
        return String::new();
    }
    let mut pid: DWORD = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    if pid == 0 {
        return String::new();
    }
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle == 0 {
        return String::new();
    }
    let mut buf = [0u16; 520];
    let mut size: DWORD = buf.len() as DWORD;
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size) };
    unsafe {
        CloseHandle(handle);
    }
    if ok == 0 || size == 0 {
        return String::new();
    }
    let full = String::from_utf16_lossy(&buf[..size as usize]);
    Path::new(&full)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string()
}

fn foreground_info_json() -> String {
    let hwnd = unsafe { GetForegroundWindow() };
    let title = window_title(hwnd);
    let process = window_process_name(hwnd);
    let is_pip = process.eq_ignore_ascii_case("pip")
        || title.to_ascii_lowercase().contains("pip");
    format!(
        "{{\"hwnd\":{},\"title\":\"{}\",\"process\":\"{}\",\"isPip\":{}}}",
        hwnd,
        json_escape(&title),
        json_escape(&process),
        if is_pip { "true" } else { "false" }
    )
}

fn is_password_focus(hwnd: HWND) -> bool {
    if hwnd == 0 {
        return false;
    }
    let mut pid: DWORD = 0;
    let tid = unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if tid == 0 {
        return false;
    }
    let mut gui: GUITHREADINFO = unsafe { zeroed() };
    gui.cbSize = size_of::<GUITHREADINFO>() as DWORD;
    let ok = unsafe { GetGUIThreadInfo(tid, &mut gui) };
    if ok == 0 || gui.hwndFocus == 0 {
        return false;
    }
    let style = unsafe { GetWindowLongW(gui.hwndFocus, GWL_STYLE) };
    if (style & ES_PASSWORD) != 0 {
        return true;
    }
    let pw_char = unsafe { SendMessageW(gui.hwndFocus, EM_GETPASSWORDCHAR, 0, 0) };
    pw_char != 0
}

pub(crate) fn send_unicode_text(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    // Send line-by-line with real VK_RETURN (0x0D) between lines so WinUI 3 Notepad,
    // RichEdit, VS Code, and browsers never swallow KEYEVENTF_UNICODE '\n' scan codes.
    let mut total_units = 0usize;
    let lines: Vec<&str> = text.split('\n').collect();
    for (idx, raw_line) in lines.iter().enumerate() {
        let line = raw_line.trim_end_matches('\r');
        let units: Vec<u16> = line.encode_utf16().collect();
        for chunk in units.chunks(32) {
            let mut inputs: Vec<INPUT> = Vec::with_capacity(chunk.len() * 2);
            for &unit in chunk {
                inputs.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    u: INPUT_UNION {
                        ki: KEYBDINPUT {
                            wVk: 0,
                            wScan: unit,
                            dwFlags: KEYEVENTF_UNICODE,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                });
                inputs.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    u: INPUT_UNION {
                        ki: KEYBDINPUT {
                            wVk: 0,
                            wScan: unit,
                            dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                });
            }
            unsafe {
                SendInput(
                    inputs.len() as UINT,
                    inputs.as_ptr(),
                    size_of::<INPUT>() as i32,
                );
            }
            total_units += chunk.len();
            if units.len() > 32 {
                thread::sleep(Duration::from_millis(8));
            }
        }
        if idx + 1 < lines.len() {
            let scan_ret = unsafe { MapVirtualKeyW(0x0D, 0) as u16 };
            let enter = [
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    u: INPUT_UNION {
                        ki: KEYBDINPUT {
                            wVk: 0x0D,
                            wScan: scan_ret,
                            dwFlags: 0,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    u: INPUT_UNION {
                        ki: KEYBDINPUT {
                            wVk: 0x0D,
                            wScan: scan_ret,
                            dwFlags: KEYEVENTF_KEYUP,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
            ];
            unsafe {
                SendInput(2, enter.as_ptr(), size_of::<INPUT>() as i32);
            }
            total_units += 1;
            thread::sleep(Duration::from_millis(16));
        }
    }
    total_units
}

fn extract_json_string(raw: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let idx = raw.find(&needle)?;
    let rest = &raw[idx + needle.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    if !after.starts_with('"') {
        return None;
    }
    let mut out = String::new();
    let mut chars = after[1..].chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => {
                if let Some(esc) = chars.next() {
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let mut hex = String::new();
                            for _ in 0..4 {
                                if let Some(h) = chars.next() {
                                    hex.push(h);
                                }
                            }
                            if let Ok(code) = u16::from_str_radix(&hex, 16) {
                                if let Some(c) = char::from_u32(code as u32) {
                                    out.push(c);
                                }
                            }
                        }
                        other => out.push(other),
                    }
                }
            }
            other => out.push(other),
        }
    }
    None
}

fn extract_json_i64(raw: &str, key: &str) -> Option<i64> {
    let needle = format!("\"{}\"", key);
    let idx = raw.find(&needle)?;
    let rest = &raw[idx + needle.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    if after.starts_with("null") {
        return None;
    }
    let mut num = String::new();
    for ch in after.chars() {
        if ch == '-' || ch.is_ascii_digit() {
            num.push(ch);
        } else if !num.is_empty() {
            break;
        } else if ch == '"' {
            continue;
        } else {
            break;
        }
    }
    num.parse::<i64>().ok()
}

fn dictate_from_json(raw: &str) -> String {
    let text = extract_json_string(raw, "text").unwrap_or_default();
    if text.trim().is_empty() {
        return "{\"ok\":false,\"message\":\"Empty dictation text\",\"error\":\"Empty dictation text\"}".to_string();
    }
    let target_hwnd = extract_json_i64(raw, "hwnd").unwrap_or(0) as HWND;
    if target_hwnd != 0 {
        for _ in 0..18 {
            if unsafe { GetForegroundWindow() } == target_hwnd {
                break;
            }
            thread::sleep(Duration::from_millis(12));
        }
        if unsafe { GetForegroundWindow() } != target_hwnd {
            return "{\"ok\":false,\"message\":\"Focus changed. Your transcript was kept in Pip; select the original field and try again.\",\"error\":\"Focus changed\"}".to_string();
        }
    }
    let active_hwnd = if target_hwnd != 0 {
        target_hwnd
    } else {
        unsafe { GetForegroundWindow() }
    };
    if is_password_focus(active_hwnd) {
        return "{\"ok\":false,\"code\":\"PASSWORD_FIELD\",\"message\":\"Enter passwords, verification codes and payment details yourself.\",\"error\":\"Target is a password field\"}".to_string();
    }
    let chars = send_unicode_text(&text);
    format!("{{\"ok\":true,\"characters\":{}}}", chars)
}

#[derive(Clone)]
struct WindowEntry {
    hwnd: HWND,
    process: String,
    title: String,
}

extern "system" fn collect_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let title = window_title(hwnd);
        if title.is_empty() {
            return 1;
        }
        let process = window_process_name(hwnd);
        if process.is_empty()
            || process.eq_ignore_ascii_case("pip")
            || process.eq_ignore_ascii_case("electron")
            || process.eq_ignore_ascii_case("textinputhost")
        {
            return 1;
        }
        let list = &mut *(lparam as *mut Vec<WindowEntry>);
        list.push(WindowEntry {
            hwnd,
            process,
            title,
        });
    }
    1
}

fn enumerate_visible_windows() -> Vec<WindowEntry> {
    let mut list: Vec<WindowEntry> = Vec::new();
    unsafe {
        EnumWindows(collect_windows_proc, &mut list as *mut Vec<WindowEntry> as LPARAM);
    }
    list
}

pub(crate) fn focus_hwnd(hwnd: HWND) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        if GetForegroundWindow() == hwnd {
            return;
        }
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        } else {
            ShowWindow(hwnd, SW_SHOW);
        }
        keybd_event(0x12, 0, 0, 0);
        keybd_event(0x12, 0, KEYEVENTF_KEYUP, 0);
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
    }
}

pub(crate) fn focus_window_by_query(query: &str) -> String {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return "error: no window query provided".to_string();
    }
    let windows = enumerate_visible_windows();
    let found = windows.into_iter().find(|w| {
        w.process.to_ascii_lowercase().contains(&q) || w.title.to_ascii_lowercase().contains(&q)
    });
    if let Some(win) = found {
        unsafe {
            if IsIconic(win.hwnd) != 0 {
                ShowWindow(win.hwnd, SW_RESTORE);
            } else {
                ShowWindow(win.hwnd, SW_SHOW);
            }
            keybd_event(0x12, 0, 0, 0);
            keybd_event(0x12, 0, KEYEVENTF_KEYUP, 0);
            BringWindowToTop(win.hwnd);
            SetForegroundWindow(win.hwnd);
        }
        format!("Focused {}: {}", win.process, win.title)
    } else {
        format!("error: no open window matched \"{}\"", query)
    }
}

fn collect_lnk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_lnk_files(&path, out);
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("lnk"))
                .unwrap_or(false)
            {
                out.push(path);
            }
        }
    }
}

fn start_menu_shortcuts() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(pd) = env::var("ProgramData") {
        collect_lnk_files(
            Path::new(&pd).join("Microsoft\\Windows\\Start Menu\\Programs").as_path(),
            &mut out,
        );
    }
    if let Ok(ad) = env::var("APPDATA") {
        collect_lnk_files(
            Path::new(&ad).join("Microsoft\\Windows\\Start Menu\\Programs").as_path(),
            &mut out,
        );
    }
    out
}

fn shell_open(target: &str, params: Option<&str>) -> bool {
    let op = to_wide("open");
    let file = to_wide(target);
    let param_w = params.map(to_wide);
    let param_ptr = param_w.as_ref().map(|v| v.as_ptr()).unwrap_or(null());
    let res = unsafe { ShellExecuteW(0, op.as_ptr(), file.as_ptr(), param_ptr, null(), SW_SHOW) };
    res > 32
}

fn open_target(raw_target: &str) -> String {
    let t = raw_target.trim();
    if t.is_empty() {
        return "No target specified".to_string();
    }
    let clean = t
        .to_ascii_lowercase()
        .replace(" app", "")
        .replace("application", "")
        .trim()
        .to_string();

    if t.starts_with("http://") || t.starts_with("https://") || t.starts_with("ms-") || Path::new(t).exists() {
        shell_open(t, None);
    } else {
        let canonical = match clean.as_str() {
            "settings" | "windows settings" | "system settings" => Some(("ms-settings:", "systemsettings")),
            "display settings" | "screen settings" => Some(("ms-settings:display", "systemsettings")),
            "sound settings" | "audio settings" => Some(("ms-settings:sound", "systemsettings")),
            "bluetooth" | "bluetooth settings" => Some(("ms-settings:bluetooth", "systemsettings")),
            "network settings" | "wifi settings" | "wi-fi settings" => Some(("ms-settings:network", "systemsettings")),
            "notepad" => Some(("notepad.exe", "notepad")),
            "calculator" | "calc" => Some(("calc.exe", "calculator")),
            "paint" | "mspaint" => Some(("mspaint.exe", "mspaint")),
            "explorer" | "file explorer" | "files" => Some(("explorer.exe", "explorer")),
            "cmd" | "command prompt" => Some(("cmd.exe", "cmd")),
            "powershell" => Some(("powershell.exe", "powershell")),
            "terminal" | "windows terminal" => Some(("wt.exe", "windowsterminal")),
            "task manager" | "taskmgr" => Some(("taskmgr.exe", "taskmgr")),
            _ => None,
        };
        if let Some((launch, expected)) = canonical {
            shell_open(launch, None);
            for _ in 0..16 {
                thread::sleep(Duration::from_millis(90));
                let fg = unsafe { GetForegroundWindow() };
                let proc_name = window_process_name(fg).to_ascii_lowercase();
                let title = window_title(fg);
                if proc_name.contains(expected) || title.to_ascii_lowercase().contains(&clean) {
                    return format!("Opened {} (foreground: {} â€” \"{}\")", t, proc_name, title);
                }
            }
        } else {
            let shortcuts = start_menu_shortcuts();
            let matched = shortcuts.iter().find(|p| {
                p.file_stem()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_ascii_lowercase().contains(&clean))
                    .unwrap_or(false)
            });
            if let Some(lnk) = matched {
                if let Some(s) = lnk.to_str() {
                    shell_open(s, None);
                }
            } else {
                shell_open(t, None);
            }
        }
    }

    thread::sleep(Duration::from_millis(350));
    let _ = focus_window_by_query(&clean);
    let fg = unsafe { GetForegroundWindow() };
    let proc_name = window_process_name(fg);
    let title = window_title(fg);
    format!("Opened {} (foreground: {} â€” \"{}\")", t, proc_name, title)
}

fn vk_from_token(token: &str) -> Option<u8> {
    let norm = token.trim().to_ascii_lowercase();
    match norm.as_str() {
        "ctrl" | "control" | "lctrl" | "rctrl" => Some(0x11),
        "alt" | "option" | "menu" | "lalt" | "ralt" => Some(0x12),
        "shift" | "lshift" | "rshift" => Some(0x10),
        "win" | "meta" | "super" | "command" | "cmd" => Some(0x5B),
        "enter" | "return" => Some(0x0D),
        "tab" => Some(0x09),
        "esc" | "escape" => Some(0x1B),
        "space" | "spacebar" => Some(0x20),
        "backspace" | "bksp" => Some(0x08),
        "delete" | "del" => Some(0x2E),
        "insert" | "ins" => Some(0x2D),
        "up" | "arrowup" => Some(0x26),
        "down" | "arrowdown" => Some(0x28),
        "left" | "arrowleft" => Some(0x25),
        "right" | "arrowright" => Some(0x27),
        "home" => Some(0x24),
        "end" => Some(0x23),
        "pageup" | "pgup" => Some(0x21),
        "pagedown" | "pgdn" => Some(0x22),
        "f1" => Some(0x70),
        "f2" => Some(0x71),
        "f3" => Some(0x72),
        "f4" => Some(0x73),
        "f5" => Some(0x74),
        "f6" => Some(0x75),
        "f7" => Some(0x76),
        "f8" => Some(0x77),
        "f9" => Some(0x78),
        "f10" => Some(0x79),
        "f11" => Some(0x7A),
        "f12" => Some(0x7B),
        s if s.len() == 1 => {
            let b = s.as_bytes()[0].to_ascii_uppercase();
            if b.is_ascii_alphanumeric() {
                Some(b)
            } else {
                None
            }
        }
        _ => None,
    }
}

pub(crate) fn send_key_chord(key_str: &str) {
    let vks: Vec<u8> = key_str
        .split('+')
        .filter_map(vk_from_token)
        .collect();
    if vks.is_empty() {
        return;
    }
    let is_mod = |vk: u8| matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B);
    unsafe {
        for &vk in &vks {
            let sc = MapVirtualKeyW(vk as UINT, 0) as u8;
            keybd_event(vk, sc, 0, 0);
            if is_mod(vk) && vks.len() > 1 {
                thread::sleep(Duration::from_millis(28));
            }
        }
        thread::sleep(Duration::from_millis(28));
        for &vk in vks.iter().rev() {
            let sc = MapVirtualKeyW(vk as UINT, 0) as u8;
            keybd_event(vk, sc, KEYEVENTF_KEYUP, 0);
            if is_mod(vk) && vks.len() > 1 {
                thread::sleep(Duration::from_millis(14));
            }
        }
    }
}

fn execute_input_json(raw: &str) -> String {
    unsafe {
        SetProcessDpiAwarenessContext(-4isize);
    }
    let action = extract_json_string(raw, "action").unwrap_or_default();
    let x = extract_json_i64(raw, "x").unwrap_or(0) as i32;
    let y = extract_json_i64(raw, "y").unwrap_or(0) as i32;
    match action.as_str() {
        "move" => unsafe {
            SetCursorPos(x, y);
        },
        "click" => {
            let button = extract_json_string(raw, "button").unwrap_or_else(|| "left".to_string());
            unsafe {
                SetCursorPos(x, y);
                thread::sleep(Duration::from_millis(20));
                if button == "right" {
                    mouse_event(MOUSEEVENTF_RIGHTDOWN, 0, 0, 0, 0);
                    mouse_event(MOUSEEVENTF_RIGHTUP, 0, 0, 0, 0);
                } else {
                    mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                    mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
                    if button == "double" {
                        thread::sleep(Duration::from_millis(60));
                        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
                    }
                }
            }
        }
        "scroll" => {
            let delta = extract_json_i64(raw, "delta").unwrap_or(-3) as i32;
            unsafe {
                SetCursorPos(x, y);
                mouse_event(MOUSEEVENTF_WHEEL, 0, 0, (delta * 120) as DWORD, 0);
            }
        }
        "drag" => {
            let fx = extract_json_i64(raw, "fromX").unwrap_or(x as i64) as i32;
            let fy = extract_json_i64(raw, "fromY").unwrap_or(y as i64) as i32;
            let tx = extract_json_i64(raw, "toX").unwrap_or(x as i64) as i32;
            let ty = extract_json_i64(raw, "toY").unwrap_or(y as i64) as i32;
            unsafe {
                SetCursorPos(fx, fy);
                thread::sleep(Duration::from_millis(30));
                mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                thread::sleep(Duration::from_millis(25));
                for step in 1..=14 {
                    let ix = fx + ((tx - fx) * step) / 14;
                    let iy = fy + ((ty - fy) * step) / 14;
                    SetCursorPos(ix, iy);
                    thread::sleep(Duration::from_millis(12));
                }
                thread::sleep(Duration::from_millis(25));
                mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
            }
        }
        "type" => {
            let text = extract_json_string(raw, "text").unwrap_or_default();
            send_unicode_text(&text);
        }
        "key" => {
            let key_str = extract_json_string(raw, "key").unwrap_or_default();
            send_key_chord(&key_str);
        }
        _ => {}
    }
    "{\"ok\":true}".to_string()
}

struct LocateQuery {
    query: String,
    best_rect: Option<RECT>,
    best_score: i32,
}

fn score_window_match(hwnd: HWND, query: &str) -> Option<(i32, RECT)> {
    unsafe {
        if IsWindowVisible(hwnd) == 0 {
            return None;
        }
        let mut r: RECT = zeroed();
        if GetWindowRect(hwnd, &mut r) == 0 {
            return None;
        }
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        if w < 6 || h < 6 {
            return None;
        }
        let title = window_title(hwnd).to_ascii_lowercase();
        let class = window_class(hwnd).to_ascii_lowercase();

        let mut score = 0;
        if !title.is_empty() {
            if title == query {
                score = 100;
            } else if title.contains(query) {
                score = 80;
            } else if query.contains(&title) && title.len() >= 4 {
                score = 65;
            }
        }
        if score == 0 {
            if query.contains("start") && (class.contains("start") || title.contains("start")) {
                score = 90;
            } else if query.contains("search") && (class.contains("search") || title.contains("search") || title.contains("type here to search")) {
                score = 90;
            } else if (query.contains("tray") || query.contains("clock") || query.contains("notification"))
                && (class.contains("traynotifywnd") || class.contains("clock") || class.contains("systemtray"))
            {
                score = 85;
            } else if query.contains("taskbar") && class.contains("shell_traywnd") {
                score = 85;
            }
        }
        if score > 0 {
            let area_penalty = ((w * h) / 40000).min(25);
            Some((score - area_penalty, r))
        } else {
            None
        }
    }
}

extern "system" fn enum_child_locate_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        let state = &mut *(lparam as *mut LocateQuery);
        if let Some((score, rect)) = score_window_match(hwnd, &state.query) {
            if score > state.best_score {
                state.best_score = score;
                state.best_rect = Some(rect);
            }
        }
    }
    1
}

extern "system" fn enum_top_locate_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let proc_name = window_process_name(hwnd);
        if proc_name.eq_ignore_ascii_case("pip") {
            return 1;
        }
        let state = &mut *(lparam as *mut LocateQuery);
        if let Some((score, rect)) = score_window_match(hwnd, &state.query) {
            if score > state.best_score {
                state.best_score = score;
                state.best_rect = Some(rect);
            }
        }
        EnumChildWindows(hwnd, enum_child_locate_proc, lparam);
    }
    1
}

fn to_normalized_coords(px: i32, py: i32) -> (i32, i32) {
    let (ox, oy, pw, ph) = crate::winrt::primary_monitor_rect();
    let nx = (((px - ox) as f64 / pw.max(1) as f64) * 1000.0).round() as i32;
    let ny = (((py - oy) as f64 / ph.max(1) as f64) * 1000.0).round() as i32;
    (nx.clamp(0, 1000), ny.clamp(0, 1000))
}

fn locate_element(raw_query: &str) -> String {
    unsafe {
        SetProcessDpiAwarenessContext(-4isize);
    }
    let q = raw_query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return "NOTFOUND".to_string();
    }

    let mut state = LocateQuery {
        query: q.clone(),
        best_rect: None,
        best_score: 0,
    };

    unsafe {
        let tray_class = to_wide("Shell_TrayWnd");
        let tray = FindWindowW(tray_class.as_ptr(), null());
        if tray != 0 {
            if let Some((score, rect)) = score_window_match(tray, &state.query) {
                state.best_score = score;
                state.best_rect = Some(rect);
            }
            EnumChildWindows(tray, enum_child_locate_proc, &mut state as *mut LocateQuery as LPARAM);
        }

        EnumWindows(enum_top_locate_proc, &mut state as *mut LocateQuery as LPARAM);

        if state.best_rect.is_none() {
            let mut tr = RECT {
                left: 0,
                top: (GetSystemMetrics(SM_CYSCREEN).max(720)) - 48,
                right: GetSystemMetrics(SM_CXSCREEN).max(1280),
                bottom: GetSystemMetrics(SM_CYSCREEN).max(720),
            };
            if tray != 0 {
                let mut actual: RECT = zeroed();
                if GetWindowRect(tray, &mut actual) != 0 && (actual.right - actual.left) > 100 {
                    tr = actual;
                }
            }
            let cy = tr.top + (tr.bottom - tr.top) / 2;
            let width = (tr.right - tr.left).max(100);
            if q.contains("search") {
                let cx = tr.left + (width as f64 * 0.36) as i32;
                let (nx, ny) = to_normalized_coords(cx, cy);
                return format!("{} {}", nx, ny);
            } else if q == "start" || q.contains("start button") || q.contains("start menu") {
                let cx = tr.left + (width as f64 * 0.30) as i32;
                let (nx, ny) = to_normalized_coords(cx, cy);
                return format!("{} {}", nx, ny);
            } else if q.contains("tray") || q.contains("clock") || q.contains("notification") {
                let cx = tr.right - 70;
                let (nx, ny) = to_normalized_coords(cx, cy);
                return format!("{} {}", nx, ny);
            } else if q.contains("taskbar") {
                let cx = tr.left + width / 2;
                let (nx, ny) = to_normalized_coords(cx, cy);
                return format!("{} {}", nx, ny);
            }
        }

        if state.best_rect.is_none() {
            let fg = GetForegroundWindow();
            if fg != 0 && !window_process_name(fg).eq_ignore_ascii_case("pip") {
                let mut r: RECT = zeroed();
                if GetWindowRect(fg, &mut r) != 0 && (r.right - r.left) > 120 {
                    if q.contains("close") {
                        let (nx, ny) = to_normalized_coords(r.right - 22, r.top + 18);
                        return format!("{} {}", nx, ny);
                    } else if q.contains("maximize") {
                        let (nx, ny) = to_normalized_coords(r.right - 68, r.top + 18);
                        return format!("{} {}", nx, ny);
                    } else if q.contains("minimize") {
                        let (nx, ny) = to_normalized_coords(r.right - 114, r.top + 18);
                        return format!("{} {}", nx, ny);
                    }
                }
            }
        }
    }

    if let Some(r) = state.best_rect {
        let cx = r.left + (r.right - r.left) / 2;
        let cy = r.top + (r.bottom - r.top) / 2;
        let (nx, ny) = to_normalized_coords(cx, cy);
        format!("{} {}", nx, ny)
    } else {
        "NOTFOUND".to_string()
    }
}

fn reg_read_string(subkey: &str, value_name: &str) -> Option<String> {
    let subkey_w = to_wide(subkey);
    let val_w = to_wide(value_name);
    let mut hkey: HKEY = 0;
    let status = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) };
    if status != 0 || hkey == 0 {
        return None;
    }
    let mut buf = [0u16; 256];
    let mut size: DWORD = (buf.len() * 2) as DWORD;
    let mut reg_type: DWORD = 0;
    let q_status = unsafe {
        RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            null(),
            &mut reg_type,
            buf.as_mut_ptr() as *mut u8,
            &mut size,
        )
    };
    unsafe {
        RegCloseKey(hkey);
    }
    if q_status != 0 || size < 2 {
        return None;
    }
    let u16_len = (size as usize / 2).saturating_sub(1);
    let s = String::from_utf16_lossy(&buf[..u16_len])
        .trim_matches('\0')
        .trim()
        .to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn sysinfo_json() -> String {
    let mut gpu = String::from("Unknown");
    for idx in ["0000", "0001", "0002", "0003"] {
        let path = format!(
            "SYSTEM\\CurrentControlSet\\Control\\Class\\{{4d36e968-e325-11ce-bfc1-08002be10318}}\\{}",
            idx
        );
        if let Some(desc) = reg_read_string(&path, "DriverDesc") {
            gpu = desc;
            if !gpu.to_ascii_lowercase().contains("basic") {
                break;
            }
        }
    }
    let mut mem: MEMORYSTATUSEX = unsafe { zeroed() };
    mem.dwLength = size_of::<MEMORYSTATUSEX>() as DWORD;
    unsafe {
        GlobalMemoryStatusEx(&mut mem);
    }
    let total_gb = ((mem.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0)) * 10.0).round() / 10.0;
    let free_gb = ((mem.ullAvailPhys as f64 / (1024.0 * 1024.0 * 1024.0)) * 10.0).round() / 10.0;
    format!(
        "{{\"gpu\":\"{}\",\"totalRamGb\":{:.1},\"freeRamGb\":{:.1}}}",
        json_escape(&gpu),
        total_gb,
        free_gb
    )
}

fn vocab_json() -> String {
    let windows = enumerate_visible_windows();
    let mut open_set = BTreeSet::new();
    for w in windows {
        if w.process.len() >= 2 && w.process.len() <= 40 {
            open_set.insert(w.process);
        }
    }
    let mut installed_set = BTreeSet::new();
    for lnk in start_menu_shortcuts() {
        if let Some(stem) = lnk.file_stem().and_then(|s| s.to_str()) {
            let clean = stem.trim();
            if clean.len() >= 3
                && clean.len() <= 36
                && !clean.to_ascii_lowercase().contains("uninstall")
            {
                installed_set.insert(clean.to_string());
                if installed_set.len() >= 60 {
                    break;
                }
            }
        }
    }
    let open_json: Vec<String> = open_set
        .into_iter()
        .map(|s| format!("\"{}\"", json_escape(&s)))
        .collect();
    let installed_json: Vec<String> = installed_set
        .into_iter()
        .map(|s| format!("\"{}\"", json_escape(&s)))
        .collect();
    format!(
        "{{\"openApps\":[{}],\"installedApps\":[{}]}}",
        open_json.join(","),
        installed_json.join(",")
    )
}

fn parse_chord(shortcut: &str) -> Vec<i32> {
    shortcut
        .split('+')
        .filter_map(|p| vk_from_token(p).map(|v| v as i32))
        .collect()
}

fn is_chord_down(chord: &[i32]) -> bool {
    if chord.is_empty() {
        return false;
    }
    chord.iter().all(|&vk| unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 })
}

fn is_fullscreen_foreground() -> (bool, String) {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd == 0 || IsWindowVisible(hwnd) == 0 {
            return (false, String::new());
        }
        let class = window_class(hwnd);
        if class == "Progman" || class == "WorkerW" || class == "Shell_TrayWnd" {
            return (false, String::new());
        }
        let style = GetWindowLongW(hwnd, GWL_STYLE);
        if (style & 0x00C00000) != 0 {
            return (false, String::new());
        }
        let mut rect: RECT = zeroed();
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return (false, String::new());
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor == 0 {
            return (false, String::new());
        }
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as DWORD;
        if GetMonitorInfoW(monitor, &mut mi) == 0 {
            return (false, String::new());
        }
        if !(rect.left <= mi.rcMonitor.left
            && rect.top <= mi.rcMonitor.top
            && rect.right >= mi.rcMonitor.right
            && rect.bottom >= mi.rcMonitor.bottom)
        {
            return (false, String::new());
        }
        let proc_name = window_process_name(hwnd).to_ascii_lowercase();
        let ignored = [
            "explorer",
            "pip",
            "electron",
            "searchhost",
            "startmenuexperiencehost",
            "shellexperiencehost",
            "lockapp",
            "textinputhost",
        ];
        if proc_name.is_empty() || ignored.iter().any(|&ig| proc_name == ig) {
            return (false, String::new());
        }
        (true, format!("{}.exe", proc_name))
    }
}

fn run_watch_loop(bindings_raw: &str) {
    let chat_str = extract_json_string(bindings_raw, "chat")
        .or_else(|| extract_json_string(bindings_raw, "pushToTalk"))
        .unwrap_or_default();
    let dict_str = extract_json_string(bindings_raw, "dictation")
        .or_else(|| extract_json_string(bindings_raw, "toggleShortcut"))
        .unwrap_or_default();

    let chat_chord = parse_chord(&chat_str);
    let dict_chord = parse_chord(&dict_str);

    println!("{{\"phase\":\"ready\"}}");
    let _ = io::stdout().flush();

    let mut chat_down = false;
    let mut dict_down = false;
    let mut escape_down = false;
    let mut lbutton_down = false;
    let mut last_fs = false;
    let mut fs_tick: u32 = 0;

    loop {
        let escape_now = unsafe { (GetAsyncKeyState(0x1B) as u16 & 0x8000) != 0 };
        if escape_now && !escape_down {
            println!("{{\"phase\":\"cancel\",\"mode\":\"all\"}}");
            let _ = io::stdout().flush();
        }
        escape_down = escape_now;

        if !chat_chord.is_empty() {
            let down = is_chord_down(&chat_chord);
            if down && !chat_down {
                let hwnd = unsafe { GetForegroundWindow() };
                let title = window_title(hwnd);
                let proc_name = window_process_name(hwnd);
                println!(
                    "{{\"phase\":\"start\",\"mode\":\"chat\",\"hwnd\":{},\"title\":\"{}\",\"process\":\"{}\"}}",
                    hwnd,
                    json_escape(&title),
                    json_escape(&proc_name)
                );
                let _ = io::stdout().flush();
            } else if !down && chat_down {
                println!("{{\"phase\":\"end\",\"mode\":\"chat\"}}");
                let _ = io::stdout().flush();
            }
            chat_down = down;
        }

        if !dict_chord.is_empty() {
            let down = is_chord_down(&dict_chord);
            if down && !dict_down {
                let hwnd = unsafe { GetForegroundWindow() };
                let title = window_title(hwnd);
                let proc_name = window_process_name(hwnd);
                println!(
                    "{{\"phase\":\"start\",\"mode\":\"dictation\",\"hwnd\":{},\"title\":\"{}\",\"process\":\"{}\"}}",
                    hwnd,
                    json_escape(&title),
                    json_escape(&proc_name)
                );
                let _ = io::stdout().flush();
            } else if !down && dict_down {
                println!("{{\"phase\":\"end\",\"mode\":\"dictation\"}}");
                let _ = io::stdout().flush();
            }
            dict_down = down;
        }

        let lbutton_now = unsafe { (GetAsyncKeyState(0x01) as u16 & 0x8000) != 0 };
        if lbutton_now && !lbutton_down {
            println!("{{\"phase\":\"interaction\"}}");
            let _ = io::stdout().flush();
        }
        lbutton_down = lbutton_now;

        fs_tick = (fs_tick + 1) % 30;
        if fs_tick == 0 {
            let (active_fs, proc_name) = is_fullscreen_foreground();
            if active_fs != last_fs {
                last_fs = active_fs;
                println!(
                    "{{\"phase\":\"fullscreen\",\"active\":{},\"process\":\"{}\"}}",
                    if active_fs { "true" } else { "false" },
                    json_escape(&proc_name)
                );
                let _ = io::stdout().flush();
            }
        }

        thread::sleep(Duration::from_millis(25));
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
            "foreground" => format!("{{\"id\":{},\"ok\":true,\"data\":{}}}", id, foreground_info_json()),
            "windows" => {
                let wins: Vec<String> = enumerate_visible_windows()
                    .into_iter()
                    .take(28)
                    .map(|w| format!("\"{}: {}\"", json_escape(&w.process), json_escape(&w.title)))
                    .collect();
                format!("{{\"id\":{},\"ok\":true,\"data\":[{}]}}", id, wins.join(","))
            }
            "focus" => {
                let q = extract_json_string(trimmed, "query").unwrap_or_default();
                let res = focus_window_by_query(&q);
                format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&res))
            }
            "open" => {
                let target = extract_json_string(trimmed, "target").unwrap_or_default();
                let res = open_target(&target);
                format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&res))
            }
            "locate" => {
                let q = extract_json_string(trimmed, "query").unwrap_or_default();
                let res = locate_element(&q);
                format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&res))
            }
            "input" => {
                let _ = execute_input_json(trimmed);
                format!("{{\"id\":{},\"ok\":true}}", id)
            }
            "dictate" => {
                let res = dictate_from_json(trimmed);
                format!("{{\"id\":{},\"ok\":true,\"data\":{}}}", id, res)
            }
            "sysinfo" => format!("{{\"id\":{},\"ok\":true,\"data\":{}}}", id, sysinfo_json()),
            "vocab" => format!("{{\"id\":{},\"ok\":true,\"data\":{}}}", id, vocab_json()),
            "screen_text" => {
                let filter = extract_json_string(trimmed, "filter").unwrap_or_default();
                match crate::winrt::screen_text(&filter) {
                    Some(s) => format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&s)),
                    None => format!("{{\"id\":{},\"ok\":false,\"error\":\"native OCR unavailable\"}}", id),
                }
            }
            "click_text" => {
                let text = extract_json_string(trimmed, "text").unwrap_or_default();
                let nth = extract_json_i64(trimmed, "nth").unwrap_or(1);
                let button = extract_json_string(trimmed, "button").unwrap_or_else(|| "left".to_string());
                let double = trimmed.contains("\"double\":true");
                match crate::winrt::click_text(&text, nth, &button, double) {
                    Some(s) => format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&s)),
                    None => format!("{{\"id\":{},\"ok\":false,\"error\":\"native OCR unavailable\"}}", id),
                }
            }
            "locate_text" => {
                let q = extract_json_string(trimmed, "query").unwrap_or_default();
                match crate::winrt::locate_text(&q) {
                    Some(s) => format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&s)),
                    None => format!("{{\"id\":{},\"ok\":false,\"error\":\"native OCR unavailable\"}}", id),
                }
            }
            "ui_locate" => {
                let q = extract_json_string(trimmed, "query").unwrap_or_default();
                match crate::winrt::ui_locate(&q) {
                    Some(s) => format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&s)),
                    None => format!("{{\"id\":{},\"ok\":false,\"error\":\"native UI Automation unavailable\"}}", id),
                }
            }
            "ui_layout" => {
                match crate::winrt::ui_layout() {
                    Some(s) => format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&s)),
                    None => format!("{{\"id\":{},\"ok\":true,\"data\":\"\"}}", id),
                }
            }
            "ui_at_cursor" => {
                match crate::winrt::ui_at_cursor() {
                    Some(s) => format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&s)),
                    None => format!("{{\"id\":{},\"ok\":true,\"data\":\"\"}}", id),
                }
            }
            "ui_list" => {
                let filter = extract_json_string(trimmed, "filter").unwrap_or_default();
                let app_hint = extract_json_string(trimmed, "app").unwrap_or_default();
                match crate::winrt::ui_list(&filter, &app_hint) {
                    Some(s) => format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&s)),
                    None => format!("{{\"id\":{},\"ok\":false,\"error\":\"native UI Automation unavailable\"}}", id),
                }
            }
            "ui_click" => {
                let name = extract_json_string(trimmed, "name").unwrap_or_default();
                let want = extract_json_string(trimmed, "type").unwrap_or_default();
                let app_hint = extract_json_string(trimmed, "app").unwrap_or_default();
                let text = extract_json_string(trimmed, "text");
                match crate::winrt::ui_click(&name, &want, text.as_deref(), &app_hint) {
                    Some(s) => format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&s)),
                    None => format!("{{\"id\":{},\"ok\":false,\"error\":\"native UI Automation unavailable\"}}", id),
                }
            }
            "notepad_new" => {
                let force_new = trimmed.contains("\"forceNew\":true");
                let res = crate::winrt::notepad_new_note(force_new);
                format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&res))
            }
            "notepad_type" => {
                let text = extract_json_string(trimmed, "text").unwrap_or_default();
                let res = crate::winrt::notepad_type(&text);
                format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&res))
            }
            _ => format!("{{\"id\":{},\"ok\":false,\"error\":\"Unknown command\"}}", id),
        };
        let _ = writeln!(stdout, "{}", response);
        let _ = stdout.flush();
    }
}

pub fn run() {
    let args: Vec<String> = env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("--foreground");
    match mode {
        "--foreground" => {
            println!("{}", foreground_info_json());
        }
        "--dictate" => {
            let mut raw = String::new();
            let _ = io::stdin().read_to_string(&mut raw);
            println!("{}", dictate_from_json(&raw));
        }
        "--watch" | "--bindings" => {
            let mut bindings = String::from("{}");
            if mode == "--bindings" {
                if let Some(val) = args.get(2) {
                    bindings = val.clone();
                }
            } else {
                for i in 2..args.len() {
                    if args[i] == "--bindings" {
                        if let Some(val) = args.get(i + 1) {
                            bindings = val.clone();
                        }
                    }
                }
            }
            run_watch_loop(&bindings);
        }
        "--windows" => {
            for w in enumerate_visible_windows().into_iter().take(28) {
                println!("{}: {}", w.process, w.title);
            }
        }
        "--focus" => {
            let query = args.get(2).map(|s| s.as_str()).unwrap_or("");
            println!("{}", focus_window_by_query(query));
        }
        "--open" => {
            let target = args.get(2).map(|s| s.as_str()).unwrap_or("");
            println!("{}", open_target(target));
        }
        "--input" => {
            let payload = if let Some(arg) = args.get(2) {
                arg.clone()
            } else {
                let mut buf = String::new();
                let _ = io::stdin().read_to_string(&mut buf);
                buf
            };
            println!("{}", execute_input_json(&payload));
        }
        "--locate" => {
            let query = args.get(2).map(|s| s.as_str()).unwrap_or("");
            println!("{}", locate_element(query));
        }
        "--sysinfo" => {
            println!("{}", sysinfo_json());
        }
        "--vocab" => {
            println!("{}", vocab_json());
        }
        "--screen-text" => {
            let filter = args.get(2).map(|s| s.as_str()).unwrap_or("");
            match crate::winrt::screen_text(filter) {
                Some(s) => println!("{}", s),
                None => println!("error: native OCR unavailable"),
            }
        }
        "--click-text" => {
            let text = args.get(2).map(|s| s.as_str()).unwrap_or("");
            match crate::winrt::click_text(text, 1, "left", false) {
                Some(s) => println!("{}", s),
                None => println!("error: native OCR unavailable"),
            }
        }
        "--locate-text" => {
            let q = args.get(2).map(|s| s.as_str()).unwrap_or("");
            match crate::winrt::locate_text(q) {
                Some(s) => println!("{}", s),
                None => println!("NOTFOUND"),
            }
        }
        "--ui-locate" => {
            let q = args.get(2).map(|s| s.as_str()).unwrap_or("");
            match crate::winrt::ui_locate(q) {
                Some(s) => println!("{}", s),
                None => println!("NOTFOUND"),
            }
        }
        "--ui-layout" => {
            match crate::winrt::ui_layout() {
                Some(s) => println!("{}", s),
                None => println!(""),
            }
        }
        "--ui-list" => {
            let filter = args.get(2).map(|s| s.as_str()).unwrap_or("");
            let app_hint = args.get(3).map(|s| s.as_str()).unwrap_or("");
            match crate::winrt::ui_list(filter, app_hint) {
                Some(s) => println!("{}", s),
                None => println!("error: native UI Automation unavailable"),
            }
        }
        "--ui-click" => {
            let name = args.get(2).map(|s| s.as_str()).unwrap_or("");
            let want = args.get(3).map(|s| s.as_str()).unwrap_or("");
            let app_hint = args.get(4).map(|s| s.as_str()).unwrap_or("");
            match crate::winrt::ui_click(name, want, None, app_hint) {
                Some(s) => println!("{}", s),
                None => println!("error: native UI Automation unavailable"),
            }
        }
        "--daemon" => {
            run_daemon();
        }
        _ => {
            println!("{}", foreground_info_json());
        }
    }
}
