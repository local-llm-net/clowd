//! Chat and session management commands

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::{Emitter, State, Window};
use chrono::Utc;

use clowd_core::{ChatSession as CoreChatSession, StoredMessage};
use clowd_storage::Storage;

use crate::error::{CommandError, CommandResult};
use crate::events::TokenEvent;
use crate::state::AppState;

// ===================== ATTACHMENT TYPES =====================

/// Type of attachment
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AttachmentType {
    /// Document file (PDF, TXT, DOCX, etc.)
    Document,
    /// Image file (PNG, JPG, etc.)
    Image,
}

/// A chat attachment from the frontend
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatAttachment {
    /// Path to the file
    pub file_path: String,
    /// Type of attachment
    pub attachment_type: AttachmentType,
    /// For images: use vision model instead of OCR (if available)
    #[serde(default)]
    pub use_vision: bool,
}

/// Context extracted from an attachment
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentContext {
    /// Source file name
    pub file_name: String,
    /// Extracted text content
    pub content: String,
    /// How the content was extracted (ocr, text, vision)
    pub extraction_method: String,
}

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
pub async fn create_session(state: State<'_, Arc<AppState>>) -> CommandResult<ChatSession> {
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
    state: State<'_, Arc<AppState>>,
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
    state: State<'_, Arc<AppState>>,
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
    state: State<'_, Arc<AppState>>,
    session_id: String,
) -> CommandResult<()> {
    state.storage.delete_session(&session_id)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    Ok(())
}

/// Rename a chat session
#[tauri::command]
pub async fn rename_session(
    state: State<'_, Arc<AppState>>,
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
    state: State<'_, Arc<AppState>>,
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

    // Tool schema: render the system-prompt prelude listing every available
    // tool. Prepended to the prompt so the model sees it on every turn.
    let tool_prelude = state.tools.read().await.render_system_prompt();
    if let Some(prelude) = &tool_prelude {
        prompt = format!("{}\n\n{}", prelude, prompt);
    }
    let max_tool_turns = state.settings.read().await.tools.max_tool_turns.max(1) as usize;

    // Reset stop flag
    *state.stop_generation.write().await = false;

    // Clone what we need for the async task
    let engine = state.engine.clone();
    let storage = state.storage.clone();
    let stop_flag = state.stop_generation.clone();
    let tools = state.tools.clone();
    let window_clone = window.clone();
    let session_id_clone = session_id.clone();

    // Spawn generation task with tool-call loop
    tokio::spawn(async move {
        let mut combined_response = String::new();
        let mut working_prompt = prompt;

        for turn in 0..max_tool_turns {
            let mut turn_text = String::new();
            let mut token_count = 0;

            tracing::info!(
                "Generation turn {}/{} for message {}",
                turn + 1,
                max_tool_turns,
                assistant_position
            );

            let engine_guard = engine.read().await;
            let stream_result = engine_guard
                .generate_chat_streaming(&working_prompt, max_tokens)
                .await;

            match stream_result {
                Ok(mut rx) => {
                    while let Some(chat_token) = rx.recv().await {
                        if *stop_flag.read().await {
                            tracing::info!("Generation stopped by user");
                            break;
                        }
                        if chat_token.is_done && chat_token.text.starts_with("Error") {
                            tracing::error!("Generation error: {}", chat_token.text);
                            let _ = window_clone.emit("chat:token", TokenEvent {
                                message_id: assistant_position,
                                token: chat_token.text.clone(),
                                is_done: false,
                            });
                            turn_text.push_str(&chat_token.text);
                            break;
                        }
                        if chat_token.is_done {
                            break;
                        }

                        token_count += 1;
                        turn_text.push_str(&chat_token.text);

                        let _ = window_clone.emit("chat:token", TokenEvent {
                            message_id: assistant_position,
                            token: chat_token.text,
                            is_done: false,
                        });
                    }
                    drop(engine_guard);
                }
                Err(e) => {
                    tracing::error!("Failed to start generation: {}", e);
                    let _ = window_clone.emit("chat:error", serde_json::json!({
                        "messageId": assistant_position,
                        "error": e.to_string()
                    }));
                    return;
                }
            }

            // No tokens at all → model error; bail without loop
            if token_count == 0 && turn_text.is_empty() {
                turn_text = "Model failed to generate response. Try reloading the model or using a different model.".to_string();
                let _ = window_clone.emit("chat:token", TokenEvent {
                    message_id: assistant_position,
                    token: turn_text.clone(),
                    is_done: false,
                });
            }

            combined_response.push_str(&turn_text);

            // Parse for tool calls
            let calls = clowd_tools::parse_tool_calls(&turn_text);
            if calls.is_empty() {
                break;
            }
            tracing::info!("Parsed {} tool call(s) on turn {}", calls.len(), turn + 1);

            // Execute each call and append results to the prompt for the next turn.
            let tools_guard = tools.read().await;
            let mut next_prompt_segment = String::new();
            for call in calls {
                let _ = window_clone.emit("chat:tool-call", serde_json::json!({
                    "messageId": assistant_position,
                    "name": call.name,
                    "arguments": call.arguments,
                }));
                let result = tools_guard
                    .call(&call.name, call.arguments.clone())
                    .await;
                let (ok, content) = match result {
                    Ok(r) => (
                        r.success,
                        if r.success { r.content } else { r.error.unwrap_or_default() },
                    ),
                    Err(e) => (false, e.to_string()),
                };
                let _ = window_clone.emit("chat:tool-result", serde_json::json!({
                    "messageId": assistant_position,
                    "name": call.name,
                    "ok": ok,
                    "content": content.clone(),
                }));
                next_prompt_segment.push_str(&format!(
                    "\n<tool_result name=\"{}\">{}</tool_result>\n",
                    call.name, content
                ));
            }
            drop(tools_guard);

            // Build the prompt for the next turn: previous prompt + model's
            // turn output + the tool results + a nudge to continue.
            working_prompt = format!(
                "{}\n{}\n{}\nPlease continue your response using the tool result(s) above.\n",
                working_prompt, turn_text, next_prompt_segment
            );
        }

        tracing::info!(
            "Generation finished, storing message ({} chars)",
            combined_response.len()
        );

        let assistant_msg = StoredMessage::new(
            session_id_clone,
            "assistant",
            combined_response,
            assistant_position,
        );
        if let Err(e) = storage.append_message(&assistant_msg) {
            tracing::error!("Failed to store message: {}", e);
        }

        if let Err(e) = window_clone.emit("chat:token", TokenEvent {
            message_id: assistant_position,
            token: String::new(),
            is_done: true,
        }) {
            tracing::warn!("Failed to emit done event: {}", e);
        }
    });

    Ok(assistant_position)
}

