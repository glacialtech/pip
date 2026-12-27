#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::mem::{size_of, zeroed};
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::sync::OnceLock;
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
const GWL_EXSTYLE: i32 = -20;
const WS_EX_LAYERED: LONG = 0x00080000;
const WS_EX_TRANSPARENT: LONG = 0x00000020;
const ES_PASSWORD: LONG = 0x0020;
const EM_GETPASSWORDCHAR: UINT = 0x00D2;
const INPUT_MOUSE: DWORD = 0;
const INPUT_KEYBOARD: DWORD = 1;
const KEYEVENTF_EXTENDEDKEY: DWORD = 0x0001;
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
const MOUSEEVENTF_MOVE: DWORD = 0x0001;
const MOUSEEVENTF_LEFTDOWN: DWORD = 0x0002;
const MOUSEEVENTF_LEFTUP: DWORD = 0x0004;
const MOUSEEVENTF_RIGHTDOWN: DWORD = 0x0008;
const MOUSEEVENTF_RIGHTUP: DWORD = 0x0010;
const MOUSEEVENTF_MIDDLEDOWN: DWORD = 0x0020;
const MOUSEEVENTF_MIDDLEUP: DWORD = 0x0040;
const MOUSEEVENTF_WHEEL: DWORD = 0x0800;
const MOUSEEVENTF_VIRTUALDESK: DWORD = 0x4000;
const MOUSEEVENTF_ABSOLUTE: DWORD = 0x8000;
const WM_KEYDOWN: UINT = 0x0100;
const WM_KEYUP: UINT = 0x0101;
const WM_CHAR: UINT = 0x0102;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_LBUTTONDBLCLK: UINT = 0x0203;
const WM_RBUTTONDOWN: UINT = 0x0204;
const WM_RBUTTONUP: UINT = 0x0205;
const WM_MBUTTONDOWN: UINT = 0x0207;
const WM_MBUTTONUP: UINT = 0x0208;
const WM_MOUSEWHEEL: UINT = 0x020A;
const MK_LBUTTON: WPARAM = 0x0001;
const MK_RBUTTON: WPARAM = 0x0002;
const MK_MBUTTON: WPARAM = 0x0010;
const GCL_STYLE: i32 = -26;
const CS_DBLCLKS: DWORD = 0x0008;
const DWMWA_EXTENDED_FRAME_BOUNDS: DWORD = 9;
const DWMWA_CLOAKED: DWORD = 14;
const HKEY_LOCAL_MACHINE: HKEY = 0x80000002u32 as isize;
const KEY_READ: DWORD = 0x20019;

pub(crate) const FREEFALL_EVENT_TAG: ULONG_PTR = 0x05C7_D1FE;
pub(crate) const TYPE_GAP_MS: u64 = 15;
const MODIFIER_VKS: [u16; 8] = [0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0x5B, 0x5C];
const EXTENDED_VKS: [u16; 17] = [
    0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x2D, 0x2E, 0x5B, 0x5C, 0xA3, 0xA5, 0xAD,
    0xAE, 0xAF,
];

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
    fn GetWindowDisplayAffinity(hWnd: HWND, pdwAffinity: *mut DWORD) -> BOOL;
    fn SendMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn PostMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    fn WindowFromPoint(Point: POINT) -> HWND;
    fn ScreenToClient(hWnd: HWND, lpPoint: *mut POINT) -> BOOL;
    fn SendInput(cInputs: UINT, pInputs: *const INPUT, cbSize: i32) -> UINT;
    fn GetAsyncKeyState(vKey: i32) -> i16;
    fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    fn SetCursorPos(X: i32, Y: i32) -> BOOL;
    fn GetClassLongW(hWnd: HWND, nIndex: i32) -> DWORD;
    fn GetKeyboardLayout(idThread: DWORD) -> isize;
    fn VkKeyScanExW(ch: u16, dwhkl: isize) -> i16;
    fn MapVirtualKeyExW(uCode: UINT, uMapType: UINT, dwhkl: isize) -> UINT;
    fn ToUnicodeEx(
        wVirtKey: UINT,
        wScanCode: UINT,
        lpKeyState: *const u8,
        pwszBuff: *mut u16,
        cchBuff: i32,
        wFlags: UINT,
        dwhkl: isize,
    ) -> i32;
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
    fn GetModuleHandleW(lpModuleName: *const u16) -> isize;
    fn GetProcAddress(hModule: isize, lpProcName: *const u8) -> Option<unsafe extern "system" fn() -> isize>;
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

#[link(name = "shlwapi")]
extern "system" {
    fn SHLoadIndirectString(
        pszSource: *const u16,
        pszOutBuf: *mut u16,
        cchOutBuf: UINT,
        ppvReserved: *const core::ffi::c_void,
    ) -> i32;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmGetWindowAttribute(
        hwnd: HWND,
        dwAttribute: DWORD,
        pvAttribute: *mut core::ffi::c_void,
        cbAttribute: DWORD,
    ) -> i32;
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
    let is_pip = process.eq_ignore_ascii_case("pip");
    format!(
        "{{\"hwnd\":{},\"title\":\"{}\",\"process\":\"{}\",\"isPip\":{}}}",
        hwnd,
        json_escape(&title),
        json_escape(&process),
        if is_pip { "true" } else { "false" }
    )
}

pub(crate) fn is_password_focus(hwnd: HWND) -> bool {
    if crate::winrt::is_uia_password_focus() {
        return true;
    }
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TypedPiece {
    Key(u16),
    Units([u16; 2], usize),
}

pub(crate) fn is_extended_vk(vk: u16) -> bool {
    EXTENDED_VKS.contains(&vk)
}

pub(crate) fn pace_typed_pieces(text: &str) -> Vec<TypedPiece> {
    let mut out = Vec::new();
    let mut buf = [0u16; 2];
    for ch in text.replace("\r\n", "\n").chars() {
        match ch {
            '\n' | '\r' => out.push(TypedPiece::Key(0x0D)),
            '\t' => out.push(TypedPiece::Key(0x09)),
            _ => {
                let encoded = ch.encode_utf16(&mut buf);
                let len = encoded.len();
                let mut pair = [0u16; 2];
                pair[..len].copy_from_slice(encoded);
                out.push(TypedPiece::Units(pair, len));
            }
        }
    }
    out
}

pub(crate) fn absolute_virtual_coord(point: f64, origin: i32, size: i32) -> Option<i32> {
    let pixel = point.floor() as i64 - origin as i64;
    if !(0 < size && size <= 65536 && 0 <= pixel && pixel < size as i64) {
        return None;
    }
    Some((((pixel as f64 + 0.5) * 65536.0 / size as f64) - 0.5).ceil() as i32)
}

pub(crate) fn point_lparam(x: i32, y: i32) -> LPARAM {
    (((y as u16 as u32) << 16) | (x as u16 as u32)) as i32 as isize
}

pub(crate) fn key_lparam(msg: UINT, scan: u32, extended: bool) -> LPARAM {
    let mut l = 1u32 | ((scan & 0xFF) << 16);
    if extended {
        l |= 1 << 24;
    }
    if msg == WM_KEYUP {
        l |= (1 << 30) | (1 << 31);
    }
    l as i32 as isize
}

/// Why an input was not carried out. The app decides by the code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InputError {
    pub(crate) code: &'static str,
    message: String,
}

impl InputError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        InputError { code, message: message.into() }
    }

    fn blocked() -> Self {
        InputError::new(
            "INPUT_BLOCKED",
            "Windows did not accept the input. The screen may be locked, or a prompt that asks for permission is open.",
        )
    }

    fn off_target(message: &str) -> Self {
        InputError::new("OFF_TARGET_WINDOW", message)
    }
}

impl std::fmt::Display for InputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

fn key_input(vk: u16, scan: u16, flags: DWORD) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        u: INPUT_UNION {
            ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: FREEFALL_EVENT_TAG },
        },
    }
}

/// Down and up of one key.
fn key_pair(vk: u16, scan: u16) -> [INPUT; 2] {
    let ext = if is_extended_vk(vk) { KEYEVENTF_EXTENDEDKEY } else { 0 };
    [key_input(vk, scan, ext), key_input(vk, scan, ext | KEYEVENTF_KEYUP)]
}

fn mouse_input(flags: DWORD, dx: i32, dy: i32, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        u: INPUT_UNION {
            mi: MOUSEINPUT { dx, dy, mouseData: data as DWORD, dwFlags: flags, time: 0, dwExtraInfo: FREEFALL_EVENT_TAG },
        },
    }
}

/// How many of the events Windows took.
fn send_input(events: &[INPUT]) -> usize {
    unsafe { SendInput(events.len() as UINT, events.as_ptr(), size_of::<INPUT>() as i32) as usize }
}

type Sender<'a> = &'a dyn Fn(&[INPUT]) -> usize;

/// The keys and buttons pip holds down. They are let go when this ends, on every
/// way out: a key left down would change what the user types next.
struct Held<'a> {
    send: Sender<'a>,
    gap: Duration,
    ups: Vec<INPUT>,
}

