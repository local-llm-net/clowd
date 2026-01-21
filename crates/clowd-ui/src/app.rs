use std::path::PathBuf;
use std::sync::Arc;

use iced::widget::{container, row, scrollable, vertical_rule};
use iced::{Element, Length, Subscription, Task, Theme};
use tracing::info;

use tokio::runtime::Runtime;
use tokio::sync::RwLock;

use clowd_inference::{EmbeddingEngine, InferenceEngine, ModelCatalog};
use clowd_scripting::ScriptingEngine;
use clowd_search::SearchIndex;
use clowd_storage::{SqliteStorage, SqliteVecStorage, Storage, VectorStorage};

use crate::messages::{MatchType, SearchResultData};

use crate::messages::{ChatMessage, DocumentMessage, Message, ModelMessage, SettingsMessage};
use crate::state::{AppState, ModelStatus, View};
use crate::subscriptions;
use crate::theme::{dark_theme, DARK_PALETTE};
use crate::utils::format_file_size;
use crate::views::{self, messages_scrollable_id};

/// Main application struct
pub struct ClowdApp {
    pub state: AppState,
}

impl ClowdApp {
    /// Create a new application
    pub fn new(
        storage: Arc<SqliteStorage>,
        engine: Arc<RwLock<InferenceEngine>>,
        scripting: Arc<ScriptingEngine>,
        runtime: Arc<Runtime>,
        embedding_engine: Arc<RwLock<EmbeddingEngine>>,
        search_index: Arc<SearchIndex>,
        vector_storage: Arc<SqliteVecStorage>,
        models_dir: PathBuf,
    ) -> (Self, Task<Message>) {
        let mut state = AppState::new(
            storage,
            engine,
            scripting,
            runtime,
            embedding_engine.clone(),
            search_index,
            vector_storage,
        );

        // Set paths in settings
        state.settings.data.models_dir = models_dir.to_string_lossy().to_string();

        // Determine embedding model path based on settings
        let embedding_model_path = if !state.settings.data.embedding_model_custom_path.is_empty() {
            // Use custom path if specified
            PathBuf::from(&state.settings.data.embedding_model_custom_path)
        } else {
            // Use catalog model (default: snowflake-arctic-embed-xs)
            models_dir.join("snowflake-arctic-embed-xs-f16.gguf")
        };

        let init_task = if embedding_model_path.exists() {
            // Model exists, load it
            info!("Found embedding model at: {}", embedding_model_path.display());
            let path = embedding_model_path.to_string_lossy().to_string();
            Task::perform(
                async move {
                    let mut eng = embedding_engine.write().await;
                    eng.init(&path).await
                },
                |result| match result {
                    Ok(()) => Message::EmbeddingModelLoaded,
                    Err(e) => Message::EmbeddingModelError(e.to_string()),
                },
            )
        } else if state.settings.data.auto_download_embedding_model {
            // Model not found, auto-download
            info!("Embedding model not found, starting auto-download...");
            state.status_text = "Downloading embedding model...".to_string();

            let model_id = state.settings.data.embedding_model_id.clone();
            let models_dir_clone = models_dir.clone();

            Task::perform(
                async move {
                    download_embedding_model(&models_dir_clone, &model_id).await
                },
                |result| match result {
                    Ok(path) => Message::EmbeddingModelDownloadComplete(path),
                    Err(e) => Message::EmbeddingModelDownloadError(e),
                },
            )
        } else {
            // No model and auto-download disabled
            info!("Embedding model not found and auto-download disabled");
            state.status_text = "Embedding disabled".to_string();
            Task::none()
        };

        (Self { state }, init_task)
    }

    /// Get the application title
    pub fn title(&self) -> String {
        String::from("clowd")
    }

    /// Get the application theme
    pub fn theme(&self) -> Theme {
        dark_theme()
    }

    /// Update the application state based on a message
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Navigate(view) => {
                info!("Navigating to: {:?}", view);
                self.state.current_view = view;
                Task::none()
            }

            Message::Chat(chat_msg) => self.handle_chat_message(chat_msg),

            Message::Documents(doc_msg) => self.handle_document_message(doc_msg),

            Message::Models(model_msg) => self.handle_model_message(model_msg),

            Message::Settings(settings_msg) => self.handle_settings_message(settings_msg),

            Message::SystemStatsUpdated(stats) => {
                self.state.live_stats = stats;
                Task::none()
            }

            Message::Tick(_) => {
                // Animation tick - could update animation state here
                Task::none()
            }

            Message::EmbeddingModelLoaded => {
                info!("Embedding model loaded successfully");
                self.state.embedding_model_loaded = true;
                self.state.status_text = "Embedding model ready".to_string();
                Task::none()
            }

            Message::EmbeddingModelError(e) => {
                tracing::error!("Failed to load embedding model: {}", e);
                self.state.status_text = "Embedding model failed to load".to_string();
                Task::none()
            }

            Message::EmbeddingModelDownloadStarted => {
                info!("Embedding model download started");
                self.state.status_text = "Downloading embedding model...".to_string();
                Task::none()
            }

            Message::EmbeddingModelDownloadProgress { downloaded, total } => {
                let percentage = if total > 0 {
                    (downloaded as f64 / total as f64 * 100.0) as u32
                } else {
                    0
                };
                self.state.status_text = format!("Downloading: {}%", percentage);
                Task::none()
            }

