//! Error types for the scripting engine.

use thiserror::Error;

/// Errors that can occur during script execution.
#[derive(Debug, Error)]
pub enum ScriptError {
    /// Script file not found.
    #[error("Script not found: {0}")]
    NotFound(String),

    /// Script parsing or compilation error.
    #[error("Script error: {0}")]
    Script(String),

    /// Runtime error during script execution.
    #[error("Runtime error: {0}")]
    Runtime(String),

    /// LLM generation failed.
    #[error("LLM error: {0}")]
    Llm(String),

    /// Web search failed.
    #[error("Search error: {0}")]
    Search(String),

    /// I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Serialization error.
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

impl From<rhai::ParseError> for ScriptError {
    fn from(err: rhai::ParseError) -> Self {
        ScriptError::Script(err.to_string())
    }
}

impl From<Box<rhai::EvalAltResult>> for ScriptError {
    fn from(err: Box<rhai::EvalAltResult>) -> Self {
        ScriptError::Runtime(err.to_string())
    }
}

pub type Result<T> = std::result::Result<T, ScriptError>;
