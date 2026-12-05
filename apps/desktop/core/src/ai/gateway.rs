//! The one way into the AI: check, rewrite, explain and status. The app and
//! the eval call these; they never talk to an engine directly.

use super::diff::{changed_share, diff};
use super::engines::{extract_json, Engine, GenRequest, Health, ModelSize};
use super::error::AiError;
use super::segment::sentences;
use crate::offsets::{resolve_offsets, truncate, utf16_len};
use crate::prompts::{self, large_check, Message, Pack, Role};
use crate::types::{Category, CheckRequest, ExplainRequest, Lang, RawSuggestion, Rewrite, RewriteRequest, Suggestion};
use serde::Serialize;
use std::sync::{Arc, RwLock};
use std::time::Instant;
use tokio_util::sync::CancellationToken;

/// A small model that changes more than this share of a sentence's words is
/// rewriting, not correcting: the sentence is left alone.
const MAX_CHANGED_SHARE: f32 = 0.5;
/// How much of the sentence before goes along as context.
const CONTEXT_CHARS: usize = 300;

#[derive(Clone, Debug, Serialize)]
pub struct CheckOutput {
    pub suggestions: Vec<Suggestion>,
    pub engine: String,
    pub model: String,
    pub prompt_version: String,
    pub elapsed_ms: u64,
    /// Sentences sent to the model (small models check one at a time).
    pub calls: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    pub engine: String,
    pub model: String,
    pub remote: bool,
    pub size: ModelSize,
    pub health: Health,
}

#[derive(Default)]
pub struct Gateway {
    engine: RwLock<Option<Arc<dyn Engine>>>,
}

impl Gateway {
    pub fn new(engine: Option<Arc<dyn Engine>>) -> Self {
        Self { engine: RwLock::new(engine) }
    }

    /// Swaps the engine, as when the person picks another provider.
    pub fn set_engine(&self, engine: Option<Arc<dyn Engine>>) {
        *self.engine.write().unwrap() = engine;
    }

    pub fn engine(&self) -> Result<Arc<dyn Engine>, AiError> {
        self.engine.read().unwrap().clone().ok_or_else(|| AiError::Unavailable("no engine configured".into()))
    }

    pub async fn status(&self) -> Option<Status> {
        let e = self.engine.read().unwrap().clone()?;
        Some(Status { engine: e.id().into(), model: e.model().into(), remote: e.remote(), size: e.size(), health: e.health().await })
    }

    pub async fn check(&self, req: &CheckRequest, cancel: &CancellationToken) -> Result<CheckOutput, AiError> {
        let engine = self.engine()?;
        let started = Instant::now();
        let text = truncate(&req.text);
        let (suggestions, version, calls) = match engine.size() {
            ModelSize::Large => (check_large(engine.as_ref(), req, text, cancel).await?, large_check::VERSION.to_string(), 1),
            ModelSize::Small => {
                let (s, calls) = check_small(engine.as_ref(), req, text, cancel).await?;
                (s, format!("correct-{}", prompts::correct().version), calls)
            }
        };
        let elapsed_ms = started.elapsed().as_millis() as u64;
        tracing::info!(engine = engine.id(), model = engine.model(), version, calls, elapsed_ms, found = suggestions.len(), "check");
        Ok(CheckOutput { suggestions, engine: engine.id().into(), model: engine.model().into(), prompt_version: version, elapsed_ms, calls })
    }

    pub async fn rewrite(&self, req: &RewriteRequest, cancel: &CancellationToken) -> Result<Rewrite, AiError> {
        let engine = self.engine()?;
        let pack = prompts::rewrite();
        let text = truncate(&req.text);
        let user = pack.user(&[
            ("language", req.lang.as_str()),
            ("explain_in", req.explain_in.as_str()),
            ("tone", req.tone.as_str()),
            ("category", Category::from_app(&req.app).as_str()),
            ("text", text),
        ]);
        let v = ask(engine.as_ref(), pack, "rewrite", req.lang, user, estimate_tokens(text), cancel).await?;
        let out: Rewrite = serde_json::from_value(v).map_err(|e| AiError::BadOutput(e.to_string()))?;
        if out.rewrite.trim().is_empty() {
            return Err(AiError::BadOutput("empty rewrite".into()));
        }
        Ok(out)
    }

