//! Runs the eval cases through the gateway (the same path as the app) and
//! prints precision, recall, F0.5, false alarms on clean text and latency,
//! by language and case type.
//!
//!   cargo run --release --bin eval -- --engine http://127.0.0.1:8080 \
//!     --model qwen3-1.7b-q4km --format b [--cases eval/cases.jsonl] \
//!     [--lang pt-BR] [--every 3] [--limit 50] [--min-precision 0.8]
//!     [--out eval/runs/x.json]

use grammish_core::ai::diff::diff;
use grammish_core::ai::engines::{openai::OpenAiCompatible, ModelSize};
use grammish_core::ai::Gateway;
use grammish_core::offsets::byte_at_utf16;
use grammish_core::types::{CheckRequest, Lang, Suggestion, Tone};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

#[derive(Deserialize)]
struct Case {
    id: String,
    lang: String,
    category: String,
    text: String,
    gold: String,
    tags: Vec<String>,
}

#[derive(Serialize)]
struct CaseResult {
    id: String,
    lang: String,
    kind: String,
    ms: u64,
    expected: usize,
    predicted: usize,
    correct: usize,
    error: Option<String>,
    suggestions: Vec<(String, String)>,
}

#[derive(Default)]
struct Tally {
    cases: usize,
    expected: usize,
    predicted: usize,
    correct: usize,
    clean: usize,
    clean_flagged: usize,
    errors: usize,
    ms: Vec<u64>,
}

impl Tally {
    fn add(&mut self, r: &CaseResult) {
        self.cases += 1;
        self.expected += r.expected;
        self.predicted += r.predicted;
        self.correct += r.correct;
        if r.expected == 0 {
            self.clean += 1;
            self.clean_flagged += (r.predicted > 0) as usize;
        }
        self.errors += r.error.is_some() as usize;
        self.ms.push(r.ms);
    }

    fn row(&mut self, name: &str) -> String {
        let p = ratio(self.correct, self.predicted);
        let r = ratio(self.correct, self.expected);
        let f = if p + r == 0.0 { 0.0 } else { 1.25 * p * r / (0.25 * p + r) };
        self.ms.sort_unstable();
        let pct = |q: f64| self.ms.get(((self.ms.len() as f64 - 1.0) * q).round() as usize).copied().unwrap_or(0);
        format!(
            "| {name} | {} | {:.2} | {:.2} | {:.2} | {}/{} | {} | {} | {} |",
            self.cases,
            p,
            r,
            f,
            self.clean_flagged,
            self.clean,
            pct(0.5),
            pct(0.95),
            self.errors
        )
    }
}

fn ratio(a: usize, b: usize) -> f64 {
    if b == 0 {
        1.0
    } else {
        a as f64 / b as f64
    }
}

fn apply(text: &str, range: std::ops::Range<usize>, replacement: &str) -> String {
    format!("{}{}{}", &text[..range.start], replacement, &text[range.end..])
}

