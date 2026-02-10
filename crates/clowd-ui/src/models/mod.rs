//! Model management for Clowd
//!
//! Provides:
//! - Curated SLM catalog with Ollama models
//! - Model manager for RAM-based multi-model loading
//! - Default model configuration

pub mod catalog;
pub mod manager;

pub use catalog::{
    get_catalog, get_compatibility, get_default_chat_model, get_default_embedding_model,
    get_default_vision_model, get_models_by_type, CatalogModel, CompatibilityTier,
    ModelCapabilities, ModelType, SizeTier,
};
pub use manager::{LoadedModel, ModelManager};