impl<'a> Held<'a> {
    fn new(send: Sender<'a>, gap_ms: u64) -> Self {
        Held { send, gap: Duration::from_millis(gap_ms), ups: Vec::new() }
    }

    fn press(&mut self, [down, up]: [INPUT; 2]) -> Result<(), InputError> {
        if (self.send)(&[down]) != 1 {
            return Err(InputError::blocked());
        }
        self.ups.push(up);
        Ok(())
    }

    /// Sends pairs of down and up in one go.
    fn tap(&mut self, pairs: &[INPUT]) -> Result<(), InputError> {
        let taken = (self.send)(pairs);
        if taken >= pairs.len() {
            return Ok(());
        }
        if taken % 2 == 1 {
            self.ups.push(pairs[taken]);
        }
        Err(InputError::blocked())
    }

    fn let_go(&mut self) -> Result<(), InputError> {
        let mut all = true;
        while let Some(up) = self.ups.pop() {
            all &= (0..3).any(|again| {
                if again > 0 {
                    thread::sleep(Duration::from_millis(5));
                }
                (self.send)(&[up]) == 1
            });
            if !self.ups.is_empty() {
                thread::sleep(self.gap);
            }
        }
        if all { Ok(()) } else { Err(InputError::blocked()) }
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let _ = self.let_go();
    }
}

/// Waits a moment for the user to let go of a modifier (a push-to-talk chord is
/// often still down when a reply starts), then refuses.
pub(crate) fn modifier_guard(agent_holds: &[u16]) -> Result<(), InputError> {
    let held = || {
        MODIFIER_VKS
            .iter()
            .any(|vk| !agent_holds.contains(vk) && unsafe { (GetAsyncKeyState(*vk as i32) as u16 & 0x8000) != 0 })
    };
    for _ in 0..16 {
        if !held() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(50));
    }
    Err(InputError::new(
        "MODIFIER_HELD",
        "The user is holding Shift, Ctrl, Alt or Win, so nothing was pressed.",
    ))
}

/// Types into the window in front. `expected` is the window an earlier part of
/// the same text went to: if another one is in front now, nothing is typed.
pub(crate) fn send_unicode_text_to(
    text: &str,
    expected: HWND,
    gap_ms: Option<u64>,
) -> Result<(usize, HWND), InputError> {
    let start_hwnd = unsafe { GetForegroundWindow() };
    if expected != 0 && start_hwnd != expected {
        return Err(InputError::off_target("Another window is in front now, so nothing was typed."));
    }
    if text.is_empty() {
        return Ok((0, start_hwnd));
    }
    if is_password_focus(start_hwnd) {
        return Err(InputError::new(
            "PASSWORD_FIELD",
            "Refused: focused control is a password field. Ask the user to enter credentials themselves.",
        ));
    }

    let pieces = pace_typed_pieces(text);
    let gap_ms = gap_ms.unwrap_or(if pieces.len() > 350 { 7 } else { TYPE_GAP_MS });
    let mut total_units = 0usize;

    for (idx, piece) in pieces.iter().enumerate() {
        if idx > 0 {
            thread::sleep(Duration::from_millis(gap_ms));
            let now_hwnd = unsafe { GetForegroundWindow() };
            if start_hwnd != 0 && now_hwnd != 0 && now_hwnd != start_hwnd {
                return Err(InputError::off_target("Interrupted: foreground window changed while typing."));
            }
        }
        total_units += type_piece(&send_input, piece)?;
    }
    Ok((total_units, start_hwnd))
}

fn type_piece(send: Sender, piece: &TypedPiece) -> Result<usize, InputError> {
    let mut held = Held::new(send, 0);
    match *piece {
        TypedPiece::Key(vk) => {
            let scan = unsafe { (MapVirtualKeyW(vk as UINT, 0) & 0xFF) as u16 };
            held.tap(&key_pair(vk, scan))?;
            Ok(1)
        }
        // Both halves of an emoji go in one call, so nothing lands between them.
        TypedPiece::Units(units, len) => {
            let events: Vec<INPUT> = units[..len]
                .iter()
                .flat_map(|&u| [key_input(0, u, KEYEVENTF_UNICODE), key_input(0, u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)])
                .collect();
            held.tap(&events)?;
            Ok(len)
        }
    }
}

pub(crate) fn send_unicode_text_checked(text: &str) -> Result<usize, InputError> {
    send_unicode_text_to(text, 0, None).map(|(units, _)| units)
}

/// The text right after `"key":`. Looks at keys only, so a value that happens
/// to read "text" is not mistaken for the key.
fn json_after_key<'a>(raw: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{}\"", key);
    raw.match_indices(&needle).find_map(|(at, _)| {
        raw[at + needle.len()..]
            .trim_start()
            .strip_prefix(':')
            .map(str::trim_start)
    })
}

fn extract_json_string(raw: &str, key: &str) -> Option<String> {
    let after = json_after_key(raw, key)?;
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
    let after = json_after_key(raw, key)?;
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
    match send_unicode_text_checked(&text) {
        Ok(chars) => format!("{{\"ok\":true,\"characters\":{}}}", chars),
        Err(e) => format!(
            "{{\"ok\":false,\"code\":\"{}\",\"message\":\"Your transcript was kept in Pip; select the field and try again.\",\"error\":\"{}\"}}",
            e.code,
            json_escape(&e.message)
        ),
    }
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
        let minimized = IsIconic(hwnd) != 0;
        // The Alt tap below would open the menu of a window that is in front.
        if !minimized && GetForegroundWindow() == hwnd {
            return;
        }
        ShowWindow(hwnd, if minimized { SW_RESTORE } else { SW_SHOW });
        // Windows lets a process change the window in front only after input from it.
        let _ = Held::new(&send_input, 0).tap(&key_pair(0x12, 0));
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
    }
}