/// A suggestion is right when it overlaps an expected edit and leads to the
/// same text, whatever the span's size ("has went" → "went" or "has " → "").
fn score(text: &str, gold: &str, got: &[Suggestion]) -> (usize, usize) {
    let expected = diff(text, gold);
    let mut used = vec![false; expected.len()];
    let mut correct = 0;
    for s in got {
        let r = byte_at_utf16(text, s.start)..byte_at_utf16(text, s.end);
        let mine = apply(text, r.clone(), &s.replacement);
        for (i, e) in expected.iter().enumerate() {
            let overlap = r.start < e.range.end && e.range.start < r.end;
            if !used[i] && overlap && (mine == apply(text, e.range.clone(), &e.replacement) || s.replacement.trim() == e.replacement.trim()) {
                used[i] = true;
                correct += 1;
                break;
            }
        }
    }
    (expected.len(), correct)
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let engine_url = arg(&args, "--engine").unwrap_or_else(|| "http://127.0.0.1:8080".into());
    let model = arg(&args, "--model").unwrap_or_else(|| "local".into());
    let format = arg(&args, "--format").unwrap_or_else(|| "b".into());
    let cases_path = arg(&args, "--cases").unwrap_or_else(|| "eval/cases.jsonl".into());
    let only_lang = arg(&args, "--lang");
    let every: usize = arg(&args, "--every").and_then(|v| v.parse().ok()).unwrap_or(1).max(1);
    let limit: usize = arg(&args, "--limit").and_then(|v| v.parse().ok()).unwrap_or(usize::MAX);

    let size = if format == "a" { ModelSize::Large } else { ModelSize::Small };
    let gw = Gateway::new(Some(Arc::new(OpenAiCompatible::new("local", &engine_url, None, &model, size))));
    let body = std::fs::read_to_string(&cases_path).unwrap_or_else(|e| panic!("{cases_path}: {e}"));
    let cases: Vec<Case> = body
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("bad case"))
        .filter(|c: &Case| only_lang.as_ref().map_or(true, |l| &c.lang == l))
        .enumerate()
        .filter(|(i, _)| i % every == 0)
        .map(|(_, c)| c)
        .take(limit)
        .collect();

    let mut results = Vec::new();
    for c in &cases {
        let app = match c.category.as_str() {
            "chat" => "slack.exe",
            "email" => "outlook.exe",
            "document" => "winword.exe",
            _ => "jira.exe",
        };
        let req = CheckRequest { text: c.text.clone(), app: app.into(), lang: Lang::parse(&c.lang), tone: Tone::Neutral, explain_in: Lang::En };
        let started = std::time::Instant::now();
        let out = gw.check(&req, &CancellationToken::new()).await;
        let ms = started.elapsed().as_millis() as u64;
        let kind = c.tags.iter().find(|t| *t != "synthetic").cloned().unwrap_or_default();
        let r = match out {
            Ok(o) => {
                let (expected, correct) = score(&c.text, &c.gold, &o.suggestions);
                let suggestions = o.suggestions.iter().map(|s| (s.original.clone(), s.replacement.clone())).collect();
                CaseResult { id: c.id.clone(), lang: c.lang.clone(), kind, ms, expected, predicted: o.suggestions.len(), correct, error: None, suggestions }
            }
            Err(e) => CaseResult { id: c.id.clone(), lang: c.lang.clone(), kind, ms, expected: diff(&c.text, &c.gold).len(), predicted: 0, correct: 0, error: Some(e.to_string()), suggestions: vec![] },
        };
        eprintln!("{} {}ms exp={} got={} ok={} {:?}", r.id, r.ms, r.expected, r.predicted, r.correct, r.suggestions);
        results.push(r);
    }

    let mut groups: BTreeMap<String, Tally> = BTreeMap::new();
    for r in &results {
        groups.entry("all".into()).or_default().add(r);
        groups.entry(r.lang.clone()).or_default().add(r);
        groups.entry(format!("{} {}", r.lang, r.kind)).or_default().add(r);
    }
    println!("engine {engine_url}, model {model}, format {format}, {} cases\n", results.len());
    println!("| group | cases | precision | recall | F0.5 | clean flagged | p50 ms | p95 ms | errors |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for (name, t) in groups.iter_mut() {
        println!("{}", t.row(name));
    }
    if let Some(out) = arg(&args, "--out") {
        let _ = std::fs::write(&out, serde_json::to_string_pretty(&results).unwrap());
    }
    // Regression gate: precision comes first for a writing assistant.
    if let Some(min) = arg(&args, "--min-precision").and_then(|v| v.parse::<f64>().ok()) {
        let all = &groups["all"];
        let p = ratio(all.correct, all.predicted);
        if p < min {
            eprintln!("precision {p:.2} is below {min}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use grammish_core::types::Kind;

    fn sug(start: u32, end: u32, rep: &str) -> Suggestion {
        Suggestion { id: 0, start, end, original: String::new(), replacement: rep.into(), kind: Kind::Grammar, explanation: String::new() }
    }

    #[test]
    fn scores_by_resulting_text() {
        let t = "I has went home.";
        assert_eq!(score(t, "I went home.", &[sug(2, 10, "went")]), (1, 1));
        assert_eq!(score(t, "I went home.", &[sug(2, 6, "")]), (1, 1));
        assert_eq!(score(t, "I went home.", &[sug(11, 15, "house")]), (1, 0));
        assert_eq!(score("All fine.", "All fine.", &[]), (0, 0));
    }
}