    /// Why a change is right, asked for only when the person opens it.
    pub async fn explain(&self, req: &ExplainRequest, cancel: &CancellationToken) -> Result<String, AiError> {
        let engine = self.engine()?;
        let pack = prompts::explain();
        let user = pack.user(&[
            ("explain_in", req.explain_in.as_str()),
            ("sentence", &req.sentence),
            ("original", &req.original),
            ("replacement", &req.replacement),
        ]);
        let v = ask(engine.as_ref(), pack, "explain", Lang::En, user, 0, cancel).await?;
        v["explanation"].as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).ok_or_else(|| AiError::BadOutput("no explanation".into()))
    }
}

/// One call with a pack's prefix and schema; returns the parsed JSON.
async fn ask(engine: &dyn Engine, pack: &Pack, name: &str, lang: Lang, user: String, input_tokens: u32, cancel: &CancellationToken) -> Result<serde_json::Value, AiError> {
    let variant = pack.variant(engine.size().as_str(), lang);
    let mut messages = pack.prefix(variant);
    messages.push(Message::new(Role::User, user));
    let req = GenRequest {
        messages,
        schema: Some((name.to_string(), pack.schema.clone())),
        max_tokens: pack.max_tokens(input_tokens),
        temperature: pack.sampling.temperature,
        top_k: pack.sampling.top_k,
        logprobs: false,
    };
    let out = engine.generate(&req, cancel).await?;
    extract_json(&out.text).ok_or_else(|| AiError::BadOutput(format!("not JSON: {}", out.text.chars().take(120).collect::<String>())))
}

/// Format A: the whole text in one call, a list of spans with explanations.
async fn check_large(engine: &dyn Engine, req: &CheckRequest, text: &str, cancel: &CancellationToken) -> Result<Vec<Suggestion>, AiError> {
    let user = large_check::user(req.lang.as_str(), req.explain_in.as_str(), req.tone.as_str(), Category::from_app(&req.app).as_str(), text);
    let gen = GenRequest {
        messages: vec![Message::new(Role::System, large_check::SYSTEM), Message::new(Role::User, user)],
        schema: Some(("check".into(), large_check::schema())),
        max_tokens: 4096,
        temperature: 0.0,
        top_k: 1,
        logprobs: false,
    };
    let out = engine.generate(&gen, cancel).await?;
    let v = extract_json(&out.text).ok_or_else(|| AiError::BadOutput("not JSON".into()))?;
    let raw: Vec<RawSuggestion> = serde_json::from_value(v["suggestions"].clone()).map_err(|e| AiError::BadOutput(e.to_string()))?;
    Ok(resolve_offsets(text, &raw))
}

/// Format B: one sentence per call, the model returns it corrected and the
/// suggestions come from the diff.
async fn check_small(engine: &dyn Engine, req: &CheckRequest, text: &str, cancel: &CancellationToken) -> Result<(Vec<Suggestion>, u32), AiError> {
    let pack = prompts::correct();
    let variant = pack.variant("small", req.lang);
    let prefix = pack.prefix(variant);
    let category = Category::from_app(&req.app);
    let mut out: Vec<Suggestion> = Vec::new();
    let mut calls = 0;
    let mut previous = "";
    for range in sentences(text) {
        if cancel.is_cancelled() {
            return Err(AiError::Cancelled);
        }
        let sentence = &text[range.clone()];
        let context = tail(previous, CONTEXT_CHARS);
        previous = sentence;
        if !sentence.chars().any(char::is_alphabetic) {
            continue;
        }
        let mut messages = prefix.clone();
        messages.push(Message::new(Role::User, pack.user(&[("context", context), ("category", category.as_str()), ("sentence", sentence)])));
        let gen = GenRequest {
            messages,
            schema: Some(("correct".into(), pack.schema.clone())),
            max_tokens: pack.max_tokens(estimate_tokens(sentence)),
            temperature: pack.sampling.temperature,
            top_k: pack.sampling.top_k,
            logprobs: false,
        };
        calls += 1;
        let answer = engine.generate(&gen, cancel).await?;
        let Some(corrected) = extract_json(&answer.text).and_then(|v| v["corrected"].as_str().map(str::to_string)) else {
            tracing::warn!("correct: answer without a corrected sentence");
            continue;
        };
        let corrected = corrected.trim();
        if corrected == sentence || corrected.is_empty() {
            continue;
        }
        let edits = diff(sentence, corrected);
        if changed_share(sentence, &edits) > MAX_CHANGED_SHARE {
            tracing::info!(share = changed_share(sentence, &edits), "correct: dropped a rewrite");
            continue;
        }
        for e in edits {
            let (start, end) = (range.start + e.range.start, range.start + e.range.end);
            let s = Suggestion {
                id: out.len() as u32,
                start: utf16_len(&text[..start]),
                end: utf16_len(&text[..end]),
                original: e.original,
                replacement: e.replacement,
                kind: e.kind,
                explanation: String::new(),
            };
            out.push(s);
        }
    }
    Ok((out, calls))
}

