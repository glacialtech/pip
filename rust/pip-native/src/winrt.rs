#![allow(non_snake_case, dead_code, unused_imports)]

use std::mem::size_of;
use std::sync::Once;
use std::thread;
use std::time::Duration;

use windows::core::{Interface, BSTR, HSTRING};
use windows::Foundation::Rect;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::{OcrEngine, OcrResult};
use windows::Security::Cryptography::CryptographicBuffer;
use windows::Win32::Foundation::{CloseHandle, BOOL, HANDLE, HWND, LPARAM};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationExpandCollapsePattern,
    IUIAutomationInvokePattern, IUIAutomationSelectionItemPattern, IUIAutomationTogglePattern,
    IUIAutomationValuePattern, TreeScope_Descendants, UIA_ExpandCollapsePatternId,
    UIA_InvokePatternId, UIA_SelectionItemPatternId, UIA_TogglePatternId, UIA_ValuePatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowThreadProcessId,
    IsWindowVisible,
};
use windows::core::PWSTR;

const SRCCOPY: u32 = 0x00CC0020;
const MONITOR_DEFAULTTOPRIMARY: u32 = 1;
const MONITOR_DEFAULTTONEAREST: u32 = 2;
const MOUSEEVENTF_LEFTDOWN: u32 = 0x0002;
const MOUSEEVENTF_LEFTUP: u32 = 0x0004;
const MOUSEEVENTF_RIGHTDOWN: u32 = 0x0008;
const MOUSEEVENTF_RIGHTUP: u32 = 0x0010;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PointC {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RectC {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct MonitorInfoC {
    cbSize: u32,
    rcMonitor: RectC,
    rcWork: RectC,
    dwFlags: u32,
}

#[repr(C)]
struct BitmapInfoHeaderC {
    biSize: u32,
    biWidth: i32,
    biHeight: i32,
    biPlanes: u16,
    biBitCount: u16,
    biCompression: u32,
    biSizeImage: u32,
    biXPelsPerMeter: i32,
    biYPelsPerMeter: i32,
    biClrUsed: u32,
    biClrImportant: u32,
}

#[repr(C)]
struct BitmapInfoC {
    header: BitmapInfoHeaderC,
    colors: [u32; 1],
}

#[link(name = "user32")]
extern "system" {
    fn SetProcessDpiAwarenessContext(value: isize) -> i32;
    fn GetCursorPos(p: *mut PointC) -> i32;
    fn MonitorFromPoint(p: PointC, flags: u32) -> isize;
    fn GetMonitorInfoW(hmon: isize, mi: *mut MonitorInfoC) -> i32;
    fn GetDC(hwnd: isize) -> isize;
    fn ReleaseDC(hwnd: isize, hdc: isize) -> i32;
    fn SetCursorPos(x: i32, y: i32) -> i32;
    fn mouse_event(flags: u32, dx: u32, dy: u32, data: u32, extra: usize);
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: isize) -> isize;
    fn CreateCompatibleBitmap(hdc: isize, w: i32, h: i32) -> isize;
    fn SelectObject(hdc: isize, obj: isize) -> isize;
    fn BitBlt(dst: isize, x: i32, y: i32, w: i32, h: i32, src: isize, sx: i32, sy: i32, rop: u32) -> i32;
    fn GetDIBits(hdc: isize, bmp: isize, start: u32, lines: u32, bits: *mut u8, info: *mut BitmapInfoC, usage: u32) -> i32;
    fn DeleteObject(obj: isize) -> i32;
    fn DeleteDC(hdc: isize) -> i32;
}

fn sleep_ms(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}

static COM_INIT: Once = Once::new();
fn ensure_com() {
    COM_INIT.call_once(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    });
}

struct Capture {
    px: Vec<u8>,
    w: i32,
    h: i32,
    origin_x: i32,
    origin_y: i32,
}

