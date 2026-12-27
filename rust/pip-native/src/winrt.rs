#![allow(non_snake_case, dead_code, unused_imports)]

use std::cell::{OnceCell, RefCell};
use std::mem::size_of;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, Once};
use std::thread;
use std::time::{Duration, Instant};

use windows::core::{Interface, IUnknown, BSTR, GUID, HSTRING, PWSTR};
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
    CUIAutomation, CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationElement,
    IUIAutomationExpandCollapsePattern,
    IUIAutomationInvokePattern, IUIAutomationLegacyIAccessiblePattern,
    IUIAutomationSelectionItemPattern, IUIAutomationTogglePattern, IUIAutomationValuePattern,
    IUIAutomationWindowPattern, TreeScope_Descendants, TreeScope_Subtree, UIA_AutomationIdPropertyId,
    UIA_BoundingRectanglePropertyId, UIA_ClassNamePropertyId, UIA_ControlTypePropertyId,
    UIA_HelpTextPropertyId, UIA_IsEnabledPropertyId, UIA_IsOffscreenPropertyId, UIA_IsPasswordPropertyId,
    UIA_NamePropertyId, UIA_ExpandCollapsePatternId,
    UIA_InvokePatternId, UIA_IsDialogPropertyId, UIA_LegacyIAccessiblePatternId,
    UIA_SelectionItemPatternId, UIA_TogglePatternId, UIA_ValuePatternId, UIA_WindowPatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongW, GWL_STYLE,
    EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindow,
    IsWindowVisible,
};

const SRCCOPY: u32 = 0x00CC0020;
const MONITOR_DEFAULTTOPRIMARY: u32 = 1;
const MONITOR_DEFAULTTONEAREST: u32 = 2;
const WM_GETOBJECT: u32 = 0x003D;
const SMTO_ABORTIFHUNG: u32 = 0x0002;
const OBJID_CLIENT_LPARAM: isize = -4;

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
    fn EnumChildWindows(
        hWndParent: isize,
        lpEnumFunc: extern "system" fn(isize, isize) -> i32,
        lParam: isize,
    ) -> i32;
    fn GetClassNameW(hWnd: isize, lpClassName: *mut u16, nMaxCount: i32) -> i32;
    fn GetAncestor(hwnd: isize, flags: u32) -> isize;
    fn SendMessageTimeoutW(
        hWnd: isize,
        Msg: u32,
        wParam: usize,
        lParam: isize,
        fuFlags: u32,
        uTimeout: u32,
        lpdwResult: *mut usize,
    ) -> isize;
}

#[link(name = "oleacc")]
extern "system" {
    fn AccessibleObjectFromWindow(
        hwnd: isize,
        dwId: u32,
        riid: *const GUID,
        ppvObject: *mut *mut core::ffi::c_void,
    ) -> i32;
}

pub(crate) fn fold_diacritics(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars().flat_map(|c| c.to_lowercase()) {
        match ch {
            'š' | 'ś' | 'ŝ' | 'ş' => out.push('s'),
            'č' | 'ć' | 'ç' | 'ĉ' => out.push('c'),
            'ž' | 'ź' | 'ż' => out.push('z'),
            'đ' | 'ď' => out.push('d'),
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' | 'ă' | 'ą' => out.push('a'),
            'é' | 'è' | 'ë' | 'ê' | 'ě' | 'ę' => out.push('e'),
            'í' | 'ì' | 'î' | 'ï' | 'ı' => out.push('i'),
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'ő' | 'ø' => out.push('o'),
            'ú' | 'ù' | 'ü' | 'û' | 'ű' | 'ů' => out.push('u'),
            'ñ' | 'ń' | 'ň' => out.push('n'),
            'ł' => out.push('l'),
            'ř' => out.push('r'),
            'ť' => out.push('t'),
            'ý' | 'ÿ' => out.push('y'),
            'ß' => out.push_str("ss"),
            'æ' => out.push_str("ae"),
            'œ' => out.push_str("oe"),
            other => out.push(other),
        }
    }
    out
}

fn is_browser_process(proc_name: &str) -> bool {
    matches!(
        proc_name.to_ascii_lowercase().as_str(),
        "chrome"
            | "msedge"
            | "brave"
            | "firefox"
            | "opera"
            | "vivaldi"
            | "arc"
            | "zen"
            | "waterfox"
            | "librewolf"
            | "chromium"
    )
}

extern "system" fn wake_render_child_cb(child: isize, _lparam: isize) -> i32 {
    unsafe {
        let mut buf = [0u16; 128];
        let n = GetClassNameW(child, buf.as_mut_ptr(), buf.len() as i32);
        if n > 0 {
            let cls = String::from_utf16_lossy(&buf[..n as usize]);
            if cls.contains("Chrome_RenderWidgetHostHWND") || cls.contains("MozillaWindowClass") {
                let mut res: usize = 0;
                let _ = SendMessageTimeoutW(
                    child,
                    WM_GETOBJECT,
                    0,
                    OBJID_CLIENT_LPARAM,
                    SMTO_ABORTIFHUNG,
                    90,
                    &mut res,
                );
                let mut unk: Option<IUnknown> = None;
                let _ = AccessibleObjectFromWindow(
                    child,
                    0xFFFFFFFC,
                    &IUnknown::IID,
                    &mut unk as *mut Option<IUnknown> as *mut *mut core::ffi::c_void,
                );
            }
        }
    }
    1
}

unsafe fn wake_browser_uia(hwnd: HWND) {
    let proc_name = process_base_name(hwnd);
    if is_browser_process(&proc_name) {
        let _ = EnumChildWindows(hwnd.0 as isize, wake_render_child_cb, 0);
    }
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
    capture_area(ox, oy, w, h)
}

