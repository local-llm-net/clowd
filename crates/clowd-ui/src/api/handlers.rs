//! API Endpoint Handlers
//!
//! Implements OpenAI, Anthropic, and Ollama compatible API handlers.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    Json,
};
use futures::stream::{self, Stream};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tokio_stream::StreamExt;
use tracing::{error, info};

use crate::state::AppState;

// ============================================================================
// Common Types
// ============================================================================

/// API Error Response
#[derive(Debug, Serialize)]
pub struct ApiError {
    pub error: ApiErrorDetail,
}

#[derive(Debug, Serialize)]
pub struct ApiErrorDetail {
    pub message: String,
    #[serde(rename = "type")]
    pub error_type: String,
    pub code: Option<String>,
}

impl ApiError {
    pub fn new(message: impl Into<String>, error_type: impl Into<String>) -> Self {
        Self {
            error: ApiErrorDetail {
                message: message.into(),
                error_type: error_type.into(),
                code: None,
            },
        }
    }

    pub fn model_not_loaded() -> Self {
        Self::new("No model loaded. Please load a model first.", "model_error")
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(message, "internal_error")
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(self)).into_response()
    }
}

// ============================================================================
// OpenAI Compatible Types
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct ChatCompletionRequest {
    pub model: Option<String>,
    pub messages: Vec<ChatMessage>,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
    #[serde(default = "default_temperature")]
    pub temperature: f32,
    pub top_p: Option<f32>,
    #[serde(default)]
    pub stream: bool,
    pub stop: Option<Vec<String>>,
}

fn default_max_tokens() -> u32 {
    2048
}

fn default_temperature() -> f32 {
    0.7
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Serialize)]
pub struct ChatCompletionResponse {
    pub id: String,
    pub object: String,
    pub created: u64,
    pub model: String,
    pub choices: Vec<ChatChoice>,
    pub usage: Usage,
}

#[derive(Debug, Serialize)]
pub struct ChatChoice {
    pub index: u32,
    pub message: ChatMessage,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ChatCompletionChunk {
    pub id: String,
    pub object: String,
    pub created: u64,
    pub model: String,
    pub choices: Vec<ChatChoiceDelta>,
}

#[derive(Debug, Serialize)]
pub struct ChatChoiceDelta {
    pub index: u32,
    pub delta: DeltaContent,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct DeltaContent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

#[derive(Debug, Serialize)]
pub struct ModelsResponse {
    pub object: String,
    pub data: Vec<ModelInfo>,
}

#[derive(Debug, Serialize)]
pub struct ModelInfo {
    pub id: String,
    pub object: String,
    pub created: u64,
    pub owned_by: String,
}

#[derive(Debug, Deserialize)]
pub struct CompletionRequest {
    pub model: Option<String>,
    pub prompt: String,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
    #[serde(default = "default_temperature")]
    pub temperature: f32,
    #[serde(default)]
    pub stream: bool,
}

#[derive(Debug, Serialize)]
pub struct CompletionResponse {
    pub id: String,
    pub object: String,
    pub created: u64,
    pub model: String,
    pub choices: Vec<CompletionChoice>,
    pub usage: Usage,
}

#[derive(Debug, Serialize)]
pub struct CompletionChoice {
    pub text: String,
    pub index: u32,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct EmbeddingRequest {
    pub model: Option<String>,
    pub input: EmbeddingInput,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum EmbeddingInput {
    Single(String),
    Multiple(Vec<String>),
}

#[derive(Debug, Serialize)]
pub struct EmbeddingResponse {
    pub object: String,
    pub data: Vec<EmbeddingData>,
    pub model: String,
    pub usage: EmbeddingUsage,
}

#[derive(Debug, Serialize)]
pub struct EmbeddingData {
    pub object: String,
    pub embedding: Vec<f32>,
    pub index: usize,
}

#[derive(Debug, Serialize)]
pub struct EmbeddingUsage {
    pub prompt_tokens: u32,
    pub total_tokens: u32,
}

// ============================================================================
// Anthropic Compatible Types
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct AnthropicMessagesRequest {
    pub model: Option<String>,
    pub messages: Vec<AnthropicMessage>,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
    pub system: Option<String>,
    #[serde(default)]
    pub stream: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnthropicMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Serialize)]
pub struct AnthropicMessagesResponse {
    pub id: String,
    #[serde(rename = "type")]
    pub response_type: String,
    pub role: String,
    pub content: Vec<AnthropicContentBlock>,
    pub model: String,
    pub stop_reason: Option<String>,
    pub usage: AnthropicUsage,
}

#[derive(Debug, Serialize)]
pub struct AnthropicContentBlock {
    #[serde(rename = "type")]
    pub block_type: String,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct AnthropicUsage {
    pub input_tokens: u32,
    pub output_tokens: u32,
}

// ============================================================================
// Ollama Compatible Types
// ============================================================================

#[derive(Debug, Serialize)]
pub struct OllamaTagsResponse {
    pub models: Vec<OllamaModelInfo>,
}

#[derive(Debug, Serialize)]
pub struct OllamaModelInfo {
    pub name: String,
    pub modified_at: String,
    pub size: u64,
}

#[derive(Debug, Deserialize)]
pub struct OllamaChatRequest {
    pub model: Option<String>,
    pub messages: Vec<OllamaMessage>,
    #[serde(default)]
    pub stream: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Serialize)]
pub struct OllamaChatResponse {
    pub model: String,
    pub created_at: String,
    pub message: OllamaMessage,
    pub done: bool,
}

#[derive(Debug, Deserialize)]
pub struct OllamaGenerateRequest {
    pub model: Option<String>,
    pub prompt: String,
    #[serde(default)]
    pub stream: bool,
}

#[derive(Debug, Serialize)]
pub struct OllamaGenerateResponse {
    pub model: String,
    pub created_at: String,
    pub response: String,
    pub done: bool,
}

// ============================================================================
// Handler Implementations
// ============================================================================

fn current_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn generate_id() -> String {
    format!("chatcmpl-{}", uuid::Uuid::new_v4().to_string()[..8].to_string())
}

/// Health check endpoint
pub async fn health() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "ok",
        "service": "clowd-api"
    }))
}