pub fn primary_monitor_rect() -> (i32, i32, i32, i32) {
    unsafe {
        SetProcessDpiAwarenessContext(-4isize);
        let hmon = MonitorFromPoint(PointC { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        if hmon != 0 {
            let mut mi = MonitorInfoC {
                cbSize: size_of::<MonitorInfoC>() as u32,
                rcMonitor: RectC::default(),
                rcWork: RectC::default(),
                dwFlags: 0,
            };
            if GetMonitorInfoW(hmon, &mut mi) != 0 {
                let r = mi.rcMonitor;
                let w = (r.right - r.left).max(1);
                let h = (r.bottom - r.top).max(1);
                return (r.left, r.top, w, h);
            }
        }
        (0, 0, 1920, 1080)
    }
}

fn monitor_under_cursor() -> Option<(i32, i32, i32, i32)> {
    Some(primary_monitor_rect())
}

fn capture_screen() -> Option<Capture> {
    let (ox, oy, w, h) = monitor_under_cursor()?;
    if w <= 0 || h <= 0 {
        return None;
    }
    unsafe {
        let screen = GetDC(0);
        if screen == 0 {
            return None;
        }
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp);
        let blt = BitBlt(mem, 0, 0, w, h, screen, ox, oy, SRCCOPY);
        let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
        let mut bi = BitmapInfoC {
            header: BitmapInfoHeaderC {
                biSize: size_of::<BitmapInfoHeaderC>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: 0,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            colors: [0],
        };
        let got = GetDIBits(mem, bmp, 0, h as u32, buf.as_mut_ptr(), &mut bi, 0);
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
        ReleaseDC(0, screen);
        if blt == 0 || got == 0 {
            return None;
        }
        for px in buf.chunks_exact_mut(4) {
            px[3] = 0xFF;
        }
        Some(Capture { px: buf, w, h, origin_x: ox, origin_y: oy })
    }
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

fn run_ocr(cap: &Capture) -> Option<Vec<OcrLine>> {
    ensure_com();
    let buffer = CryptographicBuffer::CreateFromByteArray(&cap.px).ok()?;
    let bmp = SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, cap.w, cap.h).ok()?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().ok()?;
    let result: OcrResult = engine.RecognizeAsync(&bmp).ok()?.get().ok()?;
    Some(extract_lines(&result))
}

fn extract_lines(result: &OcrResult) -> Vec<OcrLine> {
    let mut out = Vec::new();
    let lines = match result.Lines() {
        Ok(l) => l,
        Err(_) => return out,
    };
    let line_count = lines.Size().unwrap_or(0);
    for li in 0..line_count {
        let line = match lines.GetAt(li) {
            Ok(l) => l,
            Err(_) => continue,
        };
        let text = line.Text().map(|t| t.to_string()).unwrap_or_default();
        let mut words = Vec::new();
        if let Ok(ws) = line.Words() {
            let wc = ws.Size().unwrap_or(0);
            for wi in 0..wc {
                if let Ok(word) = ws.GetAt(wi) {
                    let r: Rect = word.BoundingRect().unwrap_or(Rect {
                        X: 0.0,
                        Y: 0.0,
                        Width: 0.0,
                        Height: 0.0,
                    });
                    let t = word.Text().map(|t| t.to_string()).unwrap_or_default();
                    words.push(OcrWord {
                        x: r.X as f64,
                        y: r.Y as f64,
                        w: r.Width as f64,
                        h: r.Height as f64,
                        text: t,
                    });
                }
            }
        }
        out.push(OcrLine { text, words });
    }
    out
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
    s.to_lowercase()
        .trim_matches(|c: char| ".,:;!?()[]{}\"'\u{2026}".contains(c))
        .to_string()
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
    } else if joined.starts_with(q)
        || (q.starts_with(joined) && joined.len() >= 3.max(q.len().saturating_sub(2)))
    {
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
            let mut parts = Vec::with_capacity(m);
            for k in 0..m {
                parts.push(clean_word(&ws[i + k].text));
            }
            let joined = parts.join(" ");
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
                    hits.push(Hit {
                        s,
                        x: (x1 + x2) / 2.0,
                        y: (y1 + y2) / 2.0,
                        t: l.text.clone(),
                    });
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

pub fn screen_text(filter: &str) -> Option<String> {
    let cap = capture_screen()?;
    let lines = run_ocr(&cap)?;
    let f = filter.to_lowercase();
    let mut out: Vec<String> = Vec::new();
    for l in &lines {
        if !f.is_empty() && !l.text.to_lowercase().contains(&f) {
            continue;
        }
        let (cx, cy) = box_center(&l.words);
        let fx = cx / cap.w as f64;
        let fy = cy / cap.h as f64;
        let txt: String = l.text.chars().take(90).collect();
        out.push(format!("{} @ ({:.3}, {:.3})", txt, fx, fy));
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

pub fn locate_text(query: &str) -> Option<String> {
    let q = query.trim().to_lowercase();
    if q.split_whitespace().count() == 0 {
        return Some("NOTFOUND".to_string());
    }
    let cap = capture_screen()?;
    let lines = run_ocr(&cap)?;
    let mut hits = find_hits(&lines, &q);
    if hits.is_empty() {
        return Some("NOTFOUND".to_string());
    }
    sort_hits(&mut hits);
    let h = &hits[0];
    let fx = h.x / cap.w as f64;
    let fy = h.y / cap.h as f64;
    Some(format!("{:.4} {:.4}", fx, fy))
}

pub fn click_text(text: &str, nth: i64, button: &str, double: bool) -> Option<String> {
    let q = text.trim().to_lowercase();
    let cap = capture_screen()?;
    let lines = run_ocr(&cap)?;
    let mut hits = find_hits(&lines, &q);
    if hits.is_empty() {
        return Some(format!(
            "error: '{}' isn't visible on screen right now. Look at the screen or use screen_text; the item may be inside a menu or need a keyboard shortcut / the app's command search.",
            q
        ));
    }
    sort_hits(&mut hits);
    let best = hits[0].s;
    let pool: Vec<&Hit> = hits.iter().filter(|h| h.s == best).collect();
    let n = (nth.max(1) as usize).min(pool.len());
    let h = pool[n - 1];
    let absx = cap.origin_x + h.x.round() as i32;
    let absy = cap.origin_y + h.y.round() as i32;
    let (down, up) = if button == "right" {
        (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
    } else {
        (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
    };
    unsafe {
        SetCursorPos(absx, absy);
        sleep_ms(60);
        if double {
            mouse_event(down, 0, 0, 0, 0);
            mouse_event(up, 0, 0, 0, 0);
            sleep_ms(70);
        }
        mouse_event(down, 0, 0, 0, 0);
        mouse_event(up, 0, 0, 0, 0);
    }
    let kind = ["exact", "starts with", "contains"][h.s.min(2) as usize];
    let fx = h.x / cap.w as f64;
    let fy = h.y / cap.h as f64;
    let mut msg = format!("clicked '{}' ({} match) at ({:.3}, {:.3})", h.t, kind, fx, fy);
    if pool.len() > 1 {
        msg.push_str(&format!(
            " - {} equally good matches, used #{} (top to bottom)",
            pool.len(),
            n
        ));
    }
    Some(msg)
}

unsafe fn process_base_name(hwnd: HWND) -> String {
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid as *mut u32));
    if pid == 0 {
        return String::new();
    }
    let handle = match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, BOOL(0), pid) {
        Ok(h) => h,
        Err(_) => return String::new(),
    };
    if handle.is_invalid() {
        return String::new();
    }
    let mut buf = [0u16; 260];
    let mut size = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size).is_ok();
    let _ = CloseHandle(handle);
    if !ok || size == 0 {
        return String::new();
    }
    let full = String::from_utf16_lossy(&buf[..size as usize]);
    let base = full.rsplit(|c| c == '\\' || c == '/').next().unwrap_or("");
    base.strip_suffix(".exe")
        .or_else(|| base.strip_suffix(".EXE"))
        .unwrap_or(base)
        .to_string()
}

fn is_pip_shell(name: &str) -> bool {
    matches!(
        name.to_lowercase().as_str(),
        "pip" | "electron" | "textinputhost" | "shellexperiencehost" | ""
    )
}

unsafe extern "system" fn enum_app_windows(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<HWND>);
    if out.len() >= 6 {
        return BOOL(0);
    }
    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }
    if GetWindowTextLengthW(hwnd) <= 0 {
        return BOOL(1);
    }
    if is_pip_shell(&process_base_name(hwnd)) {
        return BOOL(1);
    }
    out.push(hwnd);
    BOOL(1)
}

fn top_app_windows() -> Vec<HWND> {
    unsafe {
        let mut list: Vec<HWND> = Vec::new();
        let fg = GetForegroundWindow();
        if fg != HWND::default() && IsWindowVisible(fg).as_bool() && !is_pip_shell(&process_base_name(fg)) {
            list.push(fg);
        }
        let _ = EnumWindows(Some(enum_app_windows), LPARAM(&mut list as *mut _ as isize));
        list.dedup();
        list
    }
}

fn first_app_window() -> Option<HWND> {
    top_app_windows().into_iter().next()
}

fn uia() -> Option<IUIAutomation> {
    ensure_com();
    unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok() }
}

