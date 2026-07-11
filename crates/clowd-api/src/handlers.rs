//! HTTP handlers for every supported endpoint family.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    extract::{Path, State},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Json, Response,
    },
};
use futures::stream::{self, StreamExt};
use tokio_stream::wrappers::ReceiverStream;

use crate::provider::InferenceProvider;
use crate::types::*;

fn current_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn generate_id() -> String {
    format!("chatcmpl-{}", &uuid::Uuid::new_v4().to_string()[..8])
}

// ----- Discovery -----

pub async fn health() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "ok",
        "service": "clowd-api"
    }))
}

pub async fn root() -> impl IntoResponse {
    Json(serde_json::json!({
        "name": "Clowd API Server",
        "version": env!("CARGO_PKG_VERSION"),
        "endpoints": {
            "openai": {
                "chat": "/v1/chat/completions",
                "completions": "/v1/completions",
                "models": "/v1/models",
                "embeddings": "/v1/embeddings"
            },
            "anthropic": { "messages": "/v1/messages" },
            "ollama": {
                "tags": "/api/tags",
                "chat": "/api/chat",
                "generate": "/api/generate"
            }
        }
    }))
}

// ----- OpenAI: Models -----

pub async fn list_models(State(provider): State<Arc<dyn InferenceProvider>>) -> impl IntoResponse {
    let now = current_timestamp();
    let ids = provider.list_models().await;
    let data: Vec<ModelInfo> = ids
        .into_iter()
        .map(|id| ModelInfo {
            id,
            object: "model".into(),
            created: now,
            owned_by: "clowd".into(),
        })
        .collect();

    Json(ModelsResponse {
        object: "list".into(),
        data,
    })
}

pub async fn get_model(
    State(_provider): State<Arc<dyn InferenceProvider>>,
    Path(model_id): Path<String>,
) -> impl IntoResponse {
    Json(ModelInfo {
        id: model_id,
        object: "model".into(),
        created: current_timestamp(),
        owned_by: "clowd".into(),
    })
}

// ----- OpenAI: Chat completions -----

pub async fn chat_completions(
    State(provider): State<Arc<dyn InferenceProvider>>,
    Json(request): Json<ChatCompletionRequest>,
) -> Response {
    if !provider.is_chat_ready().await {
        return ApiError::model_not_loaded().into_response();
    }

    let model_name = provider
        .loaded_model()
        .await
        .unwrap_or_else(|| "clowd".to_string());

    let prompt = build_chat_prompt(&request.messages);

    if request.stream {
        match provider.generate_streaming(&prompt, request.max_tokens as usize).await {
            Ok(receiver) => streaming_chat_response(receiver, model_name).into_response(),
            Err(e) => ApiError::internal(e.to_string()).into_response(),
        }
    } else {
        match provider.generate(&prompt, request.max_tokens as usize).await {
            Ok(content) => Json(ChatCompletionResponse {
                id: generate_id(),
                object: "chat.completion".into(),
                created: current_timestamp(),
                model: model_name,
                choices: vec![ChatChoice {
                    index: 0,
                    message: ChatMessage {
                        role: "assistant".into(),
                        content,
                    },
                    finish_reason: Some("stop".into()),
                }],
                usage: Usage {
                    prompt_tokens: 0,
                    completion_tokens: 0,
                    total_tokens: 0,
                },
            })
            .into_response(),
            Err(e) => ApiError::internal(e.to_string()).into_response(),
        }
    }
}

fn streaming_chat_response(
    receiver: tokio::sync::mpsc::Receiver<String>,
    model: String,
) -> Sse<impl futures::Stream<Item = Result<Event, Infallible>>> {
    let id = generate_id();
    let created = current_timestamp();
    let id_role = id.clone();
    let id_finish = id.clone();
    let model_role = model.clone();
    let model_finish = model.clone();

    // Leading: role delta
    let role_chunk = stream::once(async move {
        let chunk = ChatCompletionChunk {
            id: id_role,
            object: "chat.completion.chunk".into(),
            created,
            model: model_role,
            choices: vec![ChatChoiceDelta {
                index: 0,
                delta: DeltaContent {
                    role: Some("assistant".into()),
                    content: None,
                },
                finish_reason: None,
            }],
        };
        Ok::<_, Infallible>(Event::default().data(serde_json::to_string(&chunk).unwrap_or_default()))
    });

    // Content tokens
    let token_stream = ReceiverStream::new(receiver).map(move |token| {
        let chunk = ChatCompletionChunk {
            id: id.clone(),
            object: "chat.completion.chunk".into(),
            created,
            model: model.clone(),
            choices: vec![ChatChoiceDelta {
                index: 0,
                delta: DeltaContent {
                    role: None,
                    content: Some(token),
                },
                finish_reason: None,
            }],
        };
        Ok::<_, Infallible>(Event::default().data(serde_json::to_string(&chunk).unwrap_or_default()))
    });

    // Trailing: finish_reason chunk, then [DONE] marker
    let finish_chunk = stream::once(async move {
        let chunk = ChatCompletionChunk {
            id: id_finish,
            object: "chat.completion.chunk".into(),
            created,
            model: model_finish,
            choices: vec![ChatChoiceDelta {
                index: 0,
                delta: DeltaContent::default(),
                finish_reason: Some("stop".into()),
            }],
        };
        Ok::<_, Infallible>(Event::default().data(serde_json::to_string(&chunk).unwrap_or_default()))
    });
    let done_marker = stream::once(async move {
        Ok::<_, Infallible>(Event::default().data("[DONE]"))
    });

    Sse::new(role_chunk.chain(token_stream).chain(finish_chunk).chain(done_marker))
        .keep_alive(KeepAlive::default())
}

