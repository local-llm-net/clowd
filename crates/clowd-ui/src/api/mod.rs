//! Adapter that bridges Clowd's `AppState` to the `clowd-api` HTTP server.
//!
//! The OpenAI-, Anthropic-, and Ollama-compatible endpoints all live in the
//! `clowd-api` crate (it's backend-agnostic). This module just supplies an
//! `InferenceProvider` impl wired to our inference engines.

mod provider;

pub use clowd_api::{ApiServer, ApiServerConfig, ApiServerError};
pub use provider::AppStateProvider;