unsafe fn target_window(uia: &IUIAutomation) -> Option<(IUIAutomationElement, String)> {
    let mut hwnd = GetForegroundWindow();
    if is_pip_shell(&process_base_name(hwnd)) {
        if let Some(alt) = first_app_window() {
            hwnd = alt;
        }
    }
    if hwnd == HWND::default() {
        return None;
    }
    let el = uia.ElementFromHandle(hwnd).ok()?;
    let name = el.CurrentName().map(|b| b.to_string()).unwrap_or_default();
    Some((el, name))
}

fn ct_name(id: i32) -> Option<&'static str> {
    match id {
        50000 => Some("Button"),
        50002 => Some("CheckBox"),
        50003 => Some("ComboBox"),
        50004 => Some("Edit"),
        50005 => Some("Hyperlink"),
        50007 => Some("ListItem"),
        50009 => Some("Menu"),
        50010 => Some("MenuBar"),
        50011 => Some("MenuItem"),
        50013 => Some("RadioButton"),
        50019 => Some("TabItem"),
        50020 => Some("Text"),
        50021 => Some("ToolBar"),
        50024 => Some("TreeItem"),
        50025 => Some("Custom"),
        50026 => Some("Group"),
        50029 => Some("DataItem"),
        50030 => Some("Document"),
        50031 => Some("SplitButton"),
        50034 => Some("Header"),
        50035 => Some("HeaderItem"),
        _ => None,
    }
}