/// Rough token count for budgets: about three characters a token, on the
/// safe side for Portuguese.
fn estimate_tokens(s: &str) -> u32 {
    (s.chars().count() as u32).div_ceil(3)
}

fn tail(s: &str, max_chars: usize) -> &str {
    let n = s.chars().count();
    if n <= max_chars {
        return s;
    }
    let skip = s.char_indices().nth(n - max_chars).map_or(0, |(i, _)| i);
    &s[skip..]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::engines::{Capabilities, GenOutput};
    use crate::types::Tone;
    use async_trait::async_trait;
    use std::sync::Mutex;

    /// Answers each call with the next canned reply.
    struct Canned {
        size: ModelSize,
        replies: Mutex<Vec<String>>,
        seen: Mutex<Vec<String>>,
    }

    #[async_trait]
    impl Engine for Canned {
        fn id(&self) -> &str {
            "canned"
        }
        fn model(&self) -> &str {
            "test"
        }
        fn size(&self) -> ModelSize {
            self.size
        }
        fn remote(&self) -> bool {
            false
        }
        async fn capabilities(&self) -> Capabilities {
            Capabilities::default()
        }
        async fn generate(&self, req: &GenRequest, _: &CancellationToken) -> Result<GenOutput, AiError> {
            self.seen.lock().unwrap().push(req.messages.last().unwrap().content.clone());
            let text = self.replies.lock().unwrap().remove(0);
            Ok(GenOutput { text, ..Default::default() })
        }
        async fn tokenize(&self, _: &str) -> Option<u32> {
            None
        }
        async fn health(&self) -> Health {
            Health::Ok
        }
    }

    fn gateway(size: ModelSize, replies: &[&str]) -> (Gateway, Arc<Canned>) {
        let e = Arc::new(Canned { size, replies: Mutex::new(replies.iter().map(|s| s.to_string()).collect()), seen: Mutex::new(vec![]) });
        (Gateway::new(Some(e.clone())), e)
    }

    fn req(text: &str) -> CheckRequest {
        CheckRequest { text: text.into(), app: "slack.exe".into(), lang: Lang::En, tone: Tone::Neutral, explain_in: Lang::En }
    }

    #[tokio::test]
    async fn small_models_check_each_sentence() {
        let (g, e) = gateway(ModelSize::Small, &[r#"{"corrected":"I went home."}"#, r#"{"corrected":"It's late 🙂 now."}"#]);
        let text = "I has went home. Its late 🙂 now.";
        let out = g.check(&req(text), &CancellationToken::new()).await.unwrap();
        assert_eq!(out.calls, 2);
        let s: Vec<_> = out.suggestions.iter().map(|s| (s.original.as_str(), s.replacement.as_str(), s.start, s.end)).collect();
        assert_eq!(s, vec![("has went", "went", 2, 10), ("Its", "It's", 17, 20)]);
        let seen = e.seen.lock().unwrap();
        assert!(seen[1].contains("<context>I has went home.</context>"));
        assert!(seen[1].contains("<category>chat</category>"));
    }

    #[tokio::test]
    async fn small_models_that_rewrite_are_ignored() {
        let (g, _) = gateway(ModelSize::Small, &[r#"{"corrected":"Totally different words entirely here."}"#]);
        let out = g.check(&req("this is fine ok"), &CancellationToken::new()).await.unwrap();
        assert!(out.suggestions.is_empty());
    }

    #[tokio::test]
    async fn large_models_return_spans() {
        let reply = r#"{"suggestions":[{"original":"teh","replacement":"the","type":"spelling","explanation":"Typo."}]}"#;
        let (g, _) = gateway(ModelSize::Large, &[reply]);
        let out = g.check(&req("See teh doc."), &CancellationToken::new()).await.unwrap();
        assert_eq!(out.suggestions[0].start, 4);
        assert_eq!(out.suggestions[0].explanation, "Typo.");
    }

    #[tokio::test]
    async fn no_engine_is_an_error() {
        let g = Gateway::new(None);
        assert!(matches!(g.check(&req("x"), &CancellationToken::new()).await, Err(AiError::Unavailable(_))));
    }
}
