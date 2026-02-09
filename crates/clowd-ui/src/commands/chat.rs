//! Chat and session management commands

use serde::Serialize;
use tauri::{Emitter, State, Window};
use chrono::Utc;

use clowd_core::{ChatSession as CoreChatSession, StoredMessage};
use clowd_storage::Storage;

use crate::error::{CommandError, CommandResult};
use crate::events::TokenEvent;
use crate::state::AppState;

/// Chat session for the frontend
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatSession {
    pub id: String,
    pub title: String,
    pub updated_at: String,
    pub is_active: bool,
}

/// Chat message for the frontend
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: i32,
    pub role: String,
    pub content: String,
    pub created_at: String,
    pub is_streaming: bool,
}

/// Create a new chat session
#[tauri::command]
pub async fn create_session(state: State<'_, AppState>) -> CommandResult<ChatSession> {
    let session = CoreChatSession::new("New Chat");

    state.storage.create_session(&session)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    Ok(ChatSession {
        id: session.id.clone(),
        title: session.title,
        updated_at: session.updated_at.format("%Y-%m-%d %H:%M").to_string(),
        is_active: false,
    })
}

/// Get all chat sessions
#[tauri::command]
pub async fn get_sessions(
    state: State<'_, AppState>,
    limit: usize,
) -> CommandResult<Vec<ChatSession>> {
    let sessions = state.storage.list_sessions(limit)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    Ok(sessions.into_iter().map(|s| ChatSession {
        id: s.id,
        title: s.title,
        updated_at: s.updated_at.format("%Y-%m-%d %H:%M").to_string(),
        is_active: false,
    }).collect())
}

/// Get messages for a session
#[tauri::command]
pub async fn get_session_messages(
    state: State<'_, AppState>,
    session_id: String,
) -> CommandResult<Vec<ChatMessage>> {
    let messages = state.storage.get_messages(&session_id)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    Ok(messages.into_iter().map(|m| ChatMessage {
        id: m.position,
        role: m.role,
        content: m.content,
        created_at: m.created_at.format("%Y-%m-%d %H:%M").to_string(),
        is_streaming: false,
    }).collect())
}

/// Delete a chat session
#[tauri::command]
pub async fn delete_session(
    state: State<'_, AppState>,
    session_id: String,
) -> CommandResult<()> {
    state.storage.delete_session(&session_id)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    Ok(())
}

/// Rename a chat session
#[tauri::command]
pub async fn rename_session(
    state: State<'_, AppState>,
    session_id: String,
    title: String,
) -> CommandResult<()> {
    // Get existing session
    let session = state.storage.get_session(&session_id)
        .map_err(|e| CommandError::storage(e.to_string()))?
        .ok_or_else(|| CommandError::not_found("Session not found"))?;

    // Update with new title
    let updated = CoreChatSession {
        title,
        updated_at: Utc::now(),
        ..session
    };

    state.storage.update_session(&updated)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    Ok(())
}