fn ui_symbol_synonyms(q: &str) -> Vec<String> {
    let mut out = vec![q.to_string()];
    let mapped: &[(&str, &[&str])] = &[
        ("0", &["zero", "num0button"]),
        ("1", &["one", "num1button"]),
        ("2", &["two", "num2button"]),
        ("3", &["three", "num3button"]),
        ("4", &["four", "num4button"]),
        ("5", &["five", "num5button"]),
        ("6", &["six", "num6button"]),
        ("7", &["seven", "num7button"]),
        ("8", &["eight", "num8button"]),
        ("9", &["nine", "num9button"]),
        ("*", &["multiply by", "multiply", "multiplybutton", "×"]),
        ("x", &["multiply by", "multiplybutton"]),
        ("×", &["multiply by", "multiply", "multiplybutton"]),
        ("multiply", &["multiply by", "multiplybutton"]),
        ("times", &["multiply by", "multiplybutton"]),
        ("/", &["divide by", "divide", "dividebutton", "÷"]),
        ("÷", &["divide by", "divide", "dividebutton"]),
        ("divide", &["divide by", "dividebutton"]),
        ("+", &["plus", "add", "plusbutton"]),
        ("plus", &["plus", "plusbutton"]),
        ("-", &["minus", "subtract", "minusbutton"]),
        ("minus", &["minus", "minusbutton"]),
        ("=", &["equals", "equalbutton"]),
        ("equals", &["equals", "equalbutton"]),
        ("equal", &["equals", "equalbutton"]),
        ("c", &["clear", "clearbutton", "clear entry", "clearentrybutton"]),
        ("clear", &["clear", "clearbutton", "clear entry"]),
        ("file menu", &["file", "menubar"]),
        ("edit menu", &["edit"]),
        ("view menu", &["view"]),
    ];
    for (k, alts) in mapped {
        if q.eq_ignore_ascii_case(k) {
            for a in *alts {
                out.push((*a).to_string());
            }
        }
    }
    out
}

