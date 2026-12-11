//! The one way into the AI: check, rewrite, explain and status. The app and
//! the eval call these; they never talk to an engine directly.

use super::cache::{self, Cache};
use super::context::{estimate_tokens, tail};
use super::diff::diff;
use super::engines::{extract_json, Engine, GenOutput, GenRequest, Health, ModelSize};
use super::error::AiError;
use super::guard;
use super::log::{now_ms, CallLog, CallRecord};
use super::protect::{protect, restore};
use super::segment::sentences;
use crate::offsets::{resolve_offsets, truncate, utf16_len};
use crate::prompts::{self, large_check, Message, Pack, Role};
use crate::types::{Category, CheckRequest, DictateRequest, ExplainRequest, Lang, RawSuggestion, Rewrite, RewriteRequest, Suggestion};
use serde::Serialize;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

/// Deadlines per call. A check isn't retried: the next edit starts another.
/// Rewrite and explain get one more try.
const CHECK_DEADLINE: Duration = Duration::from_secs(20);
const LONG_DEADLINE: Duration = Duration::from_secs(90);

#[derive(Clone, Debug, Serialize)]
pub struct CheckOutput {
    pub suggestions: Vec<Suggestion>,
    pub engine: String,
    pub model: String,
    pub prompt_version: String,
    pub elapsed_ms: u64,
    /// Sentences sent to the model (small models check one at a time).
    pub calls: u32,
    /// Sentences answered from the cache.
    pub cached: u32,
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
    cache: Cache,
    /// One model call at a time: a local model answers one request faster
    /// than two at once, and a newer check cancels the older one anyway.
    slot: tokio::sync::Mutex<()>,
    /// The person's own words, never corrected.
    words: RwLock<Vec<String>>,
    /// Changes the person dismissed often enough to stop suggesting them.
    muted: RwLock<Vec<(String, String)>>,
    /// Consecutive failures, and until when calls fail fast.
    breaker: std::sync::Mutex<(u32, Option<Instant>)>,
    store: RwLock<Option<Arc<crate::store::Store>>>,
    speller: RwLock<Option<Arc<crate::spell::Speller>>>,
    pub log: CallLog,
}

/// After this many failures in a row the engine gets a rest before the next try.
const BREAKER_FAILURES: u32 = 3;
const BREAKER_REST: Duration = Duration::from_secs(30);

impl Gateway {
    pub fn new(engine: Option<Arc<dyn Engine>>) -> Self {
        Self { engine: RwLock::new(engine), ..Default::default() }
    }

    /// Swaps the engine, as when the person picks another provider.
    pub fn set_engine(&self, engine: Option<Arc<dyn Engine>>) {
        *self.engine.write().unwrap() = engine;
    }

    /// Words to leave alone: names, jargon, the personal dictionary.
    pub fn set_words(&self, words: Vec<String>) {
        *self.words.write().unwrap() = words;
        self.cache.clear();
    }

    pub fn set_muted(&self, muted: Vec<(String, String)>) {
        *self.muted.write().unwrap() = muted;
    }

    pub fn set_speller(&self, speller: Arc<crate::spell::Speller>) {
        *self.speller.write().unwrap() = Some(speller);
    }

    fn unmuted(&self, list: Vec<Suggestion>) -> Vec<Suggestion> {
        let muted = self.muted.read().unwrap();
        list.into_iter().filter(|s| !muted.iter().any(|(o, r)| *o == s.original && *r == s.replacement)).collect()
    }

    /// Spelling only, from the dictionaries: instant, no model.
    pub fn spell(&self, req: &CheckRequest) -> Vec<Suggestion> {
        let Some(speller) = self.speller.read().unwrap().clone() else { return vec![] };
        let words = self.words.read().unwrap().clone();
        crate::spell::merge(self.unmuted(speller.check(truncate(&req.text), req.lang, &words)), vec![])
    }