/// A copy of that part of the screen with password managers painted black, so
/// nothing in them is ever read.
fn capture_area(ox: i32, oy: i32, w: i32, h: i32) -> Option<Capture> {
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
        for [rx, ry, rw, rh] in crate::win::visible_password_manager_rects() {
            let clip = |v: f64, origin: i32, size: i32| (v as i32 - origin).clamp(0, size) as usize;
            let (x0, x1) = (clip(rx, ox, w), clip(rx + rw, ox, w));
            for y in clip(ry, oy, h)..clip(ry + rh, oy, h) {
                let row = y * w as usize;
                buf[(row + x0) * 4..(row + x1.max(x0)) * 4].fill(0);
            }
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
    read_lines(cap, false)
}

/// `quick` reads with one language, which is enough to find places.
fn read_lines(cap: &Capture, quick: bool) -> Option<Vec<OcrLine>> {
    ensure_com();
    let buffer = CryptographicBuffer::CreateFromByteArray(&cap.px).ok()?;
    let bmp = SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, cap.w, cap.h).ok()?;

    let en_engine = Language::CreateLanguage(&HSTRING::from("en-US"))
        .ok()
        .and_then(|l| OcrEngine::TryCreateFromLanguage(&l).ok())
        .or_else(|| {
            Language::CreateLanguage(&HSTRING::from("en"))
                .ok()
                .and_then(|l| OcrEngine::TryCreateFromLanguage(&l).ok())
        });
    let prof_engine = if quick && en_engine.is_some() { None } else { OcrEngine::TryCreateFromUserProfileLanguages().ok() };

    let mut lines: Vec<OcrLine> = Vec::new();
    if let Some(ref eng) = en_engine {
        if let Some(res) = eng.RecognizeAsync(&bmp).ok().and_then(|op| op.get().ok()) {
            lines = extract_lines(&res, cap.w, cap.h);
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
                for pl in extract_lines(&res, cap.w, cap.h) {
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

/// Slanted text makes OCR turn the picture and measure in the turned one. This is
/// the way back: a point turned clockwise around the middle of the picture.
fn turned((x, y): (f64, f64), degrees: f64, w: i32, h: i32) -> (f64, f64) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (mx, my) = (w as f64 / 2.0, h as f64 / 2.0);
    let (dx, dy) = (x - mx, y - my);
    (mx + dx * cos - dy * sin, my + dx * sin + dy * cos)
}

fn extract_lines(result: &OcrResult, w: i32, h: i32) -> Vec<OcrLine> {
    let mut out = Vec::new();
    let angle = result.TextAngle().ok().and_then(|a| a.Value().ok()).unwrap_or(0.0);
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
                    let (bw, bh) = (r.Width as f64, r.Height as f64);
                    let (x, y) = turned((r.X as f64 + bw / 2.0, r.Y as f64 + bh / 2.0), angle, w, h);
                    words.push(OcrWord {
                        x: x - bw / 2.0,
                        y: y - bh / 2.0,
                        w: bw,
                        h: bh,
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
    fold_diacritics(s)
        .trim_matches(|c: char| ".,:;!?()[]{}\"'\u{2026}".contains(c))
        .to_string()
}

fn word_boundary_contains(hay: &str, q: &str) -> bool {
    if q.is_empty() {
        return false;
    }
    let mut start = 0usize;
    while start <= hay.len() {
        let Some(rel) = hay[start..].find(q) else {
            break;
        };
        let pos = start + rel;
        let prev_is_alnum = hay[..pos]
            .chars()
            .next_back()
            .map(|c| c.is_alphanumeric())
            .unwrap_or(false);
        if !prev_is_alnum {
            return true;
        }
        let step = hay[pos..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        start = pos + step;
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
    fold_diacritics(s)
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

fn find_hits(lines: &[OcrLine], raw_q: &str) -> Vec<Hit> {
    let folded_q = fold_diacritics(raw_q);
    let qw: Vec<&str> = folded_q.split_whitespace().collect();
    let m = qw.len();
    let mut hits = Vec::new();
    if m == 0 {
        return hits;
    }
    let q_compact = alnum_compact(&folded_q);

    for l in lines {
        let ws = &l.words;
        if ws.is_empty() {
            continue;
        }

        if ws.len() >= m {
            for i in 0..=(ws.len() - m) {
                let mut parts = Vec::with_capacity(m);
                for k in 0..m {
                    parts.push(clean_word(&ws[i + k].text));
                }
                let joined = parts.join(" ");
                let s = score_phrase(&joined, &folded_q);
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
    let f = fold_diacritics(filter.trim());
    let mut out: Vec<String> = Vec::new();
    for l in &lines {
        if !f.is_empty() && !fold_diacritics(&l.text).contains(&f) {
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

pub fn ocr_region(x1: f64, y1: f64, x2: f64, y2: f64) -> Option<String> {
    let cap = capture_screen()?;
    let rx1 = (x1.clamp(0.0, 1.0) * cap.w as f64).floor() as i32;
    let ry1 = (y1.clamp(0.0, 1.0) * cap.h as f64).floor() as i32;
    let rx2 = (x2.clamp(0.0, 1.0) * cap.w as f64).ceil() as i32;
    let ry2 = (y2.clamp(0.0, 1.0) * cap.h as f64).ceil() as i32;
    let cw = (rx2 - rx1).clamp(16, cap.w - rx1.clamp(0, cap.w - 16));
    let ch = (ry2 - ry1).clamp(16, cap.h - ry1.clamp(0, cap.h - 16));
    let sx0 = rx1.clamp(0, cap.w - cw);
    let sy0 = ry1.clamp(0, cap.h - ch);

    let scale: i32 = if cw < 720 && ch < 540 { 2 } else { 1 };
    let lines = run_ocr(&cut_out(&cap, sx0, sy0, cw, ch, scale))?;
    let mut out = Vec::new();
    for l in &lines {
        let (cx, cy) = box_center(&l.words);
        let full_fx = ((sx0 as f64 + (cx / scale as f64)) / cap.w as f64).clamp(0.0, 1.0);
        let full_fy = ((sy0 as f64 + (cy / scale as f64)) / cap.h as f64).clamp(0.0, 1.0);
        let txt: String = l.text.chars().take(100).collect();
        if !txt.trim().is_empty() {
            out.push(format!("{} @ ({:.3}, {:.3})", txt, full_fx, full_fy));
        }
        if out.len() >= 80 {
            break;
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out.join("\n"))
    }
}

/// Neighbouring parts of the screen share this many pixels, so that a word on
/// the border is whole in one of them.
const SHARED: i32 = 160;

/// Every piece of text on the main screen as "x y text" lines, with its middle in
/// 0..1. The screen is read in enlarged parts at the same time, because OCR misses
/// small letters.
pub fn screen_words() -> Option<String> {
    let (ox, oy, w, h) = primary_monitor_rect();
    let cap = capture_area(ox, oy, w, h)?;
    let scale = if w > 2600 { 1 } else { 2 };
    let (cols, rows) = (2, 2);
    let mut found: Vec<(f64, f64, String)> = std::thread::scope(|threads| {
        let parts: Vec<_> = (0..cols * rows)
            .map(|n| {
                let cap = &cap;
                threads.spawn(move || {
                    let (x0, x1) = (w * (n % cols) / cols, w * (n % cols + 1) / cols);
                    let (y0, y1) = (h * (n / cols) / rows, h * (n / cols + 1) / rows);
                    let (cx, cy) = ((x0 - SHARED).max(0), (y0 - SHARED).max(0));
                    let (cw, ch) = ((x1 + SHARED).min(w) - cx, (y1 + SHARED).min(h) - cy);
                    let lines = read_lines(&cut_smooth(cap, cx, cy, cw, ch, scale), true).unwrap_or_default();
                    let mut own = Vec::new();
                    for run in lines.iter().flat_map(runs_of) {
                        let left = run.iter().map(|w| w.x).fold(f64::MAX, f64::min);
                        let right = run.iter().map(|w| w.x + w.w).fold(f64::MIN, f64::max);
                        let top = run.iter().map(|w| w.y).fold(f64::MAX, f64::min);
                        let bottom = run.iter().map(|w| w.y + w.h).fold(f64::MIN, f64::max);
                        let x = cx as f64 + (left + right) / 2.0 / scale as f64;
                        let y = cy as f64 + (top + bottom) / 2.0 / scale as f64;
                        // The part in whose middle it lies reports it, the others do not.
                        if (x0 as f64..x1 as f64).contains(&x) && (y0 as f64..y1 as f64).contains(&y) {
                            own.push((x, y, run.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")));
                        }
                    }
                    own
                })
            })
            .collect();
        parts.into_iter().flat_map(|p| p.join().unwrap_or_default()).collect()
    });
    found.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
    Some(
        found
            .into_iter()
            .map(|(x, y, text)| format!("{:.3} {:.3} {}", x / w as f64, y / h as f64, text))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

/// Like `cut_out`, with soft edges. OCR reads small letters much better that way.
fn cut_smooth(cap: &Capture, x0: i32, y0: i32, w: i32, h: i32, scale: i32) -> Capture {
    if scale == 1 {
        return cut_out(cap, x0, y0, w, h, 1);
    }
    let (ow, oh) = (w * scale, h * scale);
    let mut px = vec![255u8; ow as usize * oh as usize * 4];
    // Where a pixel of the result lies: the source pixel, the next one, and its share in 1/256.
    let spots = |out: i32, from: i32, size: i32| -> Vec<(usize, usize, u32)> {
        (0..out)
            .map(|i| {
                let at = ((i as f64 + 0.5) / scale as f64 - 0.5).clamp(0.0, (size - 1) as f64);
                let first = at.floor();
                let next = (first as i32 + 1).min(size - 1);
                ((from + first as i32) as usize, (from + next) as usize, ((at - first) * 256.0) as u32)
            })
            .collect()
    };
    let (xs, ys) = (spots(ow, x0, w), spots(oh, y0, h));
    let stride = cap.w as usize * 4;
    for (row, &(ya, yb, fy)) in px.chunks_exact_mut(ow as usize * 4).zip(&ys) {
        let (above, below) = (&cap.px[ya * stride..(ya + 1) * stride], &cap.px[yb * stride..(yb + 1) * stride]);
        for (dot, &(xa, xb, fx)) in row.chunks_exact_mut(4).zip(&xs) {
            for c in 0..3 {
                let mix = |line: &[u8]| line[xa * 4 + c] as u32 * (256 - fx) + line[xb * 4 + c] as u32 * fx;
                dot[c] = ((mix(above) * (256 - fy) + mix(below) * fy) >> 16) as u8;
            }
        }
    }
    Capture { px, w: ow, h: oh, origin_x: cap.origin_x + x0, origin_y: cap.origin_y + y0 }
}

/// Part of a capture, enlarged, because OCR misses small letters.
fn cut_out(cap: &Capture, x0: i32, y0: i32, w: i32, h: i32, scale: i32) -> Capture {
    let (ow, oh) = (w * scale, h * scale);
    let mut px = vec![0u8; (ow as usize) * (oh as usize) * 4];
    for dy in 0..oh {
        let src_y = (y0 + dy / scale).clamp(0, cap.h - 1) as usize;
        for dx in 0..ow {
            let src_x = (x0 + dx / scale).clamp(0, cap.w - 1) as usize;
            let si = (src_y * cap.w as usize + src_x) * 4;
            let di = (dy as usize * ow as usize + dx as usize) * 4;
            px[di..di + 4].copy_from_slice(&cap.px[si..si + 4]);
        }
    }
    Capture { px, w: ow, h: oh, origin_x: cap.origin_x + x0, origin_y: cap.origin_y + y0 }
}

/// The words drawn at a pixel, for a control that does not tell its name.
pub fn text_at(x: i32, y: i32) -> Option<String> {
    let (mx, my, mw, mh) = primary_monitor_rect();
    let (w, h) = (440.min(mw), 72.min(mh));
    let ox = (x - w / 2).clamp(mx, mx + mw - w);
    let oy = (y - h / 2).clamp(my, my + mh - h);
    let cap = capture_area(ox, oy, w, h)?;
    let lines = run_ocr(&cut_out(&cap, 0, 0, w, h, 2))?;
    words_at(&lines, (x - ox) as f64 * 2.0, (y - oy) as f64 * 2.0)
}

/// The words of a line that belong together. A wide gap separates two buttons
/// that OCR read as one line.
fn runs_of(line: &OcrLine) -> Vec<Vec<&OcrWord>> {
    let mut runs: Vec<Vec<&OcrWord>> = Vec::new();
    for word in &line.words {
        match runs.last_mut() {
            Some(run) if run.last().map(|w| word.x - (w.x + w.w) <= word.h.max(w.h) * 1.1).unwrap_or(false) => {
                run.push(word)
            }
            _ => runs.push(vec![word]),
        }
    }
    runs
}

/// The run of words under a point.
fn words_at(lines: &[OcrLine], px: f64, py: f64) -> Option<String> {
    for line in lines {
        for run in runs_of(line) {
            let tall = run.iter().map(|w| w.h).fold(0.0, f64::max);
            let left = run.iter().map(|w| w.x).fold(f64::MAX, f64::min) - tall * 1.5;
            let right = run.iter().map(|w| w.x + w.w).fold(f64::MIN, f64::max) + tall * 1.5;
            let top = run.iter().map(|w| w.y).fold(f64::MAX, f64::min) - tall * 0.7;
            let bottom = run.iter().map(|w| w.y + w.h).fold(f64::MIN, f64::max) + tall * 0.7;
            if (left..=right).contains(&px) && (top..=bottom).contains(&py) {
                return Some(run.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "));
            }
        }
    }
    None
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

struct FoundText {
    absx: i32,
    absy: i32,
    note: String,
    line: String,
}

/// Which of equally good matches is meant: the one nearest to a spot, else the
/// `nth`, else the first that is written with the same capital letters.
fn choose(places: &[(f64, f64, &str)], text: &str, nth: i64, near: Option<(f64, f64)>) -> usize {
    if let Some((x, y)) = near {
        let far = |i: &usize| (places[*i].0 - x).powi(2) + (places[*i].1 - y).powi(2);
        return (0..places.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0);
    }
    if nth > 1 {
        return (nth as usize).min(places.len()) - 1;
    }
    places.iter().position(|(_, _, line)| line.contains(text.trim())).unwrap_or(0)
}

fn find_text(text: &str, nth: i64, near: Option<(i64, i64)>) -> Result<FoundText, String> {
    let q = text.trim().to_lowercase();
    let (cap, lines) = capture_screen()
        .and_then(|cap| run_ocr(&cap).map(|lines| (cap, lines)))
        .ok_or_else(|| "native OCR unavailable".to_string())?;
    let mut hits = find_hits(&lines, &q);
    if hits.is_empty() {
        return Err(format!(
            "error: '{}' isn't visible on screen right now. Look at the screen or use screen_text; the item may be inside a menu or need a keyboard shortcut / the app's command search.",
            q
        ));
    }
    sort_hits(&mut hits);
    let best = hits[0].s;
    let pool: Vec<&Hit> = hits.iter().filter(|h| h.s == best).collect();
    let places: Vec<(f64, f64, &str)> = pool.iter().map(|h| (h.x, h.y, h.t.as_str())).collect();
    let near = near.map(|(x, y)| ((x - cap.origin_x as i64) as f64, (y - cap.origin_y as i64) as f64));
    let used = choose(&places, text, nth, near);
    let h = pool[used];
    let kind = ["exact", "starts with", "contains"][h.s.min(2) as usize];
    let fx = h.x / cap.w as f64;
    let fy = h.y / cap.h as f64;
    let mut note = format!("'{}' ({} match) at ({:.3}, {:.3})", h.t, kind, fx, fy);
    if pool.len() > 1 {
        note.push_str(&format!(
            " - {} equally good matches, used #{} (top to bottom)",
            pool.len(),
            used + 1
        ));
        let others: Vec<String> = pool.iter().enumerate().filter(|(i, _)| *i != used).take(4)
            .map(|(_, h)| format!("'{}' ({:.3}, {:.3})", h.t, h.x / cap.w as f64, h.y / cap.h as f64)).collect();
        note.push_str(&format!(", the others: {}", others.join(", ")));
    }
    Ok(FoundText {
        absx: cap.origin_x + h.x.round() as i32,
        absy: cap.origin_y + h.y.round() as i32,
        note,
        line: h.t.clone(),
    })
}

/// Where a piece of visible text is and which control it belongs to, without
/// clicking it, so the app can judge the real control before it is pressed.
pub fn text_find(text: &str, nth: i64, near: Option<(i64, i64)>) -> Result<String, String> {
    let hit = find_text(text, nth, near)?;
    let control = ui_at_point(hit.absx, hit.absy).unwrap_or_else(|| "null".to_string());
    Ok(format!(
        "{{\"x\":{},\"y\":{},\"text\":\"{}\",\"note\":\"{}\",\"control\":{}}}",
        hit.absx,
        hit.absy,
        json_esc(&hit.line),
        json_esc(&hit.note),
        control
    ))
}

pub fn click_text(text: &str, nth: i64, button: &str, double: bool) -> Option<String> {
    let hit = match find_text(text, nth, None) {
        Ok(hit) => hit,
        Err(e) if e.starts_with("error:") => return Some(e),
        Err(_) => return None,
    };
    let button = if double { "double" } else { button };
    if let Err(e) = crate::win::hardware_click(hit.absx, hit.absy, button, &[]) {
        return Some(format!("error: {}", e));
    }
    Some(format!("clicked {}", hit.note))
}

unsafe fn process_base_name(hwnd: HWND) -> String {
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid as *mut u32));
    process_name_of(pid)
}

unsafe fn process_name_of(pid: u32) -> String {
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

fn is_shell_desktop_class(hwnd: HWND) -> bool {
    let mut buf = [0u16; 96];
    let len = unsafe { GetClassNameW(hwnd.0 as isize, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return false;
    }
    let cls = String::from_utf16_lossy(&buf[..len as usize]);
    matches!(
        cls.as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "#32769"
    )
}

unsafe fn resolve_uwp_core_window(hwnd: HWND) -> HWND {
    let mut buf = [0u16; 96];
    let len = GetClassNameW(hwnd.0 as isize, buf.as_mut_ptr(), buf.len() as i32);
    if len <= 0 {
        return hwnd;
    }
    let cls = String::from_utf16_lossy(&buf[..len as usize]);
    if cls != "ApplicationFrameWindow" {
        return hwnd;
    }
    struct CoreSearch {
        parent_pid: u32,
        found: isize,
    }
    extern "system" fn find_core_cb(child: isize, lparam: isize) -> i32 {
        unsafe {
            let ctx = &mut *(lparam as *mut CoreSearch);
            let mut cbuf = [0u16; 96];
            let clen = GetClassNameW(child, cbuf.as_mut_ptr(), cbuf.len() as i32);
            if clen > 0 {
                let ccls = String::from_utf16_lossy(&cbuf[..clen as usize]);
                if ccls == "Windows.UI.Core.CoreWindow" {
                    let mut cpid = 0u32;
                    GetWindowThreadProcessId(HWND(child as *mut core::ffi::c_void), Some(&mut cpid));
                    if cpid != 0 && cpid != ctx.parent_pid {
                        ctx.found = child;
                        return 0;
                    }
                }
            }
        }
        1
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    let mut search = CoreSearch {
        parent_pid: pid,
        found: 0,
    };
    let _ = EnumChildWindows(hwnd.0 as isize, find_core_cb, &mut search as *mut CoreSearch as isize);
    if search.found != 0 {
        HWND(search.found as *mut core::ffi::c_void)
    } else {
        hwnd
    }
}

unsafe extern "system" fn enum_app_windows(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<HWND>);
    if out.len() >= 6 {
        return BOOL(0);
    }
    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }
    if is_shell_desktop_class(hwnd) {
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
        if fg != HWND::default()
            && IsWindowVisible(fg).as_bool()
            && !is_shell_desktop_class(fg)
            && !is_pip_shell(&process_base_name(fg))
        {
            list.push(fg);
        }
        let _ = EnumWindows(Some(enum_app_windows), LPARAM(&mut list as *mut _ as isize));
        list.dedup();
        list
    }
}

pub fn is_uia_password_focus() -> bool {
    let Some(uia) = uia() else {
        return false;
    };
    unsafe {
        uia.GetFocusedElement()
            .ok()
            .and_then(|el| el.CurrentIsPassword().ok())
            .map(|b| b.as_bool())
            .unwrap_or(false)
    }
}

fn first_app_window() -> Option<HWND> {
    top_app_windows().into_iter().next()
}

thread_local! {
    static UIA: OnceCell<IUIAutomation> = const { OnceCell::new() };
}

fn uia() -> Option<IUIAutomation> {
    UIA.with(|cell| {
        if let Some(ready) = cell.get() {
            return Some(ready.clone());
        }
        ensure_com();
        let made: IUIAutomation = unsafe {
            CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                .or_else(|_| CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER))
                .ok()?
        };
        // Windows waits up to 20 s for an app that hangs, and the helper would
        // hang with it.
        if let Ok(limits) = made.cast::<IUIAutomation2>() {
            unsafe {
                let _ = limits.SetConnectionTimeout(1500);
                let _ = limits.SetTransactionTimeout(5000);
                // On, every press and write first waits up to two seconds for the
                // keyboard to arrive. `take_focus` does that part, with a limit.
                let _ = limits.SetAutoSetFocus(false);
            }
        }
        let _ = cell.set(made.clone());
        Some(made)
    })
}

unsafe fn has_focus(el: &IUIAutomationElement) -> bool {
    el.CurrentHasKeyboardFocus().map(|b| b.as_bool()).unwrap_or(false)
}

/// Moves the keyboard to a control the way a real click does, so the field left
/// behind saves its text. Only while its window is in front: Windows would wait two
/// seconds for a focus it never gives to another window.
unsafe fn take_focus(el: &IUIAutomationElement, in_front: bool) {
    if in_front && !has_focus(el) && el.CurrentIsKeyboardFocusable().map(|b| b.as_bool()).unwrap_or(false) {
        let _ = el.SetFocus();
    }
}

const GA_ROOT: u32 = 2;
const GA_ROOTOWNER: u32 = 3;

unsafe fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 96];
    let n = GetClassNameW(hwnd.0 as isize, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

/// Puts the window holding `hwnd` in front, unless it or something it owns is
/// already there: raising an app closes the menu it has open.
/// False when Windows kept another window in front, which it may do while the user
/// is typing there.
unsafe fn bring_to_front(hwnd: HWND) -> bool {
    let raw = hwnd.0 as isize;
    let root = match GetAncestor(raw, GA_ROOT) {
        0 => raw,
        r => r,
    };
    let fg = GetForegroundWindow().0 as isize;
    let same_family = fg != 0 && GetAncestor(fg, GA_ROOTOWNER) == GetAncestor(raw, GA_ROOTOWNER);
    if same_family || class_of(hwnd) == "#32768" {
        return true;
    }
    crate::win::focus_hwnd(root);
    for _ in 0..20 {
        sleep_ms(15);
        if GetForegroundWindow().0 as isize == root {
            return true;
        }
    }
    false
}

struct PopupSearch {
    top: isize,
    pid: u32,
    found: Vec<HWND>,
}

unsafe extern "system" fn collect_popup(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut PopupSearch);
    if hwnd.0 as isize == ctx.top || !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid != ctx.pid {
        return BOOL(1);
    }
    let class = class_of(hwnd);
    let transient = matches!(
        class.as_str(),
        "#32768" | "ComboLBox" | "Auto-Suggest Dropdown" | "Xaml_WindowedPopupClass" | "DropDown"
    );
    let owned = GetAncestor(hwnd.0 as isize, GA_ROOTOWNER) == ctx.top
        && !matches!(class.as_str(), "tooltips_class32" | "SysShadow" | "IME" | "MSCTFIME UI");
    let r = win_rect(hwnd);
    if (transient || owned) && r.right - r.left > 8 && r.bottom - r.top > 8 {
        ctx.found.push(hwnd);
    }
    BOOL((ctx.found.len() < 5) as i32)
}

/// Open menus and dropdown lists are windows of their own next to the app, so
/// a search inside the app window never sees them.
unsafe fn popups_of(top: HWND) -> Vec<HWND> {
    let mut pid = 0u32;
    GetWindowThreadProcessId(top, Some(&mut pid));
    let mut ctx = PopupSearch { top: top.0 as isize, pid, found: Vec::new() };
    let _ = EnumWindows(Some(collect_popup), LPARAM(&mut ctx as *mut PopupSearch as isize));
    ctx.found
}

/// Whether `inner` is `outer` or sits somewhere below it.
unsafe fn is_inside(uia: &IUIAutomation, outer: &IUIAutomationElement, inner: &IUIAutomationElement) -> bool {
    let Ok(walker) = uia.ControlViewWalker() else {
        return false;
    };
    let mut cur = inner.clone();
    for _ in 0..10 {
        if uia.CompareElements(outer, &cur).map(|b| b.as_bool()).unwrap_or(false) {
            return true;
        }
        match walker.GetParentElement(&cur) {
            Ok(parent) => cur = parent,
            Err(_) => return false,
        }
    }
    false
}

/// Where a click on `el` really arrives, or what is in the way. A banner or
/// another window can sit on a control that still reports itself as visible.
unsafe fn reachable_point(uia: &IUIAutomation, el: &IUIAutomationElement) -> Result<(i32, i32), String> {
    let r = el.CurrentBoundingRectangle().unwrap_or_default();
    let (w, h) = ((r.right - r.left) as f64, (r.bottom - r.top) as f64);
    let at = |fx: f64, fy: f64| (r.left + (w * fx) as i32, r.top + (h * fy) as i32);
    let own_pid = el.CurrentProcessId().unwrap_or(0);
    let mut in_the_way = String::new();
    for (fx, fy) in [(0.5, 0.5), (0.25, 0.5), (0.75, 0.5), (0.5, 0.25), (0.5, 0.75)] {
        let (x, y) = at(fx, fy);
        let Ok(hit) = uia.ElementFromPoint(POINT { x, y }) else {
            return Ok((x, y));
        };
        let hit_pid = hit.CurrentProcessId().unwrap_or(0);
        if hit_pid == own_pid || hit_pid == 0 {
            if is_inside(uia, el, &hit) || is_inside(uia, &hit, el) {
                return Ok((x, y));
            }
            // Some apps answer with a loosely related pane. Only a control that
            // would react to the click itself counts as being in the way.
            let owner = owning_control(uia, &hit);
            let role = ct_name(owner.CurrentControlType().map(|c| c.0).unwrap_or(0)).unwrap_or("");
            if !matches!(
                role,
                "Button" | "SplitButton" | "MenuItem" | "Hyperlink" | "CheckBox" | "RadioButton" | "ListItem" | "Edit"
            ) {
                return Ok((x, y));
            }
            in_the_way = element_label(&owner).trim().chars().take(60).collect();
        } else {
            in_the_way = process_name_of(hit_pid as u32);
        }
    }
    Err(in_the_way)
}

unsafe fn target_window_for(uia: &IUIAutomation, app_hint: &str) -> Option<(HWND, IUIAutomationElement, String)> {
    let hint = app_hint.trim().to_ascii_lowercase();
        if !hint.is_empty() {
            let hint_f = fold_diacritics(&hint);
            for hwnd in top_app_windows() {
                let proc_name = process_base_name(hwnd).to_lowercase();
                if let Ok(el) = uia.ElementFromHandle(hwnd) {
                    let title = el.CurrentName().map(|b| b.to_string()).unwrap_or_default();
                    if proc_name.contains(&hint) || fold_diacritics(&title).contains(&hint_f) {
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
        "Image" | "Document" | "MenuBar" | "ToolBar" | "DataItem" => 2,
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
        50006 => Some("Image"),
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
    let folded = fold_diacritics(q);
    if folded != q && !folded.is_empty() {
        out.push(folded.clone());
    }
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
        ("saved", &["spaseni oglasi", "spaseni", "sacuvano", "sacuvani", "saved listings", "favorites", "bookmarks", "omiljeni"]),
        ("saved listings", &["spaseni oglasi", "spaseni", "moji spaseni", "sacuvani oglasi", "favorites", "saved"]),
        ("spaseni oglasi", &["saved listings", "spaseni", "moj olx", "sacuvano"]),
        ("search", &["pretraga", "pretrazi", "trazi", "search box"]),
        ("profile", &["moj olx", "moj profil", "profil", "account", "nalog"]),
        ("login", &["prijava", "prijavi se", "sign in", "log in"]),
    ];
    for (k, alts) in mapped {
        if folded.eq_ignore_ascii_case(k) || q.eq_ignore_ascii_case(k) {
            for a in *alts {
                if !out.iter().any(|e| e.eq_ignore_ascii_case(a)) {
                    out.push((*a).to_string());
                }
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

fn json_esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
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

/// The control a hit belongs to: the deepest element at a point is often the
/// text or icon inside a button.
unsafe fn owning_control(uia: &IUIAutomation, el: &IUIAutomationElement) -> IUIAutomationElement {
    let role_of = |e: &IUIAutomationElement| {
        ct_name(e.CurrentControlType().map(|c| c.0).unwrap_or(0)).unwrap_or("")
    };
    if matches!(role_of(el), "Edit" | "Document") {
        return el.clone();
    }
    let Ok(walker) = uia.ControlViewWalker() else {
        return el.clone();
    };
    let mut cur = el.clone();
    for _ in 0..6 {
        if matches!(
            role_of(&cur),
            "Button" | "SplitButton" | "MenuItem" | "Hyperlink" | "CheckBox" | "RadioButton" | "TabItem"
                | "ListItem" | "TreeItem" | "DataItem" | "Edit" | "ComboBox"
        ) {
            return cur;
        }
        match walker.GetParentElement(&cur) {
            Ok(parent) => cur = parent,
            Err(_) => break,
        }
    }
    el.clone()
}

/// Role, name and owner of one control as JSON. The name and value of a
/// password field are never read.
unsafe fn describe_control(el: &IUIAutomationElement) -> String {
    let secure = el.CurrentIsPassword().map(|b| b.as_bool()).unwrap_or(false);
    let role = if secure {
        "password"
    } else {
        ct_name(el.CurrentControlType().map(|c| c.0).unwrap_or(0)).unwrap_or("Control")
    };
    let name: String = if secure {
        String::new()
    } else {
        element_label(el).trim().chars().take(160).collect()
    };
    let pid = el.CurrentProcessId().unwrap_or(0) as u32;
    let fg = GetForegroundWindow();
    let mut fg_pid = 0u32;
    GetWindowThreadProcessId(fg, Some(&mut fg_pid as *mut u32));
    let window = if fg_pid == pid || pid == 0 {
        window_title(fg)
    } else {
        String::new()
    };
    let r = el.CurrentBoundingRectangle().unwrap_or_default();
    let field = matches!(role, "Edit" | "ComboBox" | "Document");
    let value = if field { current_value(el) } else { None };
    // What a short field holds, to check typed text. Never that of a password.
    let reads = value
        .as_deref()
        .filter(|v| !secure && role != "Document" && v.chars().count() <= 2000)
        .map(|v| format!(",\"reads\":\"{}\"", json_esc(v)))
        .unwrap_or_default();
    format!(
        "{{\"role\":\"{}\",\"name\":\"{}\",\"secure\":{},\"web\":{},\"multiline\":{},\"filled\":{},\"process\":\"{}\",\"window\":\"{}\",\"x\":{},\"y\":{}{}}}",
        role,
        json_esc(&name),
        secure,
        is_web_content(el),
        field && is_multiline(el, role),
        value.is_some_and(|v| !v.trim().is_empty()),
        json_esc(&process_name_of(pid)),
        json_esc(&window),
        r.left + (r.right - r.left) / 2,
        r.top + (r.bottom - r.top) / 2,
        reads
    )
}

unsafe fn window_title(hwnd: HWND) -> String {
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; len as usize + 1];
    let n = GetWindowTextW(hwnd, &mut buf).max(0) as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

/// The control that has the keyboard.
pub fn ui_focused() -> Option<String> {
    let uia = uia()?;
    unsafe {
        wake_browser_uia(GetForegroundWindow());
        let el = uia.GetFocusedElement().ok()?;
        Some(describe_control(&el))
    }
}

/// The control under a screen point, in pixels.
pub fn ui_at_point(x: i32, y: i32) -> Option<String> {
    let uia = uia()?;
    unsafe {
        SetProcessDpiAwarenessContext(-4isize);
        let el = uia.ElementFromPoint(POINT { x, y }).ok()?;
        Some(describe_control(&owning_control(&uia, &el)))
    }
}

fn looks_like_address_bar(name_f: &str, aid_l: &str, val: &str) -> bool {
    if aid_l == "view_1012" || aid_l == "addresseditbox" || aid_l == "urlbar-input" {
        return true;
    }
    if name_f.contains("address and search")
        || name_f.contains("adresna traka")
        || name_f.contains("search or enter web address")
        || name_f.contains("address bar")
        || name_f.contains("url")
    {
        return true;
    }
    let v = val.trim();
    v.starts_with("http://")
        || v.starts_with("https://")
        || (!v.contains(' ') && v.contains('.') && v.len() >= 4 && v.len() <= 240)
}

struct HarvestedNode {
    hwnd: isize,
    role: &'static str,
    label: String,
    val: String,
    cx: f64,
    cy: f64,
    bx: f64,
    by: f64,
    bw: f64,
    bh: f64,
    in_doc: bool,
    is_enabled: bool,
    is_password: bool,
    layer: &'static str,
    prio: i32,
    el: IUIAutomationElement,
    /// Which tree this came from and its place in it, to tell a control inside
    /// another from one lying on top of it.
    tree: usize,
    at: usize,
    end: usize,
}

impl HarvestedNode {
    fn holds(&self, other: &HarvestedNode) -> bool {
        self.tree == other.tree && self.at <= other.at && other.at <= self.end
    }
}

#[derive(Clone)]
struct CachedSomTarget {
    id: usize,
    hwnd: isize,
    role: &'static str,
    label: String,
    cx: f64,
    cy: f64,
    bw: f64,
    bh: f64,
    is_password: bool,
    is_enabled: bool,
}

struct UiaSnapshotCache {
    table_id: String,
    targets: Vec<CachedSomTarget>,
}

static SOM_TABLE_SEQ: AtomicU64 = AtomicU64::new(1);
static LAST_UIA_SNAPSHOT: Mutex<Option<UiaSnapshotCache>> = Mutex::new(None);

struct FoundControl {
    at: Instant,
    query: String,
    hwnd: HWND,
    el: IUIAutomationElement,
    role: String,
    name: String,
}

thread_local! {
    /// The elements behind the last snapshot's numbers, in order. The daemon
    /// answers every request on one thread, so they can be used directly.
    static SNAPSHOT_ELEMENTS: RefCell<(String, Vec<IUIAutomationElement>)> = const { RefCell::new((String::new(), Vec::new())) };
    /// What `ui_find` picked, so the click that follows lands on the same control.
    static LAST_FOUND: RefCell<Option<FoundControl>> = const { RefCell::new(None) };
}

/// One control as read in a single trip to its app. Asking for each property on
/// its own costs a round trip per question, thousands for a busy window.
struct TreeNode {
    el: IUIAutomationElement,
    parent: usize,
    /// Index of the last node below this one; nodes are stored in tree order.
    end: usize,
    ctid: i32,
    rect: RectC,
    offscreen: bool,
    enabled: bool,
    password: bool,
    name: String,
    aid: String,
    class: String,
    dialog: bool,
}

const NO_PARENT: usize = usize::MAX;
const MAX_NODES: usize = 3600;

fn read_tree(uia: &IUIAutomation, root: &IUIAutomationElement) -> Vec<TreeNode> {
    let mut out: Vec<TreeNode> = Vec::new();
    let cached = unsafe {
        uia.CreateCacheRequest().and_then(|req| {
            for prop in [
                UIA_ControlTypePropertyId,
                UIA_BoundingRectanglePropertyId,
                UIA_IsOffscreenPropertyId,
                UIA_IsEnabledPropertyId,
                UIA_IsPasswordPropertyId,
                UIA_NamePropertyId,
                UIA_HelpTextPropertyId,
                UIA_AutomationIdPropertyId,
                UIA_ClassNamePropertyId,
                UIA_IsDialogPropertyId,
            ] {
                req.AddProperty(prop)?;
            }
            req.SetTreeScope(TreeScope_Subtree)?;
            root.BuildUpdatedCache(&req)
        })
    };
    if let Ok(top) = cached {
        unsafe { read_children(&top, NO_PARENT, 0, &mut out) };
    }
    out
}

unsafe fn read_children(of: &IUIAutomationElement, parent: usize, depth: usize, out: &mut Vec<TreeNode>) {
    if depth > 90 {
        return;
    }
    let Ok(children) = of.GetCachedChildren() else {
        return;
    };
    for i in 0..children.Length().unwrap_or(0) {
        if out.len() >= MAX_NODES {
            return;
        }
        let Ok(el) = children.GetElement(i) else { continue };
        let r = el.CachedBoundingRectangle().unwrap_or_default();
        let password = el.CachedIsPassword().map(|b| b.as_bool()).unwrap_or(false);
        // A password field is known by its role only.
        let text = |v: windows::core::Result<BSTR>| {
            if password { String::new() } else { v.map(|b| b.to_string()).unwrap_or_default() }
        };
        let aid = text(el.CachedAutomationId());
        let name = [text(el.CachedName()), text(el.CachedHelpText()), aid.clone()]
            .into_iter()
            .map(|t| t.trim().to_string())
            .find(|t| !t.is_empty())
            .unwrap_or_default();
        let at = out.len();
        out.push(TreeNode {
            parent,
            end: at,
            ctid: el.CachedControlType().map(|c| c.0).unwrap_or(0),
            rect: RectC { left: r.left, top: r.top, right: r.right, bottom: r.bottom },
            offscreen: el.CachedIsOffscreen().map(|b| b.as_bool()).unwrap_or(true),
            enabled: el.CachedIsEnabled().map(|b| b.as_bool()).unwrap_or(true),
            password,
            name,
            aid: aid.trim().to_string(),
            class: el.CachedClassName().map(|b| b.to_string()).unwrap_or_default(),
            dialog: el
                .GetCachedPropertyValue(UIA_IsDialogPropertyId)
                .ok()
                .and_then(|v| bool::try_from(&v).ok())
                .unwrap_or(false),
            el: el.clone(),
        });
        read_children(&el, at, depth + 1, out);
        out[at].end = out.len() - 1;
    }
}

/// The open menu, dialog or popover a control belongs to, if any.
fn layer_of(tree: &[TreeNode], at: usize) -> &'static str {
    let mut cur = at;
    for step in 0..12 {
        let n = &tree[cur];
        if n.ctid == 50009 {
            return "menu";
        }
        let class = n.class.to_ascii_lowercase();
        if n.dialog || class == "#32770" {
            return "dialog";
        }
        if step > 0 {
            if class.contains("popover") {
                return "popover";
            }
            if class.contains("dialog") || class.contains("modal") {
                return "dialog";
            }
            if n.ctid == 50032 {
                let modal = unsafe {
                    n.el.GetCurrentPatternAs::<IUIAutomationWindowPattern>(UIA_WindowPatternId)
                        .and_then(|w| w.CurrentIsModal())
                        .map(|b| b.as_bool())
                        .unwrap_or(false)
                };
                return if modal { "dialog" } else { "" };
            }
        }
        if n.parent == NO_PARENT {
            break;
        }
        cur = n.parent;
    }
    ""
}

fn harvest_window_controls(
    filter: &str,
    app_hint: &str,
) -> Option<(String, String, String, Vec<HarvestedNode>)> {
    let uia = uia()?;
    let (top_hwnd, top_root, winname) = unsafe { target_window_for(&uia, app_hint)? };
    let uia_hwnd = unsafe { resolve_uwp_core_window(top_hwnd) };
    let root = if uia_hwnd != top_hwnd {
        unsafe { uia.ElementFromHandle(uia_hwnd).unwrap_or(top_root) }
    } else {
        top_root
    };
    unsafe {
        wake_browser_uia(top_hwnd);
    }
    let proc_name = unsafe { process_base_name(uia_hwnd) };
    if crate::win::is_password_manager_window(&proc_name, &winname) {
        return Some(("a password manager, which pip does not read".into(), proc_name, String::new(), Vec::new()));
    }
    let is_browser = is_browser_process(&proc_name);
    let wr = unsafe { win_rect(top_hwnd) };
    let chrome_bar_bottom = wr.top + 106;

    let mut sources: Vec<(HWND, &'static str, Vec<TreeNode>)> = Vec::new();
    for popup in unsafe { popups_of(top_hwnd) } {
        let layer = if unsafe { class_of(popup) } == "#32768" { "menu" } else { "" };
        if let Ok(p) = unsafe { uia.ElementFromHandle(popup) } {
            sources.push((popup, layer, read_tree(&uia, &p)));
        }
    }
    sources.push((uia_hwnd, "", read_tree(&uia, &root)));
    let (sx, sy, sw, sh) = monitor_under_cursor().unwrap_or((0, 0, 1, 1));
    let f = fold_diacritics(filter.trim());

    let mut detected_url = String::new();
    let mut nodes: Vec<HarvestedNode> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();

    for (tree, (src_hwnd, src_layer, items)) in sources.iter().enumerate() {
        for (at, item) in items.iter().enumerate() {
            let (el, end) = (&item.el, item.end);
            let Some(tname) = ct_name(item.ctid) else {
                continue;
            };
            if matches!(tname, "Group" | "Custom") {
                continue;
            }
            if item.offscreen {
                continue;
            }
            let r = item.rect;
            let w = r.right - r.left;
            let h = r.bottom - r.top;
            if w <= 2 || h <= 2 {
                continue;
            }
            if r.right <= sx || r.bottom <= sy || r.left >= sx + sw || r.top >= sy + sh {
                continue;
            }

            let cx = ((r.left as f64 + w as f64 / 2.0 - sx as f64) / sw as f64).clamp(0.0, 1.0);
            let cy = ((r.top as f64 + h as f64 / 2.0 - sy as f64) / sh as f64).clamp(0.0, 1.0);
            let bx = ((r.left - sx) as f64 / sw as f64).clamp(0.0, 1.0);
            let by = ((r.top - sy) as f64 / sh as f64).clamp(0.0, 1.0);
            let bw = (w as f64 / sw as f64).clamp(0.002, 1.0);
            let bh = (h as f64 / sh as f64).clamp(0.002, 1.0);
            let is_enabled = item.enabled;
            let is_password = item.password;

            // Freefall privacy rule: list password fields by role ("password") and frame only;
            // never read or transmit their name, help text, automation ID, or value.
            if is_password {
                if !f.is_empty() && !"password".contains(&f) {
                    continue;
                }
                let dedup_pw = format!("password:{:.2}:{:.2}", cx, cy);
                if seen.insert(dedup_pw) {
                    nodes.push(HarvestedNode {
                        hwnd: src_hwnd.0 as isize,
                        role: "password",
                        label: String::new(),
                        val: String::new(),
                        cx,
                        cy,
                        bx,
                        by,
                        bw,
                        bh,
                        in_doc: true,
                        is_enabled,
                        is_password: true,
                        layer: "",
                        prio: if is_enabled { 1 } else { 8 },
                        el: el.clone(),
                        tree,
                        at,
                        end,
                    });
                }
                continue;
            }

            let name = item.name.as_str();
            let aid_l = item.aid.to_lowercase();
            let val_str = if matches!(tname, "Edit" | "ComboBox" | "Document") {
                unsafe {
                    el.GetCurrentPattern(UIA_ValuePatternId)
                        .ok()
                        .and_then(|p| p.cast::<IUIAutomationValuePattern>().ok())
                        .and_then(|vp| vp.CurrentValue().ok())
                        .map(|b| b.to_string().trim().chars().take(120).collect::<String>())
                        .unwrap_or_default()
                }
            } else {
                String::new()
            };

            if is_browser && tname == "Edit" && r.top < wr.top + 140 && detected_url.is_empty() {
                let nf = fold_diacritics(name);
                if looks_like_address_bar(&nf, &aid_l, &val_str) && !val_str.is_empty() {
                    detected_url = val_str.clone();
                }
            }

            if name.is_empty() && val_str.is_empty() {
                continue;
            }
            if tname == "Image" && name.len() < 2 {
                continue;
            }
            if tname == "Document" && (w > sw * 7 / 10 && h > sh * 5 / 10) {
                if detected_url.is_empty() && val_str.starts_with("http") {
                    detected_url = val_str;
                }
                continue;
            }
            let name_f = fold_diacritics(name);
            let val_f = fold_diacritics(&val_str);
            if !f.is_empty() && !name_f.contains(&f) && !val_f.contains(&f) {
                continue;
            }

            let label: String = name.chars().take(74).collect();
            let dedup_key = format!("{}:{}:{:.2}:{:.2}", tname, name_f, cx, cy);
            if !seen.insert(dedup_key) {
                continue;
            }

            let is_addr = is_browser && tname == "Edit" && r.top < wr.top + 140 && looks_like_address_bar(&name_f, &aid_l, &val_str);
            let in_doc = if is_browser && src_hwnd == &uia_hwnd {
                r.top >= chrome_bar_bottom && tname != "TabItem"
            } else {
                true
            };
            let layer = if !src_layer.is_empty() {
                src_layer
            } else if !matches!(tname, "Text" | "Header" | "HeaderItem") {
                layer_of(items, at)
            } else {
                ""
            };

            // Freefall layer & enabled ordering: open menu/popover/dialog controls come first,
            // then enabled interactive controls, ahead of browser tab clutter and disabled elements.
            let mut prio = role_priority(tname);
            if !layer.is_empty() {
                prio -= 3;
            }
            if is_browser && !in_doc && !is_addr {
                prio += 4;
            }
            if !is_enabled {
                prio += 7;
            }
            nodes.push(HarvestedNode {
                hwnd: src_hwnd.0 as isize,
                role: tname,
                label,
                val: val_str.chars().take(64).collect(),
                cx,
                cy,
                bx,
                by,
                bw,
                bh,
                in_doc,
                is_enabled,
                is_password: false,
                layer,
                prio,
                el: el.clone(),
                tree,
                at,
                end,
            });
            if nodes.len() >= 480 {
                break;
            }
        }
    }

    nodes.sort_by(|a, b| {
        a.prio
            .cmp(&b.prio)
            .then(a.cy.partial_cmp(&b.cy).unwrap_or(std::cmp::Ordering::Equal))
            .then(a.cx.partial_cmp(&b.cx).unwrap_or(std::cmp::Ordering::Equal))
    });

    Some((winname, proc_name, detected_url, nodes))
}

pub fn ui_list(filter: &str, app_hint: &str) -> Option<String> {
    let (winname, _proc, url, mut nodes) = harvest_window_controls(filter, app_hint)?;
    nodes.truncate(120);
    let url_part = if url.is_empty() {
        String::new()
    } else {
        format!(" · URL: {}", url)
    };
    let mut s = format!(
        "Window: \"{}\"{} ({} interactive/visible elements)",
        winname,
        url_part,
        nodes.len()
    );
    for n in nodes {
        s.push('\n');
        let dis = if n.is_enabled { "" } else { " (disabled)" };
        let lay = if n.layer.is_empty() {
            String::new()
        } else {
            format!(" (in open {})", n.layer)
        };
        if n.is_password {
            s.push_str(&format!("[password]{}{} @ ({:.3}, {:.3})", dis, lay, n.cx, n.cy));
        } else if !n.val.is_empty() && n.val != n.label {
            s.push_str(&format!(
                "[{}] \"{}\" (value: \"{}\"){}{} @ ({:.3}, {:.3})",
                n.role, n.label, n.val, dis, lay, n.cx, n.cy
            ));
        } else {
            s.push_str(&format!(
                "[{}] \"{}\"{}{} @ ({:.3}, {:.3})",
                n.role, n.label, dis, lay, n.cx, n.cy
            ));
        }
    }
    Some(s)
}

pub fn ui_som(app_hint: &str) -> Option<String> {
    let (winname, proc_name, url, nodes) = harvest_window_controls("", app_hint)?;
    let uia = uia()?;
    let (sx, sy, sw, sh) = primary_monitor_rect();
    let mut chosen: Vec<&HarvestedNode> = Vec::new();
    for n in &nodes {
        // For Set-of-Mark badges, keep interactive roles (skip passive Text unless very few controls).
        if matches!(n.role, "Text" | "Header" | "HeaderItem" | "ToolBar" | "MenuBar") {
            continue;
        }
        // One badge per spot. Of two controls at the same place, the one on top
        // is the one a click reaches.
        if let Some(same) = chosen
            .iter()
            .position(|c| (c.cx - n.cx).abs() < 0.011 && (c.cy - n.cy).abs() < 0.011)
        {
            if chosen[same].holds(n) || n.holds(chosen[same]) {
                continue;
            }
            let at = POINT {
                x: sx + (n.cx * sw as f64) as i32,
                y: sy + (n.cy * sh as f64) as i32,
            };
            if let Ok(hit) = unsafe { uia.ElementFromPoint(at) } {
                if unsafe { is_inside(&uia, &n.el, &hit) && !is_inside(&uia, &chosen[same].el, &hit) } {
                    chosen[same] = n;
                }
            }
            continue;
        }
        chosen.push(n);
        if chosen.len() >= 80 {
            break;
        }
    }
    // Sort chosen badges: Freefall puts open top-layer controls (menu/popover/dialog) first,
    // then enabled controls ahead of disabled controls, and spatially top-to-bottom left-to-right within each group.
    chosen.sort_by(|a, b| {
        let top_a = if !a.layer.is_empty() { 0 } else if a.is_enabled { 1 } else { 2 };
        let top_b = if !b.layer.is_empty() { 0 } else if b.is_enabled { 1 } else { 2 };
        let row_a = (a.cy * 25.0).round() as i32;
        let row_b = (b.cy * 25.0).round() as i32;
        top_a
            .cmp(&top_b)
            .then(row_a.cmp(&row_b))
            .then(a.cx.partial_cmp(&b.cx).unwrap_or(std::cmp::Ordering::Equal))
    });

    let table_id = format!("t{}", SOM_TABLE_SEQ.fetch_add(1, Ordering::Relaxed));
    let mut snapshot_targets: Vec<CachedSomTarget> = Vec::with_capacity(chosen.len());
    let mut els_json: Vec<String> = Vec::with_capacity(chosen.len());
    let mut live: Vec<IUIAutomationElement> = Vec::with_capacity(chosen.len());

    for (idx, n) in chosen.into_iter().enumerate() {
        live.push(n.el.clone());
        snapshot_targets.push(CachedSomTarget {
            id: idx + 1,
            hwnd: n.hwnd,
            role: n.role,
            label: n.label.clone(),
            cx: n.cx,
            cy: n.cy,
            bw: n.bw,
            bh: n.bh,
            is_password: n.is_password,
            is_enabled: n.is_enabled,
        });
        els_json.push(format!(
            "{{\"role\":\"{}\",\"name\":\"{}\",\"value\":\"{}\",\"x\":{:.4},\"y\":{:.4},\"bx\":{:.4},\"by\":{:.4},\"bw\":{:.4},\"bh\":{:.4},\"inDoc\":{},\"enabled\":{},\"secure\":{},\"layer\":\"{}\"}}",
            json_esc(n.role),
            json_esc(&n.label),
            json_esc(&n.val),
            n.cx,
            n.cy,
            n.bx,
            n.by,
            n.bw,
            n.bh,
            if n.in_doc { "true" } else { "false" },
            if n.is_enabled { "true" } else { "false" },
            if n.is_password { "true" } else { "false" },
            json_esc(n.layer)
        ));
    }

    SNAPSHOT_ELEMENTS.with(|cell| *cell.borrow_mut() = (table_id.clone(), live));
    if let Ok(mut guard) = LAST_UIA_SNAPSHOT.lock() {
        *guard = Some(UiaSnapshotCache {
            table_id: table_id.clone(),
            targets: snapshot_targets,
        });
    }

    Some(format!(
        "{{\"table\":\"{}\",\"window\":\"{}\",\"process\":\"{}\",\"url\":\"{}\",\"elements\":[{}]}}",
        json_esc(&table_id),
        json_esc(&winname),
        json_esc(&proc_name),
        json_esc(&url),
        els_json.join(",")
    ))
}

unsafe fn invoke_legacy_default_action(el: &IUIAutomationElement) -> bool {
    if let Ok(pat) = el.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId) {
        if let Ok(def_act) = pat.CurrentDefaultAction() {
            if !def_act.is_empty() && pat.DoDefaultAction().is_ok() {
                return true;
            }
        }
    }
    false
}

/// "Inbox (3)" and "Inbox (12)" are the same control; prices and words are not.
fn without_counters(label: &str) -> String {
    let folded = fold_diacritics(label);
    let mut out = String::new();
    let mut rest = folded.as_str();
    while let Some(open) = rest.find(['(', '[']) {
        out.push_str(&rest[..open]);
        let close = if rest.as_bytes()[open] == b'(' { ')' } else { ']' };
        let inner = &rest[open + 1..];
        match inner.find(close) {
            Some(end)
                if end > 0
                    && inner[..end].chars().any(|c| c.is_ascii_digit())
                    && inner[..end].chars().all(|c| c.is_ascii_digit() || c == '+') =>
            {
                rest = &inner[end + 1..];
            }
            _ => {
                out.push_str(&rest[open..=open]);
                rest = inner;
            }
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Only a name cut at the 74-character list limit may match by prefix.
fn label_still_matches(cached_label: &str, live_label: &str) -> bool {
    let want = without_counters(cached_label);
    let got = without_counters(live_label.trim());
    let cut = cached_label.chars().count() >= 74;
    want.is_empty() || got == want || (cut && got.starts_with(&want))
}

/// Whether a live element is still the one that was listed: same role, same
/// name, on screen. Returns its centre as screen fractions.
unsafe fn still_matches(el: &IUIAutomationElement, cached: &CachedSomTarget) -> Option<(f64, f64)> {
    if el.CurrentIsOffscreen().map(|b| b.as_bool()).unwrap_or(true) {
        return None;
    }
    if !el.CurrentIsPassword().map(|b| b.as_bool()).unwrap_or(false) {
        let role = ct_name(el.CurrentControlType().map(|c| c.0).unwrap_or(0))?;
        if role != cached.role {
            return None;
        }
        if !label_still_matches(&cached.label, &element_label(el)) {
            return None;
        }
    }
    let r = el.CurrentBoundingRectangle().ok()?;
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 2 || h <= 2 {
        return None;
    }
    let (sx, sy, sw, sh) = primary_monitor_rect();
    let cx = (r.left as f64 + w as f64 * 0.5 - sx as f64) / sw as f64;
    let cy = (r.top as f64 + h as f64 * 0.5 - sy as f64) / sh as f64;
    if !(0.0..=1.0).contains(&cx) || !(0.0..=1.0).contains(&cy) {
        return None;
    }
    Some((cx, cy))
}

/// Finds element #N again: the element itself, then whatever is at its old
/// place, then a search of the window. Pages redraw between looking and acting.
unsafe fn live_target(
    uia: &IUIAutomation,
    hwnd: HWND,
    table: &str,
    cached: &CachedSomTarget,
) -> Option<(IUIAutomationElement, f64, f64)> {
    let kept = SNAPSHOT_ELEMENTS.with(|cell| {
        let cell = cell.borrow();
        if cell.0 == table {
            cell.1.get(cached.id - 1).cloned()
        } else {
            None
        }
    });
    if let Some(el) = kept {
        if let Some((cx, cy)) = still_matches(&el, cached) {
            return Some((el, cx, cy));
        }
    }

    let (sx, sy, sw, sh) = primary_monitor_rect();
    let at = POINT {
        x: sx + (cached.cx * sw as f64).round() as i32,
        y: sy + (cached.cy * sh as f64).round() as i32,
    };
    if let (Ok(hit), Ok(walker)) = (uia.ElementFromPoint(at), uia.ControlViewWalker()) {
        let mut cur = hit;
        for _ in 0..6 {
            if let Some((cx, cy)) = still_matches(&cur, cached) {
                return Some((cur, cx, cy));
            }
            match walker.GetParentElement(&cur) {
                Ok(parent) => cur = parent,
                Err(_) => break,
            }
        }
    }

    wake_browser_uia(hwnd);
    let root = uia.ElementFromHandle(hwnd).ok()?;
    let near = (cached.bw.max(cached.bh) * 0.75).clamp(0.028, 0.09);
    let mut best: Option<(f64, IUIAutomationElement, f64, f64)> = None;
    for item in read_tree(uia, &root) {
        if item.offscreen || (!item.password && ct_name(item.ctid) != Some(cached.role)) {
            continue;
        }
        let el = item.el;
        let Some((cx, cy)) = still_matches(&el, cached) else { continue };
        let dist = ((cx - cached.cx).powi(2) + (cy - cached.cy).powi(2)).sqrt();
        if dist <= near && best.as_ref().map(|(d, ..)| dist < *d).unwrap_or(true) {
            best = Some((dist, el, cx, cy));
        }
    }
    best.map(|(_, el, cx, cy)| (el, cx, cy))
}

/// Web pages redraw their own state on real events: a value or press set behind
/// a page's back can show up on screen and still be ignored by it.
unsafe fn is_web_content(el: &IUIAutomationElement) -> bool {
    let framework = el.CurrentFrameworkId().map(|b| b.to_string()).unwrap_or_default();
    matches!(framework.as_str(), "Chrome" | "Gecko" | "WebKit" | "InternetExplorer")
}

/// A field where Enter starts a new line, such as a mail body or a note.
unsafe fn is_multiline(el: &IUIAutomationElement, role: &str) -> bool {
    const ES_MULTILINE: i32 = 0x0004;
    if role == "Document" {
        return true;
    }
    if el.CurrentAriaProperties().map(|b| b.to_string().contains("multiline=true")).unwrap_or(false) {
        return true;
    }
    let hwnd = el.CurrentNativeWindowHandle().unwrap_or_default();
    !hwnd.is_invalid()
        && class_of(hwnd).to_ascii_lowercase().contains("edit")
        && GetWindowLongW(hwnd, GWL_STYLE) & ES_MULTILINE != 0
}

unsafe fn current_value(el: &IUIAutomationElement) -> Option<String> {
    el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
        .ok()?
        .CurrentValue()
        .ok()
        .map(|b| b.to_string())
}

/// Presses a control without the pointer. None when the control refused or has
/// no way to be pressed like that, so the caller can click it for real.
unsafe fn press_with_patterns(el: &IUIAutomationElement) -> Option<&'static str> {
    if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
        if p.Invoke().is_ok() {
            return Some("pressed");
        }
    }
    if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId) {
        if p.Select().is_ok() {
            return Some("selected");
        }
    }
    if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
        if p.Toggle().is_ok() {
            return Some("toggled");
        }
    }
    None
}

fn same_text(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.replace("\r\n", "\n").replace('\r', "\n");
    norm(a).trim_end() == norm(b).trim_end()
}

/// Acts on element #N of a snapshot after finding it again on the live screen.
/// Order of methods and the read-back after a write follow Freefall's Windows
/// client and `Executor.swift` (MIT). `USE_MOUSE` and `NEEDS_KEYS` tell the app
/// to finish with real input at the returned position.
pub fn ui_act(
    el_id: usize,
    table_id: &str,
    action: &str,
    text: Option<&str>,
    clear: bool,
    background: bool,
) -> String {
    let fail = |code: &str, error: &str| {
        format!(
            "{{\"ok\":false,\"code\":\"{}\",\"error\":\"{}\"}}",
            code,
            json_esc(error)
        )
    };
    let (cached, table) = {
        let guard = match LAST_UIA_SNAPSHOT.lock() {
            Ok(g) => g,
            Err(_) => return fail("NO_SNAPSHOT", "No screen snapshot is available."),
        };
        let Some(snap) = guard.as_ref() else {
            return fail("NO_SNAPSHOT", "No screen snapshot is available.");
        };
        if !table_id.is_empty() && snap.table_id != table_id {
            return fail(
                "STALE_TARGET",
                &format!("The numbers changed since that screenshot, so #{} was not used. Look at the newest one.", el_id),
            );
        }
        match snap.targets.iter().find(|t| t.id == el_id).cloned() {
            Some(t) => (t, snap.table_id.clone()),
            None => {
                return fail("NOT_FOUND", &format!("Element #{} is not in the current snapshot.", el_id));
            }
        }
    };

    if !cached.is_enabled {
        return fail(
            "DISABLED",
            &format!("Element #{} [{}] \"{}\" is disabled right now.", el_id, cached.role, cached.label),
        );
    }
    let hwnd = HWND(cached.hwnd as *mut core::ffi::c_void);
    if cached.hwnd == 0 || !unsafe { IsWindow(hwnd).as_bool() } {
        return fail("STALE_TARGET", &format!("The window that held #{} has closed.", el_id));
    }
    let Some(uia) = uia() else {
        return fail("NO_UIA", "UI Automation unavailable");
    };
    let in_front = !background && unsafe { bring_to_front(hwnd) };
    let Some((live, cx, cy)) = (unsafe { live_target(&uia, hwnd, &table, &cached) }) else {
        return fail(
            "STALE_TARGET",
            &format!(
                "Element #{} [{}] \"{}\" moved or disappeared since the last screenshot. Look at the newest one.",
                el_id, cached.role, cached.label
            ),
        );
    };
    let secure = cached.is_password || unsafe { live.CurrentIsPassword().map(|b| b.as_bool()).unwrap_or(false) };
    let web = unsafe { is_web_content(&live) };
    let done = |via: &str, what: &str| {
        format!(
            "{{\"ok\":true,\"via\":\"{}\",\"x\":{:.4},\"y\":{:.4},\"message\":\"{} #{} [{}] \\\"{}\\\"\"}}",
            via, cx, cy, what, el_id, json_esc(cached.role), json_esc(&cached.label)
        )
    };
    let hand_over = |code: &str, focused: bool| {
        let (sx, sy, sw, sh) = primary_monitor_rect();
        match unsafe { reachable_point(&uia, &live) } {
            Ok((x, y)) => format!(
                "{{\"ok\":false,\"code\":\"{}\",\"focused\":{},\"x\":{:.5},\"y\":{:.5},\"error\":\"finish with real input\"}}",
                code,
                focused,
                (x - sx) as f64 / sw as f64,
                (y - sy) as f64 / sh as f64
            ),
            Err(_) if focused => format!(
                "{{\"ok\":false,\"code\":\"{}\",\"focused\":true,\"x\":{:.5},\"y\":{:.5},\"error\":\"finish with real input\"}}",
                code, cx, cy
            ),
            Err(what) => fail(
                "COVERED",
                &format!(
                    "Element #{} [{}] \"{}\" is covered by \"{}\". Close or move that first.",
                    el_id, cached.role, cached.label, what
                ),
            ),
        }
    };
    let focus_now = || unsafe {
        take_focus(&live, in_front);
        for _ in 0..8 {
            if has_focus(&live) {
                return true;
            }
            if !in_front {
                break;
            }
            sleep_ms(15);
        }
        false
    };

    match action {
        "locate" => done("located", "found"),
        "focus" => {
            if background {
                return fail("BACKGROUND_FOCUS", "Focusing would take the keyboard from the user.");
            }
            if focus_now() {
                done("ax-focus", "focused")
            } else {
                hand_over("USE_MOUSE", false)
            }
        }
        "type" => {
            if secure {
                return fail(
                    "PASSWORD_FIELD",
                    &format!("Element #{} is a password field. Ask the user to fill it in.", el_id),
                );
            }
            let txt = text.unwrap_or("");
            let before = if web { None } else { unsafe { current_value(&live) } };
            let one_line_field = matches!(cached.role, "Edit" | "ComboBox") && !txt.contains(['\n', '\r']);
            // Writing the whole value replaces what is there, so only into a field
            // that is empty or was meant to be cleared.
            if let Some(before) = before.filter(|b| one_line_field && (clear || b.is_empty())) {
                let pattern = unsafe {
                    live.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                };
                if let Ok(vp) = pattern {
                    let read_only = unsafe { vp.CurrentIsReadOnly().map(|b| b.as_bool()).unwrap_or(true) };
                    if !read_only && unsafe { vp.SetValue(&BSTR::from(txt)) }.is_ok() {
                        let mut now = before.clone();
                        for _ in 0..20 {
                            now = unsafe { current_value(&live) }.unwrap_or_default();
                            if same_text(&now, txt) {
                                if !background {
                                    focus_now();
                                }
                                return done("ax-value", "typed into");
                            }
                            sleep_ms(10);
                        }
                        // Not a retry case: something landed, and typing again
                        // would add to it.
                        if !same_text(&now, &before) {
                            return format!(
                                "{{\"ok\":true,\"via\":\"ax-value\",\"x\":{:.4},\"y\":{:.4},\"message\":\"typed into #{} but the field now reads \\\"{}\\\"\"}}",
                                cx, cy, el_id, json_esc(&now.chars().take(80).collect::<String>())
                            );
                        }
                    }
                }
            }
            if background {
                return fail("NO_PATTERN", "This field only takes real keystrokes.");
            }
            hand_over("NEEDS_KEYS", focus_now())
        }
        _ => {
            // Lists, menus and web pages treat a real click differently from a
            // programmatic press (select against open), so those get the mouse.
            let presses_cleanly = matches!(
                cached.role,
                "Button" | "SplitButton" | "CheckBox" | "RadioButton" | "Hyperlink" | "TabItem"
            );
            if (web && !background) || !presses_cleanly || action == "mouse" {
                return if background {
                    fail("NO_PATTERN", "This control only takes a real click.")
                } else {
                    hand_over("USE_MOUSE", false)
                };
            }
            let how = unsafe {
                take_focus(&live, in_front);
                press_with_patterns(&live)
            };
            match how {
                Some(how) => done("ax-press", how),
                None if background => fail("NO_PATTERN", "This control only takes a real click."),
                None => hand_over("USE_MOUSE", false),
            }
        }
    }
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
        unsafe {
            wake_browser_uia(hwnd);
        }
        let root = match unsafe { uia.ElementFromHandle(hwnd) } {
            Ok(e) => e,
            Err(_) => continue,
        };
        let arr = match unsafe { root.FindAll(TreeScope_Descendants, &cond) } {
            Ok(a) => a,
            Err(_) => continue,
        };
        let len = unsafe { arr.Length().unwrap_or(0) }.min(3600);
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
            let label = fold_diacritics(unsafe { element_label(&el) }.trim());
            let aid = fold_diacritics(&unsafe {
                el.CurrentAutomationId()
                    .map(|b| b.to_string())
                    .unwrap_or_default()
            });
            let aid = aid.trim().to_string();
            if label.is_empty() && aid.is_empty() {
                continue;
            }

            let mut score = 999i32;
            for raw_cand in &syns {
                let cand = fold_diacritics(raw_cand);
                if (!label.is_empty() && label == cand) || (!aid.is_empty() && aid == cand) {
                    score = score.min(0);
                } else if !label.is_empty()
                    && (label.starts_with(&format!("{} ", cand))
                        || label.starts_with(&format!("{}(", cand))
                        || label.starts_with(&format!("{}\t", cand)))
                {
                    score = score.min(4);
                } else if !label.is_empty() && word_boundary_contains(&label, &cand) {
                    score = score.min(12);
                } else if !aid.is_empty() && aid.contains(&cand) && cand.len() >= 3 {
                    score = score.min(18);
                }
            }
            if score >= 999 {
                continue;
            }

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

fn find_control(name: &str, want_type: &str, for_text: bool, app_hint: &str) -> Result<FoundControl, String> {
    let uia = uia().ok_or_else(|| "native UI Automation unavailable".to_string())?;
    let name_key = name;
    let q = name.trim().to_lowercase();
    let syns = ui_symbol_synonyms(&q);
    let want = want_type.trim().to_lowercase();
    let (_, _, sw, sh) = primary_monitor_rect();

    let mut windows_to_check: Vec<(HWND, IUIAutomationElement, String)> = Vec::new();
    if !app_hint.trim().is_empty() {
        if let Some(target) = unsafe { target_window_for(&uia, app_hint) } {
            windows_to_check.push(target);
        } else {
            return Err("error: requested application has no visible target window".into());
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
    windows_to_check
        .retain(|(hwnd, _, title)| !crate::win::is_password_manager_window(&unsafe { process_base_name(*hwnd) }, title));
    if windows_to_check.is_empty() {
        return Err("error: no visible target window found".into());
    }
    let primary_winname = windows_to_check[0].2.clone();

    let mut best: Option<(i32, HWND, IUIAutomationElement, String, String)> = None;
    for (win_rank, (hwnd, root, _wname)) in windows_to_check.into_iter().enumerate() {
        unsafe {
            wake_browser_uia(hwnd);
        }
        let is_browser = is_browser_process(&unsafe { process_base_name(hwnd) });
        let wr = unsafe { win_rect(hwnd) };
        let mut items = Vec::new();
        for popup in unsafe { popups_of(hwnd) } {
            if let Ok(p) = unsafe { uia.ElementFromHandle(popup) } {
                items.append(&mut read_tree(&uia, &p));
            }
        }
        items.append(&mut read_tree(&uia, &root));
        for item in items {
            if item.offscreen {
                continue;
            }
            let r = item.rect;
            let rw = r.right - r.left;
            let rh = r.bottom - r.top;
            if rw <= 2 || rh <= 2 || (rw > sw * 9 / 10 && rh > sh * 9 / 10) {
                continue;
            }
            let tname = ct_name(item.ctid).unwrap_or("Control");
            if for_text && !matches!(tname, "Edit" | "ComboBox" | "Document") {
                continue;
            }
            if !want.is_empty() && !tname.eq_ignore_ascii_case(&want) {
                continue;
            }
            let (label, aid) = if item.password {
                // Found by its label so the user can be told about it, never read back.
                (unsafe { element_label(&item.el) }.trim().to_string(), String::new())
            } else {
                (item.name, item.aid)
            };
            if label.is_empty() && aid.is_empty() {
                continue;
            }
            let nl = fold_diacritics(&label);
            let aid_f = fold_diacritics(&aid);
            let mut match_score = 999i32;
            for raw_cand in &syns {
                let cand = fold_diacritics(raw_cand);
                if (!nl.is_empty() && nl == cand) || (!aid_f.is_empty() && aid_f == cand) {
                    match_score = match_score.min(0);
                } else if !nl.is_empty()
                    && (nl.starts_with(&format!("{} ", cand))
                        || nl.starts_with(&format!("{}(", cand))
                        || nl.starts_with(&format!("{}\t", cand))
                        || (cand.len() >= 3 && nl.starts_with(&cand)))
                {
                    match_score = match_score.min(4);
                } else if !nl.is_empty() && word_boundary_contains(&nl, &cand) {
                    match_score = match_score.min(10);
                } else if (!nl.is_empty() && cand.len() >= 3 && nl.contains(&cand))
                    || (!aid_f.is_empty() && cand.len() >= 3 && aid_f.contains(&cand))
                {
                    match_score = match_score.min(16);
                }
            }
            if match_score >= 999 {
                continue;
            }

            let role_pen = if for_text {
                match tname {
                    "Edit" | "ComboBox" | "Document" => 0,
                    "Button" | "Custom" => 6,
                    _ => 14,
                }
            } else {
                role_priority(tname) * 2
            };
            // Prefer webpage controls over inactive browser tabs when clicking inside a browser.
            let chrome_pen = if is_browser && r.top < wr.top + 106 && tname == "TabItem" {
                8
            } else {
                0
            };
            let area_pen = ((rw * rh) / 25000).min(16);
            let total = match_score + role_pen + chrome_pen + area_pen + (win_rank as i32) * 14;
            if best.as_ref().map(|(bs, ..)| total < *bs).unwrap_or(true) {
                let disp = if label.is_empty() { aid } else { label };
                best = Some((total, hwnd, item.el, tname.to_string(), disp));
            }
        }
        if best.as_ref().map(|(bs, ..)| *bs <= 2).unwrap_or(false) {
            break;
        }
    }

    match best {
        Some((_, hwnd, el, role, name)) => Ok(FoundControl {
            at: Instant::now(),
            query: find_key(name_key, want_type, app_hint),
            hwnd,
            el,
            role,
            name,
        }),
        None => Err(format!(
            "error: nothing named '{}' in \"{}\". Call ui_list or screen_text to inspect exact control labels.",
            q, primary_winname
        )),
    }
}

fn find_key(name: &str, want_type: &str, app_hint: &str) -> String {
    format!("{}\u{1}{}\u{1}{}", name.trim(), want_type.trim(), app_hint.trim())
}

/// The control a named click would press, without pressing it.
pub fn ui_find(name: &str, want_type: &str, for_text: bool, app_hint: &str) -> Result<String, String> {
    let found = find_control(name, want_type, for_text, app_hint)?;
    let json = unsafe { describe_control(&found.el) };
    LAST_FOUND.with(|cell| *cell.borrow_mut() = Some(found));
    Ok(json)
}

/// Presses a named control, or with `set_text` fills it. The flag next to the
/// text allows replacing what the field holds; without it the field only gets
/// the keyboard and the app adds to it.
pub fn ui_click(name: &str, want_type: &str, set_text: Option<(&str, bool)>, app_hint: &str, mouse: bool, background: bool) -> Option<String> {
    let key = find_key(name, want_type, app_hint);
    let remembered = LAST_FOUND
        .with(|cell| cell.borrow_mut().take())
        .filter(|f| f.query == key && f.at.elapsed() < Duration::from_secs(3))
        .filter(|f| unsafe { f.el.CurrentProcessId().is_ok() });
    let found = match remembered {
        Some(f) => f,
        None => match find_control(name, want_type, set_text.is_some(), app_hint) {
            Ok(f) => f,
            Err(e) if e.starts_with("error:") => return Some(e),
            Err(_) => return None,
        },
    };
    let FoundControl { hwnd: matched_hwnd, el, role: tname, name: elname, .. } = found;

    if unsafe { el.CurrentIsPassword().map(|b| b.as_bool()).unwrap_or(false) } && set_text.is_some() {
        return Some(
            "error: target is a password field. Ask the user to enter passwords, verification codes, or payment details themselves.".into(),
        );
    }

    let in_front = unsafe { bring_to_front(matched_hwnd) };
    let uia = uia()?;
    let web = unsafe { is_web_content(&el) };
    let click_it = || -> Result<(), String> {
        let (x, y) = unsafe { reachable_point(&uia, &el) }
            .map_err(|what| format!("error: \"{}\" is covered by \"{}\". Close or move that first.", elname, what))?;
        if background {
            crate::win::background_click_point(x, y, "left", false)
                .map(|_| ())
                .map_err(|code| format!("error: {}", code))
        } else {
            crate::win::hardware_click(x, y, "left", &[]).map_err(|e| format!("error: {}", e))
        }
    };

    if let Some((txt, replace)) = set_text {
        if !web && replace {
            if let Ok(vp) = unsafe { el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) } {
                let read_only = unsafe { vp.CurrentIsReadOnly().map(|b| b.as_bool()).unwrap_or(false) };
                if !read_only {
                    let before = unsafe { current_value(&el) }.unwrap_or_default();
                    unsafe { take_focus(&el, in_front) };
                    if unsafe { vp.SetValue(&BSTR::from(txt)) }.is_ok() {
                        let mut now = before.clone();
                        for _ in 0..20 {
                            now = unsafe { current_value(&el) }.unwrap_or_default();
                            if same_text(&now, txt) {
                                return Some(format!("set [{}] \"{}\" to text", tname, elname));
                            }
                            sleep_ms(10);
                        }
                        // Something landed, so typing it again would double it.
                        if !same_text(&now, &before) {
                            return Some(format!(
                                "set [{}] \"{}\" but the field now reads \"{}\"",
                                tname,
                                elname,
                                now.chars().take(80).collect::<String>()
                            ));
                        }
                    }
                }
            }
        }
        unsafe { take_focus(&el, in_front) };
        sleep_ms(30);
        if !unsafe { has_focus(&el) } {
            if let Err(e) = click_it() {
                return Some(e);
            }
            sleep_ms(35);
        }
        // The app types the text itself so it can stop between parts.
        return Some(format!("focused [{}] \"{}\"", tname, elname));
    }

    // Web pages get a real click: menus and buttons there often listen for the
    // pointer, which a programmatic press never sends.
    if mouse || web {
        match click_it() {
            Ok(()) => return Some(format!("clicked [{}] {}", tname, elname)),
            Err(e) if mouse || e.contains("is covered by") => return Some(e),
            Err(_) => {}
        }
    }
    let how = unsafe {
        take_focus(&el, in_front);
        press_with_patterns(&el)
    };
    if let Some(how) = how {
        return Some(format!("{} [{}] {}", how, tname, elname));
    }
    if let Ok(p) = unsafe {
        el.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId)
    } {
        if unsafe { p.Expand() }.is_ok() {
            return Some(format!("expanded [{}] {}", tname, elname));
        }
    }
    if unsafe { invoke_legacy_default_action(&el) } {
        return Some(format!("pressed [{}] {}", tname, elname));
    }
    match click_it() {
        Ok(()) => Some(format!("clicked [{}] {}", tname, elname)),
        Err(e) => Some(e),
    }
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
        if proc_name.eq_ignore_ascii_case("notepad") {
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

/// Clicks a pixel and puts the user's pointer back.
unsafe fn click_and_return(x: i32, y: i32) -> Result<(), String> {
    let mut saved = PointC::default();
    let got_pos = GetCursorPos(&mut saved) != 0;
    let clicked = crate::win::hardware_click(x, y, "left", &[]);
    sleep_ms(30);
    if got_pos {
        SetCursorPos(saved.x, saved.y);
    }
    clicked.map_err(|e| format!("error: {}", e))
}

/// Notepad has to be in front before anything in it is clicked: the click goes
/// to whatever window is at that place.
unsafe fn bring_notepad_front(hwnd: HWND) -> Result<(), String> {
    crate::win::focus_hwnd(hwnd.0 as isize);
    for _ in 0..20 {
        let front = GetForegroundWindow().0 as isize;
        if front != 0 && GetAncestor(front, GA_ROOTOWNER) == GetAncestor(hwnd.0 as isize, GA_ROOTOWNER) {
            return Ok(());
        }
        sleep_ms(20);
    }
    Err("error: Notepad could not be brought to the front".into())
}

unsafe fn focus_notepad_editor(el: &IUIAutomationElement) -> Result<(), String> {
    let _ = el.SetFocus();
    sleep_ms(35);
    let has_focus = el.CurrentHasKeyboardFocus().map(|b| b.as_bool()).unwrap_or(false);
    if !has_focus {
        let r = el.CurrentBoundingRectangle().unwrap_or_default();
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        if w > 80 && h > 60 {
            return click_and_return(r.left + w / 2, r.top + (h / 3).max(40));
        }
    }
    Ok(())
}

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
            crate::win::focus_hwnd(h.0 as isize);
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
    if let Err(e) = unsafe { bring_notepad_front(hwnd) } {
        return e;
    }
    sleep_ms(120);
    if let Some(ref ed) = editor_el {
        if let Err(e) = unsafe { focus_notepad_editor(ed) } {
            return e;
        }
        sleep_ms(60);
    }

    let wt_low = win_title.trim().to_lowercase();
    let is_untitled = wt_low.starts_with("untitled") || wt_low.starts_with("bez naslova");
    let needs_new_tab = force_new || tab_count > 1 || !is_untitled || win_title.contains('*');

    if needs_new_tab {
        let before_tabs = tab_count;
        let mut created = false;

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

        if !created {
            if let Some(ref btn) = add_btn_el {
                let br = unsafe { btn.CurrentBoundingRectangle().unwrap_or_default() };
                if (br.right - br.left) > 8 && (br.bottom - br.top) > 8 {
                    let (x, y) = (br.left + (br.right - br.left) / 2, br.top + (br.bottom - br.top) / 2);
                    if let Err(e) = unsafe { click_and_return(x, y) } {
                        return e;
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

        if !created {
            if let Err(e) = unsafe { bring_notepad_front(hwnd) } {
                return e;
            }
            if let Some(ref ed) = editor_el {
                if let Err(e) = unsafe { focus_notepad_editor(ed) } {
                    return e;
                }
            }
            sleep_ms(80);
            if let Err(e) = crate::win::send_key_chord("ctrl+n") {
                return format!("error: {}", e);
            }
            sleep_ms(340);
            let (ed2, _, _, wt2) = unsafe { find_notepad_editor_and_add_btn(&uia, hwnd) };
            if ed2.is_some() {
                editor_el = ed2;
            }
            win_title = wt2;
        }
    }

    if let Some(ed) = editor_el {
        if let Err(e) = unsafe { focus_notepad_editor(&ed) } {
            return e;
        }
    }
    format!("Opened Notepad with a clean blank note tab ({})", win_title)
}

/// Brings Notepad's editor to the keyboard. The app types the text itself.
pub fn notepad_focus() -> String {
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
    if let Err(e) = unsafe { bring_notepad_front(hwnd) } {
        return e;
    }
    sleep_ms(100);

    let (editor, _, _, _) = unsafe { find_notepad_editor_and_add_btn(&uia, hwnd) };
    let focused = match editor {
        Some(ed) => unsafe { focus_notepad_editor(&ed) },
        None => {
            let r = unsafe { win_rect(hwnd) };
            unsafe { click_and_return(r.left + (r.right - r.left) / 2, r.top + (r.bottom - r.top) / 2) }
        }
    };
    if let Err(e) = focused {
        return e;
    }

    "focused the Notepad note".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_diacritics_normalizes_bosnian_and_european_ui_labels() {
        assert_eq!(fold_diacritics("Spašeni oglasi"), "spaseni oglasi");
        assert_eq!(fold_diacritics("SPAŠENI OGLASI - Pretraži ČĆŽŠĐ"), "spaseni oglasi - pretrazi cczsd");
        let syns = ui_symbol_synonyms("Spašeni oglasi");
        assert!(syns.iter().any(|s| s == "spaseni oglasi"));
        assert!(syns.iter().any(|s| s == "saved listings"));
    }

    #[test]
    fn a_counter_in_a_label_does_not_make_it_another_control() {
        assert_eq!(without_counters("Inbox (3)"), without_counters("Inbox (12)"));
        assert_eq!(without_counters("Inbox (99+)"), without_counters("Inbox [4]"));
        assert_eq!(without_counters("Inbox (3) - Mail"), without_counters("Inbox - Mail"));
        assert_ne!(without_counters("Obriši 2"), without_counters("obrisi 7"));
        assert_ne!(without_counters("Pay 24.99 EUR"), without_counters("Pay 2499.00 EUR"));
        assert_ne!(without_counters("Zoom (+)"), without_counters("Zoom"));
        assert_ne!(without_counters("Save"), without_counters("Delete"));
    }

    #[test]
    fn a_changed_label_is_rejected_unless_cut_at_list_limit() {
        assert!(label_still_matches("Inbox (3)", "Inbox (12)"));
        assert!(!label_still_matches("Pay 24.99 EUR", "Pay 2499.00 EUR"));
        assert!(!label_still_matches("Continue", "Continue and pay 49 KM"));
        assert!(!label_still_matches("Save", "Saved 1"));
        let cut = "a".repeat(74);
        assert!(label_still_matches(&cut, &format!("{cut} and more")));
        let uncut = "a".repeat(73);
        assert!(!label_still_matches(&uncut, &format!("{uncut} and more")));
    }

    #[test]
    fn the_words_under_a_point_stop_at_the_next_button() {
        let word = |text: &str, x: f64, w: f64| OcrWord { text: text.into(), x, y: 40.0, w, h: 20.0 };
        let line = OcrLine {
            text: "Cancel Pay now".into(),
            words: vec![word("Cancel", 20.0, 80.0), word("Pay", 200.0, 40.0), word("now", 248.0, 44.0)],
        };
        let lines = [line];
        assert_eq!(words_at(&lines, 230.0, 50.0).as_deref(), Some("Pay now"));
        assert_eq!(words_at(&lines, 60.0, 50.0).as_deref(), Some("Cancel"));
        assert_eq!(words_at(&lines, 230.0, 120.0), None);
        assert_eq!(words_at(&lines, 600.0, 50.0), None);
    }

    #[test]
    fn typed_text_is_compared_without_line_ending_noise() {
        assert!(same_text("a\r\nb", "a\nb"));
        assert!(same_text("a\rb\r", "a\nb"));
        assert!(!same_text("a", "ab"));
        assert!(!same_text("", "a"));
    }
}

#[cfg(test)]
mod choose_tests {
    use super::choose;

    #[test]
    fn the_word_that_is_meant_wins() {
        let places = [(100.0, 100.0, "NEW YORK"), (300.0, 300.0, "New York"), (900.0, 500.0, "New York")];
        assert_eq!(choose(&places, "New York", 1, None), 1);
        assert_eq!(choose(&places, "new york", 1, None), 0);
        assert_eq!(choose(&places, "New York", 3, None), 2);
        assert_eq!(choose(&places, "New York", 9, None), 2);
        assert_eq!(choose(&places, "New York", 1, Some((850.0, 450.0))), 2);
        assert_eq!(choose(&places, "New York", 1, Some((90.0, 120.0))), 0);
    }
}

#[cfg(test)]
mod turned_tests {
    use super::turned;

    #[test]
    fn a_quarter_turn_goes_clockwise_around_the_middle() {
        let (x, y) = turned((200.0, 50.0), 90.0, 200, 100);
        assert!((x - 100.0).abs() < 0.01 && (y - 150.0).abs() < 0.01, "{x} {y}");
        assert_eq!(turned((7.0, 9.0), 0.0, 200, 100), (7.0, 9.0));
    }
}
