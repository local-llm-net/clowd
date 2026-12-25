//! HTTP handlers for every supported endpoint family.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    body::Body,
    extract::{Path, State},
    http::header,
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Json, Response,
    },
};
use futures::stream::{self, Stream, StreamExt};
use tokio_stream::wrappers::ReceiverStream;

use crate::provider::{
    collect_stream, GenerationParams, GenerationStream, InferenceProvider, Message, ProviderError,
    StreamItem, Usage as GenUsage,
};
use crate::types::*;

fn current_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn generate_id() -> String {
    format!(
        "chatcmpl-{}",
        &uuid::Uuid::new_v4().simple().to_string()[..12]
    )
}

/// JSON body extractor that, like Ollama, does not insist on a
/// `Content-Type: application/json` header (curl -d, some Ollama clients).
pub struct LenientJson<T>(pub T);

#[axum::async_trait]
impl<S, T> axum::extract::FromRequest<S> for LenientJson<T>
where
    S: Send + Sync,
    T: serde::de::DeserializeOwned,
{
    type Rejection = Response;

    async fn from_request(req: axum::extract::Request, state: &S) -> Result<Self, Self::Rejection> {
        let bytes = axum::body::Bytes::from_request(req, state)
            .await
            .map_err(IntoResponse::into_response)?;
        serde_json::from_slice(&bytes)
            .map(LenientJson)
            .map_err(|e| {
                ApiError::invalid_request(format!("invalid JSON body: {}", e)).into_response()
            })
    }
}

fn provider_error(e: ProviderError) -> Response {
    match e {
        ProviderError::NoModelLoaded => ApiError::model_not_loaded().into_response(),
        ProviderError::InvalidRequest(m) => ApiError::invalid_request(m).into_response(),
        other => ApiError::internal(other.to_string()).into_response(),
    }
}

fn to_messages(messages: &[InputMessage]) -> Vec<Message> {
    messages
        .iter()
        .map(|m| {
            // OpenAI's "developer" role is a system prompt; tool outputs are
            // shown to the model as user turns.
            let role = match m.role.as_str() {
                "developer" | "system" => "system",
                "assistant" => "assistant",
                _ => "user",
            };
            Message::new(role, m.text())
        })
        .collect()
}

// ----- Discovery -----

/// `GET /health`: unauthenticated liveness probe used by clients (and the
/// mobile companion) before pairing. Deliberately minimal: no model names,
/// paths or anything secret.
pub async fn health(State(provider): State<Arc<dyn InferenceProvider>>) -> impl IntoResponse {
    let mut body = health_body(provider.is_chat_ready().await);
    if provider.companion_enabled().await {
        body["companion"] = serde_json::json!(1);
    }
    Json(body)
}

