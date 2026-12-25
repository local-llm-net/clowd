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

/// One chat message. `role` is "system", "user" or "assistant".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub role: String,
    pub content: String,
}

impl Message {
    pub fn new(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
        }
    }
}

/// Sampling parameters from the request. `None` means "use the host's
/// defaults" (Clowd uses the user's Settings -> Inference values).
#[derive(Debug, Clone, Default)]
pub struct GenerationParams {
    pub required_model: Option<String>,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f32>,
    pub top_p: Option<f32>,
    pub top_k: Option<i32>,
    pub min_p: Option<f32>,
    pub repeat_penalty: Option<f32>,
    pub presence_penalty: Option<f32>,
    pub frequency_penalty: Option<f32>,
    pub seed: Option<u32>,
    pub stop: Vec<String>,
}

/// Why generation ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FinishReason {
    #[default]
    Stop,
    Length,
}

impl FinishReason {
    /// OpenAI / Ollama spelling.
    pub fn openai(self) -> &'static str {
        match self {
            FinishReason::Stop => "stop",
            FinishReason::Length => "length",
        }
    }
    /// Anthropic spelling.
    pub fn anthropic(self) -> &'static str {
        match self {
            FinishReason::Stop => "end_turn",
            FinishReason::Length => "max_tokens",
        }
    }
}

/// Token counts reported at the end of a generation.
#[derive(Debug, Clone, Copy, Default)]
pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub finish_reason: FinishReason,
}

/// One item of a generation stream.
#[derive(Debug, Clone)]
pub enum StreamItem {
    /// Next piece of generated text.
    Token(String),
    /// Generation finished normally.
    Done(Usage),
    /// Generation failed part-way.
    Error(String),
}

/// A stream of generation events for a single request. A channel that closes
/// without `Done` means the generation was cancelled.
pub type GenerationStream = mpsc::Receiver<StreamItem>;

/// The minimal surface the API server needs to serve the compatible endpoints.
#[async_trait]
pub trait InferenceProvider: Send + Sync {
    async fn companion_enabled(&self) -> bool {
        false
    }

    async fn companion(
        &self,
        _action: String,
        _value: String,
        _image: Option<Vec<u8>>,
    ) -> ProviderResult<String> {
        Err(ProviderError::InvalidRequest(
            "Companion actions unavailable on this host.".into(),
        ))
    }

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

    /// Stream a chat completion. The provider applies the model's chat
    /// template to `messages`.
    async fn chat(
        &self,
        messages: Vec<Message>,
        params: GenerationParams,
    ) -> ProviderResult<GenerationStream>;

    /// Stream a raw text completion (no chat template).
    async fn complete(
        &self,
        prompt: String,
        params: GenerationParams,
    ) -> ProviderResult<GenerationStream>;

    /// Embed a single text into a vector.
    async fn embed(&self, text: &str) -> ProviderResult<Vec<f32>>;
}

/// Drain a stream into the full text plus usage.
pub async fn collect_stream(mut stream: GenerationStream) -> ProviderResult<(String, Usage)> {
    let mut text = String::new();
    while let Some(item) = stream.recv().await {
        match item {
            StreamItem::Token(t) => text.push_str(&t),
            StreamItem::Done(usage) => return Ok((text, usage)),
            StreamItem::Error(e) => return Err(ProviderError::Inference(e)),
        }
    }
    Ok((text, Usage::default()))
}