/// Root endpoint with API info
pub async fn root() -> impl IntoResponse {
    Json(serde_json::json!({
        "name": "Clowd API Server",
        "version": "1.0.0",
        "endpoints": {
            "openai": {
                "chat": "/v1/chat/completions",
                "completions": "/v1/completions",
                "models": "/v1/models",
                "embeddings": "/v1/embeddings"
            },
            "anthropic": {
                "messages": "/v1/messages"
            },
            "ollama": {
                "tags": "/api/tags",
                "chat": "/api/chat",
                "generate": "/api/generate"
            }
        }
    }))
}

/// OpenAI: List models
pub async fn list_models(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let loaded_name = state
        .loaded_model_name
        .read()
        .await
        .clone()
        .unwrap_or_else(|| "clowd".to_string());

    let models = vec![ModelInfo {
        id: loaded_name.clone(),
        object: "model".to_string(),
        created: current_timestamp(),
        owned_by: "clowd".to_string(),
    }];

    Json(ModelsResponse {
        object: "list".to_string(),
        data: models,
    })
}

/// OpenAI: Get specific model
pub async fn get_model(
    State(state): State<Arc<AppState>>,
    Path(model_id): Path<String>,
) -> impl IntoResponse {
    let loaded_name = state
        .loaded_model_name
        .read()
        .await
        .clone()
        .unwrap_or_else(|| "clowd".to_string());

    Json(ModelInfo {
        id: model_id,
        object: "model".to_string(),
        created: current_timestamp(),
        owned_by: "clowd".to_string(),
    })
}

