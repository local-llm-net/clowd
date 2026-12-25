//! Chat and session management commands

use std::sync::Arc;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use tauri::{Emitter, State, Window};

use clowd_core::{ChatSession as CoreChatSession, StoredMessage};
use clowd_storage::Storage;

use clowd_inference::{ChatTurn, SamplingOptions};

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
    #[cfg(windows)]
    pub projector: Option<String>,
    #[cfg(windows)]
    pub model_path: Option<String>,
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

    state
        .storage
        .create_session(&session)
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
    let sessions = state
        .storage
        .list_sessions(limit)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    Ok(sessions
        .into_iter()
        .map(|s| ChatSession {
            id: s.id,
            title: s.title,
            updated_at: s.updated_at.format("%Y-%m-%d %H:%M").to_string(),
            is_active: false,
        })
        .collect())
}

/// Get messages for a session
#[tauri::command]
pub async fn get_session_messages(
    state: State<'_, Arc<AppState>>,
    session_id: String,
) -> CommandResult<Vec<ChatMessage>> {
    let messages = state
        .storage
        .get_messages(&session_id)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    Ok(messages
        .into_iter()
        .map(|m| ChatMessage {
            id: m.position,
            role: m.role,
            content: m.content,
            created_at: m.created_at.format("%Y-%m-%d %H:%M").to_string(),
            is_streaming: false,
        })
        .collect())
}

/// Delete a chat session
#[tauri::command]
pub async fn delete_session(
    state: State<'_, Arc<AppState>>,
    session_id: String,
) -> CommandResult<()> {
    state
        .storage
        .delete_session(&session_id)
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
    let session = state
        .storage
        .get_session(&session_id)
        .map_err(|e| CommandError::storage(e.to_string()))?
        .ok_or_else(|| CommandError::not_found("Session not found"))?;

    // Update with new title
    let updated = CoreChatSession {
        title,
        updated_at: Utc::now(),
        ..session
    };

    state
        .storage
        .update_session(&updated)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    Ok(())
}

/// Prior conversation of a session as chat turns (oldest first). Empty and
/// failed assistant replies are skipped so they don't confuse the model.
fn history_turns(messages: &[StoredMessage]) -> Vec<ChatTurn> {
    messages
        .iter()
        .filter(|m| !m.content.trim().is_empty())
        .filter(|m| !(m.role == "assistant" && m.content.starts_with(GENERATION_FAILED)))
        .map(|m| {
            let role = if m.role == "assistant" {
                "assistant"
            } else {
                "user"
            };
            ChatTurn::new(role, m.content.clone())
        })
        .collect()
}

const GENERATION_FAILED: &str = "Model failed to generate response";