/// Stop the current generation
#[tauri::command]
pub async fn stop_generation(state: State<'_, Arc<AppState>>) -> CommandResult<()> {
    *state.stop_generation.write().await = true;
    Ok(())
}

// ===================== ATTACHMENT PROCESSING =====================

/// Process a single attachment and extract its text content
async fn process_attachment(attachment: &ChatAttachment) -> Result<AttachmentContext, CommandError> {
    let path = std::path::Path::new(&attachment.file_path);

    if !path.exists() {
        return Err(CommandError::not_found(format!(
            "Attachment not found: {}",
            attachment.file_path
        )));
    }

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string();

    match attachment.attachment_type {
        AttachmentType::Image => {
            // For images, use OCR (vision model support can be added later)
            let image_bytes = std::fs::read(path)
                .map_err(|e| CommandError::storage(format!("Failed to read image: {}", e)))?;

            let text = clowd_core::ocr::ocr_image(&image_bytes)
                .map_err(|e| CommandError::storage(format!("OCR failed: {}", e)))?;

            Ok(AttachmentContext {
                file_name,
                content: text,
                extraction_method: "ocr".to_string(),
            })
        }
        AttachmentType::Document => {
            // For documents, use the conversion/preparation pipeline
            let extension = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();

            let content = match extension.as_str() {
                "txt" | "md" | "rs" | "py" | "js" | "ts" | "json" | "yaml" | "yml" | "toml" => {
                    // Plain text files - read directly
                    std::fs::read_to_string(path)
                        .map_err(|e| CommandError::storage(format!("Failed to read file: {}", e)))?
                }
                "pdf" => {
                    // PDF files - use OCR or text extraction
                    let pdf_bytes = std::fs::read(path)
                        .map_err(|e| CommandError::storage(format!("Failed to read PDF: {}", e)))?;

                    // Try text extraction first, fall back to OCR
                    clowd_core::ocr::ocr_pdf(&pdf_bytes)
                        .unwrap_or_else(|_| "[PDF text extraction failed]".to_string())
                }
                _ => {
                    // Other documents - try to read as text
                    std::fs::read_to_string(path).unwrap_or_else(|_| {
                        "[Unable to extract text from this file format]".to_string()
                    })
                }
            };

            Ok(AttachmentContext {
                file_name,
                content,
                extraction_method: "text".to_string(),
            })
        }
    }
}