    /// Call records also go to the store, for the debug panel.
    pub fn set_store(&self, store: Arc<crate::store::Store>) {
        *self.store.write().unwrap() = Some(store);
    }

    /// False while the engine is starting.
    pub fn ready(&self) -> bool {
        self.engine.read().unwrap().as_ref().is_some_and(|e| e.ready())
    }

    /// One call to the engine, in the queue, with a deadline.
    async fn call(&self, engine: &dyn Engine, req: &GenRequest, deadline: Duration, cancel: &CancellationToken) -> Result<GenOutput, AiError> {
        if let (_, Some(until)) = *self.breaker.lock().unwrap() {
            if Instant::now() < until {
                return Err(AiError::Unavailable("resting after repeated errors".into()));
            }
        }
        let _turn = tokio::select! {
            g = self.slot.lock() => g,
            _ = cancel.cancelled() => return Err(AiError::Cancelled),
        };
        let result = match tokio::time::timeout(deadline, engine.generate(req, cancel)).await {
            Ok(r) => r,
            Err(_) => Err(AiError::Timeout),
        };
        let mut b = self.breaker.lock().unwrap();
        match &result {
            Ok(_) => *b = (0, None),
            Err(AiError::Unavailable(_) | AiError::Timeout | AiError::OutOfMemory) => {
                b.0 += 1;
                if b.0 >= BREAKER_FAILURES {
                    tracing::warn!(failures = b.0, "engine failing: resting");
                    *b = (0, Some(Instant::now() + BREAKER_REST));
                }
            }
            Err(_) => {}
        }
        result
    }

    fn record(&self, task: &'static str, engine: &dyn Engine, version: &str, out: Option<&GenOutput>, ms: u64, outcome: &str) {
        let r = CallRecord {
            at_ms: now_ms(),
            task,
            engine: engine.id().into(),
            model: engine.model().into(),
            prompt_version: version.into(),
            prompt_tokens: out.map_or(0, |o| o.prompt_tokens),
            completion_tokens: out.map_or(0, |o| o.completion_tokens),
            ms,
            outcome: outcome.into(),
        };
        if let Some(store) = self.store.read().unwrap().as_ref() {
            store.add_call(&r);
        }
        self.log.push(r);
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
        let (suggestions, version, calls, cached) = match engine.size() {
            ModelSize::Large => (self.check_large(engine.as_ref(), req, text, cancel).await?, large_check::VERSION.to_string(), 1, 0),
            ModelSize::Small => {
                let (s, calls, cached) = self.check_small(engine.as_ref(), req, text, cancel).await?;
                (s, format!("correct-{}", prompts::correct().version), calls, cached)
            }
        };
        // The dictionaries' marks stay where the model said nothing.
        let suggestions = crate::spell::merge(self.spell(req), self.unmuted(suggestions));
        let elapsed_ms = started.elapsed().as_millis() as u64;
        tracing::info!(engine = engine.id(), model = engine.model(), version, calls, elapsed_ms, found = suggestions.len(), "check");
        Ok(CheckOutput { suggestions, engine: engine.id().into(), model: engine.model().into(), prompt_version: version, elapsed_ms, calls, cached })
    }

