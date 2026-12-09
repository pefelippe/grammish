//! The person's own cloud account: Anthropic, OpenAI or Gemini, called
//! straight from the app with their key. Text only goes here when they chose
//! a cloud provider in Settings.

use super::openai::parse_completion;
use super::{http_error, send_error, Capabilities, Engine, GenOutput, GenRequest, Health, ModelSize};
use crate::ai::error::AiError;
use crate::meeting::Source;
use crate::prompts::Role;
use async_trait::async_trait;
use serde_json::{json, Value};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Anthropic,
    OpenAi,
    Gemini,
}

impl Provider {
    pub fn parse(s: &str) -> Option<Provider> {
        match s {
            "anthropic" => Some(Provider::Anthropic),
            "openai" => Some(Provider::OpenAi),
            "gemini" => Some(Provider::Gemini),
            _ => None,
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Provider::Anthropic => "anthropic",
            Provider::OpenAi => "openai",
            Provider::Gemini => "gemini",
        }
    }

    /// Fast models by default: checks run while the person types.
    pub fn default_model(&self) -> &'static str {
        match self {
            Provider::Anthropic => "claude-haiku-5-5",
            Provider::OpenAi => "gpt-5-mini",
            Provider::Gemini => "gemini-2.5-flash",
        }
    }
}

pub struct Remote {
    provider: Provider,
    key: String,
    model: String,
    http: reqwest::Client,
}

impl Remote {
    pub fn new(provider: Provider, key: &str, model: &str) -> Self {
        let model = if model.trim().is_empty() { provider.default_model() } else { model.trim() };
        Self {
            provider,
            key: key.trim().to_string(),
            model: model.to_string(),
            http: reqwest::Client::builder().timeout(Duration::from_secs(60)).build().expect("http client"),
        }
    }

    /// System prompt, and the rest of the conversation.
    fn split(req: &GenRequest) -> (String, Vec<(&'static str, String)>) {
        let mut system = String::new();
        let mut turns = Vec::new();
        for m in &req.messages {
            match m.role {
                Role::System => system.push_str(&m.content),
                Role::User => turns.push(("user", m.content.clone())),
                Role::Assistant => turns.push(("assistant", m.content.clone())),
            }
        }
        (system, turns)
    }

    fn anthropic(&self, req: &GenRequest) -> reqwest::RequestBuilder {
        let (system, turns) = Self::split(req);
        let messages: Vec<Value> = turns.iter().map(|(r, c)| json!({ "role": r, "content": c })).collect();
        let mut body = json!({
            "model": self.model,
            "max_tokens": req.max_tokens.max(256),
            "system": [{ "type": "text", "text": system, "cache_control": { "type": "ephemeral" } }],
            "messages": messages,
        });
        // A forced tool call is how the answer is kept to the schema.
        if let Some((name, schema)) = &req.schema {
            body["tools"] = json!([{ "name": name, "description": "Report the result.", "input_schema": schema }]);
            body["tool_choice"] = json!({ "type": "tool", "name": name });
        }
        self.http
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", &self.key)
            .header("anthropic-version", "2023-06-01")
            .json(&body)
    }

    fn openai(&self, req: &GenRequest) -> reqwest::RequestBuilder {
        let (system, turns) = Self::split(req);
        let mut messages = vec![json!({ "role": "system", "content": system })];
        messages.extend(turns.iter().map(|(r, c)| json!({ "role": r, "content": c })));
        let mut body = json!({ "model": self.model, "messages": messages, "max_completion_tokens": req.max_tokens.max(256) });
        if let Some((name, schema)) = &req.schema {
            body["response_format"] = json!({ "type": "json_schema", "json_schema": { "name": name, "strict": true, "schema": schema } });
        }
        self.http.post("https://api.openai.com/v1/chat/completions").bearer_auth(&self.key).json(&body)
    }

    fn gemini(&self, req: &GenRequest) -> reqwest::RequestBuilder {
        let (system, turns) = Self::split(req);
        let contents: Vec<Value> = turns
            .iter()
            .map(|(r, c)| json!({ "role": if *r == "assistant" { "model" } else { "user" }, "parts": [{ "text": c }] }))
            .collect();
        let mut config = json!({ "maxOutputTokens": req.max_tokens.max(256) });
        if let Some((_, schema)) = &req.schema {
            config["responseMimeType"] = json!("application/json");
            config["responseJsonSchema"] = schema.clone();
        }
        let body = json!({ "systemInstruction": { "parts": [{ "text": system }] }, "contents": contents, "generationConfig": config });
        self.http
            .post(format!("https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent", self.model))
            .header("x-goog-api-key", &self.key)
            .json(&body)
    }
}

#[async_trait]
impl Engine for Remote {
    fn id(&self) -> &str {
        self.provider.id()
    }

    fn model(&self) -> &str {
        &self.model
    }