unsafe fn element_label(el: &IUIAutomationElement) -> String {
    let name = el.CurrentName().map(|b| b.to_string()).unwrap_or_default();
    if !name.trim().is_empty() {
        return name;
    }
    let help = el.CurrentHelpText().map(|b| b.to_string()).unwrap_or_default();
    if !help.trim().is_empty() {
        return help;
    }
    el.CurrentAutomationId().map(|b| b.to_string()).unwrap_or_default()
}

pub fn ui_list(filter: &str) -> Option<String> {
    let uia = uia()?;
    let (root, winname) = unsafe { target_window(&uia)? };
    let cond = unsafe { uia.CreateTrueCondition().ok()? };
    let arr = unsafe { root.FindAll(TreeScope_Descendants, &cond).ok()? };
    let len = unsafe { arr.Length().ok()? };
    let (sx, sy, sw, sh) = monitor_under_cursor().unwrap_or((0, 0, 1, 1));
    let f = filter.to_lowercase();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0i32;
    while i < len && out.len() < 80 {
        let el = match unsafe { arr.GetElement(i) } {
            Ok(e) => e,
            Err(_) => {
                i += 1;
                continue;
            }
        };
        i += 1;
        let ctid = unsafe { el.CurrentControlType().map(|c| c.0).unwrap_or(0) };
        let tname = match ct_name(ctid) {
            Some(t) => t,
            None => continue,
        };
        if unsafe { el.CurrentIsOffscreen().map(|b| b.as_bool()).unwrap_or(true) } {
            continue;
        }
        let r = unsafe { el.CurrentBoundingRectangle().unwrap_or_default() };
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        if w <= 1 || h <= 1 {
            continue;
        }
        let name = unsafe { element_label(&el) };
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        if !f.is_empty() && !name.to_lowercase().contains(&f) {
            continue;
        }
        let cx = (r.left as f64 + w as f64 / 2.0 - sx as f64) / sw as f64;
        let cy = (r.top as f64 + h as f64 / 2.0 - sy as f64) / sh as f64;
        let label: String = name.chars().take(70).collect();
        out.push(format!("[{}] {} @ ({:.3}, {:.3})", tname, label, cx, cy));
    }
    let mut s = format!("Window: {} - {} elements", winname, out.len());
    for line in out {
        s.push('\n');
        s.push_str(&line);
    }
    Some(s)
}