    pub async fn rewrite(&self, req: &RewriteRequest, cancel: &CancellationToken) -> Result<Rewrite, AiError> {
        let engine = self.engine()?;
        let pack = prompts::rewrite();
        let text = truncate(&req.text);
        let user = pack.user(&[
            ("language", req.lang.as_str()),
            ("explain_in", req.explain_in.as_str()),
            ("tone", req.tone.as_str()),
            ("translate_to", req.translate_to.map_or("none", |l| l.as_str())),
            ("category", Category::from_app(&req.app).as_str()),
            ("text", text),
        ]);
        // Revising never changes the language, only translating does: a
        // rewrite that drifted into the other one is asked for again, once.
        let mut out: Rewrite;
        let mut tries = 0;
        loop {
            let v = self.ask(engine.as_ref(), pack, "rewrite", req.lang, user.clone(), estimate_tokens(text), cancel).await?;
            out = serde_json::from_value(v).map_err(|e| AiError::BadOutput(e.to_string()))?;
            if out.rewrite.trim().is_empty() {
                return Err(AiError::BadOutput("empty rewrite".into()));
            }
            let drifted = req.translate_to.is_none() && req.lang != Lang::Auto && crate::lang::guess(&out.rewrite).is_some_and(|l| l != req.lang);
            tries += 1;
            if !drifted {
                break;
            }
            if tries == 2 {
                return Err(AiError::BadOutput("the rewrite changed the language".into()));
            }
        }
        // Links, numbers, @mentions and code must come through unchanged. A
        // translation may write numbers the other language's way ("2,5" →
        // "2.5", "15h" → "3 PM"), so it is not held to them.
        let words = self.words.read().unwrap().clone();
        let spans = protect(text, &words).spans.into_iter().filter(|span| req.translate_to.is_none() || !span.starts_with(|c: char| c.is_ascii_digit()));
        if let Some(lost) = spans.into_iter().find(|span| !out.rewrite.contains(span.as_str())) {
            return Err(AiError::BadOutput(format!("the rewrite dropped \"{lost}\"")));
        }
        Ok(out)
    }

    /// Dictation: the recognizer's text, cleaned up (fillers, self-corrections,
    /// punctuation) in the tone, and translated when asked. Not held to the
    /// protected spans: spoken numbers become digits.
    pub async fn dictate(&self, req: &DictateRequest, cancel: &CancellationToken) -> Result<String, AiError> {
        let engine = self.engine()?;
        let pack = prompts::dictate();
        let speech = truncate(&req.speech);
        let words = self.words.read().unwrap().join(", ");
        let lang = crate::lang::detect(speech).unwrap_or(Lang::Auto);
        let user = pack.user(&[
            ("write_in", req.write_in.map_or("same", |l| l.as_str())),
            ("tone", req.tone.as_str()),
            ("category", Category::from_app(&req.app).as_str()),
            ("words", &words),
            ("speech", speech),
        ]);
        let v = self.ask(engine.as_ref(), pack, "dictate", lang, user, estimate_tokens(speech), cancel).await?;
        Ok(v["text"].as_str().unwrap_or_default().trim().to_string())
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
        let v = self.ask(engine.as_ref(), pack, "explain", Lang::En, user, 0, cancel).await?;
        v["explanation"].as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).ok_or_else(|| AiError::BadOutput("no explanation".into()))
    }
}

impl Gateway {
    /// One call with a pack's prefix and schema, retried once; returns the
    /// parsed JSON. For rewrite and explain.
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn ask(&self, engine: &dyn Engine, pack: &Pack, name: &'static str, lang: Lang, user: String, input_tokens: u32, cancel: &CancellationToken) -> Result<serde_json::Value, AiError> {
        self.ask_within(engine, pack, name, lang, user, input_tokens, LONG_DEADLINE, cancel).await
    }

    /// `ask` with its own deadline, for work nobody waits on (meeting notes).
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn ask_within(&self, engine: &dyn Engine, pack: &Pack, name: &'static str, lang: Lang, user: String, input_tokens: u32, deadline: Duration, cancel: &CancellationToken) -> Result<serde_json::Value, AiError> {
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
        let version = format!("{}-{}", pack.task, pack.version);
        let mut last = AiError::Timeout;
        for _ in 0..2 {
            let started = Instant::now();
            let result = self.call(engine, &req, deadline, cancel).await.and_then(|out| {
                let v = extract_json(&out.text).ok_or_else(|| AiError::BadOutput(format!("not JSON: {}", out.text.chars().take(120).collect::<String>())));
                self.record(name, engine, &version, Some(&out), started.elapsed().as_millis() as u64, if v.is_ok() { "ok" } else { "bad output" });
                v
            });
            match result {
                Ok(v) => return Ok(v),
                Err(e @ (AiError::Timeout | AiError::BadOutput(_))) => last = e,
                Err(e) => return Err(e),
            }
        }
        Err(last)
    }