pub(crate) fn focus_window_by_query(query: &str) -> String {
    let q = crate::winrt::fold_diacritics(query.trim());
    if q.is_empty() {
        return "error: no window query provided".to_string();
    }
    let front = unsafe { GetForegroundWindow() };
    let mut matching: Vec<WindowEntry> = enumerate_visible_windows()
        .into_iter()
        .filter(|w| {
            crate::winrt::fold_diacritics(&w.process).contains(&q) || crate::winrt::fold_diacritics(&w.title).contains(&q)
        })
        .collect();
    // An always-on-top window is listed before the one in front.
    matching.sort_by_key(|w| w.hwnd != front);
    match matching.first() {
        Some(win) => {
            focus_hwnd(win.hwnd);
            format!("Focused {}: {}", win.process, win.title)
        }
        None => format!("error: no open window matched \"{}\"", query),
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
        return "error: say what to open".to_string();
    }
    let failed = || format!("error: could not open {}", t);
    let folded = crate::winrt::fold_diacritics(t);
    let clean = crate::shortcuts::without_app_word(&folded);

    if t.starts_with("http://") || t.starts_with("https://") || t.starts_with("ms-") || Path::new(t).exists() {
        if !shell_open(t, None) {
            return failed();
        }
    } else {
        let canonical = match clean {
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
            if !shell_open(launch, None) {
                return failed();
            }
            for _ in 0..16 {
                thread::sleep(Duration::from_millis(90));
                let fg = unsafe { GetForegroundWindow() };
                let proc_name = window_process_name(fg).to_ascii_lowercase();
                let title = window_title(fg);
                if proc_name.contains(expected) || crate::winrt::fold_diacritics(&title).contains(clean) {
                    return format!("Opened {} (foreground: {}, \"{}\")", t, proc_name, title);
                }
            }
        } else {
            let shortcut = crate::shortcuts::find(t, start_menu_shortcuts());
            let launch = shortcut.as_deref().and_then(Path::to_str).unwrap_or(t);
            // An error sends the app to its own search, which knows Store apps too.
            if !shell_open(launch, None) {
                return failed();
            }
        }
    }

    thread::sleep(Duration::from_millis(350));
    let _ = focus_window_by_query(clean);
    let fg = unsafe { GetForegroundWindow() };
    let proc_name = window_process_name(fg);
    let title = window_title(fg);
    format!("Opened {} (foreground: {}, \"{}\")", t, proc_name, title)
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
        "backspace" | "bksp" | "back" => Some(0x08),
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

fn is_modifier_vk(vk: u8) -> bool {
    matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
}

const SHIFT: u8 = 1;
const CTRL: u8 = 2;
const ALT: u8 = 4;

/// Where a keyboard layout has a character: the key, and the modifiers it needs.
type LayoutKey<'a> = &'a dyn Fn(char) -> Option<(u8, u8)>;

/// Reads "ctrl+shift+t" into the keys to press, modifiers first. A key nobody
/// knows is an error: dropping it would press a different shortcut than the one
/// that was asked for.
pub(crate) fn parse_key_chord(key_str: &str, layout_key: LayoutKey) -> Result<Vec<u8>, InputError> {
    let bad = |message: String| InputError::new("BAD_KEY", message);
    let raw = key_str.trim();
    if raw.is_empty() {
        return Err(bad("no key given".to_string()));
    }
    let mut parts: Vec<&str> = raw.split('+').collect();
    // "ctrl++" is Ctrl and the plus key.
    if raw.ends_with("++") {
        parts.truncate(parts.len() - 2);
        parts.push("plus");
    } else if raw == "+" {
        parts = vec!["plus"];
    }

    let mut mods: Vec<u8> = Vec::new();
    let mut keys: Vec<u8> = Vec::new();
    let mut symbols: Vec<char> = Vec::new();
    for part in parts.iter().map(|p| p.trim()) {
        let mut chars = part.chars();
        if let Some(vk) = vk_from_token(part) {
            let list = if is_modifier_vk(vk) { &mut mods } else { &mut keys };
            if !list.contains(&vk) {
                list.push(vk);
            }
        } else if part.eq_ignore_ascii_case("plus") {
            symbols.push('+');
        } else if part.eq_ignore_ascii_case("minus") {
            symbols.push('-');
        } else if let (Some(symbol), None) = (chars.next(), chars.next()) {
            symbols.push(symbol);
        } else {
            return Err(bad(format!("\"{}\" is not a key pip can press", part)));
        }
    }

    let shortcut = mods.iter().any(|&vk| vk != 0x10);
    for symbol in symbols {
        // Zoom in: every layout has this key, and Ctrl+Shift+0 would be another
        // shortcut on layouts that type "=" that way.
        let (vk, needs) = if shortcut && matches!(symbol, '+' | '=') {
            (0xBB, 0)
        } else {
            layout_key(symbol)
                .ok_or_else(|| bad(format!("\"{}\" is not a key on the keyboard layout in use", symbol)))?
        };
        // AltGr is Ctrl and the right Alt key.
        for (need, either, press) in [(SHIFT, [0x10, 0xA0], 0x10), (CTRL, [0x11, 0xA2], 0xA2), (ALT, [0x12, 0xA5], 0xA5)] {
            if needs & need != 0 && !mods.iter().any(|vk| either.contains(vk)) {
                mods.push(press);
            }
        }
        if !keys.contains(&vk) {
            keys.push(vk);
        }
    }
    mods.extend(keys);
    Ok(mods)
}

/// The keyboard layout of the window that gets the keys.
fn layout_in_front() -> isize {
    unsafe {
        let front = GetForegroundWindow();
        let mut thread = GetWindowThreadProcessId(front, std::ptr::null_mut());
        let mut gui: GUITHREADINFO = zeroed();
        gui.cbSize = size_of::<GUITHREADINFO>() as DWORD;
        // The field with the keyboard can belong to another thread than its window.
        if front != 0 && GetGUIThreadInfo(thread, &mut gui) != 0 && gui.hwndFocus != 0 {
            thread = GetWindowThreadProcessId(gui.hwndFocus, std::ptr::null_mut());
        }
        match GetKeyboardLayout(thread) {
            0 => GetKeyboardLayout(0),
            layout => layout,
        }
    }
}

fn layout_key(symbol: char, layout: isize) -> Option<(u8, u8)> {
    let mut units = [0u16; 2];
    let [unit] = *symbol.encode_utf16(&mut units) else {
        return None;
    };
    let found = unsafe { VkKeyScanExW(unit, layout) } as u16;
    let (vk, needs) = ((found & 0xFF) as u8, (found >> 8) as u8);
    if vk == 0xFF || needs & !(SHIFT | CTRL | ALT) != 0 {
        return None;
    }
    // A dead key types nothing and puts an accent on the next letter instead.
    let mut state = [0u8; 256];
    for (need, key) in [(SHIFT, 0x10), (CTRL, 0x11), (ALT, 0x12)] {
        if needs & need != 0 {
            state[key] = 0x80;
        }
    }
    const KEEP_KEYBOARD_STATE: UINT = 4;
    let mut out = [0u16; 8];
    let typed = unsafe {
        ToUnicodeEx(vk as UINT, 0, state.as_ptr(), out.as_mut_ptr(), out.len() as i32, KEEP_KEYBOARD_STATE, layout)
    };
    (typed >= 0).then_some((vk, needs))
}

fn scan_code(vk: u8, layout: isize) -> u16 {
    (unsafe { MapVirtualKeyExW(vk as UINT, 0, layout) } & 0xFF) as u16
}

pub(crate) fn send_key_chord(key_str: &str) -> Result<(), InputError> {
    let layout = layout_in_front();
    let vks = parse_key_chord(key_str, &|symbol| layout_key(symbol, layout))?;
    press_chord(&send_input, &vks, &|vk| scan_code(vk, layout))
}

/// Keys that stay down between two requests, and which hold they belong to.
struct DownKeys {
    id: u64,
    ups: Vec<INPUT>,
}

static DOWN_KEYS: std::sync::Mutex<DownKeys> = std::sync::Mutex::new(DownKeys { id: 0, ups: Vec::new() });
/// A keyboard repeats a key that stays down. Text fields and lists count on it.
const REPEAT_AFTER: Duration = Duration::from_millis(450);
const REPEAT_EVERY: Duration = Duration::from_millis(33);

fn down_keys() -> std::sync::MutexGuard<'static, DownKeys> {
    DOWN_KEYS.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// Presses keys and leaves them down. They come up with `release_keys`, and by
/// themselves after `most`, so a pip that crashed leaves nothing pressed.
fn hold_keys(key_str: &str, most: Duration) -> Result<(), InputError> {
    release_keys(None)?;
    let layout = layout_in_front();
    let vks = parse_key_chord(key_str, &|symbol| layout_key(symbol, layout))?;
    let mut held = Held::new(&send_input, 12);
    for &vk in &vks {
        held.press(key_pair(vk as u16, scan_code(vk, layout)))?;
    }
    let again = vks.last().filter(|vk| !is_modifier_vk(**vk)).map(|&vk| key_pair(vk as u16, scan_code(vk, layout))[0]);
    let id = {
        let mut down = down_keys();
        down.id += 1;
        down.ups = std::mem::take(&mut held.ups);
        down.id
    };
    thread::spawn(move || {
        let since = std::time::Instant::now();
        while since.elapsed() < most {
            thread::sleep(REPEAT_EVERY.min(most.saturating_sub(since.elapsed())));
            // Locked while it repeats, so no key goes down after it was let go.
            let down = down_keys();
            if down.id != id || down.ups.is_empty() {
                return;
            }
            if let Some(key) = again.filter(|_| since.elapsed() >= REPEAT_AFTER) {
                send_input(&[key]);
            }
        }
        let _ = release_keys(Some(id));
    });
    Ok(())
}

/// Lets go of the keys that are down. With an id only if they still belong to it.
fn release_keys(only: Option<u64>) -> Result<(), InputError> {
    let mut down = down_keys();
    if only.is_some_and(|id| id != down.id) {
        return Ok(());
    }
    let mut held = Held::new(&send_input, 0);
    held.ups = std::mem::take(&mut down.ups);
    held.let_go()
}

fn press_chord(send: Sender, vks: &[u8], scan: &dyn Fn(u8) -> u16) -> Result<(), InputError> {
    let mut held = Held::new(send, 12);
    for &vk in vks {
        held.press(key_pair(vk as u16, scan(vk)))?;
        if is_modifier_vk(vk) && vks.len() > 1 {
            thread::sleep(Duration::from_millis(24));
        }
    }
    thread::sleep(Duration::from_millis(24));
    held.let_go()
}

fn extract_json_f64(raw: &str, key: &str) -> Option<f64> {
    let after = json_after_key(raw, key)?;
    if after.starts_with("null") {
        return None;
    }
    let mut num = String::new();
    for ch in after.chars() {
        if ch == '-' || ch == '.' || ch.is_ascii_digit() {
            num.push(ch);
        } else if !num.is_empty() {
            break;
        } else if ch == '"' {
            continue;
        } else {
            break;
        }
    }
    num.parse::<f64>().ok()
}

/// Puts the pointer on a screen pixel. False when Windows did not let it move.
fn move_cursor_with_event(x: i32, y: i32) -> bool {
    unsafe {
        let placed = SetCursorPos(x, y) != 0;
        let (Some(nx), Some(ny)) = (
            absolute_virtual_coord(x as f64, GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN)),
            absolute_virtual_coord(y as f64, GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)),
        ) else {
            // Outside every screen: SetCursorPos stopped at the nearest edge.
            return placed;
        };
        let flags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
        send_input(&[mouse_input(flags, nx, ny, 0)]) == 1
    }
}

fn click_count(button: &str) -> usize {
    match button {
        "triple" => 3,
        "double" => 2,
        _ => 1,
    }
}

/// The button-down message of each click. Windows makes a double click only out
/// of real input, so a posted one has to say it itself.
fn press_messages(clicks: usize, down: UINT, double_click: Option<UINT>) -> Vec<UINT> {
    (0..clicks).map(|n| if n % 2 == 1 { double_click.unwrap_or(down) } else { down }).collect()
}

/// The process of a window that Chromium draws, which takes a pen as a pointer of
/// its own.
fn chromium_process(hwnd: HWND) -> Option<u32> {
    let mut name = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32) }.max(0) as usize;
    if !String::from_utf16_lossy(&name[..len]).starts_with("Chrome_") {
        return None;
    }
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut process) };
    Some(process)
}

