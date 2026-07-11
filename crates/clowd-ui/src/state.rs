//! Application state managed by Tauri

use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;

use serde::{Deserialize, Serialize};

use clowd_inference::{EmbeddingEngine, InferenceEngine};
use clowd_scripting::ScriptingEngine;
use clowd_search::SearchIndex;
use clowd_storage::{SqliteStorage, SqliteVecStorage};

use clowd_tools::ToolRegistry;

use crate::api::{ApiServer, ApiServerConfig};
use crate::commands::settings::SettingsData;
use crate::models::catalog::{get_default_chat_model, get_default_embedding_model};
use crate::models::manager::ModelManager;

/// Configuration for default model auto-loading
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefaultModelConfig {
    /// Default chat model (Ollama name, e.g., "qwen3:0.6b")
    pub chat_model: String,
    /// Default embedding model reference (HF repo id, e.g., "minishlab/potion-base-8M")
    pub embed_model: String,
    /// Whether to auto-load models on startup
    pub auto_load: bool,
}

impl Default for DefaultModelConfig {
    fn default() -> Self {
        Self {
            chat_model: get_default_chat_model().ollama_name,
            embed_model: get_default_embedding_model().ollama_name,
            auto_load: true,
        }
    }
}

/// Application state shared across all Tauri commands
pub struct AppState {
    /// SQLite storage for documents, sessions, messages
    pub storage: Arc<SqliteStorage>,
    /// Inference engine for LLM generation
    pub engine: Arc<RwLock<InferenceEngine>>,
    /// Embedding engine for vector embeddings
    pub embedding_engine: Arc<RwLock<EmbeddingEngine>>,
    /// Tantivy search index for full-text search
    pub search_index: Arc<SearchIndex>,
    /// Vector storage for semantic search
    pub vector_storage: Arc<SqliteVecStorage>,
    /// Scripting engine for Rhai scripts
    pub scripting: Arc<ScriptingEngine>,
    /// Model manager for RAM-based multi-model loading
    pub model_manager: Arc<RwLock<ModelManager>>,
    /// Default model configuration
    pub default_model_config: Arc<RwLock<DefaultModelConfig>>,
    /// API server for external tool connections
    pub api_server: Arc<RwLock<ApiServer>>,
    /// Path to models directory
    pub models_dir: PathBuf,
    /// Path to data directory
    pub data_dir: PathBuf,
    /// Whether a model is currently loaded
    pub model_loaded: Arc<RwLock<bool>>,
    /// Name of the currently loaded model
    pub loaded_model_name: Arc<RwLock<Option<String>>>,
    /// Whether embedding model is loaded
    pub embedding_loaded: Arc<RwLock<bool>>,
    /// Flag to stop generation
    pub stop_generation: Arc<RwLock<bool>>,
    /// Persisted user settings (loaded from data_dir/settings.json on startup)
    pub settings: Arc<RwLock<SettingsData>>,
    /// Aggregated tool registry (built-ins + MCP servers).
    pub tools: Arc<RwLock<ToolRegistry>>,
}

impl AppState {
    /// Create a new AppState with all services
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        storage: Arc<SqliteStorage>,
        engine: Arc<RwLock<InferenceEngine>>,
        embedding_engine: Arc<RwLock<EmbeddingEngine>>,
        search_index: Arc<SearchIndex>,
        vector_storage: Arc<SqliteVecStorage>,
        scripting: Arc<ScriptingEngine>,
        models_dir: PathBuf,
        data_dir: PathBuf,
        settings: SettingsData,
    ) -> Self {
        let api_config = ApiServerConfig {
            enabled: settings.api.api_enabled,
            port: settings.api.api_port as u16,
            host: settings.api.api_host.clone(),
            api_key: if settings.api.auth_token.is_empty() {
                None
            } else {
                Some(settings.api.auth_token.clone())
            },
            cors_origins: settings.api.cors_origins.clone(),
        };
        Self {
            storage,
            engine,
            embedding_engine,
            search_index,
            vector_storage,
            scripting,
            model_manager: Arc::new(RwLock::new(ModelManager::new())),
            default_model_config: Arc::new(RwLock::new(DefaultModelConfig::default())),
            api_server: Arc::new(RwLock::new(ApiServer::new(api_config))),
            models_dir,
            data_dir,
            model_loaded: Arc::new(RwLock::new(false)),
            loaded_model_name: Arc::new(RwLock::new(None)),
            embedding_loaded: Arc::new(RwLock::new(false)),
            stop_generation: Arc::new(RwLock::new(false)),
            settings: Arc::new(RwLock::new(settings)),
            tools: Arc::new(RwLock::new(ToolRegistry::new())),
        }
    }

    /// Get the default model configuration
    pub async fn get_default_config(&self) -> DefaultModelConfig {
        self.default_model_config.read().await.clone()
    }

    /// Update the default model configuration
    pub async fn set_default_config(&self, config: DefaultModelConfig) {
        *self.default_model_config.write().await = config;
    }
}
