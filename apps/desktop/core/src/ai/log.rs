//! A record of each model call, without the text: for the debug panel and
//! for measuring. Kept in memory; the app may also persist it.

use serde::Serialize;
use std::collections::VecDeque;
use std::sync::Mutex;

#[derive(Clone, Debug, Serialize)]
pub struct CallRecord {
    pub at_ms: u64,
    pub task: &'static str,
    pub engine: String,
    pub model: String,
    pub prompt_version: String,
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub ms: u64,
    /// "ok", "cached", or why the answer was dropped.
    pub outcome: String,
}

const KEEP: usize = 500;

#[derive(Default)]
pub struct CallLog(Mutex<VecDeque<CallRecord>>);

impl CallLog {
    pub fn push(&self, r: CallRecord) {
        tracing::debug!(task = r.task, engine = %r.engine, ms = r.ms, outcome = %r.outcome, "ai call");
        let mut g = self.0.lock().unwrap();
        g.push_back(r);
        while g.len() > KEEP {
            g.pop_front();
        }
    }

    pub fn recent(&self, n: usize) -> Vec<CallRecord> {
        let g = self.0.lock().unwrap();
        g.iter().rev().take(n).cloned().collect()
    }
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}