fn health_body(model_loaded: bool) -> serde_json::Value {
    serde_json::json!({
        "status": "ok",
        "kind": "clowd",
        "service": "clowd-api",
        "version": env!("CARGO_PKG_VERSION"),
        "model_loaded": model_loaded
    })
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

#[derive(serde::Deserialize)]
pub struct CompanionRequest {
    action: String,
    #[serde(default)]
    value: String,
    image: Option<String>,
}

pub async fn companion(
    State(provider): State<Arc<dyn InferenceProvider>>,
    Json(request): Json<CompanionRequest>,
) -> Response {
    use base64::Engine;
    if request.value.len() > 2048
        || request.value.chars().any(char::is_control)
        || (request.action == "vision") != request.image.is_some()
    {
        return ApiError::invalid_request("Invalid companion request").into_response();
    }
    let image = match request.image {
        Some(data) => match base64::engine::general_purpose::STANDARD.decode(data) {
            Ok(bytes) if !bytes.is_empty() && bytes.len() <= 4 * 1024 * 1024 => Some(bytes),
            _ => {
                return ApiError::invalid_request("Invalid image or larger than 4 MiB")
                    .into_response()
            }
        },
        None => None,
    };
    match provider
        .companion(request.action, request.value, image)
        .await
    {
        Ok(text) => Json(serde_json::json!({"text": text})).into_response(),
        Err(e) => provider_error(e),
    }
}

// ----- OpenAI: Chat completions -----

pub async fn chat_completions(
    State(provider): State<Arc<dyn InferenceProvider>>,
    LenientJson(request): LenientJson<ChatCompletionRequest>,
) -> Response {
    if !provider.is_chat_ready().await {
        return ApiError::model_not_loaded().into_response();
    }
    if request.messages.is_empty() {
        return ApiError::invalid_request("messages must not be empty").into_response();
    }

    let model_name = provider
        .loaded_model()
        .await
        .unwrap_or_else(|| "clowd".to_string());

    let params = GenerationParams {
        required_model: request
            .model
            .filter(|m| request.clowd_require_model && m != "clowd"),
        max_tokens: request.max_completion_tokens.or(request.max_tokens),
        temperature: request.temperature,
        top_p: request.top_p,
        top_k: request.top_k,
        min_p: request.min_p,
        repeat_penalty: request.repeat_penalty,
        presence_penalty: request.presence_penalty,
        frequency_penalty: request.frequency_penalty,
        seed: request.seed,
        stop: request
            .stop
            .clone()
            .map(StopSpec::into_vec)
            .unwrap_or_default(),
    };

    let stream = match provider.chat(to_messages(&request.messages), params).await {
        Ok(s) => s,
        Err(e) => return provider_error(e),
    };

    if request.stream {
        return streaming_chat_response(stream, model_name).into_response();
    }

    match collect_stream(stream).await {
        Ok((content, usage)) => Json(ChatCompletionResponse {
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
                finish_reason: Some(usage.finish_reason.openai().into()),
            }],
            usage: openai_usage(&usage),
        })
        .into_response(),
        Err(e) => provider_error(e),
    }
}

fn openai_usage(usage: &GenUsage) -> Usage {
    Usage {
        prompt_tokens: usage.prompt_tokens,
        completion_tokens: usage.completion_tokens,
        total_tokens: usage.prompt_tokens + usage.completion_tokens,
    }
}

fn chunk_event(
    id: &str,
    created: u64,
    model: &str,
    delta: DeltaContent,
    finish: Option<String>,
) -> Event {
    let chunk = ChatCompletionChunk {
        id: id.to_string(),
        object: "chat.completion.chunk".into(),
        created,
        model: model.to_string(),
        choices: vec![ChatChoiceDelta {
            index: 0,
            delta,
            finish_reason: finish,
        }],
    };
    Event::default().data(serde_json::to_string(&chunk).unwrap_or_default())
}

fn streaming_chat_response(
    receiver: GenerationStream,
    model: String,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let id = generate_id();
    let created = current_timestamp();

    let role = chunk_event(
        &id,
        created,
        &model,
        DeltaContent {
            role: Some("assistant".into()),
            content: None,
        },
        None,
    );
    let body = ReceiverStream::new(receiver).filter_map(move |item| {
        let event = match item {
            StreamItem::Token(token) => Some(chunk_event(
                &id,
                created,
                &model,
                DeltaContent {
                    role: None,
                    content: Some(token),
                },
                None,
            )),
            StreamItem::Done(usage) => Some(chunk_event(
                &id,
                created,
                &model,
                DeltaContent::default(),
                Some(usage.finish_reason.openai().into()),
            )),
            StreamItem::Error(e) => Some(
                Event::default().data(
                    serde_json::json!({ "error": { "message": e, "type": "internal_error" } })
                        .to_string(),
                ),
            ),
        };
        futures::future::ready(event.map(Ok::<_, Infallible>))
    });
    let done = stream::once(async { Ok::<_, Infallible>(Event::default().data("[DONE]")) });

    Sse::new(
        stream::once(async move { Ok(role) })
            .chain(body)
            .chain(done),
    )
    .keep_alive(KeepAlive::default())
}

// ----- OpenAI: Text completions -----

