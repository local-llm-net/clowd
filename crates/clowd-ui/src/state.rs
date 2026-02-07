//! Application state managed by Tauri

use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;

use clowd_inference::{EmbeddingEngine, InferenceEngine};
use clowd_scripting::ScriptingEngine;
use clowd_search::SearchIndex;
use clowd_storage::{SqliteStorage, SqliteVecStorage};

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
}

impl AppState {
    /// Create a new AppState with all services
    pub fn new(
        storage: Arc<SqliteStorage>,
        engine: Arc<RwLock<InferenceEngine>>,
        embedding_engine: Arc<RwLock<EmbeddingEngine>>,
        search_index: Arc<SearchIndex>,
        vector_storage: Arc<SqliteVecStorage>,
        scripting: Arc<ScriptingEngine>,
        models_dir: PathBuf,
        data_dir: PathBuf,
    ) -> Self {
        Self {
            storage,
            engine,
            embedding_engine,
            search_index,
            vector_storage,
            scripting,
            models_dir,
            data_dir,
            model_loaded: Arc::new(RwLock::new(false)),
            loaded_model_name: Arc::new(RwLock::new(None)),
            embedding_loaded: Arc::new(RwLock::new(false)),
            stop_generation: Arc::new(RwLock::new(false)),
        }
    }
}
