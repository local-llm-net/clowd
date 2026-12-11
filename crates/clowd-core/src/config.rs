//! Application configuration with TOML persistence.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tracing::{info, warn};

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

    /// Chunking configuration.
    #[serde(default)]
    pub chunking: ChunkingConfig,

    /// Retrieval configuration.
    #[serde(default)]
    pub retrieval: RetrievalConfig,

    /// API configuration.
    pub api: ApiConfig,

    /// Appearance configuration.
    #[serde(default)]
    pub appearance: AppearanceConfig,
}

impl Default for Config {
    fn default() -> Self {
        let data_dir = clowd_home();

        Self {
            models_dir: data_dir.join("models"),
            storage: StorageConfig::default(),
            inference: InferenceConfig::default(),
            chunking: ChunkingConfig::default(),
            retrieval: RetrievalConfig::default(),
            api: ApiConfig::default(),
            appearance: AppearanceConfig::default(),
            data_dir,
        }
    }
}

impl Config {
    /// Load configuration from ~/.clowd/config.toml.
    /// Returns default config if file doesn't exist or is invalid.
    pub fn load() -> Self {
        let config_path = clowd_home().join("config.toml");

        if config_path.exists() {
            match std::fs::read_to_string(&config_path) {
                Ok(contents) => match toml::from_str(&contents) {
                    Ok(config) => {
                        info!("Loaded configuration from {}", config_path.display());
                        return config;
                    }
                    Err(e) => {
                        warn!("Failed to parse config file: {}. Using defaults.", e);
                    }
                },
                Err(e) => {
                    warn!("Failed to read config file: {}. Using defaults.", e);
                }
            }
        }

        Self::default()
    }

    /// Save configuration to ~/.clowd/config.toml.
    pub fn save(&self) -> std::io::Result<()> {
        let config_dir = clowd_home();
        std::fs::create_dir_all(&config_dir)?;

        let config_path = config_dir.join("config.toml");
        let contents = toml::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

        std::fs::write(&config_path, contents)?;
        info!("Saved configuration to {}", config_path.display());
        Ok(())
    }

    /// Get the config file path.
    pub fn config_path() -> PathBuf {
        clowd_home().join("config.toml")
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

/// Inference configuration with expert settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceConfig {
    /// Default context size for models (tokens).
    pub default_context_size: usize,

    /// Maximum tokens to generate.
    pub max_tokens: usize,

    /// Whether to prefer GPU when available.
    pub prefer_gpu: bool,

    /// Temperature for sampling (0.0 = deterministic, higher = more random).
    #[serde(default = "default_temperature")]
    pub temperature: f32,

    /// Top-p (nucleus) sampling probability.
    #[serde(default = "default_top_p")]
    pub top_p: f32,

    /// Top-k sampling (0 = disabled).
    #[serde(default = "default_top_k")]
    pub top_k: u32,

    /// Batch size for prompt processing.
    #[serde(default = "default_batch_size")]
    pub batch_size: usize,

    /// Number of CPU threads (0 = auto-detect).
    #[serde(default)]
    pub n_threads: u32,

    /// Use memory-mapped file loading.
    #[serde(default = "default_true")]
    pub use_mmap: bool,
}

fn default_temperature() -> f32 {
    0.7
}
fn default_top_p() -> f32 {
    0.95
}
fn default_top_k() -> u32 {
    40
}
fn default_batch_size() -> usize {
    2048
}
fn default_true() -> bool {
    true
}

impl Default for InferenceConfig {
    fn default() -> Self {
        Self {
            default_context_size: 8192,
            max_tokens: 2048,
            prefer_gpu: true,
            temperature: 0.7,
            top_p: 0.95,
            top_k: 40,
            batch_size: 2048,
            n_threads: 0,
            use_mmap: true,
        }
    }
}

/// Chunking configuration for document processing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkingConfig {
    /// Target chunk size in characters.
    pub chunk_size: usize,

    /// Overlap between chunks in characters.
    pub chunk_overlap: usize,

    /// Minimum chunk size (smaller chunks will be merged).
    pub min_chunk_size: usize,
}

impl Default for ChunkingConfig {
    fn default() -> Self {
        Self {
            chunk_size: 1000,
            chunk_overlap: 150,
            min_chunk_size: 100,
        }
    }
}

/// Retrieval configuration for hybrid search.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetrievalConfig {
    /// Weight for BM25 keyword search (0.0 to 1.0).
    pub keyword_weight: f32,

    /// Weight for semantic/vector search (0.0 to 1.0).
    pub semantic_weight: f32,

    /// Number of results to return.
    pub top_k: usize,

    /// RRF (Reciprocal Rank Fusion) constant for result merging.
    pub rrf_k: f32,
}

impl Default for RetrievalConfig {
    fn default() -> Self {
        Self {
            keyword_weight: 0.5,
            semantic_weight: 0.5,
            top_k: 5,
            rrf_k: 60.0,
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
            port: 11435,
            host: "127.0.0.1".to_string(),
        }
    }
}

/// Appearance configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppearanceConfig {
    /// Color theme.
    pub theme: Theme,

    /// Base font size.
    pub font_size: u32,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            font_size: 14,
        }
    }
}

/// Color theme options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
}

impl Theme {
    /// Get the theme name as a string.
    pub fn as_str(&self) -> &'static str {
        match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
            Theme::System => "system",
        }
    }

    /// Parse a theme from a string.
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "light" => Theme::Light,
            "system" => Theme::System,
            _ => Theme::Dark,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert_eq!(config.inference.default_context_size, 8192);
        assert_eq!(config.inference.temperature, 0.7);
        assert_eq!(config.chunking.chunk_size, 1000);
        assert_eq!(config.retrieval.keyword_weight, 0.5);
        assert!(!config.api.enabled);
        assert_eq!(config.api.port, 11435);
        assert_eq!(config.appearance.theme, Theme::System);
    }

    #[test]
    fn test_theme_serialization() {
        assert_eq!(Theme::Dark.as_str(), "dark");
        assert_eq!(Theme::Light.as_str(), "light");
        assert_eq!(Theme::System.as_str(), "system");
    }

    #[test]
    fn test_theme_parsing() {
        assert_eq!(Theme::from_str("dark"), Theme::Dark);
        assert_eq!(Theme::from_str("LIGHT"), Theme::Light);
        assert_eq!(Theme::from_str("system"), Theme::System);
        assert_eq!(Theme::from_str("invalid"), Theme::Dark);
    }

    #[test]
    fn test_config_toml_roundtrip() {
        let config = Config::default();
        let toml_str = toml::to_string_pretty(&config).unwrap();
        let parsed: Config = toml::from_str(&toml_str).unwrap();

        assert_eq!(
            config.inference.default_context_size,
            parsed.inference.default_context_size
        );
        assert_eq!(config.inference.temperature, parsed.inference.temperature);
        assert_eq!(config.chunking.chunk_size, parsed.chunking.chunk_size);
    }
}