pub fn ui_locate(query: &str) -> Option<String> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Some("NOTFOUND".to_string());
    }
    let syns = ui_symbol_synonyms(&q);
    let uia = uia()?;
    let cond = unsafe { uia.CreateTrueCondition().ok()? };
    let (sx, sy, sw, sh) = primary_monitor_rect();

    let mut best: Option<(i32, f64, f64)> = None;
    for (win_rank, hwnd) in top_app_windows().into_iter().take(5).enumerate() {
        let root = match unsafe { uia.ElementFromHandle(hwnd) } {
            Ok(e) => e,
            Err(_) => continue,
        };
        let arr = match unsafe { root.FindAll(TreeScope_Descendants, &cond) } {
            Ok(a) => a,
            Err(_) => continue,
        };
        let len = unsafe { arr.Length().unwrap_or(0) };
        let mut i = 0i32;
        while i < len {
            let el = match unsafe { arr.GetElement(i) } {
                Ok(e) => e,
                Err(_) => {
                    i += 1;
                    continue;
                }
            };
            i += 1;
            if unsafe { el.CurrentIsOffscreen().map(|b| b.as_bool()).unwrap_or(true) } {
                continue;
            }
            let r = unsafe { el.CurrentBoundingRectangle().unwrap_or_default() };
            let w = r.right - r.left;
            let h = r.bottom - r.top;
            if w <= 2 || h <= 2 || w > (sw * 9 / 10) || h > (sh * 9 / 10) {
                continue;
            }
            let ctid = unsafe { el.CurrentControlType().map(|c| c.0).unwrap_or(0) };
            let tname = ct_name(ctid).unwrap_or("");
            let label = unsafe { element_label(&el) }.trim().to_lowercase();
            let aid = unsafe {
                el.CurrentAutomationId()
                    .map(|b| b.to_string().trim().to_lowercase())
                    .unwrap_or_default()
            };
            if label.is_empty() && aid.is_empty() {
                continue;
            }

            let mut score = 999i32;
            for cand in &syns {
                if (!label.is_empty() && label == *cand) || (!aid.is_empty() && aid == *cand) {
                    score = score.min(0);
                } else if !label.is_empty()
                    && (label.starts_with(&format!("{} ", cand))
                        || label.starts_with(&format!("{}(", cand))
                        || label.starts_with(&format!("{}\t", cand)))
                {
                    score = score.min(4);
                } else if !label.is_empty() && word_boundary_contains(&label, cand) {
                    score = score.min(12);
                } else if !aid.is_empty() && aid.contains(cand) && cand.len() >= 3 {
                    score = score.min(18);
                }
            }
            if score >= 999 {
                continue;
            }
            // Prefer interactive menu/button/tab controls over static container groups
            let role_bonus = match tname {
                "MenuItem" | "Button" | "SplitButton" | "TabItem" | "Hyperlink" => 0,
                "CheckBox" | "RadioButton" | "ComboBox" | "Edit" | "ListItem" | "TreeItem" => 2,
                "Text" | "HeaderItem" | "MenuBar" | "ToolBar" => 5,
                _ => 14,
            };
            let area_pen = ((w * h) / 15000).min(20);
            let total = score + role_bonus + area_pen + (win_rank as i32) * 8;
            let cx = (r.left as f64 + w as f64 * 0.5 - sx as f64) / sw as f64;
            let cy = (r.top as f64 + h as f64 * 0.5 - sy as f64) / sh as f64;
            if (0.0..=1.0).contains(&cx) && (0.0..=1.0).contains(&cy) {
                if best.map(|(bs, _, _)| total < bs).unwrap_or(true) {
                    best = Some((total, cx, cy));
                }
            }
        }
        if best.map(|(bs, _, _)| bs <= 4).unwrap_or(false) {
            break;
        }
    }

    if let Some((_, fx, fy)) = best {
        Some(format!("{:.4} {:.4}", fx, fy))
    } else {
        Some("NOTFOUND".to_string())
    }
}

