//! HTTP server lifecycle.

use std::sync::Arc;

use axum::{
    http::{HeaderValue, Method},
    middleware,
    routing::{get, post},
    Router,
};
use tokio::sync::{watch, RwLock};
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
    shutdown_tx: Option<watch::Sender<bool>>,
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

        let router = self.build_router(provider);

        // Bind every address up front so a failure leaves nothing listening.
        let mut listeners = Vec::new();
        for host in self.config.bind_hosts() {
            listeners.push(bind(&host, self.config.port).await?);
        }

        for l in &listeners {
            if let Ok(addr) = l.local_addr() {
                info!("API server listening on http://{}", addr);
            }
        }
        info!("  OpenAI endpoint: {}", self.config.openai_endpoint());
        if self.config.api_key.is_some() {
            info!("  Bearer-token auth: enabled");
        }

        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let servers = listeners.into_iter().map(|listener| {
            let router = router.clone();
            let mut rx = shutdown_rx.clone();
            async move {
                axum::serve(listener, router)
                    .with_graceful_shutdown(async move {
                        let _ = rx.wait_for(|stop| *stop).await;
                    })
                    .await
                    .ok();
            }
        });
        let all = futures::future::join_all(servers);
        let handle = tokio::spawn(async move {
            all.await;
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
            let _ = tx.send(true);
        }
        if let Some(mut handle) = self.handle.take() {
            // Graceful shutdown waits for in-flight requests (a long SSE
            // stream included); don't let one hold up a restart forever.
            match tokio::time::timeout(std::time::Duration::from_secs(5), &mut handle).await {
                Ok(Err(e)) => error!("error waiting for server shutdown: {}", e),
                Ok(Ok(())) => {}
                Err(_) => {
                    handle.abort();
                    let _ = handle.await;
                }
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

        let mut protected = Router::new();
        if self
            .config
            .api_key
            .as_ref()
            .is_some_and(|key| !key.is_empty())
        {
            protected = protected.route(
                "/v1/companion",
                post(handlers::companion)
                    .layer(axum::extract::DefaultBodyLimit::max(6 * 1024 * 1024)),
            );
        }
        let protected = protected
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

/// Bind `host:port`. `host` may be an IPv4/IPv6 literal or a name such as
/// `localhost`.
async fn bind(host: &str, port: u16) -> Result<tokio::net::TcpListener, ApiServerError> {
    let result = match host.parse::<std::net::IpAddr>() {
        Ok(ip) => tokio::net::TcpListener::bind((ip, port)).await,
        Err(_)
            if host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') =>
        {
            tokio::net::TcpListener::bind((host, port)).await
        }
        Err(_) => return Err(ApiServerError::InvalidAddress(host.to_string())),
    };
    result.map_err(|e| match e.kind() {
        std::io::ErrorKind::AddrInUse => ApiServerError::BindFailed(format!(
            "port {} is already in use on {} (another Clowd or server?); pick another port in Settings -> API",
            port, host
        )),
        std::io::ErrorKind::AddrNotAvailable => ApiServerError::BindFailed(format!(
            "address {} is not available on this machine (network down or changed?)",
            host
        )),
        _ => ApiServerError::BindFailed(format!("{}:{}: {}", host, port, e)),
    })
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{GenerationParams, GenerationStream, Message, ProviderResult};
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    struct NoModel;

    #[async_trait::async_trait]
    impl InferenceProvider for NoModel {
        async fn loaded_model(&self) -> Option<String> {
            None
        }
        async fn is_chat_ready(&self) -> bool {
            false
        }
        async fn is_embedding_ready(&self) -> bool {
            false
        }
        async fn list_models(&self) -> Vec<String> {
            vec!["clowd".into()]
        }
        async fn chat(
            &self,
            _: Vec<Message>,
            _: GenerationParams,
        ) -> ProviderResult<GenerationStream> {
            Err(crate::ProviderError::NoModelLoaded)
        }
        async fn complete(
            &self,
            _: String,
            _: GenerationParams,
        ) -> ProviderResult<GenerationStream> {
            Err(crate::ProviderError::NoModelLoaded)
        }
        async fn embed(&self, _: &str) -> ProviderResult<Vec<f32>> {
            Err(crate::ProviderError::NoEmbeddingModel)
        }
    }

    async fn get(
        router: &Router,
        path: &str,
        token: Option<&str>,
    ) -> (StatusCode, serde_json::Value) {
        let mut req = Request::get(path);
        if let Some(t) = token {
            req = req.header("Authorization", format!("Bearer {}", t));
        }
        let res = router
            .clone()
            .oneshot(req.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), 1 << 20)
            .await
            .unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or_default())
    }

    #[tokio::test]
    async fn health_is_public_and_v1_needs_the_token() {
        let server = ApiServer::new(ApiServerConfig {
            api_key: Some("s3cret".into()),
            ..Default::default()
        });
        let router = server.build_router(Arc::new(NoModel));

        let (status, body) = get(&router, "/health", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["kind"], "clowd");
        assert_eq!(body["model_loaded"], false);

        let (status, body) = get(&router, "/v1/models", None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body["error"]["type"], "authentication_error");
        let (status, _) = get(&router, "/v1/models", Some("wrong")).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (status, body) = get(&router, "/v1/models", Some("s3cret")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["data"][0]["id"], "clowd");
    }

    #[tokio::test]
    async fn companion_requires_configured_auth() {
        for (key, token, expected) in [
            (None, "", StatusCode::NOT_FOUND),
            (Some("paired"), "bad", StatusCode::UNAUTHORIZED),
            (Some("paired"), "paired", StatusCode::BAD_REQUEST),
        ] {
            let router = ApiServer::new(ApiServerConfig {
                api_key: key.map(String::from),
                ..Default::default()
            })
            .build_router(Arc::new(NoModel));
            let req = Request::post("/v1/companion")
                .header("Authorization", format!("Bearer {token}"))
                .header("Content-Type", "application/json")
                .body(Body::from(r#"{"action":"vision","image":"!"}"#))
                .unwrap();
            assert_eq!(router.oneshot(req).await.unwrap().status(), expected);
        }
    }

    #[tokio::test]
    async fn refuses_exposed_bind_without_token() {
        let mut server = ApiServer::new(ApiServerConfig {
            host: "127.0.0.1".into(),
            extra_hosts: vec!["0.0.0.0".into()],
            port: 0,
            ..Default::default()
        });
        let err = server.start(Arc::new(NoModel)).await.unwrap_err();
        assert!(matches!(err, ApiServerError::InsecureBind(_)));
    }
}
