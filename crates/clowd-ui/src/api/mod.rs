//! Integrated API Server for external tool connections
//!
//! Provides OpenAI and Anthropic compatible endpoints for use with:
//! - Cursor IDE
//! - Continue.dev
//! - VS Code extensions
//! - Any OpenAI-compatible client
//!
//! # Endpoints
//!
//! ## OpenAI Compatible
//! - `POST /v1/chat/completions` - Chat completions (streaming supported)
//! - `POST /v1/completions` - Text completions
//! - `GET /v1/models` - List available models
//! - `POST /v1/embeddings` - Generate embeddings
//!
//! ## Anthropic Compatible
//! - `POST /v1/messages` - Messages API (streaming supported)
//!
//! ## Ollama Compatible
//! - `GET /api/tags` - List models
//! - `POST /api/chat` - Chat completion
//! - `POST /api/generate` - Text generation

pub mod config;
pub mod handlers;
pub mod server;

pub use config::ApiServerConfig;
pub use server::ApiServer;