pub fn ui_layout() -> Option<String> {
    let uia = uia()?;
    let cond = unsafe { uia.CreateTrueCondition().ok()? };
    let (sx, sy, sw, sh) = primary_monitor_rect();
    let mut lines: Vec<String> = Vec::new();

    for hwnd in top_app_windows().into_iter().take(4) {
        let root = match unsafe { uia.ElementFromHandle(hwnd) } {
            Ok(e) => e,
            Err(_) => continue,
        };
        let win_name = unsafe { root.CurrentName().map(|b| b.to_string()).unwrap_or_default() };
        let wr = unsafe { root.CurrentBoundingRectangle().unwrap_or_default() };
        let ww = wr.right - wr.left;
        let wh = wr.bottom - wr.top;
        if ww <= 40 || wh <= 40 {
            continue;
        }
        let wx = ((wr.left - sx) as f64 / sw as f64).clamp(0.0, 1.0);
        let wy = ((wr.top - sy) as f64 / sh as f64).clamp(0.0, 1.0);
        let wwf = (ww as f64 / sw as f64).clamp(0.02, 1.0);
        let whf = (wh as f64 / sh as f64).clamp(0.02, 1.0);
        let proc_name = unsafe { process_base_name(hwnd) };
        lines.push(format!(
            "Window \"{}\" ({}) at=[{:.3},{:.3}] size=[{:.3},{:.3}]",
            win_name.chars().take(60).collect::<String>(),
            proc_name,
            wx,
            wy,
            wwf,
            whf
        ));

        if lines.len() == 1 {
            if let Ok(arr) = unsafe { root.FindAll(TreeScope_Descendants, &cond) } {
                let len = unsafe { arr.Length().unwrap_or(0) };
                let mut added = 0usize;
                let mut i = 0i32;
                while i < len && added < 18 {
                    let el = match unsafe { arr.GetElement(i) } {
                        Ok(e) => e,
                        Err(_) => {
                            i += 1;
                            continue;
                        }
                    };
                    i += 1;
                    if unsafe { el.CurrentIsOffscreen().map(|b| b.as_bool()).unwrap_or(true) } {
                        continue;
                    }
                    let ctid = unsafe { el.CurrentControlType().map(|c| c.0).unwrap_or(0) };
                    let Some(tname) = ct_name(ctid) else { continue };
                    if !matches!(tname, "MenuBar" | "ToolBar" | "TabItem" | "Document" | "Edit" | "Group" | "MenuItem" | "Button") {
                        continue;
                    }
                    let r = unsafe { el.CurrentBoundingRectangle().unwrap_or_default() };
                    let rw = r.right - r.left;
                    let rh = r.bottom - r.top;
                    if rw < 24 || rh < 14 {
                        continue;
                    }
                    let lbl = unsafe { element_label(&el) }.trim().to_string();
                    if lbl.is_empty() && !matches!(tname, "MenuBar" | "ToolBar" | "Document") {
                        continue;
                    }
                    let rx = ((r.left - sx) as f64 / sw as f64).clamp(0.0, 1.0);
                    let ry = ((r.top - sy) as f64 / sh as f64).clamp(0.0, 1.0);
                    let rwf = (rw as f64 / sw as f64).clamp(0.01, 1.0);
                    let rhf = (rh as f64 / sh as f64).clamp(0.01, 1.0);
                    lines.push(format!(
                        "  [{}] \"{}\" at=[{:.3},{:.3}] size=[{:.3},{:.3}]",
                        tname,
                        lbl.chars().take(48).collect::<String>(),
                        rx,
                        ry,
                        rwf,
                        rhf
                    ));
                    added += 1;
                }
            }
        }
    }

    if lines.is_empty() {
        None
    } else {
        Some(lines.join("\n"))
    }
}