pub(crate) fn user32_function(name: &'static [u8]) -> Option<unsafe extern "system" fn() -> isize> {
    let library: Vec<u16> = "user32.dll\0".encode_utf16().collect();
    unsafe { GetProcAddress(GetModuleHandleW(library.as_ptr()), name.as_ptr()) }
}

pub(crate) fn cursor() -> (i32, i32) {
    let mut at = POINT::default();
    unsafe { GetCursorPos(&mut at) };
    (at.x, at.y)
}

pub(crate) fn put_cursor((x, y): (i32, i32)) -> bool {
    move_cursor_with_event(x, y)
}

pub(crate) fn mouse_button_down() -> bool {
    [1, 2, 4].iter().any(|&button| unsafe { GetAsyncKeyState(button) as u16 & 0x8000 != 0 })
}

/// Does something with the user's mouse and puts it back.
pub(crate) fn with_mouse(action: impl FnOnce() -> bool) -> bool {
    let before = cursor();
    let done = action();
    thread::sleep(Duration::from_millis(12));
    put_cursor(before);
    done
}

/// Two pixels aside and back, so that the window under the mouse gets a real
/// mouse message. Mouse acceleration may round the way back.
pub(crate) fn nudge_mouse() {
    let before = cursor();
    send_input(&[mouse_input(MOUSEEVENTF_MOVE, 2, 0, 0), mouse_input(MOUSEEVENTF_MOVE, -2, 0, 0)]);
    let now = cursor();
    if now != before && (now.0 - before.0).abs() <= 4 && now.1 == before.1 {
        put_cursor(before);
    }
}

/// The Chromium program under a pixel.
pub(crate) fn process_at((x, y): (i32, i32)) -> Option<u32> {
    chromium_process(unsafe { WindowFromPoint(POINT { x, y }) })
}

pub(crate) fn posted_wheel((x, y): (i32, i32), notches: i32) -> bool {
    let hwnd = unsafe { WindowFromPoint(POINT { x, y }) };
    post_mouse_move(hwnd, x, y, 0).is_ok() && post_wheel(hwnd, x, y, notches)
}

fn post_wheel(hwnd: HWND, x: i32, y: i32, notches: i32) -> bool {
    let turn = wheel_amount(notches as i64) as i16 as u16;
    unsafe { PostMessageW(hwnd, WM_MOUSEWHEEL, (turn as WPARAM) << 16, point_lparam(x, y)) != 0 }
}

pub(crate) fn real_click((x, y): (i32, i32), button: &str) -> bool {
    hardware_click(x, y, button, &[]).is_ok()
}

pub(crate) fn real_drag(way: &[(i32, i32)]) -> bool {
    hardware_drag(&send_input, &move_cursor_with_event, way).is_ok()
}

pub(crate) fn real_wheel((x, y): (i32, i32), notches: i32) -> bool {
    hardware_scroll(x, y, notches as i64).is_ok()
}

fn sent(done: bool, message: &str) -> Result<String, &'static str> {
    if done { Ok(message.to_string()) } else { Err("POST_FAILED") }
}

pub(crate) fn background_click_point(x: i32, y: i32, button: &str, borrow: bool) -> Result<String, &'static str> {
    let screen = POINT { x, y };
    let hwnd = unsafe { WindowFromPoint(screen) };
    if hwnd == 0 {
        return Err("OFF_TARGET_WINDOW");
    }
    let proc_name = window_process_name(hwnd);
    if proc_name.eq_ignore_ascii_case("pip") {
        return Err("OFF_TARGET_WINDOW");
    }
    if let Some(done) = crate::hold::click((x, y), chromium_process(hwnd), button, borrow) {
        return sent(done, "click with the resting pointer");
    }
    let mut client = screen;
    unsafe {
        let _ = ScreenToClient(hwnd, &mut client);
    }
    let lparam = point_lparam(client.x, client.y);
    let (down, up, held) = match button {
        "right" => (WM_RBUTTONDOWN, WM_RBUTTONUP, MK_RBUTTON),
        "middle" => (WM_MBUTTONDOWN, WM_MBUTTONUP, MK_MBUTTON),
        _ => (WM_LBUTTONDOWN, WM_LBUTTONUP, MK_LBUTTON),
    };
    // Only classes that ask for double clicks know what the message means.
    let double_click = (down == WM_LBUTTONDOWN && unsafe { GetClassLongW(hwnd, GCL_STYLE) } & CS_DBLCLKS != 0)
        .then_some(WM_LBUTTONDBLCLK);
    for (n, press) in press_messages(click_count(button), down, double_click).into_iter().enumerate() {
        if n > 0 {
            thread::sleep(Duration::from_millis(45));
        }
        unsafe {
            if PostMessageW(hwnd, press, held, lparam) == 0 || PostMessageW(hwnd, up, 0, lparam) == 0 {
                return Err("POST_FAILED");
            }
        }
    }
    if stay_there(hwnd, (x, y)) {
        return Ok("background click posted, and the pointer rests there".to_string());
    }
    Ok(format!("background click posted to {} ({})", proc_name, hwnd))
}

/// After a posted click or drag the pointer stays, as a mouse would, so what
/// opens under it does not close. Only where that leaves the user's mouse alone.
fn stay_there(hwnd: HWND, at: (i32, i32)) -> bool {
    let Some(process) = chromium_process(hwnd) else { return false };
    // The posted messages first: the browser drops them once it sees the pen.
    thread::sleep(Duration::from_millis(30));
    crate::hold::rest(at, process)
}

fn background_target(x: i32, y: i32) -> Result<HWND, &'static str> {
    let hwnd = unsafe { WindowFromPoint(POINT { x, y }) };
    if hwnd == 0 || window_process_name(hwnd).eq_ignore_ascii_case("pip") {
        return Err("OFF_TARGET_WINDOW");
    }
    Ok(hwnd)
}

fn post_mouse_move(hwnd: HWND, x: i32, y: i32, held: WPARAM) -> Result<(), &'static str> {
    let mut point = POINT { x, y };
    if unsafe { ScreenToClient(hwnd, &mut point) } == 0 {
        return Err("OFF_TARGET_WINDOW");
    }
    if unsafe { PostMessageW(hwnd, WM_MOUSEMOVE, held, point_lparam(point.x, point.y)) } == 0 {
        return Err("POST_FAILED");
    }
    Ok(())
}

pub(crate) fn background_hover_point(x: i32, y: i32) -> Result<String, &'static str> {
    let hwnd = background_target(x, y)?;
    if chromium_process(hwnd).is_some_and(|process| crate::hold::rest((x, y), process)) {
        return Ok("the pointer rests there".to_string());
    }
    post_mouse_move(hwnd, x, y, 0)?;
    Ok("background hover posted".to_string())
}

/// The points a drag passes after its first one, spread evenly over the way. At
/// least `steps` of them, and more on a long way, so curves stay round.
pub(crate) fn along(way: &[(i32, i32)], steps: usize) -> Vec<(i32, i32)> {
    let length = |a: (i32, i32), b: (i32, i32)| ((b.0 - a.0) as f64).hypot((b.1 - a.1) as f64);
    let total: f64 = way.windows(2).map(|leg| length(leg[0], leg[1])).sum();
    let steps = if way.len() > 2 { steps.max((total / 12.0) as usize).min(240) } else { steps };
    let mut points = Vec::new();
    for leg in way.windows(2) {
        let (a, b) = (leg[0], leg[1]);
        let part = if total > 0.0 { length(a, b) / total } else { 1.0 };
        let n = ((steps as f64 * part).round() as i32).max(1);
        points.extend((1..=n).map(|i| (a.0 + (b.0 - a.0) * i / n, a.1 + (b.1 - a.1) * i / n)));
    }
    points
}

pub(crate) fn background_drag_points(way: &[(i32, i32)], ms: u64, mouse: bool, borrow: bool) -> Result<String, &'static str> {
    let (Some(&from), Some(&to)) = (way.first(), way.last()) else { return Err("BAD_PATH") };
    let hwnd = background_target(from.0, from.1)?;
    for &(x, y) in &way[1..] {
        if background_target(x, y)? != hwnd {
            return Err("OFF_TARGET_WINDOW");
        }
    }
    if let Some(done) = crate::hold::drag(way, ms, chromium_process(hwnd), mouse, borrow) {
        return sent(done, "drag with the resting pointer");
    }
    let mut start = POINT { x: from.0, y: from.1 };
    if unsafe { ScreenToClient(hwnd, &mut start) } == 0 {
        return Err("OFF_TARGET_WINDOW");
    }
    post_mouse_move(hwnd, from.0, from.1, 0)?;
    if unsafe { PostMessageW(hwnd, WM_LBUTTONDOWN, MK_LBUTTON, point_lparam(start.x, start.y)) } == 0 {
        return Err("POST_FAILED");
    }
    let points = along(way, 12);
    let pause = Duration::from_millis((ms / points.len().max(1) as u64).clamp(4, 35));
    let result = (|| {
        for &(x, y) in &points {
            post_mouse_move(hwnd, x, y, MK_LBUTTON)?;
            thread::sleep(pause);
        }
        Ok(())
    })();
    let mut end = POINT { x: to.0, y: to.1 };
    unsafe { ScreenToClient(hwnd, &mut end); }
    unsafe { PostMessageW(hwnd, WM_LBUTTONUP, 0, point_lparam(end.x, end.y)); }
    result?;
    if stay_there(hwnd, from) {
        return Ok("background drag posted, and the pointer rests where it began".to_string());
    }
    Ok("background drag posted".to_string())
}

