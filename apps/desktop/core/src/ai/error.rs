//! Errors from the gateway, in one shape for the UI.

use serde::Serialize;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "message", rename_all = "snake_case")]
pub enum AiError {
    /// The local model is still loading or downloading.
    ModelLoading,
    /// No engine can answer right now (none configured, all down).
    Unavailable(String),
    Timeout,
    OutOfMemory,
    /// The engine declined to answer (safety filter).
    Refused,
    /// The answer didn't match the expected format.
    BadOutput(String),
    Cancelled,
    /// The provider rejected the key.
    BadKey(String),
}

impl fmt::Display for AiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AiError::ModelLoading => write!(f, "The model is loading."),
            AiError::Unavailable(m) => write!(f, "No AI engine available: {m}"),
            AiError::Timeout => write!(f, "The AI took too long to answer."),
            AiError::OutOfMemory => write!(f, "Not enough memory for the model."),
            AiError::Refused => write!(f, "The AI declined to answer."),
            AiError::BadOutput(m) => write!(f, "Unexpected answer from the AI: {m}"),
            AiError::Cancelled => write!(f, "Cancelled."),
            AiError::BadKey(m) => write!(f, "The provider didn't accept the key: {m}"),
        }
    }
}

impl std::error::Error for AiError {}
