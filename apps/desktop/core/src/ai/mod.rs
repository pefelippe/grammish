//! The AI gateway and what it runs on.

pub mod diff;
pub mod engines;
pub mod error;
pub mod gateway;
pub mod segment;

pub use error::AiError;
pub use gateway::{CheckOutput, Gateway, Status};
