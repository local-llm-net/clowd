//! HTTP routes for the OpenAI-compatible API.

use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::info;

/// Application state shared across handlers.
pub struct AppState {
    /// App name/version.
    pub app_name: String,
}

/// Create the API router.
pub fn create_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/v1/models", get(list_models))
        .route("/v1/chat/completions", post(chat_completions))
        .route("/v1/embeddings", post(embeddings))
        .route("/health", get(health_check))
        .with_state(state)
}

/// Health check endpoint.
async fn health_check() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "ok"
    }))
}

/// List available models.
async fn list_models(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    info!("Listing models");

    Json(ModelsResponse {
        object: "list".to_string(),
        data: vec![ModelInfo {
            id: "local-model".to_string(),
            object: "model".to_string(),
            created: chrono::Utc::now().timestamp(),
            owned_by: state.app_name.clone(),
        }],
    })
}

/// Models response.
#[derive(Serialize)]
struct ModelsResponse {
    object: String,
    data: Vec<ModelInfo>,
}

/// Model information.
#[derive(Serialize)]
struct ModelInfo {
    id: String,
    object: String,
    created: i64,
    owned_by: String,
}

/// Chat completion request.
#[derive(Deserialize)]
struct ChatCompletionRequest {
    model: String,
    messages: Vec<ChatMessage>,
    #[serde(default)]
    max_tokens: Option<u32>,
    #[serde(default)]
    temperature: Option<f32>,
    #[serde(default)]
    stream: bool,
}

/// Chat message.
#[derive(Deserialize, Serialize)]
struct ChatMessage {
    role: String,
    content: String,
}

/// Chat completion response.
#[derive(Serialize)]
struct ChatCompletionResponse {
    id: String,
    object: String,
    created: i64,
    model: String,
    choices: Vec<ChatChoice>,
    usage: Usage,
}

/// A chat completion choice.
#[derive(Serialize)]
struct ChatChoice {
    index: u32,
    message: ChatMessage,
    finish_reason: String,
}

/// Token usage.
#[derive(Serialize)]
struct Usage {
    prompt_tokens: u32,
    completion_tokens: u32,
    total_tokens: u32,
}

/// Chat completions endpoint.
async fn chat_completions(
    State(_state): State<Arc<AppState>>,
    Json(request): Json<ChatCompletionRequest>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    info!(
        "Chat completion request: model={}, messages={}",
        request.model,
        request.messages.len()
    );

    if request.stream {
        // TODO: Implement streaming
        return Err((
            StatusCode::NOT_IMPLEMENTED,
            "Streaming not yet implemented".to_string(),
        ));
    }

    // TODO: Integrate with inference engine
    let response = ChatCompletionResponse {
        id: format!("chatcmpl-{}", uuid::Uuid::new_v4()),
        object: "chat.completion".to_string(),
        created: chrono::Utc::now().timestamp(),
        model: request.model,
        choices: vec![ChatChoice {
            index: 0,
            message: ChatMessage {
                role: "assistant".to_string(),
                content: "This is a placeholder response. The inference engine would generate the actual response.".to_string(),
            },
            finish_reason: "stop".to_string(),
        }],
        usage: Usage {
            prompt_tokens: 10,
            completion_tokens: 20,
            total_tokens: 30,
        },
    };

    Ok(Json(response))
}

/// Embeddings request.
#[derive(Deserialize)]
struct EmbeddingsRequest {
    model: String,
    input: EmbeddingInput,
}

/// Embedding input (string or array of strings).
#[derive(Deserialize)]
#[serde(untagged)]
enum EmbeddingInput {
    Single(String),
    Multiple(Vec<String>),
}

/// Embeddings response.
#[derive(Serialize)]
struct EmbeddingsResponse {
    object: String,
    data: Vec<EmbeddingData>,
    model: String,
    usage: EmbeddingUsage,
}

/// Embedding data.
#[derive(Serialize)]
struct EmbeddingData {
    object: String,
    embedding: Vec<f32>,
    index: u32,
}

/// Embedding usage.
#[derive(Serialize)]
struct EmbeddingUsage {
    prompt_tokens: u32,
    total_tokens: u32,
}

/// Embeddings endpoint.
async fn embeddings(
    State(_state): State<Arc<AppState>>,
    Json(request): Json<EmbeddingsRequest>,
) -> impl IntoResponse {
    info!("Embeddings request: model={}", request.model);

    let inputs = match request.input {
        EmbeddingInput::Single(s) => vec![s],
        EmbeddingInput::Multiple(v) => v,
    };

    // TODO: Integrate with embedding engine
    let data: Vec<EmbeddingData> = inputs
        .iter()
        .enumerate()
        .map(|(i, _)| EmbeddingData {
            object: "embedding".to_string(),
            embedding: vec![0.0; 384], // Placeholder
            index: i as u32,
        })
        .collect();

    Json(EmbeddingsResponse {
        object: "list".to_string(),
        data,
        model: request.model,
        usage: EmbeddingUsage {
            prompt_tokens: inputs.len() as u32 * 10,
            total_tokens: inputs.len() as u32 * 10,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    #[tokio::test]
    async fn test_health_check() {
        let state = Arc::new(AppState {
            app_name: "clowd-test".to_string(),
        });
        let app = create_router(state);

        let response = app
            .oneshot(Request::builder().uri("/health").body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }
}
