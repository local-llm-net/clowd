//! API Server Configuration

use serde::{Deserialize, Serialize};

/// Configuration for the API server
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiServerConfig {
    /// Whether the API server is enabled
    pub enabled: bool,
    /// Port to listen on (default: 11434 for Ollama compatibility)
    pub port: u16,
    /// Host to bind to (default: 127.0.0.1)
    pub host: String,
    /// API key for authentication (optional)
    pub api_key: Option<String>,
    /// Enable CORS for browser-based clients
    pub enable_cors: bool,
}

impl Default for ApiServerConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            port: 11434, // Ollama-compatible port
            host: "127.0.0.1".to_string(),
            api_key: None,
            enable_cors: true,
        }
    }
}

impl ApiServerConfig {
    /// Get the full endpoint URL
    pub fn endpoint(&self) -> String {
        format!("http://{}:{}", self.host, self.port)
    }

    /// Get the OpenAI-compatible endpoint URL
    pub fn openai_endpoint(&self) -> String {
        format!("{}/v1", self.endpoint())
    }

    /// Get the Anthropic-compatible endpoint URL
    pub fn anthropic_endpoint(&self) -> String {
        format!("{}/v1", self.endpoint())
    }

    /// Get the Ollama-compatible endpoint URL
    pub fn ollama_endpoint(&self) -> String {
        format!("{}/api", self.endpoint())
    }
}
