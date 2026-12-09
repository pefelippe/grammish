//! Everything the app keeps between runs, in one SQLite file in the app's
//! data folder. No text the person typed is stored: the call log has counts
//! and times, the audit has hashes, and the dictionary has only the words
//! the person added.

use crate::ai::log::CallRecord;
use rusqlite::{params, Connection};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::Mutex;

pub struct Store(Mutex<Connection>);

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS calls (
  at_ms INTEGER NOT NULL, task TEXT NOT NULL, engine TEXT NOT NULL, model TEXT NOT NULL,
  prompt_version TEXT NOT NULL, prompt_tokens INTEGER NOT NULL, completion_tokens INTEGER NOT NULL,
  ms INTEGER NOT NULL, outcome TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS calls_at ON calls(at_ms);
CREATE TABLE IF NOT EXISTS usage (
  hour INTEGER NOT NULL, engine TEXT NOT NULL, model TEXT NOT NULL,
  calls INTEGER NOT NULL, prompt_tokens INTEGER NOT NULL, completion_tokens INTEGER NOT NULL,
  PRIMARY KEY (hour, engine, model));
CREATE TABLE IF NOT EXISTS words (word TEXT PRIMARY KEY COLLATE NOCASE, added_ms INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS glossary (term TEXT PRIMARY KEY COLLATE NOCASE, preferred TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS dismissed (original TEXT NOT NULL, replacement TEXT NOT NULL, times INTEGER NOT NULL,
  PRIMARY KEY (original, replacement));
CREATE TABLE IF NOT EXISTS apps_off (app TEXT PRIMARY KEY COLLATE NOCASE);
CREATE TABLE IF NOT EXISTS audit (
  at_ms INTEGER NOT NULL, app TEXT NOT NULL, original_sha TEXT NOT NULL, replacement_sha TEXT NOT NULL,
  outcome TEXT NOT NULL);
";

/// How many call records to keep.
const KEEP_CALLS: i64 = 5000;
/// How long the hourly token totals are kept: a bit over a year.
const KEEP_USAGE_HOURS: i64 = 400 * 24;
/// A change dismissed this many times stops being suggested.
pub const DISMISS_LIMIT: i64 = 3;

/// Tokens one model used in a span of time, for the panel.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct UsageRow {
    pub engine: String,
    pub model: String,
    pub calls: i64,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct AuditRow {
    pub at_ms: u64,
    pub app: String,
    pub outcome: String,
}

fn sha(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

impl Store {
    pub fn open(path: &Path) -> rusqlite::Result<Store> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        Self::init(Connection::open(path)?)
    }

    pub fn in_memory() -> Store {
        Self::init(Connection::open_in_memory().expect("sqlite")).expect("schema")
    }

    fn init(c: Connection) -> rusqlite::Result<Store> {
        c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")?;
        c.execute_batch(SCHEMA)?;
        Ok(Store(Mutex::new(c)))
    }

    pub fn add_call(&self, r: &CallRecord) {
        let c = self.0.lock().unwrap();
        let _ = c.execute(
            "INSERT INTO calls VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![r.at_ms as i64, r.task, r.engine, r.model, r.prompt_version, r.prompt_tokens, r.completion_tokens, r.ms as i64, r.outcome],
        );
        let _ = c.execute("DELETE FROM calls WHERE rowid <= (SELECT MAX(rowid) FROM calls) - ?1", params![KEEP_CALLS]);
        // The call log keeps the last calls only; the hourly totals keep the tokens for months.
        let hour = (r.at_ms / 3_600_000) as i64;
        let _ = c.execute(
            "INSERT INTO usage VALUES (?1,?2,?3,1,?4,?5) ON CONFLICT(hour, engine, model) DO UPDATE SET
             calls = calls + 1, prompt_tokens = prompt_tokens + ?4, completion_tokens = completion_tokens + ?5",
            params![hour, r.engine, r.model, r.prompt_tokens, r.completion_tokens],
        );
        let _ = c.execute("DELETE FROM usage WHERE hour < ?1", params![hour - KEEP_USAGE_HOURS]);
    }

    /// Calls and tokens per model since `since_ms`, counted by whole hours, most tokens first.
    pub fn usage_since(&self, since_ms: u64) -> Vec<UsageRow> {
        let c = self.0.lock().unwrap();
        let mut st = c
            .prepare(
                "SELECT engine, model, SUM(calls), SUM(prompt_tokens), SUM(completion_tokens) FROM usage
                 WHERE hour >= ?1 GROUP BY engine, model ORDER BY SUM(prompt_tokens) + SUM(completion_tokens) DESC",
            )
            .unwrap();
        st.query_map(params![(since_ms / 3_600_000) as i64], |r| {
            Ok(UsageRow { engine: r.get(0)?, model: r.get(1)?, calls: r.get(2)?, prompt_tokens: r.get(3)?, completion_tokens: r.get(4)? })
        })
        .unwrap()
        .filter_map(Result::ok)
        .collect()
    }

    /// Per task and outcome: calls, average and slowest time, for the debug panel.
    pub fn call_summary(&self) -> Vec<(String, String, i64, i64, i64)> {
        let c = self.0.lock().unwrap();
        let mut st = c.prepare("SELECT task, outcome, COUNT(*), CAST(AVG(ms) AS INTEGER), MAX(ms) FROM calls GROUP BY task, outcome ORDER BY 3 DESC").unwrap();
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).unwrap().filter_map(Result::ok).collect()
    }

    pub fn words(&self) -> Vec<String> {
        let c = self.0.lock().unwrap();
        let mut st = c.prepare("SELECT word FROM words ORDER BY word").unwrap();
        st.query_map([], |r| r.get(0)).unwrap().filter_map(Result::ok).collect()
    }

    pub fn add_word(&self, w: &str, now_ms: u64) {
        let w = w.trim();
        if !w.is_empty() {
            let _ = self.0.lock().unwrap().execute("INSERT OR IGNORE INTO words VALUES (?1, ?2)", params![w, now_ms as i64]);
        }
    }

    pub fn remove_word(&self, w: &str) {
        let _ = self.0.lock().unwrap().execute("DELETE FROM words WHERE word = ?1", params![w.trim()]);
    }

    /// Terms with the spelling the person prefers ("e-mail" → "email").
    pub fn glossary(&self) -> Vec<(String, String)> {
        let c = self.0.lock().unwrap();
        let mut st = c.prepare("SELECT term, preferred FROM glossary ORDER BY term").unwrap();
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().filter_map(Result::ok).collect()
    }

    pub fn set_glossary(&self, term: &str, preferred: &str) {
        let c = self.0.lock().unwrap();
        let _ = if preferred.trim().is_empty() {
            c.execute("DELETE FROM glossary WHERE term = ?1", params![term.trim()])
        } else {
            c.execute("INSERT OR REPLACE INTO glossary VALUES (?1, ?2)", params![term.trim(), preferred.trim()])
        };
    }

    /// Counts a dismissal. Returns how many times this change was dismissed.
    pub fn dismiss(&self, original: &str, replacement: &str) -> i64 {
        let c = self.0.lock().unwrap();
        let _ = c.execute(
            "INSERT INTO dismissed VALUES (?1, ?2, 1) ON CONFLICT(original, replacement) DO UPDATE SET times = times + 1",
            params![original, replacement],
        );
        c.query_row("SELECT times FROM dismissed WHERE original = ?1 AND replacement = ?2", params![original, replacement], |r| r.get(0)).unwrap_or(0)
    }

    /// Changes dismissed often enough to stop suggesting them.
    pub fn muted_changes(&self) -> Vec<(String, String)> {
        let c = self.0.lock().unwrap();
        let mut st = c.prepare("SELECT original, replacement FROM dismissed WHERE times >= ?1").unwrap();
        st.query_map(params![DISMISS_LIMIT], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().filter_map(Result::ok).collect()
    }

    pub fn forget_feedback(&self) {
        let _ = self.0.lock().unwrap().execute("DELETE FROM dismissed", []);
    }

    pub fn apps_off(&self) -> Vec<String> {
        let c = self.0.lock().unwrap();
        let mut st = c.prepare("SELECT app FROM apps_off ORDER BY app").unwrap();
        st.query_map([], |r| r.get(0)).unwrap().filter_map(Result::ok).collect()
    }

    pub fn set_app_off(&self, app: &str, off: bool) {
        let c = self.0.lock().unwrap();
        let _ = if off {
            c.execute("INSERT OR IGNORE INTO apps_off VALUES (?1)", params![app.trim()])
        } else {
            c.execute("DELETE FROM apps_off WHERE app = ?1", params![app.trim()])
        };
    }

    /// Records a fix typed into another app. Only hashes of the text.
    pub fn audit(&self, at_ms: u64, app: &str, original: &str, replacement: &str, outcome: &str) {
        let _ = self.0.lock().unwrap().execute(
            "INSERT INTO audit VALUES (?1, ?2, ?3, ?4, ?5)",
            params![at_ms as i64, app, sha(original), sha(replacement), outcome],
        );
    }

    pub fn recent_audit(&self, n: usize) -> Vec<AuditRow> {
        let c = self.0.lock().unwrap();
        let mut st = c.prepare("SELECT at_ms, app, outcome FROM audit ORDER BY rowid DESC LIMIT ?1").unwrap();
        st.query_map(params![n as i64], |r| Ok(AuditRow { at_ms: r.get::<_, i64>(0)? as u64, app: r.get(1)?, outcome: r.get(2)? }))
            .unwrap()
            .filter_map(Result::ok)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_words_feedback_and_audit() {
        let s = Store::in_memory();
        s.add_word("Grammish", 1);
        s.add_word("grammish", 2);
        assert_eq!(s.words(), vec!["Grammish"]);
        for _ in 0..DISMISS_LIMIT {
            s.dismiss("gonna", "going to");
        }
        assert_eq!(s.muted_changes(), vec![("gonna".to_string(), "going to".to_string())]);
        s.set_app_off("code.exe", true);
        assert_eq!(s.apps_off(), vec!["code.exe"]);
        s.audit(5, "notepad.exe", "teh", "the", "applied");
        assert_eq!(s.recent_audit(1)[0].outcome, "applied");
        let c = s.0.lock().unwrap();
        let stored: String = c.query_row("SELECT original_sha FROM audit", [], |r| r.get(0)).unwrap();
        assert_ne!(stored, "teh");
    }

    #[test]
    fn trims_the_call_log() {
        let s = Store::in_memory();
        let r = CallRecord { at_ms: 0, task: "check", engine: "local".into(), model: "m".into(), prompt_version: "v".into(), prompt_tokens: 1, completion_tokens: 1, ms: 10, outcome: "ok".into() };
        for _ in 0..3 {
            s.add_call(&r);
        }
        assert_eq!(s.call_summary()[0].2, 3);
    }

    #[test]
    fn totals_tokens_per_model_by_hour() {
        let s = Store::in_memory();
        let call = |at_ms: u64, engine: &str, p: u32, c: u32| CallRecord { at_ms, task: "check", engine: engine.into(), model: "m".into(), prompt_version: "v".into(), prompt_tokens: p, completion_tokens: c, ms: 10, outcome: "ok".into() };
        let h = 3_600_000;
        s.add_call(&call(10 * h, "anthropic", 100, 10));
        s.add_call(&call(10 * h + 5, "anthropic", 50, 5));
        s.add_call(&call(12 * h, "anthropic", 1, 1));
        s.add_call(&call(12 * h, "local", 400, 40));
        let all = s.usage_since(0);
        assert_eq!(all[0], UsageRow { engine: "local".into(), model: "m".into(), calls: 1, prompt_tokens: 400, completion_tokens: 40 });
        assert_eq!(all[1], UsageRow { engine: "anthropic".into(), model: "m".into(), calls: 3, prompt_tokens: 151, completion_tokens: 16 });
        let later = s.usage_since(11 * h);
        assert_eq!(later.iter().find(|r| r.engine == "anthropic").unwrap().calls, 1);
    }
}
