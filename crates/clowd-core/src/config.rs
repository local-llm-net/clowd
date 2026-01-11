//! Application configuration.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Get the clowd home directory.
/// Priority: $CLOWD_HOME > ~/.clowd
pub fn clowd_home() -> PathBuf {
    std::env::var("CLOWD_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join(".clowd")
        })
}

/// Main application configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Path to the data directory.
    pub data_dir: PathBuf,

    /// Path to the models directory.
    pub models_dir: PathBuf,

    /// Storage configuration.
    pub storage: StorageConfig,

    /// Inference configuration.
    pub inference: InferenceConfig,

    /// API configuration.
    pub api: ApiConfig,
}

impl Default for Config {
    fn default() -> Self {
        let data_dir = clowd_home();

        Self {
            models_dir: data_dir.join("models"),
            storage: StorageConfig::default(),
            inference: InferenceConfig::default(),
            api: ApiConfig::default(),
            data_dir,
        }
    }
}

/// Storage configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageConfig {
    /// SQLite database filename.
    pub sqlite_filename: String,

    /// DuckDB database filename.
    pub duckdb_filename: String,
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            sqlite_filename: "clowd.db".to_string(),
            duckdb_filename: "analytics.duckdb".to_string(),
        }
    }
}

/// Inference configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceConfig {
    /// Default context size for models.
    pub default_context_size: usize,

    /// Maximum tokens to generate.
    pub max_tokens: usize,

    /// Whether to prefer GPU when available.
    pub prefer_gpu: bool,
}

impl Default for InferenceConfig {
    fn default() -> Self {
        Self {
            default_context_size: 4096,
            max_tokens: 2048,
            prefer_gpu: true,
        }
    }
}

/// API configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiConfig {
    /// Whether the local API is enabled.
    pub enabled: bool,

    /// Port for the local API server.
    pub port: u16,

    /// Host to bind the API server to.
    pub host: String,
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            port: 11434,
            host: "127.0.0.1".to_string(),
        }
    }
}