    /// Format A: the whole text in one call, a list of spans with explanations.
    async fn check_large(&self, engine: &dyn Engine, req: &CheckRequest, text: &str, cancel: &CancellationToken) -> Result<Vec<Suggestion>, AiError> {
        let user = large_check::user(req.lang.as_str(), req.explain_in.as_str(), req.tone.as_str(), Category::from_app(&req.app).as_str(), text);
        let gen = GenRequest {
            messages: vec![Message::new(Role::System, large_check::SYSTEM), Message::new(Role::User, user)],
            schema: Some(("check".into(), large_check::schema())),
            max_tokens: 4096,
            temperature: 0.0,
            top_k: 1,
            logprobs: false,
        };
        let started = Instant::now();
        let out = self.call(engine, &gen, LONG_DEADLINE, cancel).await?;
        self.record("check", engine, large_check::VERSION, Some(&out), started.elapsed().as_millis() as u64, "ok");
        let v = extract_json(&out.text).ok_or_else(|| AiError::BadOutput("not JSON".into()))?;
        let raw: Vec<RawSuggestion> = serde_json::from_value(v["suggestions"].clone()).map_err(|e| AiError::BadOutput(e.to_string()))?;
        Ok(resolve_offsets(text, &raw))
    }

    /// Format B: one sentence per call, the model returns it corrected and the
    /// suggestions come from the diff. Unchanged sentences come from the cache.
    async fn check_small(&self, engine: &dyn Engine, req: &CheckRequest, text: &str, cancel: &CancellationToken) -> Result<(Vec<Suggestion>, u32, u32), AiError> {
        let pack = prompts::correct();
        let variant = pack.variant("small", req.lang);
        let prefix = pack.prefix(variant);
        let category = Category::from_app(&req.app);
        let version = format!("correct-{}", pack.version);
        let words = self.words.read().unwrap().clone();
        let mut out: Vec<Suggestion> = Vec::new();
        let (mut calls, mut cached) = (0, 0);
        let mut previous = "";
        for range in sentences(text) {
            if cancel.is_cancelled() {
                return Err(AiError::Cancelled);
            }
            let sentence = &text[range.clone()];
            let context = tail(previous, pack.budget.context_max_tokens);
            previous = sentence;
            if !sentence.chars().any(char::is_alphabetic) {
                continue;
            }
            let key = cache::key(&[sentence, &version, engine.id(), engine.model(), variant.name.as_str(), category.as_str()]);
            let edits = match self.cache.get(&key) {
                Some(edits) => {
                    cached += 1;
                    edits
                }
                None => {
                    if estimate_tokens(sentence) > pack.budget.sentence_max_tokens {
                        self.record("check", engine, &version, None, 0, "sentence too long");
                        continue;
                    }
                    calls += 1;
                    let edits = self.correct_sentence(engine, pack, &prefix, &version, sentence, context, category.as_str(), &words, cancel).await?;
                    self.cache.put(key, edits.clone());
                    edits
                }
            };
            for e in edits {
                let (start, end) = (range.start + e.range.start, range.start + e.range.end);
                out.push(Suggestion {
                    id: out.len() as u32,
                    start: utf16_len(&text[..start]),
                    end: utf16_len(&text[..end]),
                    original: e.original,
                    replacement: e.replacement,
                    kind: e.kind,
                    explanation: String::new(),
                });
            }
        }
        Ok((out, calls, cached))
    }

