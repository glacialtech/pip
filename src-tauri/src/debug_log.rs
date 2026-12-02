//! In-memory log ring buffer for the Developer → Debug terminal.
//! Collects `log::` records, `dlog!` lines (our eprintln replacement) and errors
//! forwarded from the webviews. Nothing is written to disk unless the user exports it.

use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};

const CAP: usize = 2000;

struct Line {
    seq: u64,
    ts: i64,
    level: &'static str,
    source: String,
    msg: String,
}

static BUF: Mutex<VecDeque<Line>> = Mutex::new(VecDeque::new());
static SEQ: AtomicU64 = AtomicU64::new(0);

pub fn push(level: &'static str, source: &str, msg: &str) {
    let msg = msg.trim_end();
    if msg.is_empty() {
        return;
    }
    let seq = SEQ.fetch_add(1, Ordering::Relaxed) + 1;
    let line = Line {
        seq,
        ts: chrono::Utc::now().timestamp_millis(),
        level,
        source: source.chars().take(40).collect(),
        msg: msg.chars().take(4000).collect(),
    };
    let mut b = BUF.lock();
    if b.len() >= CAP {
        b.pop_front();
    }
    b.push_back(line);
}

/// Lines after `since` (exclusive), optionally only warnings/errors.
pub fn since(since: u64, errors_only: bool, limit: usize) -> Value {
    let b = BUF.lock();
    let items: Vec<Value> = b
        .iter()
        .filter(|l| l.seq > since && (!errors_only || l.level == "error" || l.level == "warn"))
        .rev()
        .take(limit.max(1))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|l| json!({ "seq": l.seq, "ts": l.ts, "level": l.level, "source": l.source, "msg": l.msg }))
        .collect();
    json!({ "lines": items, "last": SEQ.load(Ordering::Relaxed) })
}

pub fn counts() -> (usize, usize, usize) {
    let b = BUF.lock();
    let errors = b.iter().filter(|l| l.level == "error").count();
    let warns = b.iter().filter(|l| l.level == "warn").count();
    (b.len(), warns, errors)
}

pub fn as_text() -> String {
    let b = BUF.lock();
    b.iter()
        .map(|l| {
            let t = chrono::DateTime::from_timestamp_millis(l.ts)
                .map(|d| d.with_timezone(&chrono::Local).format("%H:%M:%S%.3f").to_string())
                .unwrap_or_default();
            format!("{} {:<5} [{}] {}", t, l.level, l.source, l.msg)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn clear() {
    BUF.lock().clear();
}

struct Logger;

impl log::Log for Logger {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Info || m.target().starts_with("pip")
    }
    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let level = match r.level() {
            log::Level::Error => "error",
            log::Level::Warn => "warn",
            log::Level::Info => "info",
            _ => "debug",
        };
        let msg = r.args().to_string();
        eprintln!("[{}] {}", level, msg);
        push(level, r.target(), &msg);
    }
    fn flush(&self) {}
}

static LOGGER: Logger = Logger;

pub fn install() {
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(log::LevelFilter::Debug);
    }
    push("info", "pip", &format!("pip {} started (pid {})", env!("CARGO_PKG_VERSION"), std::process::id()));
}

/// `eprintln!` that also lands in the debug terminal.
#[macro_export]
macro_rules! dlog {
    ($($arg:tt)*) => {{
        let __m = format!($($arg)*);
        eprintln!("{}", __m);
        let __lvl = if __m.contains("error") || __m.contains("failed") || __m.contains("Error") { "error" } else { "info" };
        $crate::debug_log::push(__lvl, "pip", &__m);
    }};
}
