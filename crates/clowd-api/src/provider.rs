//! Pluggable inference backend trait.
//!
//! Host applications implement `InferenceProvider` to expose their model + embedding
//! engines through the HTTP server. Keeping this thin means the crate has no
//! dependency on any specific inference framework.

use async_trait::async_trait;
use tokio::sync::mpsc;

/// Result type used across the provider trait.
pub type ProviderResult<T> = Result<T, ProviderError>;

/// Errors returned by an inference provider. Stringly-typed on purpose — different
/// hosts have different error hierarchies and the API server just renders text.
#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("no model loaded")]
    NoModelLoaded,
    #[error("no embedding model loaded")]
    NoEmbeddingModel,
    #[error("inference error: {0}")]
    Inference(String),
    #[error("embedding error: {0}")]
    Embedding(String),
    #[error("invalid request: {0}")]
    InvalidRequest(String),
}

impl ProviderError {
    pub fn inference(msg: impl Into<String>) -> Self {
        Self::Inference(msg.into())
    }
    pub fn embedding(msg: impl Into<String>) -> Self {
        Self::Embedding(msg.into())
    }
}

/// A stream of generated text tokens from a single request. Receiving `None`
/// indicates clean end-of-stream.
pub type GenerationStream = mpsc::Receiver<String>;

/// The minimal surface the API server needs to serve OpenAI-compat endpoints.
#[async_trait]
pub trait InferenceProvider: Send + Sync {
    /// Name of the currently-loaded chat model, if any. Surfaced via `/v1/models`
    /// and as the `model` field in completion responses.
    async fn loaded_model(&self) -> Option<String>;

    /// Whether a chat model is loaded and ready to generate.
    async fn is_chat_ready(&self) -> bool;

    /// Whether the embedding model is ready.
    async fn is_embedding_ready(&self) -> bool;

    /// Discovery list for `/v1/models`. Should include the loaded model, any
    /// locally available models (e.g., on-disk GGUFs), and the canonical `clowd`
    /// alias so clients with hard-coded model names work out of the box.
    async fn list_models(&self) -> Vec<String>;

    /// Generate a complete response. Used for non-streaming requests.
    async fn generate(&self, prompt: &str, max_tokens: usize) -> ProviderResult<String>;

    /// Generate a streaming response. Each value sent on the channel is a
    /// token's text. The channel closes when generation is done.
    async fn generate_streaming(
        &self,
        prompt: &str,
        max_tokens: usize,
    ) -> ProviderResult<GenerationStream>;

    /// Embed a single text into a vector.
    async fn embed(&self, text: &str) -> ProviderResult<Vec<f32>>;
}
