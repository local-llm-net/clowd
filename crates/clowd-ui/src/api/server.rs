//! API Server Implementation
//!
//! Axum-based HTTP server providing OpenAI, Anthropic, and Ollama compatible endpoints.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::{
    routing::{get, post},
    Router,
};
use tokio::sync::{oneshot, RwLock};
use tower_http::cors::{Any, CorsLayer};
use tracing::{error, info};

use super::config::ApiServerConfig;
use super::handlers;
use crate::state::AppState;

/// Error types for API server operations
#[derive(Debug, thiserror::Error)]
pub enum ApiServerError {
    #[error("Invalid address: {0}")]
    InvalidAddress(String),
    #[error("Failed to bind to address: {0}")]
    BindFailed(String),
    #[error("Server already running")]
    AlreadyRunning,
    #[error("Server not running")]
    NotRunning,
}

/// API Server for external tool connections
pub struct ApiServer {
    config: ApiServerConfig,
    shutdown_tx: Option<oneshot::Sender<()>>,
    handle: Option<tokio::task::JoinHandle<()>>,
}

impl ApiServer {
    /// Create a new API server with the given configuration
    pub fn new(config: ApiServerConfig) -> Self {
        Self {
            config,
            shutdown_tx: None,
            handle: None,
        }
    }

    /// Start the API server
    pub async fn start(&mut self, app_state: Arc<AppState>) -> Result<(), ApiServerError> {
        if self.is_running() {
            return Err(ApiServerError::AlreadyRunning);
        }

        let (shutdown_tx, shutdown_rx) = oneshot::channel();

        let router = self.create_router(app_state);
        let addr: SocketAddr = format!("{}:{}", self.config.host, self.config.port)
            .parse()
            .map_err(|e| ApiServerError::InvalidAddress(format!("{}", e)))?;

        let listener = tokio::net::TcpListener::bind(addr)
            .await
            .map_err(|e| ApiServerError::BindFailed(e.to_string()))?;

        info!(
            "API server starting on http://{}:{}",
            self.config.host, self.config.port
        );
        info!("  OpenAI endpoint: {}", self.config.openai_endpoint());
        info!(
            "  Anthropic endpoint: {}",
            self.config.anthropic_endpoint()
        );

        let handle = tokio::spawn(async move {
            axum::serve(listener, router)
                .with_graceful_shutdown(async {
                    let _ = shutdown_rx.await;
                })
                .await
                .ok();
        });

        self.shutdown_tx = Some(shutdown_tx);
        self.handle = Some(handle);

        Ok(())
    }

    /// Stop the API server
    pub async fn stop(&mut self) -> Result<(), ApiServerError> {
        if !self.is_running() {
            return Err(ApiServerError::NotRunning);
        }

        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }

        if let Some(handle) = self.handle.take() {
            if let Err(e) = handle.await {
                error!("Error waiting for server shutdown: {}", e);
            }
        }

        info!("API server stopped");
        Ok(())
    }

    /// Check if the server is running
    pub fn is_running(&self) -> bool {
        self.handle
            .as_ref()
            .map(|h| !h.is_finished())
            .unwrap_or(false)
    }

    /// Get the server endpoint URL if running
    pub fn endpoint(&self) -> Option<String> {
        if self.is_running() {
            Some(self.config.endpoint())
        } else {
            None
        }
    }

    /// Get the OpenAI endpoint URL if running
    pub fn openai_endpoint(&self) -> Option<String> {
        if self.is_running() {
            Some(self.config.openai_endpoint())
        } else {
            None
        }
    }

    /// Get the Anthropic endpoint URL if running
    pub fn anthropic_endpoint(&self) -> Option<String> {
        if self.is_running() {
            Some(self.config.anthropic_endpoint())
        } else {
            None
        }
    }

    /// Get the current configuration
    pub fn config(&self) -> &ApiServerConfig {
        &self.config
    }

    /// Update the configuration (requires restart to take effect)
    pub fn set_config(&mut self, config: ApiServerConfig) {
        self.config = config;
    }

    /// Create the axum router with all endpoints
    fn create_router(&self, app_state: Arc<AppState>) -> Router {
        let cors = if self.config.enable_cors {
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any)
        } else {
            CorsLayer::new()
        };

        Router::new()
            // OpenAI-compatible endpoints
            .route("/v1/chat/completions", post(handlers::chat_completions))
            .route("/v1/completions", post(handlers::completions))
            .route("/v1/models", get(handlers::list_models))
            .route("/v1/models/:model", get(handlers::get_model))
            .route("/v1/embeddings", post(handlers::embeddings))
            // Anthropic-compatible endpoint
            .route("/v1/messages", post(handlers::anthropic_messages))
            // Ollama-compatible endpoints
            .route("/api/tags", get(handlers::ollama_tags))
            .route("/api/chat", post(handlers::ollama_chat))
            .route("/api/generate", post(handlers::ollama_generate))
            // Health and status
            .route("/health", get(handlers::health))
            .route("/", get(handlers::root))
            .with_state(app_state)
            .layer(cors)
    }
}

impl Default for ApiServer {
    fn default() -> Self {
        Self::new(ApiServerConfig::default())
    }
}

/// Wrapper for thread-safe API server access
pub type SharedApiServer = Arc<RwLock<ApiServer>>;

/// Create a new shared API server
pub fn create_shared_server(config: ApiServerConfig) -> SharedApiServer {
    Arc::new(RwLock::new(ApiServer::new(config)))
}
