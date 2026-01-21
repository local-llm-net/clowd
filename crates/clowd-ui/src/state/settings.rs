/// Settings tab enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Inference,
    Models,
    Storage,
    Chunking,
    Retrieval,
    Api,
    Appearance,
}

impl SettingsTab {
    /// Get display name for the tab
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Inference => "Inference",
            Self::Models => "Models",
            Self::Storage => "Storage",
            Self::Chunking => "Chunking",
            Self::Retrieval => "Retrieval",
            Self::Api => "API",
            Self::Appearance => "Appearance",
        }
    }

    /// Get all tabs in order
    pub fn all() -> &'static [SettingsTab] {
        &[
            Self::Inference,
            Self::Models,
            Self::Storage,
            Self::Chunking,
            Self::Retrieval,
            Self::Api,
            Self::Appearance,
        ]
    }
}

/// Settings data - all configurable options
#[derive(Debug, Clone)]
pub struct SettingsData {
    // Paths
    pub data_dir: String,
    pub models_dir: String,

    // Storage
    pub sqlite_filename: String,
    pub duckdb_filename: String,

    // Inference
    pub default_context_size: i32,
    pub max_tokens: i32,
    pub prefer_gpu: bool,
    pub temperature: f32,
    pub top_p: f32,
    pub top_k: i32,
    pub batch_size: i32,
    pub n_threads: i32,
    pub use_mmap: bool,

    // Embedding Model
    /// ID of the embedding model to use (from catalog)
    pub embedding_model_id: String,
    /// Custom path to embedding model (overrides catalog if set)
    pub embedding_model_custom_path: String,
    /// Whether to auto-download default model on first run
    pub auto_download_embedding_model: bool,

    // Chunking
    pub chunk_size: i32,
    pub chunk_overlap: i32,
    pub min_chunk_size: i32,

    // Retrieval
    pub keyword_weight: f32,
    pub semantic_weight: f32,
    pub retrieval_top_k: i32,
    pub rrf_k: f32,

    // API
    pub api_enabled: bool,
    pub api_port: i32,
    pub api_host: String,

    // Appearance
    pub theme: String,
    pub font_size: i32,
}

impl Default for SettingsData {
    fn default() -> Self {
        Self {
            // Paths
            data_dir: String::new(),
            models_dir: String::new(),

            // Storage
            sqlite_filename: "clowd.db".to_string(),
            duckdb_filename: "vectors.duckdb".to_string(),

            // Inference
            default_context_size: 4096,
            max_tokens: 512,
            prefer_gpu: true,
            temperature: 0.7,
            top_p: 0.9,
            top_k: 40,
            batch_size: 512,
            n_threads: 4,
            use_mmap: true,

            // Embedding Model
            embedding_model_id: "snowflake-arctic-embed-xs".to_string(),
            embedding_model_custom_path: String::new(),
            auto_download_embedding_model: true,

            // Chunking
            chunk_size: 512,
            chunk_overlap: 64,
            min_chunk_size: 100,

            // Retrieval
            keyword_weight: 0.3,
            semantic_weight: 0.7,
            retrieval_top_k: 5,
            rrf_k: 60.0,

            // API
            api_enabled: false,
            api_port: 3000,
            api_host: "127.0.0.1".to_string(),

            // Appearance
            theme: "dark".to_string(),
            font_size: 14,
        }
    }
}

/// Settings-related state
#[derive(Debug, Clone, Default)]
pub struct SettingsState {
    /// Current tab
    pub current_tab: SettingsTab,

    /// Settings data
    pub data: SettingsData,

    /// Whether there are unsaved changes
    pub has_unsaved_changes: bool,
}

impl SettingsState {
    /// Mark settings as modified
    pub fn mark_modified(&mut self) {
        self.has_unsaved_changes = true;
    }

    /// Clear the modified flag
    pub fn clear_modified(&mut self) {
        self.has_unsaved_changes = false;
    }
}