/// Wrap the user's question with retrieved document excerpts.
async fn with_rag_context(state: &State<'_, Arc<AppState>>, question: &str) -> Option<String> {
    let top_k = state
        .settings
        .read()
        .await
        .retrieval
        .retrieval_top_k
        .clamp(1, 20) as usize;
    let results =
        crate::commands::search::retrieve_context(state.clone(), question.to_string(), top_k)
            .await
            .unwrap_or_default();
    if results.is_empty() {
        return None;
    }
    let excerpts: String = results
        .iter()
        .enumerate()
        .map(|(i, c)| {
            format!(
                "[{}] {}\n{}\n",
                i + 1,
                c.document_title,
                c.chunk_text.trim()
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    Some(format!(
        "Answer using these excerpts from my documents. Cite them like [1]. \
         If they don't contain the answer, say so.\n\n{}\nQuestion: {}",
        excerpts, question
    ))
}

/// Run generation (with the tool-call loop) for one assistant message,
/// streaming `chat:token` events and storing the final reply.
#[allow(clippy::too_many_arguments)]
fn spawn_generation(
    window: Window,
    state: Arc<AppState>,
    session_id: String,
    assistant_position: i32,
    mut turns: Vec<ChatTurn>,
    options: SamplingOptions,
    max_tool_turns: usize,
    #[cfg(windows)] mut vision: Option<clowd_inference::model::vision::VisionInput>,
) {
    tokio::spawn(async move {
        #[cfg(windows)]
        let image_turn = vision.is_some();
        let mut combined_response = String::new();

        for turn in 0..max_tool_turns {
            let mut turn_text = String::new();
            let mut failed = false;

            let rx = {
                let engine = state.engine.read().await;
                #[cfg(windows)]
                if let Some(input) = vision.take() {
                    engine
                        .vision_stream(turns.clone(), options.clone(), input)
                        .await
                } else {
                    engine.chat_stream(turns.clone(), options.clone()).await
                }
                #[cfg(not(windows))]
                engine.chat_stream(turns.clone(), options.clone()).await
            };
            let mut rx = match rx {
                Ok(rx) => rx,
                Err(e) => {
                    tracing::error!("Failed to start generation: {}", e);
                    let _ = window.emit(
                        "chat:error",
                        serde_json::json!({
                            "messageId": assistant_position,
                            "error": e.to_string()
                        }),
                    );
                    return;
                }
            };

            while let Some(chat_token) = rx.recv().await {
                if *state.stop_generation.read().await {
                    tracing::info!("Generation stopped by user");
                    break;
                }
                if chat_token.is_done {
                    if chat_token.stats.is_none() && chat_token.text.starts_with("Error") {
                        tracing::error!("Generation error: {}", chat_token.text);
                        let _ = window.emit(
                            "chat:token",
                            TokenEvent {
                                message_id: assistant_position,
                                token: chat_token.text.clone(),
                                is_done: false,
                            },
                        );
                        turn_text.push_str(&chat_token.text);
                        failed = true;
                    }
                    break;
                }
                turn_text.push_str(&chat_token.text);
                let _ = window.emit(
                    "chat:token",
                    TokenEvent {
                        message_id: assistant_position,
                        token: chat_token.text,
                        is_done: false,
                    },
                );
            }
            // Dropping the receiver cancels a generation that is still running.
            drop(rx);

            if turn_text.is_empty() {
                turn_text = format!(
                    "{}. Try reloading the model or using a different model.",
                    GENERATION_FAILED
                );
                let _ = window.emit(
                    "chat:token",
                    TokenEvent {
                        message_id: assistant_position,
                        token: turn_text.clone(),
                        is_done: false,
                    },
                );
                failed = true;
            }

            combined_response.push_str(&turn_text);
            if failed || *state.stop_generation.read().await {
                break;
            }

            // Tool calls: execute and feed the results back as the next turn.
            #[cfg(windows)]
            if image_turn {
                break;
            }
            let calls = clowd_tools::parse_tool_calls(&turn_text);
            if calls.is_empty() {
                break;
            }
            tracing::info!("Parsed {} tool call(s) on turn {}", calls.len(), turn + 1);
            let tools_guard = state.tools.read().await;
            let mut results = String::new();
            for call in calls {
                let _ = window.emit(
                    "chat:tool-call",
                    serde_json::json!({
                        "messageId": assistant_position,
                        "name": call.name,
                        "arguments": call.arguments,
                    }),
                );
                let (ok, content) = match tools_guard.call(&call.name, call.arguments.clone()).await
                {
                    Ok(r) => (
                        r.success,
                        if r.success {
                            r.content
                        } else {
                            r.error.unwrap_or_default()
                        },
                    ),
                    Err(e) => (false, e.to_string()),
                };
                let _ = window.emit(
                    "chat:tool-result",
                    serde_json::json!({
                        "messageId": assistant_position,
                        "name": call.name,
                        "ok": ok,
                        "content": content.clone(),
                    }),
                );
                results.push_str(&format!(
                    "<tool_result name=\"{}\">{}</tool_result>\n",
                    call.name, content
                ));
            }
            drop(tools_guard);

            turns.push(ChatTurn::assistant(turn_text));
            turns.push(ChatTurn::user(format!(
                "{}\nContinue your answer using the tool result(s) above.",
                results
            )));
            combined_response.push('\n');
        }

        tracing::info!(
            "Generation finished, storing message ({} chars)",
            combined_response.len()
        );

        let assistant_msg = StoredMessage::new(
            session_id,
            "assistant",
            combined_response.trim_end().to_string(),
            assistant_position,
        );
        if let Err(e) = state.storage.append_message(&assistant_msg) {
            tracing::error!("Failed to store message: {}", e);
        }

        if let Err(e) = window.emit(
            "chat:token",
            TokenEvent {
                message_id: assistant_position,
                token: String::new(),
                is_done: true,
            },
        ) {
            tracing::warn!("Failed to emit done event: {}", e);
        }
    });
}

/// Send a message and stream the response.
///
/// The whole conversation of the session is sent to the model (trimmed from
/// the oldest end if it outgrows the context window); `max_tokens` defaults
/// to Settings -> Inference.
#[tauri::command]
pub async fn send_message(
    window: Window,
    state: State<'_, Arc<AppState>>,
    session_id: String,
    content: String,
    use_rag: bool,
    max_tokens: Option<usize>,
) -> CommandResult<i32> {
    if !*state.model_loaded.read().await {
        return Err(CommandError::inference("No model loaded"));
    }

    let history = state
        .storage
        .get_messages(&session_id)
        .map_err(|e| CommandError::storage(e.to_string()))?;
    let user_position = history.len() as i32;
    let assistant_position = user_position + 1;

    let user_msg = StoredMessage::new(session_id.clone(), "user", content.clone(), user_position);
    state
        .storage
        .append_message(&user_msg)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    let prompt = if use_rag {
        with_rag_context(&state, &content)
            .await
            .unwrap_or_else(|| content.clone())
    } else {
        content.clone()
    };

    let mut turns = Vec::new();
    if let Some(prelude) = state.tools.read().await.render_system_prompt() {
        turns.push(ChatTurn::system(prelude));
    }
    turns.extend(history_turns(&history));
    turns.push(ChatTurn::user(prompt));

    let (mut options, max_tool_turns) = {
        let settings = state.settings.read().await;
        (
            settings.sampling_options(),
            settings.tools.max_tool_turns.max(1) as usize,
        )
    };
    if let Some(n) = max_tokens.filter(|n| *n > 0) {
        options.max_tokens = n;
    }

    *state.stop_generation.write().await = false;
    spawn_generation(
        window,
        state.inner().clone(),
        session_id,
        assistant_position,
        turns,
        options,
        max_tool_turns,
        #[cfg(windows)]
        None,
    );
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
async fn process_attachment(
    attachment: &ChatAttachment,
) -> Result<AttachmentContext, CommandError> {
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
            // Ordinary image attachments use OCR.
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
    max_tokens: Option<usize>,
) -> CommandResult<i32> {
    // Check if model is loaded
    if !*state.model_loaded.read().await {
        return Err(CommandError::inference("No model loaded"));
    }

    // Process attachments
    #[cfg(windows)]
    let mut vision = None;
    let mut attachment_contexts = Vec::new();
    for attachment in &attachments {
        #[cfg(windows)]
        if attachment.use_vision {
            if window.label() != "main"
                || attachments.len() != 1
                || !matches!(attachment.attachment_type, AttachmentType::Image)
            {
                return Err(CommandError::invalid_input(
                    "Attach just one image for vision.",
                ));
            }
            let model_path = attachment
                .model_path
                .clone()
                .ok_or_else(|| CommandError::invalid_input("Select a vision model."))?;
            if state.engine.read().await.loaded_model_path().await.as_ref() != Some(&model_path) {
                return Err(CommandError::invalid_input(
                    "Model changed. Select the matching projector again.",
                ));
            }
            vision = Some(clowd_inference::model::vision::VisionInput {
                image: attachment.file_path.clone(),
                model_path,
                projector: attachment
                    .projector
                    .clone()
                    .ok_or_else(|| CommandError::invalid_input("Choose a matching mmproj file."))?,
            });
            continue;
        }
        match process_attachment(attachment).await {
            Ok(ctx) => {
                tracing::info!(
                    "Processed attachment: {} ({} chars)",
                    ctx.file_name,
                    ctx.content.len()
                );
                attachment_contexts.push(ctx);
            }
            Err(e) => {
                tracing::warn!("Failed to process attachment: {}", e);
                // Continue with other attachments
            }
        }
    }

    // Get message count for position
    let messages = state
        .storage
        .get_messages(&session_id)
        .map_err(|e| CommandError::storage(e.to_string()))?;
    let user_position = messages.len() as i32;
    let assistant_position = user_position + 1;

    // Build user message content (with attachment indicator)
    let user_content = if attachments.is_empty() {
        content.clone()
    } else {
        let attachment_names: Vec<_> = attachments
            .iter()
            .map(|a| {
                std::path::Path::new(&a.file_path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("file")
            })
            .collect();
        format!(
            "{}\n\n[Attachments: {}]",
            content,
            attachment_names.join(", ")
        )
    };

    // Store user message
    let user_msg = StoredMessage::new(session_id.clone(), "user", user_content, user_position);
    state
        .storage
        .append_message(&user_msg)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    // Build prompt with attachment context
    let mut prompt = content.clone();

    // Add attachment context
    if !attachment_contexts.is_empty() {
        let attachment_text: String = attachment_contexts
            .iter()
            .map(|ctx| {
                format!(
                    "--- Content from {} (extracted via {}) ---\n{}\n--- End of {} ---",
                    ctx.file_name, ctx.extraction_method, ctx.content, ctx.file_name
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n");

        prompt = format!(
            "The user has provided the following attachments:\n\n{}\n\nUser's message: {}",
            attachment_text, content
        );
    }

    // Add RAG context if enabled
    if use_rag {
        if let Some(with_context) = with_rag_context(&state, &content).await {
            prompt = format!("{}\n\n{}", prompt, with_context);
        }
    }

    let mut turns = history_turns(&messages);
    turns.push(ChatTurn::user(prompt));
    let mut options = state.settings.read().await.sampling_options();
    if let Some(n) = max_tokens.filter(|n| *n > 0) {
        options.max_tokens = n;
    }

    *state.stop_generation.write().await = false;
    spawn_generation(
        window,
        state.inner().clone(),
        session_id,
        assistant_position,
        turns,
        options,
        1,
        #[cfg(windows)]
        vision,
    );

    Ok(assistant_position)
}