/// OpenAI: Chat completions
pub async fn chat_completions(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ChatCompletionRequest>,
) -> Response {
    // Check if model is loaded
    if !*state.model_loaded.read().await {
        return ApiError::model_not_loaded().into_response();
    }

    let model_name = state
        .loaded_model_name
        .read()
        .await
        .clone()
        .unwrap_or_else(|| "clowd".to_string());

    // Build prompt from messages
    let prompt = build_chat_prompt(&request.messages);

    if request.stream {
        // Streaming response
        match generate_streaming(state, prompt, request.max_tokens as usize).await {
            Ok(receiver) => {
                let id = generate_id();
                let created = current_timestamp();

                let stream = ReceiverStream::new(receiver).map(move |token| {
                    let chunk = ChatCompletionChunk {
                        id: id.clone(),
                        object: "chat.completion.chunk".to_string(),
                        created,
                        model: model_name.clone(),
                        choices: vec![ChatChoiceDelta {
                            index: 0,
                            delta: DeltaContent {
                                role: None,
                                content: Some(token),
                            },
                            finish_reason: None,
                        }],
                    };
                    let data = serde_json::to_string(&chunk).unwrap_or_default();
                    Ok::<_, Infallible>(Event::default().data(data))
                });

                // Add final chunk
                let final_chunk = stream::once(async move {
                    Ok::<_, Infallible>(Event::default().data("[DONE]"))
                });

                let combined = stream.chain(final_chunk);

                Sse::new(combined)
                    .keep_alive(KeepAlive::default())
                    .into_response()
            }
            Err(e) => ApiError::internal(e).into_response(),
        }
    } else {
        // Non-streaming response
        match generate_text(state, prompt, request.max_tokens as usize).await {
            Ok(content) => {
                let response = ChatCompletionResponse {
                    id: generate_id(),
                    object: "chat.completion".to_string(),
                    created: current_timestamp(),
                    model: model_name,
                    choices: vec![ChatChoice {
                        index: 0,
                        message: ChatMessage {
                            role: "assistant".to_string(),
                            content,
                        },
                        finish_reason: Some("stop".to_string()),
                    }],
                    usage: Usage {
                        prompt_tokens: 0,
                        completion_tokens: 0,
                        total_tokens: 0,
                    },
                };
                Json(response).into_response()
            }
            Err(e) => ApiError::internal(e).into_response(),
        }
    }
}

/// OpenAI: Text completions
pub async fn completions(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CompletionRequest>,
) -> Response {
    if !*state.model_loaded.read().await {
        return ApiError::model_not_loaded().into_response();
    }

    let model_name = state
        .loaded_model_name
        .read()
        .await
        .clone()
        .unwrap_or_else(|| "clowd".to_string());

    match generate_text(state, request.prompt, request.max_tokens as usize).await {
        Ok(text) => {
            let response = CompletionResponse {
                id: generate_id(),
                object: "text_completion".to_string(),
                created: current_timestamp(),
                model: model_name,
                choices: vec![CompletionChoice {
                    text,
                    index: 0,
                    finish_reason: Some("stop".to_string()),
                }],
                usage: Usage {
                    prompt_tokens: 0,
                    completion_tokens: 0,
                    total_tokens: 0,
                },
            };
            Json(response).into_response()
        }
        Err(e) => ApiError::internal(e).into_response(),
    }
}

/// OpenAI: Embeddings
pub async fn embeddings(
    State(state): State<Arc<AppState>>,
    Json(request): Json<EmbeddingRequest>,
) -> Response {
    let texts = match request.input {
        EmbeddingInput::Single(s) => vec![s],
        EmbeddingInput::Multiple(v) => v,
    };

    let embedding_engine = state.embedding_engine.read().await;
    if !embedding_engine.is_initialized() {
        return ApiError::new("Embedding model not loaded", "model_error").into_response();
    }

    let mut data = Vec::new();
    for (i, text) in texts.iter().enumerate() {
        match embedding_engine.embed(text).await {
            Ok(embedding) => {
                data.push(EmbeddingData {
                    object: "embedding".to_string(),
                    embedding,
                    index: i,
                });
            }
            Err(e) => {
                return ApiError::internal(format!("Embedding failed: {}", e)).into_response();
            }
        }
    }

    Json(EmbeddingResponse {
        object: "list".to_string(),
        data,
        model: "clowd-embed".to_string(),
        usage: EmbeddingUsage {
            prompt_tokens: 0,
            total_tokens: 0,
        },
    })
    .into_response()
}

/// Anthropic: Messages API
pub async fn anthropic_messages(
    State(state): State<Arc<AppState>>,
    Json(request): Json<AnthropicMessagesRequest>,
) -> Response {
    if !*state.model_loaded.read().await {
        return ApiError::model_not_loaded().into_response();
    }

    let model_name = state
        .loaded_model_name
        .read()
        .await
        .clone()
        .unwrap_or_else(|| "clowd".to_string());

    // Build prompt from messages
    let mut prompt = String::new();
    if let Some(system) = &request.system {
        prompt.push_str(&format!("System: {}\n\n", system));
    }
    for msg in &request.messages {
        prompt.push_str(&format!("{}: {}\n", msg.role, msg.content));
    }
    prompt.push_str("assistant: ");

    match generate_text(state, prompt, request.max_tokens as usize).await {
        Ok(text) => {
            let response = AnthropicMessagesResponse {
                id: format!("msg_{}", uuid::Uuid::new_v4().to_string()[..8].to_string()),
                response_type: "message".to_string(),
                role: "assistant".to_string(),
                content: vec![AnthropicContentBlock {
                    block_type: "text".to_string(),
                    text,
                }],
                model: model_name,
                stop_reason: Some("end_turn".to_string()),
                usage: AnthropicUsage {
                    input_tokens: 0,
                    output_tokens: 0,
                },
            };
            Json(response).into_response()
        }
        Err(e) => ApiError::internal(e).into_response(),
    }
}