pub async fn completions(
    State(provider): State<Arc<dyn InferenceProvider>>,
    LenientJson(request): LenientJson<CompletionRequest>,
) -> Response {
    if !provider.is_chat_ready().await {
        return ApiError::model_not_loaded().into_response();
    }
    let model_name = provider
        .loaded_model()
        .await
        .unwrap_or_else(|| "clowd".into());
    let prompt = match request.prompt {
        StopSpec::One(p) => p,
        StopSpec::Many(v) => v.into_iter().next().unwrap_or_default(),
    };
    let params = GenerationParams {
        max_tokens: request.max_tokens,
        temperature: request.temperature,
        top_p: request.top_p,
        seed: request.seed,
        stop: request.stop.map(StopSpec::into_vec).unwrap_or_default(),
        ..Default::default()
    };
    let stream = match provider.complete(prompt, params).await {
        Ok(s) => s,
        Err(e) => return provider_error(e),
    };
    match collect_stream(stream).await {
        Ok((text, usage)) => Json(CompletionResponse {
            id: generate_id(),
            object: "text_completion".into(),
            created: current_timestamp(),
            model: model_name,
            choices: vec![CompletionChoice {
                text,
                index: 0,
                finish_reason: Some(usage.finish_reason.openai().into()),
            }],
            usage: openai_usage(&usage),
        })
        .into_response(),
        Err(e) => provider_error(e),
    }
}

// ----- OpenAI: Embeddings -----

pub async fn embeddings(
    State(provider): State<Arc<dyn InferenceProvider>>,
    LenientJson(request): LenientJson<EmbeddingRequest>,
) -> Response {
    if !provider.is_embedding_ready().await {
        return ApiError::new("Embedding model not loaded", "model_error")
            .with_status(axum::http::StatusCode::SERVICE_UNAVAILABLE)
            .into_response();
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
            Err(e) => {
                return ApiError::internal(format!("Embedding failed: {}", e)).into_response()
            }
        }
    }
    Json(EmbeddingResponse {
        object: "list".into(),
        data,
        model: "clowd-embed".into(),
        usage: EmbeddingUsage {
            prompt_tokens: 0,
            total_tokens: 0,
        },
    })
    .into_response()
}

// ----- Anthropic: Messages -----

pub async fn anthropic_messages(
    State(provider): State<Arc<dyn InferenceProvider>>,
    LenientJson(request): LenientJson<AnthropicMessagesRequest>,
) -> Response {
    if !provider.is_chat_ready().await {
        return ApiError::model_not_loaded().into_response();
    }
    let model_name = provider
        .loaded_model()
        .await
        .unwrap_or_else(|| "clowd".into());

    let mut messages = Vec::with_capacity(request.messages.len() + 1);
    if let Some(system) = &request.system {
        messages.push(Message::new("system", system.to_text()));
    }
    messages.extend(to_messages(&request.messages));

    let params = GenerationParams {
        max_tokens: Some(request.max_tokens),
        temperature: request.temperature,
        top_p: request.top_p,
        top_k: request.top_k,
        stop: request.stop_sequences.clone().unwrap_or_default(),
        ..Default::default()
    };
    let stream = match provider.chat(messages, params).await {
        Ok(s) => s,
        Err(e) => return provider_error(e),
    };
    let id = format!("msg_{}", &uuid::Uuid::new_v4().simple().to_string()[..24]);

    if request.stream {
        return anthropic_stream(stream, id, model_name).into_response();
    }

    match collect_stream(stream).await {
        Ok((text, usage)) => Json(AnthropicMessagesResponse {
            id,
            response_type: "message".into(),
            role: "assistant".into(),
            content: vec![AnthropicContentBlock {
                block_type: "text".into(),
                text,
            }],
            model: model_name,
            stop_reason: Some(usage.finish_reason.anthropic().into()),
            usage: AnthropicUsage {
                input_tokens: usage.prompt_tokens,
                output_tokens: usage.completion_tokens,
            },
        })
        .into_response(),
        Err(e) => provider_error(e),
    }
}

