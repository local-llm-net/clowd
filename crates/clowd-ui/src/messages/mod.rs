mod chat;
mod documents;
mod models;
mod settings;

pub use chat::ChatMessage;
pub use documents::{DocumentMessage, MatchType, SearchResultData};
pub use models::ModelMessage;
pub use settings::SettingsMessage;

use std::time::Instant;

use crate::state::{LiveStats, View};

/// Main application message enum
#[derive(Debug, Clone)]
pub enum Message {
    /// Navigation between views
    Navigate(View),

    /// Chat-related messages
    Chat(ChatMessage),

    /// Document-related messages
    Documents(DocumentMessage),

    /// Model-related messages
    Models(ModelMessage),

    /// Settings-related messages
    Settings(SettingsMessage),

    /// System stats update (from subscription)
    SystemStatsUpdated(LiveStats),

    /// Animation tick (for spinners, etc.)
    Tick(Instant),

    /// Embedding model loaded successfully
    EmbeddingModelLoaded,

    /// Embedding model failed to load
    EmbeddingModelError(String),

    /// Embedding model download started
    EmbeddingModelDownloadStarted,

    /// Embedding model download progress
    EmbeddingModelDownloadProgress { downloaded: u64, total: u64 },

    /// Embedding model download completed
    EmbeddingModelDownloadComplete(String),

    /// Embedding model download failed
    EmbeddingModelDownloadError(String),

    /// No-op message
    None,
}