    /// One sentence to the model, its answer checked by the guards. Returns
    /// the edits to keep (none when the answer was dropped).
    #[allow(clippy::too_many_arguments)]
    async fn correct_sentence(
        &self,
        engine: &dyn Engine,
        pack: &Pack,
        prefix: &[Message],
        version: &str,
        sentence: &str,
        context: &str,
        category: &str,
        words: &[String],
        cancel: &CancellationToken,
    ) -> Result<Vec<super::diff::Edit>, AiError> {
        let p = protect(sentence, words);
        let mut messages = prefix.to_vec();
        messages.push(Message::new(Role::User, pack.user(&[("context", context), ("category", category), ("sentence", &p.masked)])));
        let gen = GenRequest {
            messages,
            schema: Some(("correct".into(), pack.schema.clone())),
            max_tokens: pack.max_tokens(estimate_tokens(&p.masked)),
            temperature: pack.sampling.temperature,
            top_k: pack.sampling.top_k,
            logprobs: false,
        };
        let started = Instant::now();
        let answer = self.call(engine, &gen, CHECK_DEADLINE, cancel).await?;
        let ms = started.elapsed().as_millis() as u64;
        let done = |outcome: &str| self.record("check", engine, version, Some(&answer), ms, outcome);
        let Some(corrected) = extract_json(&answer.text).and_then(|v| v["corrected"].as_str().map(str::to_string)) else {
            done("bad output");
            return Ok(vec![]);
        };
        let Some(corrected) = restore(corrected.trim(), &p.spans) else {
            done("lost marker");
            return Ok(vec![]);
        };
        if corrected == sentence || corrected.is_empty() {
            done("ok");
            return Ok(vec![]);
        }
        let edits = diff(sentence, &corrected);
        if guard::sentence(sentence, &edits).is_err() {
            done("rewrite");
            return Ok(vec![]);
        }
        let kept: Vec<_> = edits.into_iter().filter(|e| guard::edit(e, e.range.start == 0)).collect();
        done("ok");
        Ok(kept)
    }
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
    async fn only_edited_sentences_reach_the_model() {
        let ok = r#"{"corrected":"x"}"#;
        let (g, e) = gateway(ModelSize::Small, &[ok, ok, ok, r#"{"corrected":"Third one is here."}"#]);
        let c = CancellationToken::new();
        let first = g.check(&req("First is fine. Second is fine. Third one is hear."), &c).await.unwrap();
        assert_eq!((first.calls, first.cached), (3, 0));
        let again = g.check(&req("First is fine. Second is fine. Third one is here."), &c).await.unwrap();
        assert_eq!((again.calls, again.cached), (1, 2));
        assert_eq!(e.seen.lock().unwrap().len(), 4);
    }

    #[tokio::test]
    async fn protected_spans_reach_the_model_as_markers() {
        let (g, e) = gateway(ModelSize::Small, &[r#"{"corrected":"Send it to ⟦1⟧ by ⟦2⟧."}"#]);
        let out = g.check(&req("Send it too ana@x.com by 5pm."), &CancellationToken::new()).await.unwrap();
        assert!(e.seen.lock().unwrap()[0].contains("Send it too ⟦1⟧ by ⟦2⟧."));
        assert_eq!(out.suggestions.len(), 1);
        assert_eq!((out.suggestions[0].original.as_str(), out.suggestions[0].replacement.as_str()), ("too", "to"));
    }

    #[tokio::test]
    async fn muted_changes_are_not_suggested() {
        let (g, _) = gateway(ModelSize::Small, &[r#"{"corrected":"They're late again."}"#]);
        g.set_muted(vec![("Their".into(), "They're".into())]);
        let out = g.check(&req("Their late again."), &CancellationToken::new()).await.unwrap();
        assert!(out.suggestions.is_empty());
    }

    #[tokio::test]
    async fn no_engine_is_an_error() {
        let g = Gateway::new(None);
        assert!(matches!(g.check(&req("x"), &CancellationToken::new()).await, Err(AiError::Unavailable(_))));
    }
}
