//! clowd-api: OpenAI-, Anthropic-, and Ollama-compatible HTTP server.
//!
//! This crate is *inference-backend agnostic*. The server is generic over an
//! `InferenceProvider` trait: an embedder + a streaming text-generation source.
//! Plug in any implementation — Clowd's `clowd-inference` crate ships one, but
//! this crate could be embedded into any host (CLI, Lambda, integration test).
//!
//! ```no_run
//! use std::sync::Arc;
//! use clowd_api::{ApiServer, ApiServerConfig, InferenceProvider};
//!
//! async fn run(provider: Arc<dyn InferenceProvider>) {
//!     let mut server = ApiServer::new(ApiServerConfig::default());
//!     server.start(provider).await.unwrap();
//! }
//! ```

pub mod auth;
pub mod config;
pub mod handlers;
pub mod provider;
pub mod server;
pub mod types;

pub use config::{ApiServerConfig, DEFAULT_PORT};
pub use provider::{
    collect_stream, FinishReason, GenerationParams, GenerationStream, InferenceProvider, Message,
    ProviderError, ProviderResult, StreamItem, Usage,
};
pub use server::{ApiServer, ApiServerError, SharedApiServer};