// ----- OpenAI: Text completions -----

pub async fn completions(
    State(provider): State<Arc<dyn InferenceProvider>>,
    Json(request): Json<CompletionRequest>,
) -> Response {
    if !provider.is_chat_ready().await {
        return ApiError::model_not_loaded().into_response();
    }
    let model_name = provider.loaded_model().await.unwrap_or_else(|| "clowd".into());
    match provider.generate(&request.prompt, request.max_tokens as usize).await {
        Ok(text) => Json(CompletionResponse {
            id: generate_id(),
            object: "text_completion".into(),
            created: current_timestamp(),
            model: model_name,
            choices: vec![CompletionChoice {
                text,
                index: 0,
                finish_reason: Some("stop".into()),
            }],
            usage: Usage { prompt_tokens: 0, completion_tokens: 0, total_tokens: 0 },
        })
        .into_response(),
        Err(e) => ApiError::internal(e.to_string()).into_response(),
    }
}

// ----- OpenAI: Embeddings -----

pub async fn embeddings(
    State(provider): State<Arc<dyn InferenceProvider>>,
    Json(request): Json<EmbeddingRequest>,
) -> Response {
    if !provider.is_embedding_ready().await {
        return ApiError::new("Embedding model not loaded", "model_error").into_response();
    }
    let texts = match request.input {
        EmbeddingInput::Single(s) => vec![s],
        EmbeddingInput::Multiple(v) => v,
    };
    let mut data = Vec::with_capacity(texts.len());
    for (i, text) in texts.iter().enumerate() {
        match provider.embed(text).await {
            Ok(embedding) => data.push(EmbeddingData {
                object: "embedding".into(),
                embedding,
                index: i,
            }),
            Err(e) => return ApiError::internal(format!("Embedding failed: {}", e)).into_response(),
        }
    }
    Json(EmbeddingResponse {
        object: "list".into(),
        data,
        model: "clowd-embed".into(),
        usage: EmbeddingUsage { prompt_tokens: 0, total_tokens: 0 },
    })
    .into_response()
}

// ----- Anthropic: Messages -----

pub async fn anthropic_messages(
    State(provider): State<Arc<dyn InferenceProvider>>,
    Json(request): Json<AnthropicMessagesRequest>,
) -> Response {
    if !provider.is_chat_ready().await {
        return ApiError::model_not_loaded().into_response();
    }
    let model_name = provider.loaded_model().await.unwrap_or_else(|| "clowd".into());

    let mut prompt = String::new();
    if let Some(system) = &request.system {
        prompt.push_str(&format!("System: {}\n\n", system));
    }
    for msg in &request.messages {
        prompt.push_str(&format!("{}: {}\n", msg.role, msg.content));
    }
    prompt.push_str("assistant: ");

    match provider.generate(&prompt, request.max_tokens as usize).await {
        Ok(text) => Json(AnthropicMessagesResponse {
            id: format!("msg_{}", &uuid::Uuid::new_v4().to_string()[..8]),
            response_type: "message".into(),
            role: "assistant".into(),
            content: vec![AnthropicContentBlock {
                block_type: "text".into(),
                text,
            }],
            model: model_name,
            stop_reason: Some("end_turn".into()),
            usage: AnthropicUsage { input_tokens: 0, output_tokens: 0 },
        })
        .into_response(),
        Err(e) => ApiError::internal(e.to_string()).into_response(),
    }
}

// ----- Ollama -----

pub async fn ollama_tags(State(provider): State<Arc<dyn InferenceProvider>>) -> impl IntoResponse {
    let models: Vec<OllamaModelInfo> = provider
        .list_models()
        .await
        .into_iter()
        .map(|name| OllamaModelInfo {
            name,
            modified_at: chrono::Utc::now().to_rfc3339(),
            size: 0,
        })
        .collect();
    Json(OllamaTagsResponse { models })
}

pub async fn ollama_chat(
    State(provider): State<Arc<dyn InferenceProvider>>,
    Json(request): Json<OllamaChatRequest>,
) -> Response {
    if !provider.is_chat_ready().await {
        return ApiError::model_not_loaded().into_response();
    }
    let model_name = provider.loaded_model().await.unwrap_or_else(|| "clowd".into());
    let prompt = request
        .messages
        .iter()
        .map(|m| format!("{}: {}", m.role, m.content))
        .collect::<Vec<_>>()
        .join("\n")
        + "\nassistant: ";
    match provider.generate(&prompt, 2048).await {
        Ok(content) => Json(OllamaChatResponse {
            model: model_name,
            created_at: chrono::Utc::now().to_rfc3339(),
            message: OllamaMessage {
                role: "assistant".into(),
                content,
            },
            done: true,
        })
        .into_response(),
        Err(e) => ApiError::internal(e.to_string()).into_response(),
    }
}

pub async fn ollama_generate(
    State(provider): State<Arc<dyn InferenceProvider>>,
    Json(request): Json<OllamaGenerateRequest>,
) -> Response {
    if !provider.is_chat_ready().await {
        return ApiError::model_not_loaded().into_response();
    }
    let model_name = provider.loaded_model().await.unwrap_or_else(|| "clowd".into());
    match provider.generate(&request.prompt, 2048).await {
        Ok(response_text) => Json(OllamaGenerateResponse {
            model: model_name,
            created_at: chrono::Utc::now().to_rfc3339(),
            response: response_text,
            done: true,
        })
        .into_response(),
        Err(e) => ApiError::internal(e.to_string()).into_response(),
    }
}

// ----- Helpers -----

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