/// Notches as a wheel distance. It is read as 16 bits, so more would wrap
/// around and scroll the other way.
fn wheel_amount(notches: i64) -> i32 {
    notches.clamp(-120, 120) as i32 * 120
}

pub(crate) fn background_scroll_point(x: i32, y: i32, delta_notches: i32) -> Result<String, &'static str> {
    let screen = POINT { x, y };
    let hwnd = unsafe { WindowFromPoint(screen) };
    if hwnd == 0 || window_process_name(hwnd).eq_ignore_ascii_case("pip") {
        return Err("OFF_TARGET_WINDOW");
    }
    if let Some(done) = crate::hold::scroll((x, y), delta_notches, chromium_process(hwnd)) {
        return sent(done, "scroll with the resting pointer");
    }
    if !post_wheel(hwnd, x, y, delta_notches) {
        return Err("POST_FAILED");
    }
    Ok("background scroll posted".to_string())
}

/// A real click at a screen pixel, with `mods` held down around it. Refused
/// while the user holds a modifier, which would turn it into another command.
pub(crate) fn hardware_click(x: i32, y: i32, button: &str, mods: &[u8]) -> Result<(), InputError> {
    modifier_guard(&[])?;
    if !move_cursor_with_event(x, y) {
        return Err(InputError::blocked());
    }
    thread::sleep(Duration::from_millis(25));
    let layout = layout_in_front();
    press_button(&send_input, button, mods, &|vk| scan_code(vk, layout))
}

fn press_button(send: Sender, button: &str, mods: &[u8], scan: &dyn Fn(u8) -> u16) -> Result<(), InputError> {
    let (down, up) = match button {
        "right" => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        "middle" => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
        _ => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
    };
    let mut held = Held::new(send, 18);
    for &vk in mods {
        held.press(key_pair(vk as u16, scan(vk)))?;
        thread::sleep(Duration::from_millis(18));
    }
    for n in 0..click_count(button) {
        if n > 0 {
            thread::sleep(Duration::from_millis(55));
        }
        held.tap(&[mouse_input(down, 0, 0, 0), mouse_input(up, 0, 0, 0)])?;
    }
    if !mods.is_empty() {
        thread::sleep(Duration::from_millis(18));
    }
    held.let_go()
}

fn hardware_scroll(x: i32, y: i32, notches: i64) -> Result<(), InputError> {
    if !move_cursor_with_event(x, y) {
        return Err(InputError::blocked());
    }
    thread::sleep(Duration::from_millis(15));
    if send_input(&[mouse_input(MOUSEEVENTF_WHEEL, 0, 0, wheel_amount(notches))]) != 1 {
        return Err(InputError::blocked());
    }
    Ok(())
}

fn hardware_drag(
    send: Sender,
    move_to: &dyn Fn(i32, i32) -> bool,
    way: &[(i32, i32)],
) -> Result<(), InputError> {
    let Some(&from) = way.first() else { return Err(InputError::new("BAD_PATH", "A drag needs a way.")) };
    let go = |x: i32, y: i32| if move_to(x, y) { Ok(()) } else { Err(InputError::blocked()) };
    go(from.0, from.1)?;
    thread::sleep(Duration::from_millis(30));
    let mut held = Held::new(send, 0);
    held.press([mouse_input(MOUSEEVENTF_LEFTDOWN, 0, 0, 0), mouse_input(MOUSEEVENTF_LEFTUP, 0, 0, 0)])?;
    thread::sleep(Duration::from_millis(25));
    for (x, y) in along(way, 14) {
        go(x, y)?;
        thread::sleep(Duration::from_millis(12));
    }
    thread::sleep(Duration::from_millis(25));
    held.let_go()
}

/// The modifiers of a click, such as "ctrl" or "ctrl, shift".
fn parse_click_modifiers(raw: &str) -> Result<Vec<u8>, InputError> {
    let names: Vec<&str> = raw.split([',', ' ', '|', '+']).filter(|p| !p.is_empty()).collect();
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let vks = parse_key_chord(&names.join("+"), &|_| None)?;
    if vks.iter().all(|&vk| is_modifier_vk(vk)) {
        Ok(vks)
    } else {
        Err(InputError::new("BAD_KEY", format!("\"{}\" is not a modifier key", raw.trim())))
    }
}

/// The way of a drag: "x,y x,y x,y" in pixels.
fn read_way(path: &str) -> Result<Vec<(i32, i32)>, InputError> {
    let way: Option<Vec<(i32, i32)>> = path
        .split_whitespace()
        .map(|point| {
            let (x, y) = point.split_once(',')?;
            Some((x.parse().ok()?, y.parse().ok()?))
        })
        .collect();
    way.filter(|way| way.len() > 1).ok_or_else(|| InputError::new("BAD_PATH", "The way of the drag could not be read."))
}

fn posted(message: &str) -> String {
    format!("{{\"ok\":true,\"via\":\"pid-events\",\"message\":\"{}\"}}", json_escape(message))
}

fn execute_input_json(raw: &str) -> String {
    unsafe {
        SetProcessDpiAwarenessContext(-4isize);
    }
    run_input(raw).unwrap_or_else(|e| {
        format!("{{\"ok\":false,\"code\":\"{}\",\"error\":\"{}\"}}", e.code, json_escape(&e.message))
    })
}