/// Ollama: List tags (models)
pub async fn ollama_tags(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let loaded_name = state
        .loaded_model_name
        .read()
        .await
        .clone()
        .unwrap_or_else(|| "clowd".to_string());

    let models = vec![OllamaModelInfo {
        name: loaded_name,
        modified_at: chrono::Utc::now().to_rfc3339(),
        size: 0,
    }];

    Json(OllamaTagsResponse { models })
}

/// Ollama: Chat
pub async fn ollama_chat(
    State(state): State<Arc<AppState>>,
    Json(request): Json<OllamaChatRequest>,
) -> Response {
    if !*state.model_loaded.read().await {
        return ApiError::model_not_loaded().into_response();
    }

    let model_name = state
        .loaded_model_name
        .read()
        .await
        .clone()
        .unwrap_or_else(|| "clowd".to_string());

    // Build prompt
    let prompt = request
        .messages
        .iter()
        .map(|m| format!("{}: {}", m.role, m.content))
        .collect::<Vec<_>>()
        .join("\n")
        + "\nassistant: ";

    match generate_text(state, prompt, 2048).await {
        Ok(content) => {
            let response = OllamaChatResponse {
                model: model_name,
                created_at: chrono::Utc::now().to_rfc3339(),
                message: OllamaMessage {
                    role: "assistant".to_string(),
                    content,
                },
                done: true,
            };
            Json(response).into_response()
        }
        Err(e) => ApiError::internal(e).into_response(),
    }
}

/// Ollama: Generate
pub async fn ollama_generate(
    State(state): State<Arc<AppState>>,
    Json(request): Json<OllamaGenerateRequest>,
) -> Response {
    if !*state.model_loaded.read().await {
        return ApiError::model_not_loaded().into_response();
    }

    let model_name = state
        .loaded_model_name
        .read()
        .await
        .clone()
        .unwrap_or_else(|| "clowd".to_string());

    match generate_text(state, request.prompt, 2048).await {
        Ok(response_text) => {
            let response = OllamaGenerateResponse {
                model: model_name,
                created_at: chrono::Utc::now().to_rfc3339(),
                response: response_text,
                done: true,
            };
            Json(response).into_response()
        }
        Err(e) => ApiError::internal(e).into_response(),
    }
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Build a chat prompt from messages
fn build_chat_prompt(messages: &[ChatMessage]) -> String {
    let mut prompt = String::new();
    for msg in messages {
        match msg.role.as_str() {
            "system" => prompt.push_str(&format!("System: {}\n\n", msg.content)),
            "user" => prompt.push_str(&format!("User: {}\n\n", msg.content)),
            "assistant" => prompt.push_str(&format!("Assistant: {}\n\n", msg.content)),
            _ => prompt.push_str(&format!("{}: {}\n\n", msg.role, msg.content)),
        }
    }
    prompt.push_str("Assistant: ");
    prompt
}

/// Generate text using the inference engine
async fn generate_text(
    state: Arc<AppState>,
    prompt: String,
    max_tokens: usize,
) -> Result<String, String> {
    let engine = state.engine.read().await;
    engine
        .generate(&prompt, max_tokens)
        .await
        .map_err(|e| e.to_string())
}

/// Generate text with streaming
async fn generate_streaming(
    state: Arc<AppState>,
    prompt: String,
    max_tokens: usize,
) -> Result<mpsc::Receiver<String>, String> {
    let engine = state.engine.read().await;

    // Use the streaming generation if available
    match engine.generate_chat_streaming(&prompt, max_tokens).await {
        Ok(receiver) => {
            // Convert ChatToken to String
            let (tx, rx) = mpsc::channel(32);
            tokio::spawn(async move {
                let mut stream = ReceiverStream::new(receiver);
                while let Some(token) = stream.next().await {
                    if token.is_done {
                        break;
                    }
                    if tx.send(token.text).await.is_err() {
                        break;
                    }
                }
            });
            Ok(rx)
        }
        Err(e) => Err(e.to_string()),
    }
}