/// Anthropic's SSE event sequence for a single text block.
fn anthropic_stream(
    receiver: GenerationStream,
    id: String,
    model: String,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let event = |name: &str, data: serde_json::Value| {
        Ok::<_, Infallible>(Event::default().event(name).data(data.to_string()))
    };
    let head = stream::iter(vec![
        event(
            "message_start",
            serde_json::json!({
                "type": "message_start",
                "message": {
                    "id": id, "type": "message", "role": "assistant", "model": model,
                    "content": [], "stop_reason": null, "stop_sequence": null,
                    "usage": { "input_tokens": 0, "output_tokens": 0 }
                }
            }),
        ),
        event(
            "content_block_start",
            serde_json::json!({
                "type": "content_block_start", "index": 0,
                "content_block": { "type": "text", "text": "" }
            }),
        ),
    ]);
    let body = ReceiverStream::new(receiver).flat_map(move |item| {
        let events = match item {
            StreamItem::Token(text) => vec![event(
                "content_block_delta",
                serde_json::json!({
                    "type": "content_block_delta", "index": 0,
                    "delta": { "type": "text_delta", "text": text }
                }),
            )],
            StreamItem::Done(usage) => vec![
                event("content_block_stop", serde_json::json!({ "type": "content_block_stop", "index": 0 })),
                event(
                    "message_delta",
                    serde_json::json!({
                        "type": "message_delta",
                        "delta": { "stop_reason": usage.finish_reason.anthropic(), "stop_sequence": null },
                        "usage": { "output_tokens": usage.completion_tokens }
                    }),
                ),
                event("message_stop", serde_json::json!({ "type": "message_stop" })),
            ],
            StreamItem::Error(e) => vec![event(
                "error",
                serde_json::json!({ "type": "error", "error": { "type": "api_error", "message": e } }),
            )],
        };
        stream::iter(events)
    });
    Sse::new(head.chain(body)).keep_alive(KeepAlive::default())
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

fn ollama_params(options: Option<OllamaOptions>) -> GenerationParams {
    let o = options.unwrap_or_default();
    GenerationParams {
        // num_predict < 0 means "until done" in Ollama.
        max_tokens: o.num_predict.filter(|n| *n > 0).map(|n| n as u32),
        temperature: o.temperature,
        top_p: o.top_p,
        top_k: o.top_k,
        min_p: o.min_p,
        repeat_penalty: o.repeat_penalty,
        presence_penalty: o.presence_penalty,
        frequency_penalty: o.frequency_penalty,
        seed: o.seed.map(|s| s as u32),
        stop: o.stop.unwrap_or_default(),
        required_model: None,
    }
}

/// Newline-delimited JSON, Ollama's streaming format.
fn ndjson_response<F>(receiver: GenerationStream, line: F) -> Response
where
    F: Fn(StreamItem) -> serde_json::Value + Send + 'static,
{
    let body = ReceiverStream::new(receiver)
        .map(move |item| Ok::<_, Infallible>(format!("{}\n", line(item))));
    Response::builder()
        .header(header::CONTENT_TYPE, "application/x-ndjson")
        .body(Body::from_stream(body))
        .unwrap_or_else(|_| ApiError::internal("stream setup failed").into_response())
}

pub async fn ollama_chat(
    State(provider): State<Arc<dyn InferenceProvider>>,
    LenientJson(request): LenientJson<OllamaChatRequest>,
) -> Response {
    if !provider.is_chat_ready().await {
        return ApiError::model_not_loaded().into_response();
    }
    let model_name = provider
        .loaded_model()
        .await
        .unwrap_or_else(|| "clowd".into());
    let stream = match provider
        .chat(
            to_messages(&request.messages),
            ollama_params(request.options),
        )
        .await
    {
        Ok(s) => s,
        Err(e) => return provider_error(e),
    };

    if request.stream {
        return ndjson_response(stream, move |item| {
            let now = chrono::Utc::now().to_rfc3339();
            match item {
                StreamItem::Token(t) => serde_json::json!({
                    "model": model_name, "created_at": now,
                    "message": { "role": "assistant", "content": t }, "done": false
                }),
                StreamItem::Done(u) => serde_json::json!({
                    "model": model_name, "created_at": now,
                    "message": { "role": "assistant", "content": "" }, "done": true,
                    "done_reason": u.finish_reason.openai(),
                    "prompt_eval_count": u.prompt_tokens, "eval_count": u.completion_tokens
                }),
                StreamItem::Error(e) => serde_json::json!({ "error": e }),
            }
        });
    }

    match collect_stream(stream).await {
        Ok((content, usage)) => Json(OllamaChatResponse {
            model: model_name,
            created_at: chrono::Utc::now().to_rfc3339(),
            message: OllamaMessage {
                role: "assistant".into(),
                content,
            },
            done: true,
            done_reason: Some(usage.finish_reason.openai().into()),
            prompt_eval_count: Some(usage.prompt_tokens),
            eval_count: Some(usage.completion_tokens),
        })
        .into_response(),
        Err(e) => provider_error(e),
    }
}

pub async fn ollama_generate(
    State(provider): State<Arc<dyn InferenceProvider>>,
    LenientJson(request): LenientJson<OllamaGenerateRequest>,
) -> Response {
    if !provider.is_chat_ready().await {
        return ApiError::model_not_loaded().into_response();
    }
    let model_name = provider
        .loaded_model()
        .await
        .unwrap_or_else(|| "clowd".into());
    let params = ollama_params(request.options);
    let result = if request.raw {
        provider.complete(request.prompt, params).await
    } else {
        let mut messages = Vec::new();
        if let Some(system) = request.system {
            messages.push(Message::new("system", system));
        }
        messages.push(Message::new("user", request.prompt));
        provider.chat(messages, params).await
    };
    let stream = match result {
        Ok(s) => s,
        Err(e) => return provider_error(e),
    };

    if request.stream {
        return ndjson_response(stream, move |item| {
            let now = chrono::Utc::now().to_rfc3339();
            match item {
                StreamItem::Token(t) => serde_json::json!({
                    "model": model_name, "created_at": now, "response": t, "done": false
                }),
                StreamItem::Done(u) => serde_json::json!({
                    "model": model_name, "created_at": now, "response": "", "done": true,
                    "done_reason": u.finish_reason.openai(),
                    "prompt_eval_count": u.prompt_tokens, "eval_count": u.completion_tokens
                }),
                StreamItem::Error(e) => serde_json::json!({ "error": e }),
            }
        });
    }

    match collect_stream(stream).await {
        Ok((response_text, usage)) => Json(OllamaGenerateResponse {
            model: model_name,
            created_at: chrono::Utc::now().to_rfc3339(),
            response: response_text,
            done: true,
            done_reason: Some(usage.finish_reason.openai().into()),
            prompt_eval_count: Some(usage.prompt_tokens),
            eval_count: Some(usage.completion_tokens),
        })
        .into_response(),
        Err(e) => provider_error(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_has_the_pairing_spec_fields() {
        let h = health_body(true);
        assert_eq!(h["status"], "ok");
        assert_eq!(h["kind"], "clowd");
        assert_eq!(h["model_loaded"], true);
        assert!(h["version"].as_str().is_some_and(|v| !v.is_empty()));
    }

    #[test]
    fn content_parts_are_flattened() {
        let m: InputMessage = serde_json::from_value(serde_json::json!({
            "role": "user",
            "content": [{"type": "text", "text": "a"}, {"type": "image_url", "image_url": {"url": "x"}}, {"type": "text", "text": "b"}]
        }))
        .unwrap();
        assert_eq!(m.text(), "a\nb");
        let m: InputMessage =
            serde_json::from_value(serde_json::json!({"role": "assistant", "content": null}))
                .unwrap();
        assert_eq!(m.text(), "");
    }

    #[test]
    fn roles_are_normalized() {
        let msgs: Vec<InputMessage> = serde_json::from_value(serde_json::json!([
            {"role": "developer", "content": "be brief"},
            {"role": "tool", "content": "42"},
            {"role": "assistant", "content": "ok"}
        ]))
        .unwrap();
        let out = to_messages(&msgs);
        assert_eq!(out[0].role, "system");
        assert_eq!(out[1].role, "user");
        assert_eq!(out[2].role, "assistant");
    }

    #[test]
    fn ollama_defaults_to_streaming() {
        let r: OllamaChatRequest =
            serde_json::from_value(serde_json::json!({"model": "m", "messages": []})).unwrap();
        assert!(r.stream);
        let p = ollama_params(Some(OllamaOptions {
            num_predict: Some(-1),
            ..Default::default()
        }));
        assert_eq!(p.max_tokens, None);
    }
}
