//! Error types for Tauri commands

use serde::Serialize;

/// Error type for Tauri commands
#[derive(Debug, Serialize)]
pub struct CommandError {
    pub message: String,
    pub code: String,
}

impl CommandError {
    pub fn new(message: impl Into<String>, code: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: code.into(),
        }
    }

    pub fn storage(message: impl Into<String>) -> Self {
        Self::new(message, "STORAGE_ERROR")
    }

    pub fn inference(message: impl Into<String>) -> Self {
        Self::new(message, "INFERENCE_ERROR")
    }

    pub fn search(message: impl Into<String>) -> Self {
        Self::new(message, "SEARCH_ERROR")
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(message, "NOT_FOUND")
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new(message, "INVALID_INPUT")
    }

    pub fn not_implemented(message: impl Into<String>) -> Self {
        Self::new(message, "NOT_IMPLEMENTED")
    }

    pub fn model_error(message: impl Into<String>) -> Self {
        Self::new(message, "MODEL_ERROR")
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(message, "INTERNAL_ERROR")
    }

    pub fn api_server(message: impl Into<String>) -> Self {
        Self::new(message, "API_SERVER_ERROR")
    }
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for CommandError {}

impl From<clowd_core::ClowdError> for CommandError {
    fn from(err: clowd_core::ClowdError) -> Self {
        Self::new(err.to_string(), "CLOWD_ERROR")
    }
}

impl From<std::io::Error> for CommandError {
    fn from(err: std::io::Error) -> Self {
        Self::new(err.to_string(), "IO_ERROR")
    }
}

/// Result type for Tauri commands
pub type CommandResult<T> = Result<T, CommandError>;
