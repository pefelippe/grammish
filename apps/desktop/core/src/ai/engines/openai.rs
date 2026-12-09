//! Any server with an OpenAI-style Chat Completions API on this computer:
//! the bundled llama-server, Ollama or LM Studio.

use super::{http_error, send_error, Capabilities, Engine, GenOutput, GenRequest, Health, ModelSize, TokenProb};
use crate::ai::error::AiError;
use crate::prompts::Role;
use async_trait::async_trait;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::OnceCell;
use tokio_util::sync::CancellationToken;

pub struct OpenAiCompatible {
    id: String,
    base: String,
    api_key: Option<String>,
    model: String,
    size: ModelSize,
    http: reqwest::Client,
    caps: OnceCell<Capabilities>,
}

impl OpenAiCompatible {
    /// `base` like "http://127.0.0.1:8080" (no /v1).
    pub fn new(id: &str, base: &str, api_key: Option<String>, model: &str, size: ModelSize) -> Self {
        Self {
            id: id.into(),
            base: base.trim_end_matches('/').trim_end_matches("/v1").to_string(),
            api_key,
            model: model.into(),
            size,
            // A safety net only: the gateway gives each task its own deadline.
            http: reqwest::Client::builder().timeout(Duration::from_secs(900)).build().expect("http client"),
            caps: OnceCell::new(),
        }
    }

    fn req(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let r = self.http.request(method, format!("{}{path}", self.base));
        match &self.api_key {
            Some(k) => r.bearer_auth(k),
            None => r,
        }
    }

    fn body(&self, req: &GenRequest) -> Value {
        let messages: Vec<Value> = req
            .messages
            .iter()
            .map(|m| {
                let role = match m.role {
                    Role::System => "system",
                    Role::User => "user",
                    Role::Assistant => "assistant",
                };
                json!({ "role": role, "content": m.content })
            })
            .collect();
        let mut body = json!({
            "model": self.model,
            "messages": messages,
            "max_tokens": req.max_tokens,
            "temperature": req.temperature,
            "top_k": req.top_k,
            "stream": false,
            // llama-server: reuse the cached prefix; Qwen3: answer without thinking.
            "cache_prompt": true,
            "chat_template_kwargs": { "enable_thinking": false },
        });
        if let Some((name, schema)) = &req.schema {
            body["response_format"] = json!({ "type": "json_schema", "json_schema": { "name": name, "strict": true, "schema": schema } });
        }
        if req.logprobs {
            body["logprobs"] = json!(true);
            body["top_logprobs"] = json!(1);
        }
        body
    }
}

#[async_trait]
impl Engine for OpenAiCompatible {
    fn id(&self) -> &str {
        &self.id
    }

    fn model(&self) -> &str {
        &self.model
    }

    fn size(&self) -> ModelSize {
        self.size
    }

    fn remote(&self) -> bool {
        false
    }

    async fn capabilities(&self) -> Capabilities {
        self.caps
            .get_or_init(|| async {
                // llama-server answers /props; others get the safe defaults.
                let props: Option<Value> = match self.req(reqwest::Method::GET, "/props").send().await {
                    Ok(r) if r.status().is_success() => r.json().await.ok(),
                    _ => None,
                };
                match props {
                    Some(p) => Capabilities {
                        json_schema: true,
                        logprobs: true,
                        tokenize: true,
                        prompt_cache: true,
                        max_ctx: p["default_generation_settings"]["n_ctx"].as_u64().or(p["n_ctx"].as_u64()).unwrap_or(4096) as u32,
                    },
                    None => Capabilities { json_schema: true, logprobs: false, tokenize: false, prompt_cache: false, max_ctx: 4096 },
                }
            })
            .await
            .clone()
    }

    async fn generate(&self, req: &GenRequest, cancel: &CancellationToken) -> Result<GenOutput, AiError> {
        let send = self.req(reqwest::Method::POST, "/v1/chat/completions").json(&self.body(req)).send();
        let resp = tokio::select! {
            r = send => r.map_err(send_error)?,
            _ = cancel.cancelled() => return Err(AiError::Cancelled),
        };
        let status = resp.status().as_u16();
        let text = tokio::select! {
            t = resp.text() => t.map_err(send_error)?,
            _ = cancel.cancelled() => return Err(AiError::Cancelled),
        };
        if !(200..300).contains(&status) {
            if text.contains("out of memory") || text.contains("failed to allocate") {
                return Err(AiError::OutOfMemory);
            }
            return Err(http_error(status, &text));
        }
        let v: Value = serde_json::from_str(&text).map_err(|e| AiError::BadOutput(e.to_string()))?;
        parse_completion(&v)
    }

    async fn tokenize(&self, text: &str) -> Option<u32> {
        if !self.capabilities().await.tokenize {
            return None;
        }
        let r = self.req(reqwest::Method::POST, "/tokenize").json(&json!({ "content": text })).send().await.ok()?;
        let v: Value = r.json().await.ok()?;
        v["tokens"].as_array().map(|t| t.len() as u32)
    }

    async fn health(&self) -> Health {
        match self.req(reqwest::Method::GET, "/health").timeout(Duration::from_secs(3)).send().await {
            Ok(r) if r.status().is_success() => Health::Ok,
            Ok(r) if r.status().as_u16() == 503 => Health::Loading,
            // Ollama and LM Studio have no /health: ask for the model list.
            Ok(_) => match self.req(reqwest::Method::GET, "/v1/models").timeout(Duration::from_secs(3)).send().await {
                Ok(r) if r.status().is_success() => Health::Ok,
                _ => Health::Down,
            },
            Err(_) => Health::Down,
        }
    }
}

/// Reads a Chat Completions response.
pub(crate) fn parse_completion(v: &Value) -> Result<GenOutput, AiError> {
    let choice = &v["choices"][0];
    if choice.is_null() {
        return Err(AiError::BadOutput("no choices".into()));
    }
    if choice["message"]["refusal"].as_str().is_some_and(|r| !r.is_empty()) {
        return Err(AiError::Refused);
    }
    if choice["finish_reason"] == "length" {
        return Err(AiError::BadOutput("answer cut at the token limit".into()));
    }
    let text = choice["message"]["content"].as_str().unwrap_or_default().to_string();
    let logprobs = choice["logprobs"]["content"].as_array().map(|items| {
        items
            .iter()
            .filter_map(|t| Some(TokenProb { token: t["token"].as_str()?.to_string(), logprob: t["logprob"].as_f64()? as f32 }))
            .collect()
    });
    Ok(GenOutput {
        text,
        prompt_tokens: v["usage"]["prompt_tokens"].as_u64().unwrap_or(0) as u32,
        completion_tokens: v["usage"]["completion_tokens"].as_u64().unwrap_or(0) as u32,
        logprobs,
    })
}

#[cfg(test)]
mod tests {
    use super::parse_completion;
    use serde_json::json;

    #[test]
    fn reads_a_completion_with_logprobs() {
        let v = json!({
            "choices": [{ "message": { "content": "{\"corrected\":\"Hi\"}" }, "finish_reason": "stop",
                "logprobs": { "content": [{ "token": "Hi", "logprob": -0.1 }] } }],
            "usage": { "prompt_tokens": 10, "completion_tokens": 3 }
        });
        let out = parse_completion(&v).unwrap();
        assert_eq!(out.prompt_tokens, 10);
        assert_eq!(out.logprobs.unwrap()[0].token, "Hi");
    }

    #[test]
    fn a_cut_answer_is_an_error() {
        let v = json!({ "choices": [{ "message": { "content": "{" }, "finish_reason": "length" }] });
        assert!(parse_completion(&v).is_err());
    }
}
