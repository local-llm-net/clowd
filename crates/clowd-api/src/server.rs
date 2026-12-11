//! HTTP server lifecycle.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::{
    http::{HeaderValue, Method},
    middleware,
    routing::{get, post},
    Router,
};
use tokio::sync::{oneshot, RwLock};
use tower_http::cors::{AllowOrigin, Any, CorsLayer};
use tracing::{error, info};

use crate::auth::{require_auth, AuthState};
use crate::config::ApiServerConfig;
use crate::handlers;
use crate::provider::InferenceProvider;

#[derive(Debug, thiserror::Error)]
pub enum ApiServerError {
    #[error("invalid address: {0}")]
    InvalidAddress(String),
    #[error("failed to bind: {0}")]
    BindFailed(String),
    #[error("server already running")]
    AlreadyRunning,
    #[error("server not running")]
    NotRunning,
    #[error("refusing to listen on {0} without an auth token; set one in Settings -> API or use 127.0.0.1")]
    InsecureBind(String),
}

pub struct ApiServer {
    config: ApiServerConfig,
    shutdown_tx: Option<oneshot::Sender<()>>,
    handle: Option<tokio::task::JoinHandle<()>>,
}

impl ApiServer {
    pub fn new(config: ApiServerConfig) -> Self {
        Self {
            config,
            shutdown_tx: None,
            handle: None,
        }
    }

    pub async fn start(
        &mut self,
        provider: Arc<dyn InferenceProvider>,
    ) -> Result<(), ApiServerError> {
        if self.is_running() {
            return Err(ApiServerError::AlreadyRunning);
        }

        if !self.config.is_loopback() && self.config.api_key.is_none() {
            return Err(ApiServerError::InsecureBind(self.config.host.clone()));
        }

        let (shutdown_tx, shutdown_rx) = oneshot::channel();
        let router = self.build_router(provider);

        let addr: SocketAddr = format!("{}:{}", self.config.host, self.config.port)
            .parse()
            .map_err(|e| ApiServerError::InvalidAddress(format!("{}", e)))?;

        let listener = tokio::net::TcpListener::bind(addr).await.map_err(|e| {
            if e.kind() == std::io::ErrorKind::AddrInUse {
                ApiServerError::BindFailed(format!(
                    "port {} is already in use (another Clowd or server?); pick another port in Settings -> API",
                    self.config.port
                ))
            } else {
                ApiServerError::BindFailed(e.to_string())
            }
        })?;

        info!(
            "API server starting on http://{}:{}",
            self.config.host, self.config.port
        );
        info!("  OpenAI endpoint: {}", self.config.openai_endpoint());
        if self.config.api_key.is_some() {
            info!("  Bearer-token auth: enabled");
        }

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

    pub async fn stop(&mut self) -> Result<(), ApiServerError> {
        if !self.is_running() {
            return Err(ApiServerError::NotRunning);
        }
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.handle.take() {
            if let Err(e) = handle.await {
                error!("error waiting for server shutdown: {}", e);
            }
        }
        info!("API server stopped");
        Ok(())
    }

    pub fn is_running(&self) -> bool {
        self.handle
            .as_ref()
            .map(|h| !h.is_finished())
            .unwrap_or(false)
    }

    pub fn endpoint(&self) -> Option<String> {
        self.is_running().then(|| self.config.endpoint())
    }
    pub fn openai_endpoint(&self) -> Option<String> {
        self.is_running().then(|| self.config.openai_endpoint())
    }
    pub fn anthropic_endpoint(&self) -> Option<String> {
        self.is_running().then(|| self.config.anthropic_endpoint())
    }
    pub fn config(&self) -> &ApiServerConfig {
        &self.config
    }
    pub fn set_config(&mut self, config: ApiServerConfig) {
        self.config = config;
    }

    fn build_router(&self, provider: Arc<dyn InferenceProvider>) -> Router {
        let cors = build_cors(&self.config);

        let protected = Router::new()
            .route("/v1/chat/completions", post(handlers::chat_completions))
            .route("/v1/completions", post(handlers::completions))
            .route("/v1/models", get(handlers::list_models))
            .route("/v1/models/:model", get(handlers::get_model))
            .route("/v1/embeddings", post(handlers::embeddings))
            .route("/v1/messages", post(handlers::anthropic_messages))
            .route("/api/tags", get(handlers::ollama_tags))
            .route("/api/chat", post(handlers::ollama_chat))
            .route("/api/generate", post(handlers::ollama_generate))
            .with_state(provider.clone())
            .layer(middleware::from_fn_with_state(
                AuthState {
                    api_key: self.config.api_key.clone(),
                },
                require_auth,
            ));

        let public = Router::new()
            .route("/health", get(handlers::health))
            .route("/", get(handlers::root));

        Router::new()
            .merge(public)
            .merge(protected)
            .with_state(provider)
            .layer(cors)
    }
}

fn build_cors(config: &ApiServerConfig) -> CorsLayer {
    if config.cors_is_permissive() {
        return CorsLayer::new()
            .allow_methods(Any)
            .allow_headers(Any)
            .allow_origin(Any);
    }
    let matcher = config.clone();
    CorsLayer::new()
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers(Any)
        .allow_origin(AllowOrigin::predicate(move |origin: &HeaderValue, _| {
            origin
                .to_str()
                .map(|o| matcher.origin_allowed(o))
                .unwrap_or(false)
        }))
}

impl Default for ApiServer {
    fn default() -> Self {
        Self::new(ApiServerConfig::default())
    }
}

pub type SharedApiServer = Arc<RwLock<ApiServer>>;
