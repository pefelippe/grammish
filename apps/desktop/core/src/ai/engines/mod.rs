//! Engines: whatever generates text. The gateway only knows this trait.

pub mod openai;
pub mod remote;

use crate::ai::error::AiError;
use crate::prompts::Message;
use async_trait::async_trait;
use serde::Serialize;
use serde_json::Value;
use tokio_util::sync::CancellationToken;

/// Which prompts fit the model: short instructions with examples and one
/// sentence per call (small), or the full check over the whole text (large).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelSize {
    Small,
    Large,
}

impl ModelSize {
    pub fn as_str(&self) -> &'static str {
        match self {
            ModelSize::Small => "small",
            ModelSize::Large => "large",
        }
    }
}

/// What an engine can do, found out when the gateway connects to it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Capabilities {
    /// Output constrained by a JSON schema (a grammar, in llama-server).
    pub json_schema: bool,
    /// Token probabilities, for the confidence threshold.
    pub logprobs: bool,
    /// Exact token counts.
    pub tokenize: bool,
    /// Reuses the cached prompt prefix.
    pub prompt_cache: bool,
    pub max_ctx: u32,
}

#[derive(Clone, Debug)]
pub struct GenRequest {
    pub messages: Vec<Message>,
    /// (name, schema) the answer must match.
    pub schema: Option<(String, Value)>,
    pub max_tokens: u32,
    pub temperature: f32,
    pub top_k: u32,
    pub logprobs: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TokenProb {
    pub token: String,
    pub logprob: f32,
}

#[derive(Clone, Debug, Default)]
pub struct GenOutput {
    pub text: String,
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub logprobs: Option<Vec<TokenProb>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Health {
    Ok,
    Loading,
    Down,
}

#[async_trait]
pub trait Engine: Send + Sync {
    /// Short id for logs and status: "local", "ollama", "anthropic"…
    fn id(&self) -> &str;
    fn model(&self) -> &str;
    fn size(&self) -> ModelSize;
    /// True when text sent to this engine leaves the computer.
    fn remote(&self) -> bool;
    /// False while the engine is starting (a local model loading).
    fn ready(&self) -> bool {
        true
    }
    async fn capabilities(&self) -> Capabilities;
    async fn generate(&self, req: &GenRequest, cancel: &CancellationToken) -> Result<GenOutput, AiError>;
    /// Exact token count, when the engine can tell.
    async fn tokenize(&self, text: &str) -> Option<u32>;
    async fn health(&self) -> Health;
    /// The engine can search the web while answering.
    fn can_search(&self) -> bool {
        false
    }
    /// A plain-text answer researched on the web, with the pages it used.
    async fn search(&self, _system: &str, _user: &str) -> Result<(String, Vec<crate::meeting::Source>), AiError> {
        Err(AiError::Unavailable("this engine can't search the web".into()))
    }
}

/// The first JSON object in a model's answer, tolerating prose or code
/// fences around it (engines without schema-constrained output).
pub fn extract_json(text: &str) -> Option<Value> {
    if let Ok(v) = serde_json::from_str::<Value>(text.trim()) {
        return Some(v);
    }
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    (end > start).then(|| serde_json::from_str(&text[start..=end]).ok()).flatten()
}

/// Maps an HTTP failure to the gateway's error.
pub(crate) fn http_error(status: u16, body: &str) -> AiError {
    let short: String = body.chars().take(200).collect();
    match status {
        401 | 403 => AiError::BadKey(short),
        408 | 504 => AiError::Timeout,
        503 if body.to_lowercase().contains("loading") => AiError::ModelLoading,
        _ => AiError::Unavailable(format!("HTTP {status}: {short}")),
    }
}

pub(crate) fn send_error(e: reqwest::Error) -> AiError {
    if e.is_timeout() {
        AiError::Timeout
    } else {
        AiError::Unavailable(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::extract_json;

    #[test]
    fn extracts_json_around_prose() {
        assert_eq!(extract_json("{\"a\":1}").unwrap()["a"], 1);
        assert_eq!(extract_json("Sure:\n```json\n{\"a\": 2}\n```").unwrap()["a"], 2);
        assert!(extract_json("no json").is_none());
    }
}
