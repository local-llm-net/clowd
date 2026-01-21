use std::sync::Arc;

use tokio::runtime::Runtime;
use tokio::sync::RwLock;

use clowd_inference::{EmbeddingEngine, InferenceEngine};
use clowd_scripting::ScriptingEngine;
use clowd_search::{HybridConfig, HybridRetriever, SearchIndex};
use clowd_storage::{SqliteStorage, SqliteVecStorage};

use super::{ChatState, DocumentsState, ModelsState, SettingsState};

/// Navigation view enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    Chat,
    Documents,
    #[default]
    Models,
    Settings,
}

/// System information for display
#[derive(Debug, Clone, Default)]
pub struct SystemInfo {
    pub cpu_name: String,
    pub ram_total: String,
    pub ram_available: String,
    pub gpu_name: String,
    pub storage_available: String,
}

/// Live system stats updated periodically
#[derive(Debug, Clone, Default)]
pub struct LiveStats {
    pub cpu_usage: String,
    pub ram_usage: String,
    pub storage_free: String,
}

/// Main application state
pub struct AppState {
    /// Current navigation view
    pub current_view: View,

    /// Chat-related state
    pub chat: ChatState,

    /// Documents-related state
    pub documents: DocumentsState,

    /// Models-related state
    pub models: ModelsState,

    /// Settings-related state
    pub settings: SettingsState,

    /// Static system information
    pub system_info: SystemInfo,

    /// Live system stats
    pub live_stats: LiveStats,

    /// Status bar text
    pub status_text: String,

    /// Whether a model is currently loaded
    pub model_loaded: bool,

    /// Name of the currently loaded model
    pub current_model_name: String,

    /// SQLite storage backend
    pub storage: Arc<SqliteStorage>,

    /// Inference engine
    pub engine: Arc<RwLock<InferenceEngine>>,

    /// Scripting engine
    pub scripting: Arc<ScriptingEngine>,

    /// Tokio runtime for async operations
    pub runtime: Arc<Runtime>,

    /// Embedding engine for generating vectors
    pub embedding_engine: Arc<RwLock<EmbeddingEngine>>,

    /// Search index for full-text keyword search
    pub search_index: Arc<SearchIndex>,

    /// Vector storage for embeddings
    pub vector_storage: Arc<SqliteVecStorage>,

    /// Hybrid retriever for search fusion
    pub retriever: HybridRetriever,

    /// Whether embedding model is loaded
    pub embedding_model_loaded: bool,
}

impl AppState {
    /// Create a new application state with the given backends
    pub fn new(
        storage: Arc<SqliteStorage>,
        engine: Arc<RwLock<InferenceEngine>>,
        scripting: Arc<ScriptingEngine>,
        runtime: Arc<Runtime>,
        embedding_engine: Arc<RwLock<EmbeddingEngine>>,
        search_index: Arc<SearchIndex>,
        vector_storage: Arc<SqliteVecStorage>,
    ) -> Self {
        Self {
            current_view: View::default(),
            chat: ChatState::default(),
            documents: DocumentsState::default(),
            models: ModelsState::default(),
            settings: SettingsState::default(),
            system_info: SystemInfo::default(),
            live_stats: LiveStats::default(),
            status_text: String::from("Ready"),
            model_loaded: false,
            current_model_name: String::new(),
            storage,
            engine,
            scripting,
            runtime,
            embedding_engine,
            search_index,
            vector_storage,
            retriever: HybridRetriever::new(HybridConfig::default()),
            embedding_model_loaded: false,
        }
    }
}
