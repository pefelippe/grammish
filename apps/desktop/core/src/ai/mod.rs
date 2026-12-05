//! The AI gateway and what it runs on.

pub mod cache;
pub mod context;
pub mod diff;
pub mod engines;
pub mod error;
pub mod gateway;
pub mod guard;
pub mod log;
pub mod protect;
pub mod segment;

pub use error::AiError;
pub use gateway::{CheckOutput, Gateway, Status};
