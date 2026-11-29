#![allow(non_snake_case, dead_code, unused_imports)]

use std::mem::size_of;
use std::sync::Once;
use std::thread;
use std::time::Duration;

use windows::core::{Interface, BSTR, HSTRING};
use windows::Foundation::Rect;
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::{OcrEngine, OcrResult};
use windows::Security::Cryptography::CryptographicBuffer;
use windows::Win32::Foundation::{CloseHandle, BOOL, HANDLE, HWND, LPARAM, POINT};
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
    fn GetWindowRect(hwnd: isize, r: *mut RectC) -> i32;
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

    // Prefer English OCR first so standard UI labels ("File", "Search", "Settings", "Save")
    // aren't distorted by non-English regional dictionaries, then merge any extra lines from
    // the user's profile OCR language when different.
    let en_engine = Language::CreateLanguage(&HSTRING::from("en-US"))
        .ok()
        .and_then(|l| OcrEngine::TryCreateFromLanguage(&l).ok())
        .or_else(|| {
            Language::CreateLanguage(&HSTRING::from("en"))
                .ok()
                .and_then(|l| OcrEngine::TryCreateFromLanguage(&l).ok())
        });
    let prof_engine = OcrEngine::TryCreateFromUserProfileLanguages().ok();

    let mut lines: Vec<OcrLine> = Vec::new();
    if let Some(ref eng) = en_engine {
        if let Some(res) = eng.RecognizeAsync(&bmp).ok().and_then(|op| op.get().ok()) {
            lines = extract_lines(&res);
        }
    }
    if let Some(ref peng) = prof_engine {
        let same_as_en = peng
            .RecognizerLanguage()
            .ok()
            .and_then(|l| l.LanguageTag().ok())
            .map(|t| t.to_string().to_ascii_lowercase().starts_with("en"))
            .unwrap_or(false);
        if lines.is_empty() || !same_as_en {
            if let Some(res) = peng.RecognizeAsync(&bmp).ok().and_then(|op| op.get().ok()) {
                for pl in extract_lines(&res) {
                    let (px, py) = box_center(&pl.words);
                    let dup = lines.iter().any(|el| {
                        let (ex, ey) = box_center(&el.words);
                        (ey - py).abs() < 10.0 && (ex - px).abs() < 28.0
                    });
                    if !dup {
                        lines.push(pl);
                    }
                }
            }
        }
    }
    if lines.is_empty() {
        None
    } else {
        Some(lines)
    }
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