fn run_input(raw: &str) -> Result<String, InputError> {
    let action = extract_json_string(raw, "action").unwrap_or_default();
    let background = raw.contains("\"background\":true");
    let borrow = raw.contains("\"borrow\":true");
    let number = |key: &str, or: i32| extract_json_i64(raw, key).map_or(or, |v| v.clamp(i32::MIN as i64, i32::MAX as i64) as i32);
    let (x, y) = (number("x", 0), number("y", 0));
    match action.as_str() {
        "move" => {
            if background {
                return background_hover_point(x, y)
                    .map(|message| posted(&message))
                    .map_err(|code| InputError::new(code, code));
            }
            if !move_cursor_with_event(x, y) {
                return Err(InputError::blocked());
            }
        }
        "release" => {
            crate::hold::release();
            return Ok(posted("released"));
        }
        "resting" => return Ok(posted(if crate::hold::resting() { "resting" } else { "gone" })),
        "click" => {
            let button = extract_json_string(raw, "button").unwrap_or_else(|| "left".to_string());
            let mods = parse_click_modifiers(&extract_json_string(raw, "modifiers").unwrap_or_default())?;
            if background && !mods.is_empty() {
                return Err(InputError::new("UNSUPPORTED", "background clicks cannot hold modifiers"));
            }
            if background {
                return background_click_point(x, y, &button, borrow)
                    .map(|message| posted(&message))
                    .map_err(|code| InputError::new(code, code));
            }
            hardware_click(x, y, &button, &mods)?;
        }
        "scroll" => {
            let notches = extract_json_i64(raw, "delta").unwrap_or(-3);
            if background {
                // No real wheel instead: that would move the user's pointer.
                let done = background_scroll_point(x, y, notches.clamp(-120, 120) as i32);
                if done.is_ok() && raw.contains("\"rest\":true") {
                    // Only where that leaves the user's mouse alone.
                    if let Some(process) = background_target(x, y).ok().and_then(chromium_process) {
                        crate::hold::rest((x, y), process);
                    }
                }
                return done
                    .map(|message| posted(&message))
                    .map_err(|code| InputError::new(code, code));
            }
            hardware_scroll(x, y, notches)?;
        }
        "drag" => {
            let way = match extract_json_string(raw, "path") {
                Some(path) => read_way(&path)?,
                None => vec![(number("fromX", x), number("fromY", y)), (number("toX", x), number("toY", y))],
            };
            if background {
                let ms = extract_json_i64(raw, "ms").unwrap_or(180).clamp(48, 4000) as u64;
                return background_drag_points(&way, ms, raw.contains("\"mouse\":true"), borrow)
                    .map(|message| posted(&message))
                    .map_err(|code| InputError::new(code, code));
            }
            hardware_drag(&send_input, &move_cursor_with_event, &way)?;
        }
        "type" => {
            modifier_guard(&[])?;
            let text = extract_json_string(raw, "text").unwrap_or_default();
            let expected = extract_json_i64(raw, "hwnd").unwrap_or(0) as HWND;
            let gap = extract_json_i64(raw, "gapMs").map(|g| g.clamp(1, 60) as u64);
            let (chars, hwnd) = send_unicode_text_to(&text, expected, gap)?;
            return Ok(format!(
                "{{\"ok\":true,\"via\":\"hid-events\",\"characters\":{},\"hwnd\":{}}}",
                chars, hwnd
            ));
        }
        "key" => {
            modifier_guard(&[])?;
            send_key_chord(&extract_json_string(raw, "key").unwrap_or_default())?;
        }
        "key_down" => {
            modifier_guard(&[])?;
            let ms = extract_json_i64(raw, "ms").unwrap_or(1000).clamp(20, 12_000) as u64;
            hold_keys(&extract_json_string(raw, "key").unwrap_or_default(), Duration::from_millis(ms))?;
        }
        "key_up" => release_keys(None)?,
        other => return Err(InputError::new("BAD_ACTION", format!("\"{}\" is not an input action", other))),
    }
    Ok("{\"ok\":true,\"via\":\"hid-events\"}".to_string())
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
                && !crate::shortcuts::name_is_no_app(clean)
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
    let layout = unsafe { GetKeyboardLayout(0) };
    // A key that is unknown gives no hotkey: without it, Ctrl alone would do.
    parse_key_chord(shortcut, &|symbol| layout_key(symbol, layout))
        .map(|vks| vks.into_iter().map(i32::from).collect())
        .unwrap_or_default()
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
                let res = execute_input_json(trimmed);
                if res.contains("\"ok\":false") {
                    let err_msg = extract_json_string(&res, "error")
                        .unwrap_or_else(|| "input rejected".to_string());
                    format!(
                        "{{\"id\":{},\"ok\":false,\"error\":\"{}\",\"data\":{}}}",
                        id,
                        json_escape(&err_msg),
                        res
                    )
                } else {
                    format!("{{\"id\":{},\"ok\":true,\"data\":{}}}", id, res)
                }
            }
            "ui_act" => {
                let el_id = extract_json_i64(trimmed, "elementId").unwrap_or(0) as usize;
                let table = extract_json_string(trimmed, "table").unwrap_or_default();
                let act = extract_json_string(trimmed, "action").unwrap_or_else(|| "press".to_string());
                let text = extract_json_string(trimmed, "text");
                let clear = trimmed.contains("\"clear\":true");
                let background = trimmed.contains("\"background\":true");
                let raw_res = crate::winrt::ui_act(el_id, &table, &act, text.as_deref(), clear, background);
                format!("{{\"id\":{},\"ok\":true,\"data\":{}}}", id, raw_res)
            }
            "vault_rects" => {
                let rects_json = visible_password_manager_rects_json();
                format!("{{\"id\":{},\"ok\":true,\"data\":{}}}", id, rects_json)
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
            "ui_focused" => {
                match crate::winrt::ui_focused() {
                    Some(s) => format!("{{\"id\":{},\"ok\":true,\"data\":{}}}", id, s),
                    None => format!("{{\"id\":{},\"ok\":false,\"error\":\"native UI Automation unavailable\"}}", id),
                }
            }
            "text_at" => {
                let x = extract_json_i64(trimmed, "x").unwrap_or(0) as i32;
                let y = extract_json_i64(trimmed, "y").unwrap_or(0) as i32;
                let text = crate::winrt::text_at(x, y).unwrap_or_default();
                format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&text))
            }
            "ui_at_point" => {
                let x = extract_json_i64(trimmed, "x").unwrap_or(0) as i32;
                let y = extract_json_i64(trimmed, "y").unwrap_or(0) as i32;
                match crate::winrt::ui_at_point(x, y) {
                    Some(s) => format!("{{\"id\":{},\"ok\":true,\"data\":{}}}", id, s),
                    None => format!("{{\"id\":{},\"ok\":false,\"error\":\"native UI Automation unavailable\"}}", id),
                }
            }
            "ui_find" => {
                let name = extract_json_string(trimmed, "name").unwrap_or_default();
                let want = extract_json_string(trimmed, "type").unwrap_or_default();
                let app_hint = extract_json_string(trimmed, "app").unwrap_or_default();
                let for_text = trimmed.contains("\"forText\":true");
                match crate::winrt::ui_find(&name, &want, for_text, &app_hint) {
                    Ok(s) => format!("{{\"id\":{},\"ok\":true,\"data\":{}}}", id, s),
                    Err(e) => format!("{{\"id\":{},\"ok\":false,\"error\":\"{}\"}}", id, json_escape(&e)),
                }
            }
            "text_find" => {
                let text = extract_json_string(trimmed, "text").unwrap_or_default();
                let nth = extract_json_i64(trimmed, "nth").unwrap_or(1);
                let near = extract_json_i64(trimmed, "nearX").zip(extract_json_i64(trimmed, "nearY"));
                match crate::winrt::text_find(&text, nth, near) {
                    Ok(s) => format!("{{\"id\":{},\"ok\":true,\"data\":{}}}", id, s),
                    Err(e) => format!("{{\"id\":{},\"ok\":false,\"error\":\"{}\"}}", id, json_escape(&e)),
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
            "ui_som" => {
                let app_hint = extract_json_string(trimmed, "app").unwrap_or_default();
                match crate::winrt::ui_som(&app_hint) {
                    Some(raw_json) => format!("{{\"id\":{},\"ok\":true,\"data\":{}}}", id, raw_json),
                    None => format!("{{\"id\":{},\"ok\":true,\"data\":{{\"window\":\"\",\"process\":\"\",\"url\":\"\",\"elements\":[]}}}}", id),
                }
            }
            "screen_words" => {
                let words = crate::winrt::screen_words().unwrap_or_default();
                format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&words))
            }
            "ocr_region" => {
                let x1 = extract_json_f64(trimmed, "x1").unwrap_or(0.0);
                let y1 = extract_json_f64(trimmed, "y1").unwrap_or(0.0);
                let x2 = extract_json_f64(trimmed, "x2").unwrap_or(1.0);
                let y2 = extract_json_f64(trimmed, "y2").unwrap_or(1.0);
                match crate::winrt::ocr_region(x1, y1, x2, y2) {
                    Some(s) => format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&s)),
                    None => format!("{{\"id\":{},\"ok\":true,\"data\":\"\"}}", id),
                }
            }
            "ui_click" => {
                let name = extract_json_string(trimmed, "name").unwrap_or_default();
                let want = extract_json_string(trimmed, "type").unwrap_or_default();
                let app_hint = extract_json_string(trimmed, "app").unwrap_or_default();
                let text = extract_json_string(trimmed, "text");
                let mouse = trimmed.contains("\"mouse\":true");
                let background = trimmed.contains("\"background\":true");
                let replace = trimmed.contains("\"replace\":true");
                let text = text.as_deref().map(|t| (t, replace));
                match crate::winrt::ui_click(&name, &want, text, &app_hint, mouse, background) {
                    Some(s) => format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&s)),
                    None => format!("{{\"id\":{},\"ok\":false,\"error\":\"native UI Automation unavailable\"}}", id),
                }
            }
            "notepad_new" => {
                let force_new = trimmed.contains("\"forceNew\":true");
                let res = crate::winrt::notepad_new_note(force_new);
                format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&res))
            }
            "notepad_focus" => {
                let res = crate::winrt::notepad_focus();
                format!("{{\"id\":{},\"ok\":true,\"data\":\"{}\"}}", id, json_escape(&res))
            }
            _ => format!("{{\"id\":{},\"ok\":false,\"error\":\"Unknown command\"}}", id),
        };
        let _ = writeln!(stdout, "{}", response);
        let _ = stdout.flush();
    }
    // pip is gone, so nobody would let go of these.
    let _ = release_keys(None);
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
            match crate::winrt::ui_click(name, want, None, app_hint, false, false) {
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

const PASSWORD_MANAGER_APPS: &[&str] = &[
    "1password",
    "bitwarden",
    "keepassxc",
    "keepass",
    "dashlane",
    "lastpass",
    "protonpass",
    "icloudpasswords",
    "nordpass",
    "enpass",
    "roboform",
    "keeperpasswordmanager",
    "credentialuibroker",
];

const PASSWORD_MANAGER_TITLES: &[(&str, &str)] = &[
    ("explorer", "credentialmanager"),
    ("seahorse", "passwordsandkeys"),
    ("kwalletd", "kdewallet"),
];

/// The title of the Credential Manager window in the language of this Windows.
fn credential_manager_title() -> &'static str {
    static TITLE: OnceLock<String> = OnceLock::new();
    TITLE.get_or_init(|| {
        let source = to_wide("@%SystemRoot%\\System32\\Vault.dll,-1");
        let mut buf = [0u16; 256];
        let hr = unsafe { SHLoadIndirectString(source.as_ptr(), buf.as_mut_ptr(), buf.len() as UINT, null()) };
        let len = buf.iter().position(|&u| u == 0).unwrap_or(0);
        if hr == 0 { squash_alnum(&String::from_utf16_lossy(&buf[..len])) } else { String::new() }
    })
}