    fn size(&self) -> ModelSize {
        ModelSize::Large
    }

    fn remote(&self) -> bool {
        true
    }

    async fn capabilities(&self) -> Capabilities {
        Capabilities { json_schema: true, logprobs: false, tokenize: false, prompt_cache: true, max_ctx: 128_000 }
    }

    async fn generate(&self, req: &GenRequest, cancel: &CancellationToken) -> Result<GenOutput, AiError> {
        if self.key.is_empty() {
            return Err(AiError::BadKey("no key".into()));
        }
        let builder = match self.provider {
            Provider::Anthropic => self.anthropic(req),
            Provider::OpenAi => self.openai(req),
            Provider::Gemini => self.gemini(req),
        };
        let resp = tokio::select! {
            r = builder.send() => r.map_err(send_error)?,
            _ = cancel.cancelled() => return Err(AiError::Cancelled),
        };
        let status = resp.status().as_u16();
        let text = resp.text().await.map_err(send_error)?;
        if !(200..300).contains(&status) {
            return Err(http_error(status, &text));
        }
        let v: Value = serde_json::from_str(&text).map_err(|e| AiError::BadOutput(e.to_string()))?;
        match self.provider {
            Provider::Anthropic => parse_anthropic(&v),
            Provider::OpenAi => parse_completion(&v),
            Provider::Gemini => parse_gemini(&v),
        }
    }

    async fn tokenize(&self, _text: &str) -> Option<u32> {
        None
    }

    async fn health(&self) -> Health {
        if self.key.is_empty() {
            Health::Down
        } else {
            Health::Ok
        }
    }

    fn can_search(&self) -> bool {
        self.provider == Provider::Anthropic && !self.key.is_empty()
    }

    /// Claude with its web search tool. A long search can pause the turn;
    /// it is resumed a couple of times.
    async fn search(&self, system: &str, user: &str) -> Result<(String, Vec<Source>), AiError> {
        if !self.can_search() {
            return Err(AiError::Unavailable("this engine can't search the web".into()));
        }
        let mut messages = vec![json!({ "role": "user", "content": user })];
        for _ in 0..3 {
            let body = json!({
                "model": self.model,
                "max_tokens": 2048,
                "system": system,
                "messages": messages,
                "tools": [{ "type": web_search_type(&self.model), "name": "web_search", "max_uses": 3 }],
            });
            let resp = self
                .http
                .post("https://api.anthropic.com/v1/messages")
                .header("x-api-key", &self.key)
                .header("anthropic-version", "2023-06-01")
                .timeout(Duration::from_secs(90))
                .json(&body)
                .send()
                .await
                .map_err(send_error)?;
            let status = resp.status().as_u16();
            let text = resp.text().await.map_err(send_error)?;
            if !(200..300).contains(&status) {
                return Err(http_error(status, &text));
            }
            let v: Value = serde_json::from_str(&text).map_err(|e| AiError::BadOutput(e.to_string()))?;
            if v["stop_reason"] == "pause_turn" {
                messages.push(json!({ "role": "assistant", "content": v["content"] }));
                continue;
            }
            return parse_search(&v);
        }
        Err(AiError::Timeout)
    }
}

/// The web search tool for the model: the version with dynamic filtering
/// needs Claude 4.6 or later.
fn web_search_type(model: &str) -> &'static str {
    let old = ["claude-3", "claude-opus-4-0", "claude-opus-4-1", "claude-opus-4-5", "claude-sonnet-4-0", "claude-sonnet-4-5", "claude-haiku-4-5", "claude-sonnet-4-2", "claude-opus-4-2"];
    if old.iter().any(|p| model.starts_with(p)) {
        "web_search_20250305"
    } else {
        "web_search_20260318"
    }
}

/// The answer's text, and the pages it cites (or, without citations, the
/// pages the search found).
fn parse_search(v: &Value) -> Result<(String, Vec<Source>), AiError> {
    if v["stop_reason"] == "refusal" {
        return Err(AiError::Refused);
    }
    let blocks = v["content"].as_array().cloned().unwrap_or_default();
    let mut text = String::new();
    let mut sources: Vec<Source> = Vec::new();
    fn add(sources: &mut Vec<Source>, title: &Value, url: &Value) {
        if let Some(url) = url.as_str() {
            if !sources.iter().any(|s| s.url == url) {
                sources.push(Source { title: title.as_str().unwrap_or(url).to_string(), url: url.to_string() });
            }
        }
    }
    for b in &blocks {
        if b["type"] == "text" {
            text.push_str(b["text"].as_str().unwrap_or_default());
            for c in b["citations"].as_array().into_iter().flatten() {
                add(&mut sources, &c["title"], &c["url"]);
            }
        }
    }
    if sources.is_empty() {
        for b in blocks.iter().filter(|b| b["type"] == "web_search_tool_result") {
            // A list on success; an error object otherwise.
            for r in b["content"].as_array().into_iter().flatten().take(3) {
                add(&mut sources, &r["title"], &r["url"]);
            }
        }
    }
    sources.truncate(4);
    Ok((text.trim().to_string(), sources))
}

