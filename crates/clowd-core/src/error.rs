//! Error types for the clowd application.

use thiserror::Error;

/// Result type alias using ClowdError.
pub type Result<T> = std::result::Result<T, ClowdError>;

/// Main error type for the clowd application.
#[derive(Error, Debug)]
pub enum ClowdError {
    #[error("Storage error: {0}")]
    Storage(String),

    #[error("Inference error: {0}")]
    Inference(String),

    #[error("Search error: {0}")]
    Search(String),

    #[error("Analytics error: {0}")]
    Analytics(String),

    #[error("Audio error: {0}")]
    Audio(String),

    #[error("Tool error: {0}")]
    Tool(String),

    #[error("API error: {0}")]
    Api(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Conversion error: {0}")]
    Conversion(String),

    #[error("Model not found: {0}")]
    ModelNotFound(String),

    #[error("Document not found: {0}")]
    DocumentNotFound(String),

    #[error("Insufficient resources: {0}")]
    InsufficientResources(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Internal error: {0}")]
    Internal(String),
}

impl ClowdError {
    pub fn storage(msg: impl Into<String>) -> Self {
        Self::Storage(msg.into())
    }

    pub fn inference(msg: impl Into<String>) -> Self {
        Self::Inference(msg.into())
    }

    pub fn search(msg: impl Into<String>) -> Self {
        Self::Search(msg.into())
    }

    pub fn config(msg: impl Into<String>) -> Self {
        Self::Config(msg.into())
    }

    pub fn conversion(msg: impl Into<String>) -> Self {
        Self::Conversion(msg.into())
    }
}