fn squash_alnum(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub(crate) fn is_password_manager_window(exe_or_proc: &str, title: &str) -> bool {
    is_vault_window(exe_or_proc, title, credential_manager_title())
}

fn is_vault_window(exe_or_proc: &str, title: &str, credential_manager: &str) -> bool {
    let file = exe_or_proc.rsplit(['/', '\\']).next().unwrap_or(exe_or_proc);
    let stem = file
        .strip_suffix(".exe")
        .or_else(|| file.strip_suffix(".EXE"))
        .unwrap_or(file);
    let app = squash_alnum(stem);
    if !app.is_empty() && PASSWORD_MANAGER_APPS.iter().any(|m| app.starts_with(m)) {
        return true;
    }
    let sq_title = squash_alnum(title);
    // Explorer can put the path before the name and its own name after it.
    if !credential_manager.is_empty() && app.starts_with("explorer") && sq_title.contains(credential_manager) {
        return true;
    }
    PASSWORD_MANAGER_TITLES
        .iter()
        .any(|(owner, t)| app.starts_with(owner) && sq_title == *t)
}

fn intersect_rect_f64(a: [f64; 4], b: [f64; 4]) -> Option<[f64; 4]> {
    let x1 = a[0].max(b[0]);
    let y1 = a[1].max(b[1]);
    let x2 = (a[0] + a[2]).min(b[0] + b[2]);
    let y2 = (a[1] + a[3]).min(b[1] + b[3]);
    (x2 > x1 && y2 > y1).then_some([x1, y1, x2 - x1, y2 - y1])
}

pub(crate) fn visible_rect_parts(rect: [f64; 4], above: &[[f64; 4]]) -> Vec<[f64; 4]> {
    let mut parts = vec![rect];
    for hole in above {
        let mut next = Vec::with_capacity(parts.len() + 3);
        for p in parts {
            let Some([hx, hy, hw, hh]) = intersect_rect_f64(p, *hole) else {
                next.push(p);
                continue;
            };
            let [x, y, w, h] = p;
            if hy > y {
                next.push([x, y, w, hy - y]);
            }
            if hy + hh < y + h {
                next.push([x, hy + hh, w, y + h - (hy + hh)]);
            }
            if hx > x {
                next.push([x, hy, hx - x, hh]);
            }
            if hx + hw < x + w {
                next.push([hx + hw, hy, x + w - (hx + hw), hh]);
            }
        }
        parts = next;
    }
    parts
}

struct TopWinProbe {
    rect: [f64; 4],
    is_vault: bool,
    covers: bool,
}

extern "system" fn collect_vault_probe_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return 1;
        }
        let mut cloaked: DWORD = 0;
        let cloaked_res = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut DWORD as *mut core::ffi::c_void,
            size_of::<DWORD>() as DWORD,
        );
        if cloaked_res == 0 && cloaked != 0 {
            return 1;
        }
        let mut r: RECT = zeroed();
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut RECT as *mut core::ffi::c_void,
            size_of::<RECT>() as DWORD,
        ) != 0
        {
            if GetWindowRect(hwnd, &mut r) == 0 {
                return 1;
            }
        }
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        if w <= 2 || h <= 2 {
            return 1;
        }
        let proc_name = window_process_name(hwnd);
        if proc_name.eq_ignore_ascii_case("pip") {
            return 1;
        }
        let title = window_title(hwnd);
        let is_vault = is_password_manager_window(&proc_name, &title);
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let see_through = (ex_style & (WS_EX_LAYERED | WS_EX_TRANSPARENT)) != 0;
        let mut aff: DWORD = 0;
        let excluded = GetWindowDisplayAffinity(hwnd, &mut aff) == 0 || aff != 0;
        let covers = !see_through && !excluded;
        let list = &mut *(lparam as *mut Vec<TopWinProbe>);
        list.push(TopWinProbe {
            rect: [r.left as f64, r.top as f64, w as f64, h as f64],
            is_vault,
            covers,
        });
    }
    1
}

/// The parts of password-manager windows that can be seen, as x, y, width, height.
pub(crate) fn visible_password_manager_rects() -> Vec<[f64; 4]> {
    unsafe {
        SetProcessDpiAwarenessContext(-4isize);
    }
    let mut probes: Vec<TopWinProbe> = Vec::new();
    unsafe {
        EnumWindows(
            collect_vault_probe_proc,
            &mut probes as *mut Vec<TopWinProbe> as LPARAM,
        );
    }
    let mut hidden: Vec<[f64; 4]> = Vec::new();
    let mut above: Vec<[f64; 4]> = Vec::new();
    for p in &probes {
        if p.is_vault {
            hidden.extend(visible_rect_parts(p.rect, &above));
        }
        if p.covers {
            above.push(p.rect);
        }
    }
    hidden
}