fn alnum_compact(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn find_hits(lines: &[OcrLine], q: &str) -> Vec<Hit> {
    let qw: Vec<&str> = q.split_whitespace().collect();
    let m = qw.len();
    let mut hits = Vec::new();
    if m == 0 {
        return hits;
    }
    let q_compact = alnum_compact(q);

    for l in lines {
        let ws = &l.words;
        if ws.is_empty() {
            continue;
        }
        // 1. Exact/phrase word-window scan
        if ws.len() >= m {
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
        // 2. Fallback span scan for OCR-merged ("SignIn") or OCR-split ("Set" + "tings") words
        if !q_compact.is_empty() && q_compact.len() >= 2 {
            for i in 0..ws.len() {
                let mut acc = String::new();
                let (mut x1, mut y1, mut x2, mut y2) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
                for k in 0..(m + 2).min(ws.len() - i) {
                    let w = &ws[i + k];
                    acc.push_str(&alnum_compact(&w.text));
                    x1 = x1.min(w.x);
                    y1 = y1.min(w.y);
                    x2 = x2.max(w.x + w.w);
                    y2 = y2.max(w.y + w.h);
                    if acc == q_compact && x2 > x1 && y2 > y1 {
                        let cx = (x1 + x2) / 2.0;
                        let cy = (y1 + y2) / 2.0;
                        if !hits.iter().any(|h| (h.x - cx).abs() < 6.0 && (h.y - cy).abs() < 6.0) {
                            hits.push(Hit { s: 1, x: cx, y: cy, t: l.text.clone() });
                        }
                        break;
                    }
                    if acc.len() > q_compact.len() + 4 {
                        break;
                    }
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

unsafe fn target_window_for(uia: &IUIAutomation, app_hint: &str) -> Option<(HWND, IUIAutomationElement, String)> {
    let hint = app_hint.trim().to_ascii_lowercase();
    if !hint.is_empty() {
        for hwnd in top_app_windows() {
            let proc_name = process_base_name(hwnd).to_ascii_lowercase();
            if let Ok(el) = uia.ElementFromHandle(hwnd) {
                let title = el.CurrentName().map(|b| b.to_string()).unwrap_or_default();
                if proc_name.contains(&hint) || title.to_ascii_lowercase().contains(&hint) {
                    return Some((hwnd, el, title));
                }
            }
        }
    }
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
    Some((hwnd, el, name))
}

fn role_priority(tname: &str) -> i32 {
    match tname {
        "Button" | "SplitButton" | "MenuItem" | "TabItem" | "Hyperlink" => 0,
        "Edit" | "ComboBox" | "CheckBox" | "RadioButton" | "ListItem" | "TreeItem" => 1,
        "Document" | "MenuBar" | "ToolBar" | "DataItem" => 2,
        "Text" | "HeaderItem" | "Header" => 6,
        _ => 12,
    }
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

pub fn ui_list(filter: &str, app_hint: &str) -> Option<String> {
    let uia = uia()?;
    let (_hwnd, root, winname) = unsafe { target_window_for(&uia, app_hint)? };
    let cond = unsafe { uia.CreateTrueCondition().ok()? };
    let arr = unsafe { root.FindAll(TreeScope_Descendants, &cond).ok()? };
    let len = unsafe { arr.Length().ok()? };
    let (sx, sy, sw, sh) = monitor_under_cursor().unwrap_or((0, 0, 1, 1));
    let f = filter.to_lowercase();
    let mut items: Vec<(i32, String)> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut i = 0i32;
    while i < len && items.len() < 260 {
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
        if matches!(tname, "Group" | "Custom") {
            continue;
        }
        if unsafe { el.CurrentIsOffscreen().map(|b| b.as_bool()).unwrap_or(true) } {
            continue;
        }
        let r = unsafe { el.CurrentBoundingRectangle().unwrap_or_default() };
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        if w <= 2 || h <= 2 {
            continue;
        }
        let name = unsafe { element_label(&el) };
        let name = name.trim();
        let val_str = if matches!(tname, "Edit" | "ComboBox" | "Document") {
            unsafe {
                el.GetCurrentPattern(UIA_ValuePatternId)
                    .ok()
                    .and_then(|p| p.cast::<IUIAutomationValuePattern>().ok())
                    .and_then(|vp| vp.CurrentValue().ok())
                    .map(|b| b.to_string().trim().chars().take(48).collect::<String>())
                    .unwrap_or_default()
            }
        } else {
            String::new()
        };
        if name.is_empty() && val_str.is_empty() {
            continue;
        }
        if !f.is_empty() && !name.to_lowercase().contains(&f) && !val_str.to_lowercase().contains(&f) {
            continue;
        }
        let cx = ((r.left as f64 + w as f64 / 2.0 - sx as f64) / sw as f64).clamp(0.0, 1.0);
        let cy = ((r.top as f64 + h as f64 / 2.0 - sy as f64) / sh as f64).clamp(0.0, 1.0);
        let label: String = name.chars().take(70).collect();
        let dedup_key = format!("{}:{}:{:.2}:{:.2}", tname, label.to_lowercase(), cx, cy);
        if !seen.insert(dedup_key) {
            continue;
        }
        let line = if !val_str.is_empty() && val_str != label {
            format!("[{}] \"{}\" (value: \"{}\") @ ({:.3}, {:.3})", tname, label, val_str, cx, cy)
        } else {
            format!("[{}] \"{}\" @ ({:.3}, {:.3})", tname, label, cx, cy)
        };
        items.push((role_priority(tname), line));
    }
    items.sort_by_key(|(prio, _)| *prio);
    items.truncate(120);
    let mut s = format!("Window: \"{}\" ({} interactive/visible elements)", winname, items.len());
    for (_, line) in items {
        s.push('\n');
        s.push_str(&line);
    }
    Some(s)
}

pub fn ui_at_cursor() -> Option<String> {
    let uia = uia()?;
    let (sx, sy, sw, sh) = primary_monitor_rect();
    let mut pt = PointC::default();
    if unsafe { GetCursorPos(&mut pt) } == 0 {
        return None;
    }
    let fx = ((pt.x - sx) as f64 / sw as f64).clamp(0.0, 1.0);
    let fy = ((pt.y - sy) as f64 / sh as f64).clamp(0.0, 1.0);
    let el = unsafe { uia.ElementFromPoint(POINT { x: pt.x, y: pt.y }).ok()? };
    let ctid = unsafe { el.CurrentControlType().map(|c| c.0).unwrap_or(0) };
    let tname = ct_name(ctid).unwrap_or("Control");
    let mut label = unsafe { element_label(&el) }.trim().to_string();
    if label.is_empty() {
        if let Ok(walker) = unsafe { uia.ControlViewWalker() } {
            if let Ok(parent) = unsafe { walker.GetParentElement(&el) } {
                label = unsafe { element_label(&parent) }.trim().to_string();
            }
        }
    }
    let r = unsafe { el.CurrentBoundingRectangle().unwrap_or_default() };
    let rx = ((r.left - sx) as f64 / sw as f64).clamp(0.0, 1.0);
    let ry = ((r.top - sy) as f64 / sh as f64).clamp(0.0, 1.0);
    let rw = ((r.right - r.left) as f64 / sw as f64).clamp(0.0, 1.0);
    let rh = ((r.bottom - r.top) as f64 / sh as f64).clamp(0.0, 1.0);
    Some(format!(
        "Element under cursor ({:.3}, {:.3}): [{}] \"{}\" bounds=[{:.3},{:.3},{:.3},{:.3}]",
        fx,
        fy,
        tname,
        label.chars().take(90).collect::<String>(),
        rx,
        ry,
        rw,
        rh
    ))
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

pub fn ui_click(name: &str, want_type: &str, set_text: Option<&str>, app_hint: &str) -> Option<String> {
    let uia = uia()?;
    let cond = unsafe { uia.CreateTrueCondition().ok()? };
    let q = name.trim().to_lowercase();
    let syns = ui_symbol_synonyms(&q);
    let want = want_type.trim().to_lowercase();
    let (_, _, sw, sh) = primary_monitor_rect();

    let mut windows_to_check: Vec<(HWND, IUIAutomationElement, String)> = Vec::new();
    if !app_hint.trim().is_empty() {
        if let Some(target) = unsafe { target_window_for(&uia, app_hint) } {
            windows_to_check.push(target);
        }
    }
    if windows_to_check.is_empty() {
        for hwnd in top_app_windows().into_iter().take(4) {
            if let Ok(el) = unsafe { uia.ElementFromHandle(hwnd) } {
                let wt = unsafe { el.CurrentName().map(|b| b.to_string()).unwrap_or_default() };
                windows_to_check.push((hwnd, el, wt));
            }
        }
    }
    if windows_to_check.is_empty() {
        return Some("error: no visible target window found".into());
    }
    let primary_winname = windows_to_check[0].2.clone();

    let mut best: Option<(i32, HWND, IUIAutomationElement, String, String)> = None;
    for (win_rank, (hwnd, root, _wname)) in windows_to_check.into_iter().enumerate() {
        let Ok(arr) = (unsafe { root.FindAll(TreeScope_Descendants, &cond) }) else {
            continue;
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
            let rw = r.right - r.left;
            let rh = r.bottom - r.top;
            if rw <= 2 || rh <= 2 || (rw > sw * 9 / 10 && rh > sh * 9 / 10) {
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
            let mut match_score = 999i32;
            for cand in &syns {
                if (!nl.is_empty() && nl == *cand) || (!aid.is_empty() && aid == *cand) {
                    match_score = match_score.min(0);
                } else if !nl.is_empty()
                    && (nl.starts_with(&format!("{} ", cand))
                        || nl.starts_with(&format!("{}(", cand))
                        || nl.starts_with(&format!("{}\t", cand))
                        || (cand.len() >= 3 && nl.starts_with(cand)))
                {
                    match_score = match_score.min(4);
                } else if !nl.is_empty() && word_boundary_contains(&nl, cand) {
                    match_score = match_score.min(10);
                } else if (!nl.is_empty() && cand.len() >= 3 && nl.contains(cand))
                    || (!aid.is_empty() && cand.len() >= 3 && aid.contains(cand))
                {
                    match_score = match_score.min(16);
                }
            }
            if match_score >= 999 {
                continue;
            }
            // Prefer real interactive controls (Button, MenuItem, Edit, TabItem) over outer Group/Text wrappers!
            let role_pen = if set_text.is_some() {
                match tname {
                    "Edit" | "ComboBox" | "Document" => 0,
                    "Button" | "Custom" => 6,
                    _ => 14,
                }
            } else {
                role_priority(tname) * 2
            };
            let area_pen = ((rw * rh) / 25000).min(16);
            let total = match_score + role_pen + area_pen + (win_rank as i32) * 14;
            if best.as_ref().map(|(bs, ..)| total < *bs).unwrap_or(true) {
                let disp = if label.is_empty() { aid } else { label };
                best = Some((total, hwnd, el.clone(), tname.to_string(), disp));
            }
        }
        if best.as_ref().map(|(bs, ..)| *bs <= 2).unwrap_or(false) {
            break;
        }
    }

    let (_, matched_hwnd, el, tname, elname) = match best {
        Some(b) => b,
        None => {
            return Some(format!(
                "error: nothing named '{}' in \"{}\". Call ui_list or screen_text to inspect exact control labels.",
                q, primary_winname
            ))
        }
    };

    // Bring the target window to the front before invoking/clicking so unfocused windows don't eat clicks
    crate::win::focus_hwnd(matched_hwnd.0 as isize);
    sleep_ms(40);

    if let Some(txt) = set_text {
        let vp = unsafe {
            el.GetCurrentPattern(UIA_ValuePatternId)
                .ok()
                .and_then(|p| p.cast::<IUIAutomationValuePattern>().ok())
        };
        if let Some(vp) = vp {
            unsafe {
                let _ = el.SetFocus();
                if vp.SetValue(&BSTR::from(txt)).is_ok() {
                    return Some(format!("set [{}] \"{}\" to text", tname, elname));
                }
            }
        }
        unsafe {
            let _ = el.SetFocus();
            sleep_ms(30);
            if !el.CurrentHasKeyboardFocus().map(|b| b.as_bool()).unwrap_or(false) {
                let r = el.CurrentBoundingRectangle().unwrap_or_default();
                if (r.right - r.left) > 8 && (r.bottom - r.top) > 8 {
                    SetCursorPos(r.left + (r.right - r.left) / 2, r.top + (r.bottom - r.top) / 2);
                    sleep_ms(25);
                    mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                    mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
                    sleep_ms(35);
                }
            }
        }
        crate::win::send_unicode_text(txt);
        return Some(format!("typed into [{}] \"{}\"", tname, elname));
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

unsafe fn win_rect(hwnd: HWND) -> RectC {
    let mut r = RectC::default();
    let _ = GetWindowRect(hwnd.0 as isize, &mut r);
    r
}

unsafe fn find_notepad_hwnd() -> Option<HWND> {
    struct Ctx {
        found: Option<HWND>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let proc_name = process_base_name(hwnd);
        if proc_name == "notepad" {
            let r = win_rect(hwnd);
            if (r.right - r.left) > 120 && (r.bottom - r.top) > 100 {
                ctx.found = Some(hwnd);
                return BOOL(0);
            }
        }
        BOOL(1)
    }
    let mut ctx = Ctx { found: None };
    let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    ctx.found
}

unsafe fn find_notepad_editor_and_add_btn(
    uia: &IUIAutomation,
    hwnd: HWND,
) -> (Option<IUIAutomationElement>, Option<IUIAutomationElement>, usize, String) {
    let Ok(root) = uia.ElementFromHandle(hwnd) else {
        return (None, None, 0, String::new());
    };
    let win_title = root.CurrentName().map(|b| b.to_string()).unwrap_or_default();
    let Ok(cond) = uia.CreateTrueCondition() else {
        return (None, None, 0, win_title);
    };
    let Ok(arr) = root.FindAll(TreeScope_Descendants, &cond) else {
        return (None, None, 0, win_title);
    };
    let len = arr.Length().unwrap_or(0);
    let mut editor: Option<IUIAutomationElement> = None;
    let mut add_btn: Option<IUIAutomationElement> = None;
    let mut tab_count = 0usize;
    let mut i = 0i32;
    while i < len {
        if let Ok(el) = arr.GetElement(i) {
            let off = el.CurrentIsOffscreen().map(|b| b.as_bool()).unwrap_or(true);
            if !off {
                let ctid = el.CurrentControlType().map(|c| c.0).unwrap_or(0);
                if ctid == 50019 {
                    tab_count += 1;
                }
                let aid = el.CurrentAutomationId().map(|b| b.to_string()).unwrap_or_default();
                let cls = el.CurrentClassName().map(|b| b.to_string()).unwrap_or_default();
                let nm = el.CurrentName().map(|b| b.to_string()).unwrap_or_default();
                let nm_low = nm.to_lowercase();
                if add_btn.is_none()
                    && ctid == 50000
                    && (aid.eq_ignore_ascii_case("AddButton")
                        || nm_low.contains("add new tab")
                        || nm_low.contains("new tab")
                        || nm_low.contains("dodaj novu karticu")
                        || nm_low.contains("nova kartica")
                        || nm_low.contains("novi tab"))
                {
                    add_btn = Some(el.clone());
                }
                if editor.is_none()
                    && (cls.eq_ignore_ascii_case("RichEditD2DPT")
                        || cls.eq_ignore_ascii_case("Edit")
                        || ctid == 50030)
                {
                    let r = el.CurrentBoundingRectangle().unwrap_or_default();
                    if (r.right - r.left) > 80 && (r.bottom - r.top) > 60 {
                        editor = Some(el);
                    }
                }
            }
        }
        i += 1;
    }
    (editor, add_btn, tab_count, win_title)
}

unsafe fn focus_notepad_editor(el: &IUIAutomationElement) {
    let _ = el.SetFocus();
    sleep_ms(35);
    let has_focus = el.CurrentHasKeyboardFocus().map(|b| b.as_bool()).unwrap_or(false);
    if !has_focus {
        let r = el.CurrentBoundingRectangle().unwrap_or_default();
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        if w > 80 && h > 60 {
            let mut saved = PointC::default();
            let got_pos = GetCursorPos(&mut saved) != 0;
            let cx = r.left + w / 2;
            let cy = r.top + (h / 3).max(40);
            SetCursorPos(cx, cy);
            sleep_ms(25);
            mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
            mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
            sleep_ms(30);
            if got_pos {
                SetCursorPos(saved.x, saved.y);
            }
        }
    }
}

/// Wait up to 4.5s for Windows 11 Notepad to render its UIA editor, bring it to front,
/// open a clean blank note tab if Notepad was already open or has any existing/restored tabs, and focus the editor.
pub fn notepad_new_note(force_new: bool) -> String {
    let Some(uia) = uia() else {
        return "error: UIA unavailable".into();
    };
    let mut np_hwnd: Option<HWND> = None;
    let mut editor_el: Option<IUIAutomationElement> = None;
    let mut add_btn_el: Option<IUIAutomationElement> = None;
    let mut tab_count = 0usize;
    let mut win_title = String::new();

    for _ in 0..30 {
        if let Some(h) = unsafe { find_notepad_hwnd() } {
            np_hwnd = Some(h);
            let _ = crate::win::focus_window_by_query("notepad");
            let (ed, ab, tc, wt) = unsafe { find_notepad_editor_and_add_btn(&uia, h) };
            win_title = wt;
            tab_count = tc;
            if ed.is_some() {
                editor_el = ed;
                add_btn_el = ab;
                break;
            }
        }
        sleep_ms(150);
    }

    let Some(hwnd) = np_hwnd else {
        return "error: Notepad window did not appear".into();
    };
    crate::win::focus_hwnd(hwnd.0 as isize);
    sleep_ms(120);
    if let Some(ref ed) = editor_el {
        unsafe {
            focus_notepad_editor(ed);
        }
        sleep_ms(60);
    }

    let wt_low = win_title.trim().to_lowercase();
    let is_untitled = wt_low.starts_with("untitled") || wt_low.starts_with("bez naslova");
    let needs_new_tab = force_new || tab_count > 1 || !is_untitled || win_title.contains('*');

    if needs_new_tab {
        let before_tabs = tab_count;
        let mut created = false;

        // 1. Try UIA Invoke on AddButton and verify tab count actually increased.
        if let Some(ref btn) = add_btn_el {
            if let Some(inv) = unsafe {
                btn.GetCurrentPattern(UIA_InvokePatternId)
                    .ok()
                    .and_then(|p| p.cast::<IUIAutomationInvokePattern>().ok())
            } {
                if unsafe { inv.Invoke() }.is_ok() {
                    sleep_ms(280);
                    let (ed2, _, tc2, wt2) = unsafe { find_notepad_editor_and_add_btn(&uia, hwnd) };
                    if tc2 > before_tabs {
                        created = true;
                        if ed2.is_some() {
                            editor_el = ed2;
                        }
                        win_title = wt2;
                    }
                }
            }
        }

        // 2. If Invoke didn't add a tab, physically click AddButton and verify tab count.
        if !created {
            if let Some(ref btn) = add_btn_el {
                let br = unsafe { btn.CurrentBoundingRectangle().unwrap_or_default() };
                if (br.right - br.left) > 8 && (br.bottom - br.top) > 8 {
                    unsafe {
                        let mut saved = PointC::default();
                        let got_pos = GetCursorPos(&mut saved) != 0;
                        SetCursorPos(br.left + (br.right - br.left) / 2, br.top + (br.bottom - br.top) / 2);
                        sleep_ms(25);
                        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
                        sleep_ms(30);
                        if got_pos {
                            SetCursorPos(saved.x, saved.y);
                        }
                    }
                    sleep_ms(280);
                    let (ed2, _, tc2, wt2) = unsafe { find_notepad_editor_and_add_btn(&uia, hwnd) };
                    if tc2 > before_tabs {
                        created = true;
                        if ed2.is_some() {
                            editor_el = ed2;
                        }
                        win_title = wt2;
                    }
                }
            }
        }

        // 3. Language-independent fallback: ensure editor has keyboard focus, then send Ctrl+N.
        if !created {
            crate::win::focus_hwnd(hwnd.0 as isize);
            if let Some(ref ed) = editor_el {
                unsafe {
                    focus_notepad_editor(ed);
                }
            }
            sleep_ms(80);
            crate::win::send_key_chord("ctrl+n");
            sleep_ms(340);
            let (ed2, _, _, wt2) = unsafe { find_notepad_editor_and_add_btn(&uia, hwnd) };
            if ed2.is_some() {
                editor_el = ed2;
            }
            win_title = wt2;
        }
    }

    if let Some(ed) = editor_el {
        unsafe {
            focus_notepad_editor(&ed);
        }
    }
    format!("Opened Notepad with a clean blank note tab ({})", win_title)
}

/// Focus Notepad's active RichEditD2DPT / Document editor via UIA and type multi-line text cleanly.
pub fn notepad_type(text: &str) -> String {
    if text.is_empty() {
        return "error: empty text".into();
    }
    let Some(uia) = uia() else {
        return "error: UIA unavailable".into();
    };
    let mut np_hwnd = unsafe { find_notepad_hwnd() };
    if np_hwnd.is_none() {
        for _ in 0..20 {
            sleep_ms(150);
            np_hwnd = unsafe { find_notepad_hwnd() };
            if np_hwnd.is_some() {
                break;
            }
        }
    }
    let Some(hwnd) = np_hwnd else {
        return "error: Notepad is not open".into();
    };
    let _ = crate::win::focus_window_by_query("notepad");
    sleep_ms(100);

    let (editor_opt, _, _, _) = unsafe { find_notepad_editor_and_add_btn(&uia, hwnd) };
    if let Some(ed) = editor_opt {
        unsafe {
            focus_notepad_editor(&ed);
        }
    } else {
        let r = unsafe { win_rect(hwnd) };
        if (r.right - r.left) > 120 && (r.bottom - r.top) > 120 {
            unsafe {
                SetCursorPos(r.left + (r.right - r.left) / 2, r.top + (r.bottom - r.top) / 2);
                sleep_ms(25);
                mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
                sleep_ms(40);
            }
        }
    }

    let units = crate::win::send_unicode_text(text);
    format!("typed {} chars into Notepad note", units)
}
