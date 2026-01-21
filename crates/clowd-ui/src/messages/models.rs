use crate::state::{DownloadProgress, ModelInfoData};

/// Model-related messages
#[derive(Debug, Clone)]
pub enum ModelMessage {
    // Actions
    /// Select a model (download if not ready, load if ready)
    SelectModel(String),

    // Download
    /// Download started
    DownloadStarted {
        id: String,
    },
    /// Download progress update
    DownloadProgress {
        id: String,
        progress: DownloadProgress,
    },
    /// Download completed successfully
    DownloadComplete {
        id: String,
        path: String,
    },
    /// Download error
    DownloadError {
        id: String,
        error: String,
    },

    // Loading
    /// Load a model
    LoadModel(String),
    /// Model loaded successfully
    ModelLoaded {
        id: String,
        name: String,
    },
    /// Model loading error
    ModelLoadError {
        id: String,
        error: String,
    },
    /// Unload current model
    UnloadModel,

    // Data
    /// Models scanned from disk
    ModelsScanned(Vec<ModelInfoData>),
}