pub fn ui_click(name: &str, want_type: &str, set_text: Option<&str>) -> Option<String> {
    let uia = uia()?;
    let (root, winname) = unsafe { target_window(&uia)? };
    let cond = unsafe { uia.CreateTrueCondition().ok()? };
    let arr = unsafe { root.FindAll(TreeScope_Descendants, &cond).ok()? };
    let len = unsafe { arr.Length().ok()? };
    let q = name.trim().to_lowercase();
    let syns = ui_symbol_synonyms(&q);
    let want = want_type.trim().to_lowercase();

    let mut best: Option<(i32, IUIAutomationElement, String, String)> = None;
    let mut i = 0i32;
    while i < len {
        let el = match unsafe { arr.GetElement(i) } {
            Ok(e) => e,
            Err(_) => {
                i += 1;
                continue;
            }
        };
        i += 1;
        if unsafe { el.CurrentIsOffscreen().map(|b| b.as_bool()).unwrap_or(true) } {
            continue;
        }
        let ctid = unsafe { el.CurrentControlType().map(|c| c.0).unwrap_or(0) };
        let tname = ct_name(ctid).unwrap_or("Control");
        if !want.is_empty() && !tname.eq_ignore_ascii_case(&want) {
            continue;
        }
        let label = unsafe { element_label(&el) }.trim().to_string();
        let aid = unsafe {
            el.CurrentAutomationId()
                .map(|b| b.to_string().trim().to_lowercase())
                .unwrap_or_default()
        };
        if label.is_empty() && aid.is_empty() {
            continue;
        }
        let nl = label.to_lowercase();
        let mut s = 99i32;
        for cand in &syns {
            if (!nl.is_empty() && nl == *cand) || (!aid.is_empty() && aid == *cand) {
                s = s.min(0);
            } else if !nl.is_empty() && nl.starts_with(cand) {
                s = s.min(1);
            } else if (!nl.is_empty() && nl.contains(cand)) || (!aid.is_empty() && aid.contains(cand) && cand.len() >= 3) {
                s = s.min(2);
            }
        }
        if s < 99 {
            let better = match &best {
                Some((bs, ..)) => s < *bs,
                None => true,
            };
            if better {
                let disp = if label.is_empty() { aid } else { label };
                best = Some((s, el.clone(), tname.to_string(), disp));
                if s == 0 {
                    break;
                }
            }
        }
    }

    let (_, el, tname, elname) = match best {
        Some(b) => b,
        None => {
            return Some(format!(
                "error: nothing named '{}' in {}. Use ui_list to see what's there.",
                q, winname
            ))
        }
    };

    if let Some(txt) = set_text {
        let vp = unsafe {
            el.GetCurrentPattern(UIA_ValuePatternId)
                .ok()
                .and_then(|p| p.cast::<IUIAutomationValuePattern>().ok())
        };
        if let Some(vp) = vp {
            unsafe {
                let _ = el.SetFocus();
                let _ = vp.SetValue(&BSTR::from(txt));
            }
            return Some(format!("set [{}] {} to the text", tname, elname));
        }
        unsafe {
            let _ = el.SetFocus();
        }
        sleep_ms(40);
        crate::win::send_unicode_text(txt);
        return Some(format!("typed into [{}] {}", tname, elname));
    }

    if let Some(p) = unsafe {
        el.GetCurrentPattern(UIA_InvokePatternId)
            .ok()
            .and_then(|p| p.cast::<IUIAutomationInvokePattern>().ok())
    } {
        unsafe {
            let _ = p.Invoke();
        }
        return Some(format!("invoke [{}] {}", tname, elname));
    }
    if let Some(p) = unsafe {
        el.GetCurrentPattern(UIA_SelectionItemPatternId)
            .ok()
            .and_then(|p| p.cast::<IUIAutomationSelectionItemPattern>().ok())
    } {
        unsafe {
            let _ = p.Select();
        }
        return Some(format!("select [{}] {}", tname, elname));
    }
    if let Some(p) = unsafe {
        el.GetCurrentPattern(UIA_TogglePatternId)
            .ok()
            .and_then(|p| p.cast::<IUIAutomationTogglePattern>().ok())
    } {
        unsafe {
            let _ = p.Toggle();
        }
        return Some(format!("toggle [{}] {}", tname, elname));
    }
    if let Some(p) = unsafe {
        el.GetCurrentPattern(UIA_ExpandCollapsePatternId)
            .ok()
            .and_then(|p| p.cast::<IUIAutomationExpandCollapsePattern>().ok())
    } {
        unsafe {
            let _ = p.Expand();
        }
        return Some(format!("expand [{}] {}", tname, elname));
    }

    let r = unsafe { el.CurrentBoundingRectangle().unwrap_or_default() };
    let cx = r.left + (r.right - r.left) / 2;
    let cy = r.top + (r.bottom - r.top) / 2;
    unsafe {
        SetCursorPos(cx, cy);
        sleep_ms(40);
        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
    }
    Some(format!("click [{}] {}", tname, elname))
}
