//! Picks the engine from the settings and hands the gateway to the checker
//! and the commands. "On this computer" is the default; a cloud provider is
//! used only when the person picked it and added their own key.

use crate::client::Settings;
use grammish_core::ai::engines::{openai::OpenAiCompatible, remote::{Provider, Remote}, Engine, ModelSize};
use grammish_core::ai::Gateway;
use std::sync::Arc;

pub const LOCAL: &str = "local";

/// Where the local model answers. Until the app starts its own model server,
/// any OpenAI-compatible server works (llama-server, Ollama, LM Studio).
pub fn local_url() -> String {
    std::env::var("GRAMMISH_LOCAL_URL").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| "http://127.0.0.1:8080".into())
}

/// The engine the settings ask for. None when a cloud provider is picked
/// without a key: nothing is sent anywhere.
pub fn engine_for(s: &Settings) -> Option<Arc<dyn Engine>> {
    match Provider::parse(&s.provider) {
        Some(p) => {
            let key = s.active_key()?;
            Some(Arc::new(Remote::new(p, key, &s.model)))
        }
        None => {
            let model = if s.model.is_empty() { LOCAL } else { s.model.as_str() };
            Some(Arc::new(OpenAiCompatible::new(LOCAL, &local_url(), None, model, ModelSize::Small)))
        }
    }
}

pub fn gateway(s: &Settings) -> Arc<Gateway> {
    Arc::new(Gateway::new(engine_for(s)))
}

/// A cloud provider is picked but has no key yet.
pub fn needs_key(s: &Settings) -> bool {
    Provider::parse(&s.provider).is_some() && s.active_key().is_none()
}