/// Send a message and stream the response
#[tauri::command]
pub async fn send_message(
    window: Window,
    state: State<'_, AppState>,
    session_id: String,
    content: String,
    use_rag: bool,
    max_tokens: usize,
) -> CommandResult<i32> {
    // Check if model is loaded
    if !*state.model_loaded.read().await {
        return Err(CommandError::inference("No model loaded"));
    }

    // Get message count for position
    let messages = state.storage.get_messages(&session_id)
        .map_err(|e| CommandError::storage(e.to_string()))?;
    let user_position = messages.len() as i32;
    let assistant_position = user_position + 1;

    // Store user message
    let user_msg = StoredMessage::new(
        session_id.clone(),
        "user",
        content.clone(),
        user_position,
    );
    state.storage.append_message(&user_msg)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    // Build context with RAG if enabled
    let mut prompt = content.clone();
    if use_rag {
        // Get RAG context
        let context_results = crate::commands::search::retrieve_context(
            state.clone(),
            content.clone(),
            5,
        ).await.unwrap_or_default();

        if !context_results.is_empty() {
            let context_text: String = context_results.iter()
                .map(|c| format!("Source: {}\n{}\n", c.document_title, c.chunk_text))
                .collect();
            prompt = format!(
                "Use the following context to answer the question:\n\n{}\n\nQuestion: {}",
                context_text,
                content
            );
        }
    }

    // Reset stop flag
    *state.stop_generation.write().await = false;

    // Clone what we need for the async task
    let engine = state.engine.clone();
    let storage = state.storage.clone();
    let stop_flag = state.stop_generation.clone();
    let window_clone = window.clone();
    let session_id_clone = session_id.clone();

    // Spawn generation task
    tokio::spawn(async move {
        let mut full_response = String::new();
        let mut token_count = 0;

        tracing::info!("Starting generation for message_id: {}", assistant_position);

        // Get the stream from the engine
        let engine_guard = engine.read().await;
        match engine_guard.generate_chat_streaming(&prompt, max_tokens).await {
            Ok(mut rx) => {
                tracing::info!("Got streaming receiver, waiting for tokens...");

                while let Some(chat_token) = rx.recv().await {
                    // Check stop flag
                    if *stop_flag.read().await {
                        tracing::info!("Generation stopped by user");
                        break;
                    }

                    // Check for error messages from the inference engine
                    if chat_token.is_done && chat_token.text.starts_with("Error") {
                        tracing::error!("Generation error: {}", chat_token.text);
                        full_response = chat_token.text.clone();
                        // Emit the error as a token so the user can see it
                        let _ = window_clone.emit("chat:token", TokenEvent {
                            message_id: assistant_position,
                            token: chat_token.text,
                            is_done: false,
                        });
                        break;
                    }

                    if chat_token.is_done {
                        tracing::info!("Generation complete, {} tokens generated", token_count);
                        break;
                    }

                    token_count += 1;
                    full_response.push_str(&chat_token.text);

                    // Log every token for debugging
                    tracing::info!("Token {}: '{}' (emitting to frontend)", token_count, chat_token.text);

                    // Emit token event
                    let emit_result = window_clone.emit("chat:token", TokenEvent {
                        message_id: assistant_position,
                        token: chat_token.text,
                        is_done: false,
                    });
                    match &emit_result {
                        Ok(_) => tracing::info!("Token {} emitted successfully", token_count),
                        Err(e) => tracing::error!("Failed to emit token {}: {}", token_count, e),
                    }
                }

                // If no tokens were generated, it's likely a model error
                if token_count == 0 && full_response.is_empty() {
                    full_response = "Model failed to generate response. Try reloading the model or using a different model.".to_string();
                    let _ = window_clone.emit("chat:token", TokenEvent {
                        message_id: assistant_position,
                        token: full_response.clone(),
                        is_done: false,
                    });
                }

                tracing::info!("Generation finished, storing message ({} chars)", full_response.len());

                // Store assistant message
                let assistant_msg = StoredMessage::new(
                    session_id_clone,
                    "assistant",
                    full_response,
                    assistant_position,
                );
                if let Err(e) = storage.append_message(&assistant_msg) {
                    tracing::error!("Failed to store message: {}", e);
                }

                // Emit done event
                if let Err(e) = window_clone.emit("chat:token", TokenEvent {
                    message_id: assistant_position,
                    token: String::new(),
                    is_done: true,
                }) {
                    tracing::warn!("Failed to emit done event: {}", e);
                }
            }
            Err(e) => {
                tracing::error!("Failed to start generation: {}", e);
                let _ = window_clone.emit("chat:error", serde_json::json!({
                    "messageId": assistant_position,
                    "error": e.to_string()
                }));
            }
        }
    });

    Ok(assistant_position)
}

/// Stop the current generation
#[tauri::command]
pub async fn stop_generation(state: State<'_, AppState>) -> CommandResult<()> {
    *state.stop_generation.write().await = true;
    Ok(())
}