            Message::EmbeddingModelDownloadComplete(path) => {
                info!("Embedding model downloaded to: {}", path);
                self.state.status_text = "Loading embedding model...".to_string();

                // Now load the downloaded model
                let embedding_engine = self.state.embedding_engine.clone();
                Task::perform(
                    async move {
                        let mut eng = embedding_engine.write().await;
                        eng.init(&path).await
                    },
                    |result| match result {
                        Ok(()) => Message::EmbeddingModelLoaded,
                        Err(e) => Message::EmbeddingModelError(e.to_string()),
                    },
                )
            }

            Message::EmbeddingModelDownloadError(e) => {
                tracing::error!("Failed to download embedding model: {}", e);
                self.state.status_text = format!("Download failed: {}", e);
                Task::none()
            }

            Message::None => Task::none(),
        }
    }

    /// Handle chat-related messages
    fn handle_chat_message(&mut self, msg: ChatMessage) -> Task<Message> {
        match msg {
            ChatMessage::InputChanged(text) => {
                self.state.chat.input_text = text;
                Task::none()
            }

            ChatMessage::SendMessage => {
                let input = self.state.chat.input_text.trim().to_string();
                if input.is_empty() && !self.state.chat.has_pending_attachment {
                    return Task::none();
                }

                if !self.state.model_loaded {
                    self.state.status_text = "No model loaded".to_string();
                    return Task::none();
                }

                // Build the full prompt including any attachment
                let prompt = if let Some(path) = &self.state.chat.pending_attachment_path {
                    let file_content = extract_file_content(path, 10000); // Up to 10k chars
                    let filename = self.state.chat.pending_attachment
                        .as_ref()
                        .map(|a| a.filename.as_str())
                        .unwrap_or("attachment");

                    if input.is_empty() {
                        format!(
                            "[Attached file: {}]\n```\n{}\n```\n\nPlease analyze this file.",
                            filename, file_content
                        )
                    } else {
                        format!(
                            "[Attached file: {}]\n```\n{}\n```\n\nUser: {}",
                            filename, file_content, input
                        )
                    }
                } else {
                    input.clone()
                };

                // Clear attachment after including in prompt
                self.state.chat.has_pending_attachment = false;
                self.state.chat.pending_attachment = None;
                self.state.chat.pending_attachment_path = None;

                info!("Sending message (len={})", prompt.len());

                // Display message (without full file content)
                let display_msg = if !input.is_empty() { input.clone() } else { "[Attached file]".to_string() };

                // Check if RAG should be used
                let should_use_rag = self.state.chat.rag_enabled
                    && !self.state.documents.documents.is_empty()
                    && self.state.embedding_model_loaded;

                if should_use_rag {
                    // Perform RAG retrieval first
                    info!("Using RAG - retrieving context for query");
                    self.state.chat.rag_active = true;
                    self.state.status_text = "Retrieving context...".to_string();

                    let embedding_engine = self.state.embedding_engine.clone();
                    let vector_storage = self.state.vector_storage.clone();
                    let search_index = self.state.search_index.clone();
                    let retriever = self.state.retriever.clone();
                    let storage = self.state.storage.clone();
                    let query = prompt.clone();
                    let display_msg_clone = display_msg.clone();

                    // Add user message before retrieval
                    let user_msg_id = self.state.chat.next_message_id();
                    self.state.chat.add_message(user_msg_id, "user", &display_msg, true);

                    // Save user message to storage
                    if let Some(session_id) = &self.state.chat.current_session_id {
                        let stored_msg = clowd_core::StoredMessage::new(
                            session_id.clone(),
                            "user",
                            &display_msg,
                            self.state.chat.messages.len() as i32 - 1,
                        );
                        if let Err(e) = self.state.storage.append_message(&stored_msg) {
                            tracing::error!("Failed to save user message: {}", e);
                        }
                    }

                    self.state.chat.input_text.clear();

                    return Task::perform(
                        async move {
                            // 1. Keyword search via Tantivy
                            let keyword_results = search_index.search_chunks(&query, 10)
                                .unwrap_or_default();

                            // 2. Semantic search if embedding engine is ready
                            let semantic_results = {
                                let engine = embedding_engine.read().await;
                                if engine.is_initialized() {
                                    match engine.embed(&query).await {
                                        Ok(query_vec) => {
                                            vector_storage.search_similar(&query_vec, 10)
                                                .unwrap_or_default()
                                        }
                                        Err(e) => {
                                            tracing::warn!("Query embedding failed: {}", e);
                                            Vec::new()
                                        }
                                    }
                                } else {
                                    Vec::new()
                                }
                            };

                            // 3. Merge with RRF
                            let merged = retriever.merge_results_simple(keyword_results, semantic_results);

                            // 4. Take top 5 and convert to RagContextItem
                            let context: Vec<crate::state::RagContextItem> = merged.into_iter()
                                .take(5)
                                .map(|r| crate::state::RagContextItem {
                                    document_title: r.title,
                                    chunk_text: r.chunk_text,
                                    score: r.combined_score,
                                })
                                .collect();

                            (context, query, display_msg_clone)
                        },
                        |(context, original_prompt, display_msg)| {
                            Message::Chat(ChatMessage::RagContextRetrieved {
                                context,
                                original_prompt,
                                display_msg,
                            })
                        }
                    );
                }

                // No RAG - proceed directly to generation
                // Add user message
                let user_msg_id = self.state.chat.next_message_id();
                self.state.chat.add_message(user_msg_id, "user", &display_msg, true);

                // Save user message to storage
                if let Some(session_id) = &self.state.chat.current_session_id {
                    let stored_msg = clowd_core::StoredMessage::new(
                        session_id.clone(),
                        "user",
                        &display_msg,
                        self.state.chat.messages.len() as i32 - 1,
                    );
                    if let Err(e) = self.state.storage.append_message(&stored_msg) {
                        tracing::error!("Failed to save user message: {}", e);
                    }
                }

                // Clear input and start generating
                self.state.chat.input_text.clear();
                self.state.chat.is_generating = true;

                // Add placeholder for assistant response
                let assistant_msg_id = self.state.chat.next_message_id();
                self.state.chat.add_message(assistant_msg_id, "assistant", "", false);
                self.state.chat.streaming_message_id = Some(assistant_msg_id);

                // Increment request counter and set pending generation
                self.state.chat.request_counter += 1;
                let max_tokens = self.state.settings.data.max_tokens as usize;

                self.state.chat.pending_generation = Some(crate::state::PendingGeneration {
                    prompt,
                    message_id: assistant_msg_id,
                    max_tokens,
                    request_id: self.state.chat.request_counter,
                });

                // Scroll to bottom
                scrollable::snap_to(
                    messages_scrollable_id(),
                    scrollable::RelativeOffset { x: 0.0, y: 1.0 }
                )
            }

            ChatMessage::TokenReceived { token, is_done, msg_id } => {
                // Append the token to the message
                if let Some(id) = msg_id {
                    self.state.chat.append_to_message(id, &token);
                }

                if is_done {
                    // Only clear pending_generation when streaming is complete
                    // This prevents the subscription from being cancelled mid-stream
                    self.state.chat.pending_generation = None;
                    self.state.chat.is_generating = false;
                    self.state.chat.streaming_message_id = None;

                    // Save assistant message to storage
                    if let Some(session_id) = &self.state.chat.current_session_id {
                        if let Some(msg) = msg_id.and_then(|id| {
                            self.state.chat.messages.iter().find(|m| m.id == id)
                        }) {
                            let stored_msg = clowd_core::StoredMessage::new(
                                session_id.clone(),
                                "assistant",
                                &msg.content,
                                self.state.chat.messages.len() as i32 - 1,
                            );
                            if let Err(e) = self.state.storage.append_message(&stored_msg) {
                                tracing::error!("Failed to save assistant message: {}", e);
                            }

                            // Update session timestamp
                            if let Ok(Some(mut session)) = self.state.storage.get_session(session_id) {
                                session.updated_at = chrono::Utc::now();
                                let _ = self.state.storage.update_session(&session);
                            }
                        }
                    }
                }

                // Scroll to bottom to follow the streaming output
                scrollable::snap_to(
                    messages_scrollable_id(),
                    scrollable::RelativeOffset { x: 0.0, y: 1.0 }
                )
            }

            ChatMessage::MessageAdded { id: _, role: _, content: _ } => {
                // Note: Do NOT clear pending_generation here!
                // The subscription checks pending_generation.is_some() each frame,
                // clearing it prematurely would cancel the subscription.
                // It will be cleared when the first TokenReceived arrives.
                Task::none()
            }

            ChatMessage::GenerationError(error) => {
                tracing::error!("Generation error: {}", error);
                self.state.chat.pending_generation = None;
                self.state.chat.is_generating = false;
                self.state.chat.streaming_message_id = None;
                self.state.status_text = format!("Error: {}", error);

                // Update the assistant message with error
                if let Some(id) = self.state.chat.streaming_message_id {
                    self.state.chat.update_message_content(id, &format!("Error: {}", error));
                }
                Task::none()
            }

            ChatMessage::StopGeneration => {
                self.state.chat.is_generating = false;
                self.state.chat.streaming_message_id = None;
                Task::none()
            }

            ChatMessage::NewChat => {
                // Generate new session ID
                let session_id = uuid::Uuid::new_v4().to_string();
                let now = chrono::Utc::now();

                // Create session in storage
                let chat_session = clowd_core::ChatSession {
                    id: session_id.clone(),
                    title: "New Chat".to_string(),
                    model_id: self.state.models.loaded_model_id.clone(),
                    created_at: now,
                    updated_at: now,
                    is_archived: false,
                };

                if let Err(e) = self.state.storage.create_session(&chat_session) {
                    tracing::error!("Failed to save session: {}", e);
                }

                // Create UI session
                let session = crate::state::SessionData {
                    id: session_id.clone(),
                    title: "New Chat".to_string(),
                    updated_at: now.format("%Y-%m-%d %H:%M").to_string(),
                    is_active: true,
                };

                // Mark all other sessions as inactive
                for s in &mut self.state.chat.sessions {
                    s.is_active = false;
                }

                // Add and select new session
                self.state.chat.sessions.insert(0, session);
                self.state.chat.current_session_id = Some(session_id);
                self.state.chat.current_session_title = "New Chat".to_string();
                self.state.chat.messages.clear();
                self.state.chat.input_text.clear();

                info!("Created new chat session");
                Task::none()
            }

            ChatMessage::SelectSession(id) => {
                // Mark selected session as active
                for s in &mut self.state.chat.sessions {
                    s.is_active = s.id == id;
                }

                // Update current session title
                if let Some(s) = self.state.chat.sessions.iter().find(|s| s.id == id) {
                    self.state.chat.current_session_title = s.title.clone();
                }

                self.state.chat.current_session_id = Some(id.clone());
                self.state.chat.messages.clear();

                // Load messages from storage
                let storage = self.state.storage.clone();
                Task::perform(
                    async move {
                        storage.get_messages(&id).ok()
                    },
                    |result: Option<Vec<clowd_core::StoredMessage>>| {
                        if let Some(messages) = result {
                            let chat_messages: Vec<crate::state::ChatMessageData> = messages.into_iter()
                                .enumerate()
                                .map(|(i, m)| crate::state::ChatMessageData {
                                    id: i as i32,
                                    role: m.role.clone(),
                                    content: m.content,
                                    is_user: m.role == "user",
                                    has_thinking: false,
                                    thinking_content: String::new(),
                                    has_attachment: false,
                                    attachment: None,
                                })
                                .collect();
                            Message::Chat(ChatMessage::MessagesLoaded(chat_messages))
                        } else {
                            Message::None
                        }
                    }
                )
            }

            ChatMessage::MessagesLoaded(messages) => {
                self.state.chat.messages = messages;
                // Scroll to bottom after loading messages
                scrollable::snap_to(
                    messages_scrollable_id(),
                    scrollable::RelativeOffset { x: 0.0, y: 1.0 }
                )
            }

            ChatMessage::AttachFile => {
                info!("Opening file picker for attachment");
                Task::perform(
                    async {
                        let file = rfd::AsyncFileDialog::new()
                            .add_filter("Documents", &["pdf", "txt", "md", "docx", "rs", "py", "js", "ts", "json", "html", "css"])
                            .add_filter("All files", &["*"])
                            .pick_file()
                            .await;

                        match file {
                            Some(f) => {
                                let path = f.path().to_path_buf();
                                let filename = path.file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("unknown")
                                    .to_string();
                                let format = path.extension()
                                    .and_then(|e| e.to_str())
                                    .unwrap_or("unknown")
                                    .to_uppercase();
                                let size = std::fs::metadata(&path)
                                    .map(|m| format_file_size(m.len()))
                                    .unwrap_or_else(|_| "Unknown".to_string());

                                ChatMessage::AttachmentSelected { path, filename, format, size }
                            }
                            None => ChatMessage::AttachmentCancelled,
                        }
                    },
                    Message::Chat
                )
            }

            ChatMessage::AttachmentSelected { path, filename, format, size } => {
                info!("Attachment selected: {}", filename);

                // Extract preview text from the file
                let preview = extract_file_preview(&path, 500);

                self.state.chat.has_pending_attachment = true;
                self.state.chat.pending_attachment = Some(crate::state::ChatAttachment {
                    filename,
                    format,
                    preview,
                    size,
                    processing: false,
                });
                self.state.chat.pending_attachment_path = Some(path);

                Task::none()
            }

            ChatMessage::RemoveAttachment => {
                info!("Attachment removed");
                self.state.chat.has_pending_attachment = false;
                self.state.chat.pending_attachment = None;
                self.state.chat.pending_attachment_path = None;
                Task::none()
            }

            ChatMessage::AttachmentCancelled => {
                info!("Attachment selection cancelled");
                Task::none()
            }

            ChatMessage::DeleteSession(id) => {
                info!("Deleting session: {}", id);

                // Delete from storage
                if let Err(e) = self.state.storage.delete_session(&id) {
                    tracing::error!("Failed to delete session from storage: {}", e);
                }

                // Remove from UI state
                self.state.chat.sessions.retain(|s| s.id != id);

                // If deleting current session, clear chat
                if self.state.chat.current_session_id.as_ref() == Some(&id) {
                    self.state.chat.current_session_id = None;
                    self.state.chat.current_session_title.clear();
                    self.state.chat.messages.clear();
                }

                Task::none()
            }

            ChatMessage::RenameSession(new_title) => {
                if let Some(session_id) = &self.state.chat.current_session_id {
                    info!("Renaming session {} to: {}", session_id, new_title);

                    // Update in storage
                    if let Ok(Some(mut session)) = self.state.storage.get_session(session_id) {
                        session.title = new_title.clone();
                        if let Err(e) = self.state.storage.update_session(&session) {
                            tracing::error!("Failed to update session in storage: {}", e);
                        }
                    }

                    // Update in UI state
                    if let Some(s) = self.state.chat.sessions.iter_mut().find(|s| &s.id == session_id) {
                        s.title = new_title.clone();
                    }
                    self.state.chat.current_session_title = new_title;
                }

                Task::none()
            }

            ChatMessage::ToggleRag => {
                self.state.chat.rag_enabled = !self.state.chat.rag_enabled;
                let status = if self.state.chat.rag_enabled { "enabled" } else { "disabled" };
                info!("RAG mode {}", status);
                self.state.status_text = format!("RAG {}", status);
                Task::none()
            }

            ChatMessage::RagContextRetrieved { context, original_prompt, display_msg: _ } => {
                info!("RAG context retrieved: {} items", context.len());
                self.state.chat.rag_active = false;
                self.state.chat.rag_context = context.clone();

                // Format the augmented prompt with context
                let augmented_prompt = if context.is_empty() {
                    // No relevant context found, use original prompt
                    original_prompt
                } else {
                    format_rag_prompt(&context, &original_prompt)
                };

                info!("Augmented prompt length: {}", augmented_prompt.len());

                // Now set up generation
                self.state.chat.is_generating = true;

                // Add placeholder for assistant response
                let assistant_msg_id = self.state.chat.next_message_id();
                self.state.chat.add_message(assistant_msg_id, "assistant", "", false);
                self.state.chat.streaming_message_id = Some(assistant_msg_id);

                // Increment request counter and set pending generation
                self.state.chat.request_counter += 1;
                let max_tokens = self.state.settings.data.max_tokens as usize;

                self.state.chat.pending_generation = Some(crate::state::PendingGeneration {
                    prompt: augmented_prompt,
                    message_id: assistant_msg_id,
                    max_tokens,
                    request_id: self.state.chat.request_counter,
                });

                self.state.status_text = format!("Generating with {} context items...", context.len());

                // Scroll to bottom
                scrollable::snap_to(
                    messages_scrollable_id(),
                    scrollable::RelativeOffset { x: 0.0, y: 1.0 }
                )
            }

            ChatMessage::ClearRagContext => {
                self.state.chat.rag_context.clear();
                Task::none()
            }

            _ => Task::none(),
        }
    }

    /// Handle document-related messages
    fn handle_document_message(&mut self, msg: DocumentMessage) -> Task<Message> {
        match msg {
            DocumentMessage::SearchChanged(query) => {
                self.state.documents.search_query = query;
                Task::none()
            }

            DocumentMessage::Search => {
                let query = self.state.documents.search_query.trim().to_string();
                if query.is_empty() {
                    self.state.documents.search_results.clear();
                    return Task::none();
                }

                info!("Executing search: {}", query);
                self.state.documents.is_searching = true;

                let embedding_engine = self.state.embedding_engine.clone();
                let vector_storage = self.state.vector_storage.clone();
                let search_index = self.state.search_index.clone();
                let retriever = self.state.retriever.clone();

                Task::perform(
                    async move {
                        // 1. Keyword search via Tantivy
                        let keyword_results = search_index.search_chunks(&query, 20)
                            .unwrap_or_default();

                        // 2. Semantic search if embedding engine is ready
                        let semantic_results = {
                            let engine = embedding_engine.read().await;
                            if engine.is_initialized() {
                                match engine.embed(&query).await {
                                    Ok(query_vec) => {
                                        vector_storage.search_similar(&query_vec, 20)
                                            .unwrap_or_default()
                                    }
                                    Err(e) => {
                                        tracing::warn!("Query embedding failed: {}", e);
                                        Vec::new()
                                    }
                                }
                            } else {
                                Vec::new()
                            }
                        };

                        // 3. Merge with RRF
                        let merged = retriever.merge_results_simple(keyword_results, semantic_results);

                        // Convert to display format
                        merged.into_iter().map(|r| SearchResultData {
                            chunk_id: r.chunk_id.to_string(),
                            document_id: r.document_id.to_string(),
                            document_title: r.title,
                            chunk_text: r.chunk_text,
                            score: r.combined_score,
                            match_type: match (r.keyword_score, r.semantic_score) {
                                (Some(_), Some(_)) => MatchType::Hybrid,
                                (Some(_), None) => MatchType::Keyword,
                                _ => MatchType::Semantic,
                            },
                        }).collect::<Vec<_>>()
                    },
                    |results| Message::Documents(DocumentMessage::SearchResults(results))
                )
            }

            DocumentMessage::SearchResults(results) => {
                info!("Search returned {} results", results.len());
                self.state.documents.is_searching = false;
                self.state.documents.search_results = results;
                Task::none()
            }

            DocumentMessage::SearchError(error) => {
                tracing::error!("Search error: {}", error);
                self.state.documents.is_searching = false;
                self.state.status_text = format!("Search error: {}", error);
                Task::none()
            }

            DocumentMessage::ClearSearch => {
                self.state.documents.search_query.clear();
                self.state.documents.search_results.clear();
                Task::none()
            }

            DocumentMessage::DeleteDocument(id) => {
                info!("Deleting document: {}", id);
                self.state.documents.remove_document(&id);

                // Persist deletion to storage
                let storage = self.state.storage.clone();
                let vector_storage = self.state.vector_storage.clone();
                let search_index = self.state.search_index.clone();
                let doc_id_str = id.clone();

                Task::perform(
                    async move {
                        // Parse document UUID
                        let doc_uuid: uuid::Uuid = match doc_id_str.parse() {
                            Ok(id) => id,
                            Err(e) => {
                                tracing::error!("Invalid document ID: {}", e);
                                return;
                            }
                        };

                        // Get chunks before deletion
                        let chunks = storage.get_chunks(doc_uuid).unwrap_or_default();

                        // Delete embeddings from vector storage
                        let chunk_ids: Vec<_> = chunks.iter().map(|c| c.id).collect();
                        if !chunk_ids.is_empty() {
                            if let Err(e) = vector_storage.delete_embeddings_for_document(&chunk_ids) {
                                tracing::warn!("Failed to delete embeddings: {}", e);
                            } else {
                                tracing::info!("Deleted {} embeddings", chunk_ids.len());
                            }
                        }

                        // Delete from search index
                        match search_index.writer(50_000_000) {
                            Ok(mut writer) => {
                                if let Err(e) = search_index.delete_document(&mut writer, doc_uuid) {
                                    tracing::warn!("Failed to delete from search index: {}", e);
                                }
                                if let Err(e) = search_index.commit(&mut writer) {
                                    tracing::warn!("Failed to commit search index: {}", e);
                                } else {
                                    tracing::info!("Removed document from search index");
                                }
                            }
                            Err(e) => {
                                tracing::warn!("Failed to create search writer for deletion: {}", e);
                            }
                        }

                        // Delete document and chunks from SQLite
                        if let Err(e) = storage.delete_document(doc_uuid) {
                            tracing::error!("Failed to delete document from storage: {}", e);
                        } else {
                            tracing::info!("Document deleted from storage: {}", doc_uuid);
                        }
                    },
                    |_| Message::None
                )
            }

            DocumentMessage::AddDocument => {
                info!("Opening file picker for document");
                Task::perform(
                    async {
                        let file = rfd::AsyncFileDialog::new()
                            .add_filter("Documents", &["pdf", "txt", "md", "docx", "doc", "html", "htm"])
                            .add_filter("All files", &["*"])
                            .pick_file()
                            .await;

                        match file {
                            Some(f) => DocumentMessage::FileSelected(f.path().to_path_buf()),
                            None => DocumentMessage::FileCancelled,
                        }
                    },
                    Message::Documents
                )
            }

            DocumentMessage::FileSelected(path) => {
                let filename = path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("unknown")
                    .to_string();

                info!("File selected: {}", filename);

                let doc_id = uuid::Uuid::new_v4().to_string();

                let doc = crate::state::DocumentData {
                    id: doc_id.clone(),
                    title: filename.clone(),
                    format: path.extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("unknown")
                        .to_uppercase(),
                    size: std::fs::metadata(&path)
                        .map(|m| format_file_size(m.len()))
                        .unwrap_or_else(|_| "Unknown".to_string()),
                    chunks: 0,
                    added_at: chrono::Utc::now().format("%Y-%m-%d").to_string(),
                    status: crate::state::DocumentStatus::Processing,
                    preview: "Processing...".to_string(),
                };

                self.state.documents.add_document(doc);
                self.state.status_text = format!("Processing: {}", filename);

                // Set up pending processing for the subscription to pick up
                self.state.documents.request_counter += 1;
                self.state.documents.pending_processing = Some(crate::state::PendingDocumentProcessing {
                    doc_id,
                    path,
                    request_id: self.state.documents.request_counter,
                });

                Task::none()
            }

            DocumentMessage::FileCancelled => {
                info!("File selection cancelled");
                Task::none()
            }

            DocumentMessage::ProcessingUpdate { id, progress } => {
                // Clear pending processing once we start receiving updates
                self.state.documents.pending_processing = None;

                // Update progress
                self.state.documents.processing.insert(id.clone(), progress.clone());

                let stage_name = match progress.stage {
                    crate::state::ProcessingStage::Parsing => "Parsing",
                    crate::state::ProcessingStage::Chunking => "Chunking",
                    crate::state::ProcessingStage::Embedding => "Embedding",
                    crate::state::ProcessingStage::Indexing => "Indexing",
                };
                self.state.status_text = format!("{}: {} chunks", stage_name, progress.chunks_processed);
                Task::none()
            }

            DocumentMessage::ProcessingComplete { id, chunks } => {
                info!("Document processing complete: {} with {} chunks", id, chunks);
                self.state.documents.pending_processing = None;
                self.state.documents.processing.remove(&id);

                // Update document status
                self.state.documents.update_status(&id, crate::state::DocumentStatus::Ready);

                // Update chunk count
                if let Some(doc) = self.state.documents.documents.iter_mut().find(|d| d.id == id) {
                    doc.chunks = chunks;
                    doc.preview = format!("{} chunks indexed", chunks);
                }

                self.state.status_text = "Document ready".to_string();
                Task::none()
            }

            DocumentMessage::DocumentError { id, error } => {
                tracing::error!("Document processing error: {}", error);
                self.state.documents.pending_processing = None;

                if let Some(doc_id) = id {
                    self.state.documents.processing.remove(&doc_id);
                    self.state.documents.update_status(
                        &doc_id,
                        crate::state::DocumentStatus::Error(error.clone())
                    );
                }

                self.state.status_text = format!("Error: {}", error);
                Task::none()
            }

            DocumentMessage::ViewDocument(id) => {
                info!("Viewing document: {}", id);
                self.state.documents.selected_document_id = Some(id.clone());
                self.state.documents.show_detail_view = true;
                self.state.documents.selected_document_chunks.clear();

                let storage = self.state.storage.clone();

                Task::perform(
                    async move {
                        let doc_uuid: uuid::Uuid = match id.parse() {
                            Ok(id) => id,
                            Err(e) => {
                                tracing::error!("Invalid document ID: {}", e);
                                return Err(format!("Invalid document ID: {}", e));
                            }
                        };

                        let chunks = storage.get_chunks(doc_uuid)
                            .map_err(|e| e.to_string())?;

                        let chunk_data: Vec<crate::state::ChunkData> = chunks
                            .into_iter()
                            .map(|c| crate::state::ChunkData {
                                id: c.id.to_string(),
                                position: c.position,
                                text: c.text,
                            })
                            .collect();

                        Ok((id, chunk_data))
                    },
                    |result| match result {
                        Ok((document_id, chunks)) => Message::Documents(DocumentMessage::ChunksLoaded { document_id, chunks }),
                        Err(e) => {
                            tracing::error!("Failed to load chunks: {}", e);
                            Message::None
                        }
                    }
                )
            }

            DocumentMessage::ChunksLoaded { document_id, chunks } => {
                if self.state.documents.selected_document_id.as_ref() == Some(&document_id) {
                    self.state.documents.selected_document_chunks = chunks;
                    info!("Loaded {} chunks for document {}", self.state.documents.selected_document_chunks.len(), document_id);
                }
                Task::none()
            }

            DocumentMessage::BackToList => {
                self.state.documents.show_detail_view = false;
                self.state.documents.selected_document_id = None;
                self.state.documents.selected_document_chunks.clear();
                Task::none()
            }

            _ => Task::none(),
        }
    }

    /// Handle model-related messages
    fn handle_model_message(&mut self, msg: ModelMessage) -> Task<Message> {
        match msg {
            ModelMessage::SelectModel(id) => {
                // If model is ready, load it
                if let Some(model) = self.state.models.get_model(&id) {
                    if model.status == ModelStatus::Ready {
                        return self.handle_model_message(ModelMessage::LoadModel(id));
                    }
                }
                Task::none()
            }

            ModelMessage::LoadModel(model_id) => {
                info!("Loading model: {}", model_id);

                // Update status to Loading
                self.state.models.update_status(&model_id, ModelStatus::Loading);
                self.state.models.loading_model_id = Some(model_id.clone());
                self.state.status_text = "Loading model...".to_string();

                // Clone what we need for the async task
                let engine = self.state.engine.clone();
                let id = model_id.clone();

                // Get the model name for the result
                let name = self.state.models.get_model(&model_id)
                    .map(|m| m.name.clone())
                    .unwrap_or_else(|| model_id.clone());

                // Return async task
                Task::perform(
                    async move {
                        let result = {
                            let engine = engine.write().await;
                            engine.load_model(&id).await
                        };
                        match result {
                            Ok(_) => ModelMessage::ModelLoaded {
                                id: id.clone(),
                                name,
                            },
                            Err(e) => ModelMessage::ModelLoadError {
                                id,
                                error: e.to_string(),
                            },
                        }
                    },
                    Message::Models
                )
            }

            ModelMessage::ModelLoaded { id, name } => {
                info!("Model loaded: {}", name);
                self.state.models.update_status(&id, ModelStatus::Loaded);
                self.state.models.loaded_model_id = Some(id);
                self.state.models.loading_model_id = None;
                self.state.model_loaded = true;
                self.state.current_model_name = name.clone();
                self.state.status_text = format!("{}", name);
                Task::none()
            }

            ModelMessage::ModelLoadError { id, error } => {
                tracing::error!("Model load error: {}", error);
                self.state.models.update_status(&id, ModelStatus::Ready);
                self.state.models.loading_model_id = None;
                self.state.status_text = format!("Error: {}", error);
                Task::none()
            }

            ModelMessage::UnloadModel => {
                info!("Unloading model");
                if let Some(id) = self.state.models.loaded_model_id.take() {
                    self.state.models.update_status(&id, ModelStatus::Ready);
                }
                self.state.model_loaded = false;
                self.state.current_model_name.clear();
                self.state.status_text = "Ready".to_string();
                Task::none()
            }

            _ => Task::none(),
        }
    }

    /// Handle settings-related messages
    fn handle_settings_message(&mut self, msg: SettingsMessage) -> Task<Message> {
        match msg {
            SettingsMessage::SelectTab(tab) => {
                info!("Settings tab changed to: {:?}", tab);
                self.state.settings.current_tab = tab;
                Task::none()
            }
            SettingsMessage::SaveSettings => {
                self.state.settings.clear_modified();
                Task::none()
            }
            SettingsMessage::ResetSettings => {
                self.state.settings.data = Default::default();
                self.state.settings.mark_modified();
                Task::none()
            }
            // Inference settings
            SettingsMessage::PreferGpuChanged(v) => {
                self.state.settings.data.prefer_gpu = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            SettingsMessage::UseMmapChanged(v) => {
                self.state.settings.data.use_mmap = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            SettingsMessage::ThreadsChanged(v) => {
                self.state.settings.data.n_threads = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            SettingsMessage::ContextSizeChanged(v) => {
                self.state.settings.data.default_context_size = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            SettingsMessage::MaxTokensChanged(v) => {
                self.state.settings.data.max_tokens = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            SettingsMessage::BatchSizeChanged(v) => {
                self.state.settings.data.batch_size = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            SettingsMessage::TemperatureChanged(v) => {
                self.state.settings.data.temperature = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            SettingsMessage::TopPChanged(v) => {
                self.state.settings.data.top_p = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            SettingsMessage::TopKChanged(v) => {
                self.state.settings.data.top_k = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            // Embedding model settings
            SettingsMessage::EmbeddingModelIdChanged(v) => {
                self.state.settings.data.embedding_model_id = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            SettingsMessage::EmbeddingModelCustomPathChanged(v) => {
                self.state.settings.data.embedding_model_custom_path = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            SettingsMessage::AutoDownloadEmbeddingChanged(v) => {
                self.state.settings.data.auto_download_embedding_model = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            // Chunking settings
            SettingsMessage::ChunkSizeChanged(v) => {
                self.state.settings.data.chunk_size = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            SettingsMessage::ChunkOverlapChanged(v) => {
                self.state.settings.data.chunk_overlap = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            SettingsMessage::MinChunkSizeChanged(v) => {
                self.state.settings.data.min_chunk_size = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            // Retrieval settings
            SettingsMessage::KeywordWeightChanged(v) => {
                self.state.settings.data.keyword_weight = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            SettingsMessage::SemanticWeightChanged(v) => {
                self.state.settings.data.semantic_weight = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            SettingsMessage::RetrievalTopKChanged(v) => {
                self.state.settings.data.retrieval_top_k = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            SettingsMessage::RrfKChanged(v) => {
                self.state.settings.data.rrf_k = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            // API settings
            SettingsMessage::ApiEnabledChanged(v) => {
                self.state.settings.data.api_enabled = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            SettingsMessage::ApiPortChanged(v) => {
                self.state.settings.data.api_port = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            // Appearance settings
            SettingsMessage::FontSizeChanged(v) => {
                self.state.settings.data.font_size = v;
                self.state.settings.mark_modified();
                Task::none()
            }
            _ => Task::none(),
        }
    }

    /// Render the application view
    pub fn view(&self) -> Element<'_, Message> {
        let sidebar = views::sidebar_view(&self.state);

        let content: Element<'_, Message> = match self.state.current_view {
            View::Chat => views::chat_view(&self.state).map(Message::Chat),
            View::Documents => views::documents_view(&self.state).map(Message::Documents),
            View::Models => views::models_view(&self.state).map(Message::Models),
            View::Settings => views::settings_view(&self.state).map(Message::Settings),
        };

        let main_content = container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(iced::Background::Color(DARK_PALETTE.bg_primary)),
                ..Default::default()
            });

        row![
            sidebar,
            vertical_rule(1),
            main_content,
        ]
        .into()
    }

    /// Get active subscriptions
    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            // System stats subscription (always active)
            subscriptions::system_stats_subscription(),

            // Chat streaming (when there's a pending generation)
            subscriptions::chat_streaming_subscription(
                self.state.chat.pending_generation.clone(),
                self.state.engine.clone(),
            ).map(Message::Chat),

            // Download progress (when downloading)
            subscriptions::download_subscription(&self.state.models.downloading)
                .map(Message::Models),

            // Document processing (when there's a pending document)
            subscriptions::document_processing_subscription(
                self.state.documents.pending_processing.clone(),
                self.state.storage.clone(),
                self.state.engine.clone(),
                self.state.embedding_engine.clone(),
                self.state.vector_storage.clone(),
                self.state.search_index.clone(),
            ).map(Message::Documents),
        ])
    }
}

/// Download embedding model from HuggingFace
async fn download_embedding_model(models_dir: &PathBuf, model_id: &str) -> Result<String, String> {
    info!("Downloading embedding model: {} to {:?}", model_id, models_dir);

    // Create a catalog with the models directory
    let mut catalog = ModelCatalog::new(models_dir);

    // Refresh available models to populate the catalog
    catalog.refresh_available().await
        .map_err(|e| format!("Failed to refresh model catalog: {}", e))?;

    // Get model info
    let model_info = catalog.get_model(model_id)
        .ok_or_else(|| format!("Model {} not found in catalog", model_id))?;

    info!("Found model in catalog: {} - {}", model_info.name, model_info.hf_repo);

    // Download the model
    let installed = catalog.download_model(model_id, "f16", None).await
        .map_err(|e| format!("Failed to download model: {}", e))?;

    info!("Model downloaded to: {}", installed.local_path);
    Ok(installed.local_path)
}

/// Extract a preview (first N characters) of a file's text content
fn extract_file_preview(path: &std::path::Path, max_chars: usize) -> String {
    let content = extract_file_content(path, max_chars * 2);
    if content.len() > max_chars {
        format!("{}...", &content[..max_chars])
    } else {
        content
    }
}

/// Extract text content from a file (up to max_chars)
fn extract_file_content(path: &std::path::Path, max_chars: usize) -> String {
    use clowd_core::chunking::ChunkingConfig;
    use clowd_core::ingest::{prepare_file, IngestionOptions};

    let options = IngestionOptions {
        chunking_config: ChunkingConfig {
            chunk_size: max_chars,
            chunk_overlap: 0,
            min_chunk_size: 10,
            separators: vec![
                "\n\n".to_string(),
                "\n".to_string(),
                " ".to_string(),
            ],
        },
        generate_embeddings: false,
        index_fulltext: false,
        source: Some("attachment".to_string()),
    };

    match prepare_file(path, options) {
        Ok(prepared) => {
            let full_text: String = prepared.chunks.iter()
                .map(|c| c.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");

            if full_text.len() > max_chars {
                full_text[..max_chars].to_string()
            } else {
                full_text
            }
        }
        Err(_) => {
            // Fallback: try reading as plain text
            std::fs::read_to_string(path)
                .map(|s| {
                    if s.len() > max_chars {
                        s[..max_chars].to_string()
                    } else {
                        s
                    }
                })
                .unwrap_or_else(|_| "[Could not read file]".to_string())
        }
    }
}

/// Format the RAG prompt with context from documents
fn format_rag_prompt(context: &[crate::state::RagContextItem], query: &str) -> String {
    let mut prompt = String::from(
        "Use the following context from the user's documents to help answer their question.\n\
         If the context is not relevant, you may ignore it.\n\n\
         --- CONTEXT FROM DOCUMENTS ---\n"
    );

    for (i, item) in context.iter().enumerate() {
        prompt.push_str(&format!(
            "\n[Source {}: {}]\n{}\n",
            i + 1,
            item.document_title,
            item.chunk_text
        ));
    }

    prompt.push_str("\n--- END CONTEXT ---\n\n");
    prompt.push_str("User question: ");
    prompt.push_str(query);

    prompt
}
