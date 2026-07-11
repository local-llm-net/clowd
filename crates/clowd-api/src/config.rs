//! API Server Configuration

use serde::{Deserialize, Serialize};

/// Configuration for the API server.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiServerConfig {
    pub enabled: bool,
    /// Port to listen on (default: 11434 for Ollama compatibility).
    pub port: u16,
    /// Host to bind to (default: 127.0.0.1).
    pub host: String,
    /// Bearer-token for authentication. `None` = no auth (open).
    #[serde(default)]
    pub api_key: Option<String>,
    /// CORS origin allowlist. Empty or contains "*" → permissive (any origin).
    #[serde(default = "default_cors_origins")]
    pub cors_origins: Vec<String>,
}

fn default_cors_origins() -> Vec<String> {
    vec!["*".to_string()]
}

impl Default for ApiServerConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            port: 11434,
            host: "127.0.0.1".to_string(),
            api_key: None,
            cors_origins: default_cors_origins(),
        }
    }
}

impl ApiServerConfig {
    /// `http://host:port`
    pub fn endpoint(&self) -> String {
        format!("http://{}:{}", self.host, self.port)
    }

    /// `http://host:port/v1` — OpenAI / Anthropic share this prefix.
    pub fn openai_endpoint(&self) -> String {
        format!("{}/v1", self.endpoint())
    }

    /// `http://host:port/v1` — same prefix, different routes.
    pub fn anthropic_endpoint(&self) -> String {
        format!("{}/v1", self.endpoint())
    }

    /// `http://host:port/api` — Ollama uses `/api/...`.
    pub fn ollama_endpoint(&self) -> String {
        format!("{}/api", self.endpoint())
    }

    /// True when CORS should be permissive (no origin allowlist).
    pub fn cors_is_permissive(&self) -> bool {
        self.cors_origins.is_empty() || self.cors_origins.iter().any(|o| o == "*")
    }
}