/// Send a message with attachments and stream the response
#[tauri::command]
pub async fn send_message_with_attachments(
    window: Window,
    state: State<'_, Arc<AppState>>,
    session_id: String,
    content: String,
    attachments: Vec<ChatAttachment>,
    use_rag: bool,
    max_tokens: usize,
) -> CommandResult<i32> {
    // Check if model is loaded
    if !*state.model_loaded.read().await {
        return Err(CommandError::inference("No model loaded"));
    }

    // Process attachments
    let mut attachment_contexts = Vec::new();
    for attachment in &attachments {
        match process_attachment(attachment).await {
            Ok(ctx) => {
                tracing::info!("Processed attachment: {} ({} chars)", ctx.file_name, ctx.content.len());
                attachment_contexts.push(ctx);
            }
            Err(e) => {
                tracing::warn!("Failed to process attachment: {}", e);
                // Continue with other attachments
            }
        }
    }

    // Get message count for position
    let messages = state.storage.get_messages(&session_id)
        .map_err(|e| CommandError::storage(e.to_string()))?;
    let user_position = messages.len() as i32;
    let assistant_position = user_position + 1;

    // Build user message content (with attachment indicator)
    let user_content = if attachments.is_empty() {
        content.clone()
    } else {
        let attachment_names: Vec<_> = attachments.iter()
            .map(|a| {
                std::path::Path::new(&a.file_path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("file")
            })
            .collect();
        format!("{}\n\n[Attachments: {}]", content, attachment_names.join(", "))
    };

    // Store user message
    let user_msg = StoredMessage::new(
        session_id.clone(),
        "user",
        user_content,
        user_position,
    );
    state.storage.append_message(&user_msg)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    // Build prompt with attachment context
    let mut prompt = content.clone();

    // Add attachment context
    if !attachment_contexts.is_empty() {
        let attachment_text: String = attachment_contexts.iter()
            .map(|ctx| format!(
                "--- Content from {} (extracted via {}) ---\n{}\n--- End of {} ---",
                ctx.file_name, ctx.extraction_method, ctx.content, ctx.file_name
            ))
            .collect::<Vec<_>>()
            .join("\n\n");

        prompt = format!(
            "The user has provided the following attachments:\n\n{}\n\nUser's message: {}",
            attachment_text,
            content
        );
    }

    // Add RAG context if enabled
    if use_rag {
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
                "{}\n\nAdditional context from your knowledge base:\n\n{}",
                prompt,
                context_text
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

        tracing::info!("Starting generation with attachments for message_id: {}", assistant_position);

        let engine_guard = engine.read().await;
        match engine_guard.generate_chat_streaming(&prompt, max_tokens).await {
            Ok(mut rx) => {
                while let Some(chat_token) = rx.recv().await {
                    if *stop_flag.read().await {
                        tracing::info!("Generation stopped by user");
                        break;
                    }

                    if chat_token.is_done && chat_token.text.starts_with("Error") {
                        tracing::error!("Generation error: {}", chat_token.text);
                        full_response = chat_token.text.clone();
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

                    let _ = window_clone.emit("chat:token", TokenEvent {
                        message_id: assistant_position,
                        token: chat_token.text,
                        is_done: false,
                    });
                }

                if token_count == 0 && full_response.is_empty() {
                    full_response = "Model failed to generate response.".to_string();
                    let _ = window_clone.emit("chat:token", TokenEvent {
                        message_id: assistant_position,
                        token: full_response.clone(),
                        is_done: false,
                    });
                }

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
                let _ = window_clone.emit("chat:token", TokenEvent {
                    message_id: assistant_position,
                    token: String::new(),
                    is_done: true,
                });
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
