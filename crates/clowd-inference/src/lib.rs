//! clowd-inference: Inference engine using mullama for local LLM execution.

pub mod catalog;
pub mod chat;
pub mod embedding;
pub mod model;

pub use catalog::{DownloadProgress, InstalledModel, ModelCatalog, ModelInfo};
pub use chat::{
    ChatEngine, ChatMessage, ChatRequest, ChatResponse, FinishReason, Role, StreamToken,
};
pub use embedding::{EmbeddingEngine, DEFAULT_POTION_MODEL};
pub use model::{
    ChatToken, ChatTurn, GenerationOutput, GenerationStats, InferenceEngine, KvCachePrecision,
    LoadedModel, RuntimeOptions, SamplingOptions, StopReason,
};

// Re-export mullama for access to types
pub use mullama;

// Re-export common mullama types for convenience
pub use mullama::hf::{GGUFFile, HFClient, HFModelInfo, QuantizationType};
