//! Where the time of a task on the screen goes. Every answer of the model gives
//! one line in the log, and the end of the task gives the sum.

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Taking the picture that later ones are compared with.
    Before,
    /// Finding out what a call is about to touch, and whether to ask first.
    Find,
    /// Waiting for pip's pointer to land.
    Flight,
    Input,
    Settle,
    /// The list of controls that goes with a screenshot.
    List,
    Picture,
}

const PARTS: [(Part, &str); 7] = [
    (Part::Before, "before"),
    (Part::Find, "find"),
    (Part::Flight, "flight"),
    (Part::Input, "input"),
    (Part::Settle, "settle"),
    (Part::List, "list"),
    (Part::Picture, "picture"),
];

#[derive(Debug, Clone, Default, PartialEq)]
struct Sums {
    ms: [u64; PARTS.len()],
    model_ms: u64,
    first_ms: u64,
    calls: u32,
    acts: u32,
    tokens_new: u64,
    tokens_cached: u64,
    tokens_out: u64,
    images: u32,
    chars: u64,
}

impl Sums {
    fn add(&mut self, other: &Sums) {
        for (sum, ms) in self.ms.iter_mut().zip(other.ms) {
            *sum += ms;
        }
        self.model_ms += other.model_ms;
        self.first_ms += other.first_ms;
        self.calls += other.calls;
        self.acts += other.acts;
        self.tokens_new += other.tokens_new;
        self.tokens_cached += other.tokens_cached;
        self.tokens_out += other.tokens_out;
        self.images += other.images;
        self.chars += other.chars;
    }

    fn line(&self) -> String {
        let parts: Vec<String> = PARTS.iter().zip(self.ms).map(|((_, name), ms)| format!("{} {}", name, ms)).collect();
        format!(
            "model {} (first word {}) | {} | acts {} | sent {} chars, {} images | tokens new {}, cached {}, out {}",
            self.model_ms, self.first_ms, parts.join(", "), self.acts, self.chars, self.images,
            self.tokens_new, self.tokens_cached, self.tokens_out
        )
    }
}

#[derive(Default)]
struct Log {
    now: Sums,
    all: Sums,
    began: Option<Instant>,
}

impl Log {
    fn end_round(&mut self) -> Option<String> {
        if self.now == Sums::default() {
            return None;
        }
        let round = std::mem::take(&mut self.now);
        self.all.add(&round);
        Some(format!("answer {}: {}", self.all.calls, round.line()))
    }
}

static LOG: Lazy<Mutex<Log>> = Lazy::new(Default::default);

fn write(line: &str) {
    crate::debug_log::push("info", "timing", line);
    #[cfg(debug_assertions)]
    eprintln!("[timing] {}", line);
}

/// Held while pip works on one message. The sum is written when it is dropped.
pub struct Task;

pub fn task() -> Task {
    *LOG.lock() = Log { began: Some(Instant::now()), ..Default::default() };
    Task
}

impl Drop for Task {
    fn drop(&mut self) {
        finish();
    }
}

pub fn add(part: Part, since: Instant) {
    let ms = since.elapsed().as_millis() as u64;
    let at = PARTS.iter().position(|(p, _)| *p == part).unwrap_or(0);
    LOG.lock().now.ms[at] += ms;
}

pub fn act() {
    LOG.lock().now.acts += 1;
}

/// What goes out with a request.
pub fn sent(chars: usize, images: usize) {
    let mut log = LOG.lock();
    log.now.chars += chars as u64;
    log.now.images += images as u32;
}

pub fn tokens(new: u64, cached: u64, out: u64) {
    let mut log = LOG.lock();
    log.now.tokens_new += new;
    log.now.tokens_cached += cached;
    log.now.tokens_out += out;
}

/// The model finished one answer. `first` is when its first word or call came.
pub fn answered(since: Instant, first: Option<Instant>) {
    let mut log = LOG.lock();
    log.now.calls += 1;
    log.now.model_ms += since.elapsed().as_millis() as u64;
    log.now.first_ms += first.unwrap_or_else(Instant::now).duration_since(since).as_millis() as u64;
}

/// The next request is about to go out.
pub fn end_round() {
    let line = LOG.lock().end_round();
    if let Some(line) = line {
        write(&line);
    }
}

fn finish() {
    end_round();
    let log = std::mem::take(&mut *LOG.lock());
    if let Some(began) = log.began.filter(|_| log.all.acts > 0) {
        write(&format!("task {} ms, {} answers: {}", began.elapsed().as_millis(), log.all.calls, log.all.line()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_add_up_and_empty_ones_are_left_out() {
        let mut log = Log::default();
        assert_eq!(log.end_round(), None);
        for _ in 0..2 {
            log.now.calls = 1;
            log.now.acts = 2;
            log.now.model_ms = 1000;
            log.now.ms[4] = 300;
            assert!(log.end_round().unwrap().contains("settle 300"));
        }
        assert_eq!((log.all.calls, log.all.acts, log.all.model_ms, log.all.ms[4]), (2, 4, 2000, 600));
        assert_eq!(log.now, Sums::default());
    }
}