fn visible_password_manager_rects_json() -> String {
    let items: Vec<String> = visible_password_manager_rects()
        .into_iter()
        .map(|r| format!("[{:.0},{:.0},{:.0},{:.0}]", r[0], r[1], r[2], r[3]))
        .collect();
    format!("[{}]", items.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freefall_typed_pieces_preserve_surrogate_pairs_and_control_keys() {
        let pieces = pace_typed_pieces("a\r\nb\té😀");
        assert_eq!(pieces.len(), 6);
        assert_eq!(pieces[0], TypedPiece::Units([b'a' as u16, 0], 1));
        assert_eq!(pieces[1], TypedPiece::Key(0x0D));
        assert_eq!(pieces[2], TypedPiece::Units([b'b' as u16, 0], 1));
        assert_eq!(pieces[3], TypedPiece::Key(0x09));
        // Emoji surrogate pair stays intact inside a single SendInput batch.
        match pieces[5] {
            TypedPiece::Units(_, len) => assert_eq!(len, 2),
            _ => panic!("expected surrogate pair units"),
        }
    }

    #[test]
    fn freefall_virtual_desktop_coords_and_lparams_pack_cleanly() {
        assert_eq!(absolute_virtual_coord(0.0, 0, 1920), Some(17));
        assert_eq!(absolute_virtual_coord(1919.0, 0, 1920), Some(65519));
        assert_eq!(absolute_virtual_coord(-10.0, 0, 1920), None);
        assert_eq!(point_lparam(10, 20), 0x0014_000A);
        assert_eq!(point_lparam(-1, 0), 0x0000_FFFF);
        assert_eq!(key_lparam(WM_KEYDOWN, 0x1C, false), 0x001C_0001);
        assert_eq!(key_lparam(WM_KEYUP, 0x1C, false) as u32, 0xC01C_0001);
        assert!(is_extended_vk(0x28));
        assert!(!is_extended_vk(b'A' as u16));
    }

    /// The keys that differ on a Bosnian keyboard.
    fn bosnian(symbol: char) -> Option<(u8, u8)> {
        Some(match symbol {
            '/' => (b'7', SHIFT),
            '=' => (b'0', SHIFT),
            '+' => (0xBB, 0),
            '-' => (0xBD, 0),
            '[' => (b'F', CTRL | ALT),
            'š' => (0xDB, 0),
            _ => return None,
        })
    }

    fn chord(keys: &str) -> Result<Vec<u8>, &'static str> {
        parse_key_chord(keys, &bosnian).map_err(|e| e.code)
    }

    #[test]
    fn key_chords_are_all_or_nothing() {
        assert_eq!(chord("Ctrl+S"), Ok(vec![0x11, b'S']));
        assert_eq!(chord("ctrl+shift+t"), Ok(vec![0x11, 0x10, b'T']));
        assert_eq!(chord("ctrl+ctrl+c"), Ok(vec![0x11, b'C']));
        assert_eq!(chord("f5"), Ok(vec![0x74]));
        assert_eq!(chord("ctrl+banana"), Err("BAD_KEY"));
        assert_eq!(chord("win+printscreen"), Err("BAD_KEY"));
        assert_eq!(chord("ctrl+"), Err("BAD_KEY"));
        assert_eq!(chord(""), Err("BAD_KEY"));
    }

    #[test]
    fn symbols_are_pressed_where_the_layout_has_them() {
        assert_eq!(chord("/"), Ok(vec![0x10, b'7']));
        assert_eq!(chord("ctrl+/"), Ok(vec![0x11, 0x10, b'7']));
        assert_eq!(chord("shift+/"), Ok(vec![0x10, b'7']));
        assert_eq!(chord("["), Ok(vec![0xA2, 0xA5, b'F']));
        assert_eq!(chord("ctrl+["), Ok(vec![0x11, 0xA5, b'F']));
        assert_eq!(chord("š"), Ok(vec![0xDB]));
        assert_eq!(chord("minus"), Ok(vec![0xBD]));
        assert_eq!(chord("\\"), Err("BAD_KEY"));
        assert_eq!(chord("ctrl+😀"), Err("BAD_KEY"));
        // Alone they are characters, with Ctrl they zoom.
        assert_eq!(chord("+"), Ok(vec![0xBB]));
        assert_eq!(chord("="), Ok(vec![0x10, b'0']));
        assert_eq!(chord("ctrl++"), Ok(vec![0x11, 0xBB]));
        assert_eq!(chord("ctrl+="), Ok(vec![0x11, 0xBB]));
    }

    #[test]
    fn a_click_takes_modifiers_only() {
        let mods = |raw: &str| parse_click_modifiers(raw).map_err(|e| e.code);
        assert_eq!(mods(""), Ok(vec![]));
        assert_eq!(mods("ctrl"), Ok(vec![0x11]));
        assert_eq!(mods("ctrl, shift"), Ok(vec![0x11, 0x10]));
        assert_eq!(mods("ctrl|alt"), Ok(vec![0x11, 0x12]));
        assert_eq!(mods("ctrl+a"), Err("BAD_KEY"));
        assert_eq!(mods("hyper"), Err("BAD_KEY"));
    }

    /// Notes what is sent, takes only the events up to `limit` and everything
    /// that lets go. What it leaves in `down` is stuck.
    struct FakeWindows {
        room: std::cell::Cell<usize>,
        down: std::cell::RefCell<Vec<(DWORD, u16)>>,
        seen: std::cell::RefCell<Vec<(DWORD, u16, bool)>>,
    }

    impl FakeWindows {
        fn with_room(room: usize) -> Self {
            FakeWindows { room: room.into(), down: Default::default(), seen: Default::default() }
        }

        /// (kind, key or button, is it an up event)
        fn read(event: &INPUT) -> (DWORD, u16, bool) {
            unsafe {
                if event.r#type == INPUT_KEYBOARD {
                    let ki = event.u.ki;
                    assert_eq!(ki.dwExtraInfo, FREEFALL_EVENT_TAG);
                    return (INPUT_KEYBOARD, if ki.wVk == 0 { ki.wScan } else { ki.wVk }, ki.dwFlags & KEYEVENTF_KEYUP != 0);
                }
                let mi = event.u.mi;
                assert_eq!(mi.dwExtraInfo, FREEFALL_EVENT_TAG);
                let ups = MOUSEEVENTF_LEFTUP | MOUSEEVENTF_RIGHTUP | MOUSEEVENTF_MIDDLEUP;
                let up = mi.dwFlags & ups != 0;
                (INPUT_MOUSE, if up { mi.dwFlags >> 1 } else { mi.dwFlags } as u16, up)
            }
        }

        fn take(&self, events: &[INPUT]) -> usize {
            for (n, event) in events.iter().enumerate() {
                let (kind, key, up) = Self::read(event);
                // Letting go is always possible here, blocked presses are not.
                let alone = events.len() == 1;
                if !(up && alone) {
                    if self.room.get() == 0 {
                        return n;
                    }
                    self.room.set(self.room.get() - 1);
                }
                if up {
                    self.down.borrow_mut().retain(|d| *d != (kind, key));
                } else {
                    self.down.borrow_mut().push((kind, key));
                }
                self.seen.borrow_mut().push((kind, key, up));
            }
            events.len()
        }
    }

    #[test]
    fn nothing_stays_down_when_windows_stops_taking_input() {
        let run = |room: usize, what: &dyn Fn(Sender) -> Result<(), InputError>| {
            let windows = FakeWindows::with_room(room);
            let result = what(&|e: &[INPUT]| windows.take(e)).map_err(|e| e.code);
            assert!(windows.down.borrow().is_empty(), "stuck with room for {}: {:?}", room, windows.down.borrow());
            result
        };
        let keys = |send: Sender| press_chord(send, &[0x11, 0x10, b'T'], &|_| 0);
        let click = |send: Sender| press_button(send, "double", &[0x11], &|_| 0);
        let drag = |send: Sender| hardware_drag(send, &|_, _| true, &[(0, 0), (140, 70)]);
        let emoji = |send: Sender| type_piece(send, &TypedPiece::Units([0xD83D, 0xDE00], 2)).map(|_| ());
        let enter = |send: Sender| type_piece(send, &TypedPiece::Key(0x0D)).map(|_| ());
        let all: [(&dyn Fn(Sender) -> Result<(), InputError>, usize); 5] =
            [(&keys, 3), (&click, 5), (&drag, 1), (&emoji, 4), (&enter, 2)];
        for (what, needs) in all {
            for room in 0..needs {
                assert_eq!(run(room, what), Err("INPUT_BLOCKED"));
            }
            assert_eq!(run(needs, what), Ok(()));
        }
    }

    #[test]
    fn a_drag_that_cannot_move_lets_the_button_go() {
        let windows = FakeWindows::with_room(9);
        let moves = std::cell::Cell::new(0);
        let move_to = |_: i32, _: i32| {
            moves.set(moves.get() + 1);
            moves.get() < 5
        };
        let result = hardware_drag(&|e: &[INPUT]| windows.take(e), &move_to, &[(0, 0), (140, 70)]);
        assert_eq!(result, Err(InputError::blocked()));
        let button = MOUSEEVENTF_LEFTDOWN as u16;
        assert_eq!(*windows.seen.borrow(), vec![(INPUT_MOUSE, button, false), (INPUT_MOUSE, button, true)]);
    }

    #[test]
    fn a_release_that_never_works_is_reported() {
        let only_down = |e: &[INPUT]| usize::from(!FakeWindows::read(&e[0]).2);
        assert_eq!(press_chord(&only_down, &[b'A'], &|_| 0), Err(InputError::blocked()));
    }

    #[test]
    fn a_drag_follows_its_way_and_ends_where_it_should() {
        assert_eq!(along(&[(0, 0), (140, 70)], 14)[..2], [(10, 5), (20, 10)]);
        assert_eq!(along(&[(5, 5), (5, 5)], 14).last(), Some(&(5, 5)));
        let corner = along(&[(0, 0), (120, 0), (120, 240)], 12);
        assert!(corner.contains(&(120, 0)), "a corner must not be cut");
        assert_eq!(corner.last(), Some(&(120, 240)));
        assert!(corner.len() >= 29 && corner.len() <= 240);
        assert_eq!(read_way("1,2 -30,4").unwrap(), [(1, 2), (-30, 4)]);
        for bad in ["", "1,2", "1,2 x,4", "1 2"] {
            assert_eq!(read_way(bad).map_err(|e| e.code), Err("BAD_PATH"), "{bad}");
        }
    }

    #[test]
    fn wheel_amounts_fit_the_message() {
        assert_eq!(wheel_amount(-3), -360);
        assert_eq!(wheel_amount(-300), -14400);
        assert_eq!(wheel_amount(i64::MAX), 14400);
        assert!(i16::try_from(wheel_amount(i64::MIN)).is_ok());
    }

    #[test]
    fn a_posted_double_click_says_so() {
        let (down, double) = (WM_LBUTTONDOWN, WM_LBUTTONDBLCLK);
        assert_eq!(press_messages(click_count("left"), down, Some(double)), vec![down]);
        assert_eq!(press_messages(click_count("double"), down, Some(double)), vec![down, double]);
        assert_eq!(press_messages(click_count("triple"), down, Some(double)), vec![down, double, down]);
        assert_eq!(press_messages(click_count("double"), down, None), vec![down, down]);
    }

    #[test]
    fn input_that_makes_no_sense_is_refused() {
        assert!(execute_input_json(r#"{"action":"teleport"}"#).contains("\"code\":\"BAD_ACTION\""));
        assert!(execute_input_json(r#"{"action":"click","modifiers":"ctrl+a"}"#).contains("\"code\":\"BAD_KEY\""));
    }

    #[test]
    fn json_values_are_not_mistaken_for_keys() {
        let raw = r#"{"cmd":"ui_click","type":"text","app":"notepad","nth": 2,"note":"say \"nth\": 9"}"#;
        assert_eq!(extract_json_string(raw, "text"), None);
        assert_eq!(extract_json_string(raw, "app").as_deref(), Some("notepad"));
        assert_eq!(extract_json_i64(raw, "nth"), Some(2));
        let typed = r#"{"text":"a \"hwnd\": 7 b","hwnd":42}"#;
        assert_eq!(extract_json_i64(typed, "hwnd"), Some(42));
    }

    #[test]
    fn freefall_password_manager_detection_and_visible_vault_clipping() {
        assert!(is_password_manager_window(r"C:\Program Files\1Password\1Password.exe", ""));
        assert!(is_password_manager_window("Bitwarden.exe", ""));
        assert!(is_password_manager_window("KeePassXC", ""));
        assert!(is_password_manager_window("CredentialUIBroker.exe", "Windows Security"));
        assert!(is_password_manager_window("explorer.exe", "Credential Manager"));
        assert!(!is_password_manager_window("chrome.exe", "Credential Manager"));
        assert!(!is_password_manager_window("notepad.exe", "passwords.txt"));
        for app in ["iCloudPasswords.exe", "NordPass", "Enpass.exe", "RoboForm.exe", "KeeperPasswordManager.exe"] {
            assert!(is_password_manager_window(app, ""), "{}", app);
        }
        let title = squash_alnum("Upravitelj akreditiva");
        assert!(is_vault_window("explorer", "Upravitelj akreditiva", &title));
        assert!(is_vault_window("explorer", "Upravljačka ploča\\Upravitelj akreditiva", &title));
        assert!(!is_vault_window("explorer", "Dokumenti", &title));
        assert!(!is_vault_window("explorer", "Dokumenti", ""));

        let vault = [0.0, 0.0, 300.0, 200.0];
        let clipped = visible_rect_parts(vault, &[[100.0, 0.0, 400.0, 300.0]]);
        assert_eq!(clipped, vec![[0.0, 0.0, 100.0, 200.0]]);
    }
}