fn parse_anthropic(v: &Value) -> Result<GenOutput, AiError> {
    if v["stop_reason"] == "refusal" {
        return Err(AiError::Refused);
    }
    if v["stop_reason"] == "max_tokens" {
        return Err(AiError::BadOutput("answer cut at the token limit".into()));
    }
    let blocks = v["content"].as_array().cloned().unwrap_or_default();
    // The forced tool's input is the answer; plain text when no schema was asked.
    let text = blocks
        .iter()
        .find(|b| b["type"] == "tool_use")
        .map(|b| b["input"].to_string())
        .or_else(|| blocks.iter().find(|b| b["type"] == "text").and_then(|b| b["text"].as_str()).map(String::from))
        .ok_or_else(|| AiError::BadOutput("no answer block".into()))?;
    let u = &v["usage"];
    let input = ["input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"].iter().map(|k| u[k].as_u64().unwrap_or(0)).sum::<u64>();
    Ok(GenOutput { text, prompt_tokens: input as u32, completion_tokens: u["output_tokens"].as_u64().unwrap_or(0) as u32, logprobs: None })
}

fn parse_gemini(v: &Value) -> Result<GenOutput, AiError> {
    if v["promptFeedback"]["blockReason"].is_string() || v["candidates"][0].is_null() {
        return Err(AiError::Refused);
    }
    let c = &v["candidates"][0];
    if c["finishReason"] == "MAX_TOKENS" {
        return Err(AiError::BadOutput("answer cut at the token limit".into()));
    }
    let text: String = c["content"]["parts"].as_array().map(|p| p.iter().filter_map(|x| x["text"].as_str()).collect()).unwrap_or_default();
    let u = &v["usageMetadata"];
    Ok(GenOutput {
        text,
        prompt_tokens: u["promptTokenCount"].as_u64().unwrap_or(0) as u32,
        completion_tokens: u["candidatesTokenCount"].as_u64().unwrap_or(0) as u32,
        logprobs: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_anthropic_tool_answers() {
        let v = json!({ "stop_reason": "tool_use", "content": [{ "type": "tool_use", "name": "check", "input": { "suggestions": [] } }],
            "usage": { "input_tokens": 5, "cache_read_input_tokens": 100, "output_tokens": 7 } });
        let out = parse_anthropic(&v).unwrap();
        assert_eq!(out.text, "{\"suggestions\":[]}");
        assert_eq!(out.prompt_tokens, 105);
    }

    #[test]
    fn reads_gemini_answers() {
        let v = json!({ "candidates": [{ "content": { "parts": [{ "text": "{\"a\":1}" }] }, "finishReason": "STOP" }] });
        assert_eq!(parse_gemini(&v).unwrap().text, "{\"a\":1}");
        assert_eq!(parse_gemini(&json!({ "promptFeedback": { "blockReason": "SAFETY" } })).unwrap_err(), AiError::Refused);
    }

    #[test]
    fn reads_web_search_answers() {
        let v = json!({ "stop_reason": "end_turn", "content": [
            { "type": "server_tool_use", "name": "web_search", "input": { "query": "salesforce flow" } },
            { "type": "web_search_tool_result", "content": [{ "type": "web_search_result", "title": "Flow", "url": "https://example.com/flow" }] },
            { "type": "text", "text": "Sim, " },
            { "type": "text", "text": "pelo Flow.", "citations": [{ "type": "web_search_result_location", "title": "Flow Builder", "url": "https://example.com/builder", "cited_text": "..." }] }
        ] });
        let (text, sources) = parse_search(&v).unwrap();
        assert_eq!(text, "Sim, pelo Flow.");
        assert_eq!(sources, vec![Source { title: "Flow Builder".into(), url: "https://example.com/builder".into() }]);
        let v = json!({ "content": [{ "type": "web_search_tool_result", "content": { "type": "web_search_tool_result_error", "error_code": "max_uses_exceeded" } }, { "type": "text", "text": "Não sei." }] });
        assert_eq!(parse_search(&v).unwrap(), ("Não sei.".to_string(), vec![]));
        assert_eq!(web_search_type("claude-haiku-5-5"), "web_search_20260318");
        assert_eq!(web_search_type("claude-haiku-4-5"), "web_search_20250305");
        assert!(Remote::new(Provider::Anthropic, "k", "").can_search());
        assert!(!Remote::new(Provider::OpenAi, "k", "").can_search());
    }

    #[test]
    fn empty_model_uses_the_default() {
        assert_eq!(Remote::new(Provider::Anthropic, "k", " ").model(), "claude-haiku-5-5");
    }
}
