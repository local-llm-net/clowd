//! clowd: Local AI assistant with hardware-adaptive inference.

use mimalloc::MiMalloc;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

use anyhow::Result;
use chrono::Utc;
use clowd_core::{
    clowd_home, detect_system_info, format_bytes, get_live_stats, is_ocr_available, prepare_file,
    ChatSession, Config, DocFilter, Document, DocumentStatus, GpuVendor, IngestionOptions, StoredMessage,
};
use clowd_inference::{HFClient, InferenceEngine};
use clowd_scripting::ScriptingEngine;
use clowd_storage::{SqliteStorage, Storage};
use slint::{Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use tokio::runtime::Runtime;
use tokio::sync::RwLock;
use tracing::{error, info, warn};
use walkdir::WalkDir;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

slint::include_modules!();

/// Format file size in human-readable form
fn format_file_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

/// Messages from async tasks to the UI
enum UiMessage {
    /// Streaming chat token received
    ChatToken { token: String, is_done: bool, msg_id: Option<String> },
    /// Model load completed
    ModelLoaded { index: usize, model_id: String },
    /// Model load failed
    ModelLoadError { index: usize, error: String },
    /// Download progress update
    DownloadProgress {
        index: usize,
        percentage: f32,
        status_text: String,
    },
    /// Download completed
    DownloadComplete { index: usize, model_path: String },
    /// Download failed
    DownloadError { index: usize, error: String },
    /// Script execution result
    ScriptResult { result: String, error: Option<String>, msg_id: Option<String> },
    /// Document added successfully (initially with processing status)
    DocumentAdded { doc: DocumentData },
    /// Document processing status update
    DocumentProcessing { id: String, status: String, chunks: i32, preview: String },
    /// Document operation cancelled (resets UI state)
    DocumentCancelled,
    /// Document processing failed
    DocumentError { error: String },
}

/// Parsed chat command
enum ChatCommand {
    /// Regular chat message
    Message(String),
    /// Run a script by name: /run <script_name>
    RunScript { name: String },
    /// Run inline code: /run inline: <code>
    RunInline { code: String },
    /// List available scripts: /scripts
    ListScripts,
    /// Show help: /help
    Help,
}

/// Parse user input for commands
fn parse_command(input: &str) -> ChatCommand {
    let input = input.trim();

    if input.starts_with("/run ") {
        let rest = &input[5..].trim();
        if rest.starts_with("inline:") {
            let code = rest[7..].trim().to_string();
            ChatCommand::RunInline { code }
        } else {
            ChatCommand::RunScript { name: rest.to_string() }
        }
    } else if input == "/scripts" {
        ChatCommand::ListScripts
    } else if input == "/help" {
        ChatCommand::Help
    } else {
        ChatCommand::Message(input.to_string())
    }
}

/// Get HuggingFace repo ID for a model
fn get_hf_repo(model_id: &str) -> Option<&'static str> {
    match model_id {
        // Tiny models for fast testing
        "tinygemma3" => Some("ggml-org/tinygemma3-GGUF"),
        "qwen3-0.6b" => Some("MaziyarPanahi/Qwen3-0.6B-GGUF"),
        // Small models
        "tinyllama-1.1b" => Some("TheBloke/TinyLlama-1.1B-Chat-v1.0-GGUF"),
        "qwen3-1.7b" => Some("MaziyarPanahi/Qwen3-1.7B-GGUF"),
        _ => None,
    }
}

/// Check if a filename matches a model ID
fn model_matches_file(model_id: &str, filename: &str) -> bool {
    let filename_lower = filename.to_lowercase();
    let model_lower = model_id.to_lowercase();

    // Direct match on model ID
    if filename_lower.contains(&model_lower) {
        return true;
    }

    // Handle specific mappings
    match model_id {
        "tinygemma3" => filename_lower.contains("tinygemma3"),
        "qwen3-0.6b" => filename_lower.contains("qwen3-0.6b") || filename_lower.contains("qwen3_0.6b"),
        "tinyllama-1.1b" => filename_lower.contains("tinyllama") && filename_lower.contains("1.1b"),
        "qwen3-1.7b" => filename_lower.contains("qwen3-1.7b") || filename_lower.contains("qwen3_1.7b"),
        _ => false,
    }
}

/// Scan models directory and update model statuses based on what's downloaded
fn scan_local_models(models: &Rc<VecModel<ModelInfoData>>, models_dir: &Path) {
    if !models_dir.exists() {
        return;
    }

    // Collect all .gguf files
    let mut gguf_files: Vec<String> = Vec::new();
    for entry in WalkDir::new(models_dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().map(|ext| ext == "gguf").unwrap_or(false))
    {
        let filename = entry.file_name().to_string_lossy().to_lowercase();
        gguf_files.push(filename);
    }

    info!("Found {} GGUF files in models directory", gguf_files.len());

    // Update model statuses
    for i in 0..models.row_count() {
        if let Some(mut model) = models.row_data(i) {
            let model_id = model.id.to_string();

            // Check if any downloaded file matches this model
            let is_downloaded = gguf_files.iter().any(|f| model_matches_file(&model_id, f));

            if is_downloaded && model.status == "available" {
                model.status = SharedString::from("ready");
                models.set_row_data(i, model);
                info!("Model {} detected as downloaded", model_id);
            }
        }
    }
}

/// Application state
struct AppState {
    messages: Rc<VecModel<ChatMessageData>>,
    models: Rc<VecModel<ModelInfoData>>,
    sessions: Rc<VecModel<SessionData>>,
    documents: Rc<VecModel<DocumentData>>,
    next_message_id: RefCell<i32>,
    current_session_id: RefCell<Option<String>>,
    storage: Arc<SqliteStorage>,
}

impl AppState {
    fn new(storage: SqliteStorage) -> Self {
        Self {
            messages: Rc::new(VecModel::default()),
            models: Rc::new(VecModel::default()),
            sessions: Rc::new(VecModel::default()),
            documents: Rc::new(VecModel::default()),
            next_message_id: RefCell::new(0),
            current_session_id: RefCell::new(None),
            storage: Arc::new(storage),
        }
    }

    /// Refresh the documents list from storage
    fn refresh_documents(&self) {
        let filter = DocFilter::default();
        match self.storage.list_documents(&filter) {
            Ok(docs) => {
                info!("Loaded {} documents from storage", docs.len());

                // Clear existing and push new items (alternative to set_vec)
                while self.documents.row_count() > 0 {
                    self.documents.remove(0);
                }

                for doc in &docs {
                    let doc_data = document_to_ui(doc);
                    info!("Adding document to model: {} ({})", doc_data.title, doc_data.format);
                    self.documents.push(doc_data);
                }

                info!("Documents VecModel now has {} items", self.documents.row_count());
            }
            Err(e) => {
                error!("Failed to load documents: {}", e);
            }
        }
    }

    fn add_message(&self, role: &str, content: &str) -> i32 {
        let mut id = self.next_message_id.borrow_mut();
        let msg_id = *id;
        *id += 1;

        let msg = ChatMessageData {
            id: msg_id,
            role: SharedString::from(role),
            content: SharedString::from(content),
            is_user: role == "user",
            has_thinking: false,
            thinking_content: SharedString::new(),
            has_attachment: false,
            attachment: ChatAttachment::default(),
        };
        self.messages.push(msg);
        msg_id
    }

    /// Refresh the sessions list from storage
    fn refresh_sessions(&self) {
        if let Ok(sessions) = self.storage.list_sessions(50) {
            let current_id = self.current_session_id.borrow().clone();
            let session_data: Vec<SessionData> = sessions
                .iter()
                .map(|s| SessionData {
                    id: SharedString::from(&s.id),
                    title: SharedString::from(&s.title),
                    updated_at: SharedString::from(format_time_ago(s.updated_at)),
                    is_active: current_id.as_ref() == Some(&s.id),
                })
                .collect();
            self.sessions.set_vec(session_data);
        }
    }

    /// Create a new chat session, returns (session_id, title)
    fn new_session(&self) -> (String, String) {
        let session = ChatSession::new("New Chat");
        let title = session.title.clone();
        if let Err(e) = self.storage.create_session(&session) {
            warn!("Failed to create session: {}", e);
        }
        self.current_session_id.replace(Some(session.id.clone()));
        self.messages.set_vec(vec![]);
        *self.next_message_id.borrow_mut() = 0;
        self.refresh_sessions();
        (session.id, title)
    }

    /// Load an existing session, returns the session title
    fn load_session(&self, id: &str) -> Option<String> {
        if let Ok(Some(session)) = self.storage.get_session(&id.to_string()) {
            self.current_session_id.replace(Some(id.to_string()));

            // Load messages
            if let Ok(msgs) = self.storage.get_messages(&id.to_string()) {
                let chat_msgs: Vec<ChatMessageData> = msgs
                    .iter()
                    .map(|m| ChatMessageData {
                        id: m.position,
                        role: SharedString::from(&m.role),
                        content: SharedString::from(&m.content),
                        is_user: m.role == "user",
                        has_thinking: false,
                        thinking_content: SharedString::new(),
                        has_attachment: false,
                        attachment: ChatAttachment::default(),
                    })
                    .collect();
                self.messages.set_vec(chat_msgs);
                *self.next_message_id.borrow_mut() = msgs.len() as i32;
            }
            self.refresh_sessions();
            info!("Loaded session: {} ({})", session.title, id);
            return Some(session.title);
        }
        None
    }

    /// Get the current session title
    fn current_title(&self) -> String {
        if let Some(id) = self.current_session_id.borrow().clone() {
            if let Ok(Some(session)) = self.storage.get_session(&id) {
                return session.title;
            }
        }
        "New Chat".to_string()
    }

    /// Rename the current session
    fn rename_current_session(&self, new_title: &str) {
        if let Some(id) = self.current_session_id.borrow().clone() {
            if let Ok(Some(mut session)) = self.storage.get_session(&id) {
                session.title = new_title.to_string();
                session.updated_at = Utc::now();
                if let Err(e) = self.storage.update_session(&session) {
                    warn!("Failed to rename session: {}", e);
                }
                self.refresh_sessions();
            }
        }
    }

    /// Auto-generate title from first message (truncate to ~30 chars)
    fn auto_title(first_message: &str) -> String {
        let title: String = first_message.chars().take(30).collect();
        if first_message.len() > 30 {
            format!("{}...", title)
        } else {
            title
        }
    }

    /// Persist a message to the current session
    fn persist_message(&self, role: &str, content: &str, position: i32) -> Option<String> {
        let session_id = self.current_session_id.borrow().clone()?;

        let msg = StoredMessage::new(session_id.clone(), role, content, position);
        let msg_id = msg.id.clone();

        if let Err(e) = self.storage.append_message(&msg) {
            warn!("Failed to persist message: {}", e);
            return None;
        }

        // Update session title if this is the first user message
        if role == "user" && position == 0 {
            if let Ok(Some(mut session)) = self.storage.get_session(&session_id) {
                session.title = Self::auto_title(content);
                session.updated_at = Utc::now();
                let _ = self.storage.update_session(&session);
                self.refresh_sessions();
            }
        }

        Some(msg_id)
    }

    /// Update a message's content (for streaming)
    fn update_message_content(&self, msg_id: &str, content: &str) {
        if let Err(e) = self.storage.update_message_content(msg_id, content) {
            warn!("Failed to update message: {}", e);
        }

        // Update session timestamp
        if let Some(session_id) = self.current_session_id.borrow().clone() {
            if let Ok(Some(mut session)) = self.storage.get_session(&session_id) {
                session.updated_at = Utc::now();
                let _ = self.storage.update_session(&session);
            }
        }
    }
}

/// Convert a Document to DocumentData for the UI
fn document_to_ui(doc: &Document) -> DocumentData {
    document_to_ui_with_chunks(doc, 0, String::new())
}

/// Convert a Document to DocumentData for the UI with chunk info
fn document_to_ui_with_chunks(doc: &Document, chunk_count: i32, preview: String) -> DocumentData {
    // Determine format string from source path or default
    let format = doc
        .source
        .as_ref()
        .and_then(|s| std::path::Path::new(s).extension())
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_else(|| "txt".to_string());

    // Map to simplified format categories
    let format = match format.as_str() {
        "png" | "jpg" | "jpeg" | "tiff" | "bmp" | "webp" | "gif" => "image",
        other => other,
    };

    let status = match doc.status {
        DocumentStatus::Pending | DocumentStatus::Processing => "processing",
        DocumentStatus::Indexed => "ready",
        DocumentStatus::Failed => "error",
    };

    DocumentData {
        id: SharedString::from(doc.id.to_string()),
        title: SharedString::from(&doc.title),
        format: SharedString::from(format),
        size: SharedString::from("—"), // Would need to store file size
        chunks: chunk_count,
        added_at: SharedString::from(format_time_ago(doc.created_at)),
        status: SharedString::from(status),
        preview: SharedString::from(preview),
    }
}

/// Format a timestamp as "time ago" string
fn format_time_ago(dt: chrono::DateTime<Utc>) -> String {
    let now = Utc::now();
    let duration = now.signed_duration_since(dt);

    if duration.num_minutes() < 1 {
        "Just now".to_string()
    } else if duration.num_minutes() < 60 {
        format!("{}m ago", duration.num_minutes())
    } else if duration.num_hours() < 24 {
        format!("{}h ago", duration.num_hours())
    } else if duration.num_days() < 7 {
        format!("{}d ago", duration.num_days())
    } else {
        dt.format("%b %d").to_string()
    }
}

/// Convert Config to SettingsData for the UI
fn config_to_settings_data(config: &Config) -> SettingsData {
    SettingsData {
        data_dir: SharedString::from(config.data_dir.to_string_lossy().to_string()),
        models_dir: SharedString::from(config.models_dir.to_string_lossy().to_string()),
        sqlite_filename: SharedString::from(&config.storage.sqlite_filename),
        duckdb_filename: SharedString::from(&config.storage.duckdb_filename),
        default_context_size: config.inference.default_context_size as i32,
        max_tokens: config.inference.max_tokens as i32,
        prefer_gpu: config.inference.prefer_gpu,
        temperature: config.inference.temperature,
        top_p: config.inference.top_p,
        top_k: config.inference.top_k as i32,
        batch_size: config.inference.batch_size as i32,
        n_threads: config.inference.n_threads as i32,
        use_mmap: config.inference.use_mmap,
        chunk_size: config.chunking.chunk_size as i32,
        chunk_overlap: config.chunking.chunk_overlap as i32,
        min_chunk_size: config.chunking.min_chunk_size as i32,
        keyword_weight: config.retrieval.keyword_weight,
        semantic_weight: config.retrieval.semantic_weight,
        retrieval_top_k: config.retrieval.top_k as i32,
        rrf_k: config.retrieval.rrf_k,
        api_enabled: config.api.enabled,
        api_port: config.api.port as i32,
        api_host: SharedString::from(&config.api.host),
        theme: SharedString::from(config.appearance.theme.as_str()),
        font_size: config.appearance.font_size as i32,
    }
}

/// Convert SettingsData from UI to Config
fn settings_data_to_config(settings: &SettingsData) -> Config {
    use clowd_core::config::*;
    use std::path::PathBuf;

    Config {
        data_dir: PathBuf::from(settings.data_dir.as_str()),
        models_dir: PathBuf::from(settings.models_dir.as_str()),
        storage: StorageConfig {
            sqlite_filename: settings.sqlite_filename.to_string(),
            duckdb_filename: settings.duckdb_filename.to_string(),
        },
        inference: InferenceConfig {
            default_context_size: settings.default_context_size as usize,
            max_tokens: settings.max_tokens as usize,
            prefer_gpu: settings.prefer_gpu,
            temperature: settings.temperature,
            top_p: settings.top_p,
            top_k: settings.top_k as u32,
            batch_size: settings.batch_size as usize,
            n_threads: settings.n_threads as u32,
            use_mmap: settings.use_mmap,
        },
        chunking: ChunkingConfig {
            chunk_size: settings.chunk_size as usize,
            chunk_overlap: settings.chunk_overlap as usize,
            min_chunk_size: settings.min_chunk_size as usize,
        },
        retrieval: RetrievalConfig {
            keyword_weight: settings.keyword_weight,
            semantic_weight: settings.semantic_weight,
            top_k: settings.retrieval_top_k as usize,
            rrf_k: settings.rrf_k,
        },
        api: ApiConfig {
            enabled: settings.api_enabled,
            port: settings.api_port as u16,
            host: settings.api_host.to_string(),
        },
        appearance: AppearanceConfig {
            theme: Theme::from_str(settings.theme.as_str()),
            font_size: settings.font_size as u32,
        },
    }
}

/// Copy a directory recursively
fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_recursive(&path, &dst_path)?;
        } else {
            std::fs::copy(&path, &dst_path)?;
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    // Initialize logging
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "clowd=info,mullama=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    info!("Starting clowd...");

    // Initialize data directory (uses $CLOWD_HOME or ~/.clowd)
    let data_dir = clowd_home();
    std::fs::create_dir_all(&data_dir)?;
    info!("Data directory: {}", data_dir.display());

    // Create models directory
    let models_dir = data_dir.join("models");
    std::fs::create_dir_all(&models_dir)?;

    // Migrate models from old location if needed
    if let Some(old_data_dir) = dirs::data_local_dir() {
        let old_models_dir = old_data_dir.join("clowd").join("models");
        if old_models_dir.exists() && old_models_dir != models_dir {
            // Check if old directory has subdirs (model folders)
            if let Ok(entries) = std::fs::read_dir(&old_models_dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let path = entry.path();
                    if path.is_dir() {
                        let dir_name = path.file_name().unwrap_or_default();
                        let new_path = models_dir.join(dir_name);
                        if !new_path.exists() {
                            info!("Migrating model folder: {:?}", dir_name);
                            // Copy the directory recursively
                            if let Err(e) = copy_dir_recursive(&path, &new_path) {
                                warn!("Failed to migrate {:?}: {}", dir_name, e);
                            }
                        }
                    }
                }
            }
        }
    }

    // Create tokio runtime for async operations
    let runtime = Arc::new(Runtime::new()?);

    // Create inference engine
    let engine = Arc::new(RwLock::new(InferenceEngine::new()));
    info!("Inference engine initialized");

    // Create scripting engine
    let scripting = Arc::new(ScriptingEngine::new(engine.clone()));
    info!("Scripting engine initialized, scripts dir: {:?}", scripting.scripts_dir());

    // Create channel for UI messages
    let (ui_tx, ui_rx): (Sender<UiMessage>, Receiver<UiMessage>) = mpsc::channel();

    // Detect system hardware
    let system_info = detect_system_info();

    // Load configuration (from ~/.clowd/config.toml or defaults)
    let config = Config::load();
    info!("Configuration loaded from: {}", Config::config_path().display());

    // Initialize storage
    let db_path = data_dir.join("clowd.db");
    let storage = SqliteStorage::new(&db_path)?;
    storage.init()?;
    info!("Storage initialized at: {}", db_path.display());

    // Create application state
    let state = Rc::new(AppState::new(storage));

    // Load existing sessions
    state.refresh_sessions();

    // If there are sessions, load the most recent one; otherwise show welcome message
    let initial_title = {
        let sessions = state.storage.list_sessions(1).unwrap_or_default();
        if let Some(recent) = sessions.first() {
            state.load_session(&recent.id).unwrap_or_else(|| "New Chat".to_string())
        } else {
            // No sessions yet - add welcome message (won't be persisted)
            state.add_message(
                "assistant",
                "Hello! I'm clowd, your local AI assistant. To get started, go to the Models tab and download a model.",
            );
            "New Chat".to_string()
        }
    };

    // Add available models - ordered by size (smallest first for fast testing)
    state.models.push(ModelInfoData {
        id: SharedString::from("tinygemma3"),
        name: SharedString::from("TinyGemma3 (45 MB)"),
        size: SharedString::from("45 MB"),
        status: SharedString::from("available"),
        compatibility: SharedString::from(compatibility_text(&system_info, 100 * 1024 * 1024)),
    });

    state.models.push(ModelInfoData {
        id: SharedString::from("qwen3-0.6b"),
        name: SharedString::from("Qwen3 0.6B"),
        size: SharedString::from("~330 MB"),
        status: SharedString::from("available"),
        compatibility: SharedString::from(compatibility_text(&system_info, 512 * 1024 * 1024)),
    });

    state.models.push(ModelInfoData {
        id: SharedString::from("tinyllama-1.1b"),
        name: SharedString::from("TinyLlama 1.1B"),
        size: SharedString::from("~670 MB"),
        status: SharedString::from("available"),
        compatibility: SharedString::from(compatibility_text(&system_info, 1024 * 1024 * 1024)),
    });

    state.models.push(ModelInfoData {
        id: SharedString::from("qwen3-1.7b"),
        name: SharedString::from("Qwen3 1.7B"),
        size: SharedString::from("~1.0 GB"),
        status: SharedString::from("available"),
        compatibility: SharedString::from(compatibility_text(&system_info, 2 * 1024 * 1024 * 1024)),
    });

    // Scan for already-downloaded models and mark them as ready
    scan_local_models(&state.models, &models_dir);

    // Create UI
    let app = App::new()?;

    // Set system info
    let gpu_name = match system_info.gpu_vendor {
        GpuVendor::Nvidia => "NVIDIA GPU",
        GpuVendor::Amd => "AMD GPU",
        GpuVendor::AppleSilicon => "Apple Silicon",
        GpuVendor::IntelArc => "Intel Arc",
        GpuVendor::None => "No GPU (CPU only)",
    };

    app.set_system_info(SystemInfoData {
        ram_total: SharedString::from(format_bytes(system_info.ram_bytes)),
        ram_available: SharedString::from(format_bytes(system_info.ram_available_bytes)),
        cpu_cores: system_info.cpu_cores as i32,
        cpu_name: SharedString::from(&system_info.cpu_name),
        gpu_name: SharedString::from(gpu_name),
        storage_available: SharedString::from(format_bytes(system_info.storage_available_bytes)),
    });

    // Set RAM usage in status bar
    app.set_ram_usage(SharedString::from(format!(
        "{} / {}",
        format_bytes(system_info.ram_bytes - system_info.ram_available_bytes),
        format_bytes(system_info.ram_bytes)
    )));

    // Bind models and messages
    app.set_messages(ModelRc::from(state.messages.clone()));
    app.set_models(ModelRc::from(state.models.clone()));
    app.set_sessions(ModelRc::from(state.sessions.clone()));

    // Load documents BEFORE binding to test if that helps
    info!("Loading documents BEFORE binding to app...");
    state.refresh_documents();
    info!("Documents loaded: {} items in state.documents", state.documents.row_count());

    // For documents, create ModelRc from pre-populated VecModel
    let documents_model = ModelRc::from(state.documents.clone());
    app.set_documents(documents_model);
    app.set_current_session_title(SharedString::from(&initial_title));

    info!("Bound documents model with {} items", state.documents.row_count());

    // Set OCR status
    let ocr_status = if is_ocr_available() {
        "available"
    } else {
        "not available"
    };
    app.set_ocr_status(SharedString::from(ocr_status));

    // Set initial settings from loaded config
    app.set_settings(config_to_settings_data(&config));

    // Store config reference for settings callbacks
    let config = Rc::new(RefCell::new(config));

    // Set up polling timer for UI messages
    let state_for_timer = state.clone();
    let app_weak_for_timer = app.as_weak();
    let ui_rx = Rc::new(RefCell::new(ui_rx));
    let ui_rx_clone = ui_rx.clone();

    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(50),
        move || {
            // Check for messages from async tasks
            while let Ok(msg) = ui_rx_clone.borrow_mut().try_recv() {
                match msg {
                    UiMessage::ChatToken { token, is_done, msg_id } => {
                        // Append token to the last message (assistant's response)
                        let mut final_content = String::new();
                        if let Some(last_idx) = state_for_timer.messages.row_count().checked_sub(1)
                        {
                            if let Some(mut last_msg) = state_for_timer.messages.row_data(last_idx) {
                                if !last_msg.is_user {
                                    // Append token to existing content
                                    let mut content = last_msg.content.to_string();
                                    content.push_str(&token);
                                    last_msg.content = SharedString::from(&content);
                                    state_for_timer.messages.set_row_data(last_idx, last_msg);
                                    final_content = content;
                                }
                            }
                        }

                        if is_done {
                            // Persist final message content to database
                            if let Some(msg_id) = msg_id {
                                state_for_timer.update_message_content(&msg_id, &final_content);
                            }
                            state_for_timer.refresh_sessions();

                            if let Some(app) = app_weak_for_timer.upgrade() {
                                app.set_is_generating(false);
                            }
                        }
                    }
                    UiMessage::ModelLoaded { index, model_id } => {
                        // Get the friendly model name for display
                        let model_name = if let Some(m) = state_for_timer.models.row_data(index) {
                            let mut m = m;
                            m.status = SharedString::from("loaded");
                            state_for_timer.models.set_row_data(index, m.clone());
                            m.name.to_string()
                        } else {
                            model_id.clone()
                        };

                        if let Some(app) = app_weak_for_timer.upgrade() {
                            app.set_model_loaded(true);
                            app.set_current_model_name(SharedString::from(&model_name));
                            app.set_status_text(SharedString::from(format!("Loaded: {}", model_id)));
                        }
                    }
                    UiMessage::ModelLoadError { index, error } => {
                        if let Some(mut m) = state_for_timer.models.row_data(index) {
                            m.status = SharedString::from("ready");
                            state_for_timer.models.set_row_data(index, m);
                        }
                        if let Some(app) = app_weak_for_timer.upgrade() {
                            app.set_status_text(SharedString::from(format!("Error: {}", error)));
                        }
                    }
                    UiMessage::DownloadProgress {
                        index,
                        percentage,
                        status_text,
                    } => {
                        if let Some(mut m) = state_for_timer.models.row_data(index) {
                            m.status = SharedString::from(format!("{}%", percentage as i32));
                            state_for_timer.models.set_row_data(index, m);
                        }
                        if let Some(app) = app_weak_for_timer.upgrade() {
                            app.set_status_text(SharedString::from(status_text));
                        }
                    }
                    UiMessage::DownloadComplete { index, model_path } => {
                        if let Some(mut m) = state_for_timer.models.row_data(index) {
                            m.status = SharedString::from("ready");
                            state_for_timer.models.set_row_data(index, m);
                        }
                        if let Some(app) = app_weak_for_timer.upgrade() {
                            app.set_status_text(SharedString::from("Download complete! Click to load."));
                        }
                        info!("Model downloaded to: {}", model_path);
                    }
                    UiMessage::DownloadError { index, error } => {
                        if let Some(mut m) = state_for_timer.models.row_data(index) {
                            m.status = SharedString::from("available");
                            state_for_timer.models.set_row_data(index, m);
                        }
                        if let Some(app) = app_weak_for_timer.upgrade() {
                            app.set_status_text(SharedString::from(format!("Download failed: {}", error)));
                        }
                        error!("Download failed: {}", error);
                    }
                    UiMessage::ScriptResult { result, error, msg_id } => {
                        // Update the assistant message with script result
                        let content = if let Some(err) = error {
                            format!("Script error: {}", err)
                        } else {
                            result
                        };

                        if let Some(last_idx) = state_for_timer.messages.row_count().checked_sub(1) {
                            if let Some(mut last_msg) = state_for_timer.messages.row_data(last_idx) {
                                if !last_msg.is_user {
                                    last_msg.content = SharedString::from(&content);
                                    state_for_timer.messages.set_row_data(last_idx, last_msg);
                                }
                            }
                        }

                        // Persist to database
                        if let Some(msg_id) = msg_id {
                            state_for_timer.update_message_content(&msg_id, &content);
                        }
                        state_for_timer.refresh_sessions();

                        if let Some(app) = app_weak_for_timer.upgrade() {
                            app.set_is_generating(false);
                        }
                    }
                    UiMessage::DocumentAdded { doc } => {
                        // Add document with initial "processing" status
                        info!("DocumentAdded: Adding document '{}' to list", doc.title);
                        state_for_timer.documents.push(doc);
                        info!("Documents VecModel now has {} items", state_for_timer.documents.row_count());
                        if let Some(app) = app_weak_for_timer.upgrade() {
                            app.set_status_text(SharedString::from("Processing document..."));
                        }
                    }
                    UiMessage::DocumentProcessing { id, status, chunks, preview } => {
                        // Update document status in the list
                        let docs = &state_for_timer.documents;
                        for i in 0..docs.row_count() {
                            if let Some(mut d) = docs.row_data(i) {
                                if d.id.as_str() == id {
                                    d.status = SharedString::from(&status);
                                    d.chunks = chunks;
                                    if !preview.is_empty() {
                                        d.preview = SharedString::from(&preview);
                                    }
                                    docs.set_row_data(i, d);
                                    break;
                                }
                            }
                        }
                        // Update UI state based on status
                        if let Some(app) = app_weak_for_timer.upgrade() {
                            if status == "ready" {
                                app.set_is_adding_document(false);
                                app.set_status_text(SharedString::from("Document added successfully"));
                            } else {
                                app.set_status_text(SharedString::from(format!("Processing: {}", status)));
                            }
                        }
                    }
                    UiMessage::DocumentCancelled => {
                        if let Some(app) = app_weak_for_timer.upgrade() {
                            app.set_is_adding_document(false);
                        }
                    }
                    UiMessage::DocumentError { error } => {
                        if let Some(app) = app_weak_for_timer.upgrade() {
                            app.set_is_adding_document(false);
                            app.set_status_text(SharedString::from(format!("Document error: {}", error)));
                        }
                        error!("Document error: {}", error);
                    }
                }
            }
        },
    );

    // Handle send message
    let state_clone = state.clone();
    let app_weak = app.as_weak();
    let engine_clone = engine.clone();
    let runtime_clone = runtime.clone();
    let ui_tx_clone = ui_tx.clone();
    let scripting_clone = scripting.clone();

    app.on_send_message(move |msg| {
        let mut message = msg.to_string();

        // Check for pending attachment and process it
        let attachment_context = if let Ok(path_str) = std::env::var("CLOWD_PENDING_ATTACHMENT_PATH") {
            let path = std::path::Path::new(&path_str);
            if path.exists() {
                info!("Processing attached file: {:?}", path);

                // Process the file to extract text
                match prepare_file(path, IngestionOptions::default()) {
                    Ok(prepared) => {
                        let filename = path.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("file");

                        // Create context with extracted text
                        let context = format!(
                            "[Attached: {}]\n---\n{}\n---\n",
                            filename,
                            prepared.full_text.chars().take(8000).collect::<String>()
                        );
                        Some(context)
                    }
                    Err(e) => {
                        warn!("Failed to process attachment: {}", e);
                        Some(format!("[Attachment processing failed: {}]\n", e))
                    }
                }
            } else {
                None
            }
        } else {
            None
        };

        // Clear attachment state
        std::env::remove_var("CLOWD_PENDING_ATTACHMENT_PATH");
        if let Some(app) = app_weak.upgrade() {
            app.set_has_pending_attachment(false);
            app.set_pending_attachment(ChatAttachment::default());
        }

        // Prepend attachment context to message if present
        if let Some(context) = attachment_context {
            if message.is_empty() {
                message = format!("{}Please describe this document.", context);
            } else {
                message = format!("{}{}", context, message);
            }
        }

        if message.is_empty() {
            return;
        }

        info!("User sent: {} chars", message.len());

        // Parse the command
        let command = parse_command(&message);

        // Create a session if we don't have one
        let is_first_message = state_clone.current_session_id.borrow().is_none();
        if is_first_message {
            let (_id, title) = state_clone.new_session();
            if let Some(app) = app_weak.upgrade() {
                app.set_current_session_title(SharedString::from(&title));
            }
        }

        // Get current message position for persistence
        let user_pos = *state_clone.next_message_id.borrow();

        // Add user message to UI
        state_clone.add_message("user", &message);

        // Persist user message (this auto-titles the session on first message)
        state_clone.persist_message("user", &message, user_pos);

        // Update session title after auto-titling
        if user_pos == 0 {
            let title = state_clone.current_title();
            if let Some(app) = app_weak.upgrade() {
                app.set_current_session_title(SharedString::from(&title));
            }
        }

        // Add empty assistant message that will be filled with response
        let asst_pos = *state_clone.next_message_id.borrow();
        state_clone.add_message("assistant", "");

        // Pre-create the assistant message in DB (will be updated as response comes in)
        let asst_msg_id = state_clone.persist_message("assistant", "", asst_pos);

        // Clear input and set generating state
        if let Some(app) = app_weak.upgrade() {
            app.set_chat_input(SharedString::new());
            app.set_is_generating(true);
        }

        match command {
            ChatCommand::Help => {
                // Show help immediately
                let help_text = r#"**Available Commands:**

- `/run <script>` - Run a script from ~/.config/clowd/scripts/
- `/run inline: <code>` - Run inline Rhai code
- `/scripts` - List available scripts
- `/help` - Show this help message

**Rhai Functions:**
- `llm::generate(prompt)` - Generate text
- `llm::generate_json(prompt)` - Generate JSON
- `llm::think(prompt)` - Generate with reasoning
- `web_search(query)` - Search the web
- `get_last_user_message()` - Get previous user message
- `calculate(expr)` - Evaluate math expression"#;

                let tx = ui_tx_clone.clone();
                let _ = tx.send(UiMessage::ScriptResult {
                    result: help_text.to_string(),
                    error: None,
                    msg_id: asst_msg_id.clone(),
                });
            }
            ChatCommand::ListScripts => {
                // List scripts asynchronously
                let scripting = scripting_clone.clone();
                let runtime = runtime_clone.clone();
                let tx = ui_tx_clone.clone();

                std::thread::spawn(move || {
                    let result = runtime.block_on(async {
                        scripting.list_scripts().await
                    });

                    match result {
                        Ok(scripts) => {
                            let content = if scripts.is_empty() {
                                format!(
                                    "No scripts found.\n\nCreate scripts in: `{}`",
                                    scripting.scripts_dir().display()
                                )
                            } else {
                                format!(
                                    "**Available Scripts:**\n\n{}\n\nScripts directory: `{}`",
                                    scripts.iter().map(|s| format!("- {}", s)).collect::<Vec<_>>().join("\n"),
                                    scripting.scripts_dir().display()
                                )
                            };
                            let _ = tx.send(UiMessage::ScriptResult {
                                result: content,
                                error: None,
                                msg_id: asst_msg_id.clone(),
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(UiMessage::ScriptResult {
                                result: String::new(),
                                error: Some(e.to_string()),
                                msg_id: asst_msg_id.clone(),
                            });
                        }
                    }
                });
            }
            ChatCommand::RunScript { name } => {
                // Run script by name
                let scripting = scripting_clone.clone();
                let runtime = runtime_clone.clone();
                let tx = ui_tx_clone.clone();

                std::thread::spawn(move || {
                    let result = runtime.block_on(async {
                        scripting.run_script(&name).await
                    });

                    match result {
                        Ok(script_result) => {
                            let _ = tx.send(UiMessage::ScriptResult {
                                result: script_result.value,
                                error: None,
                                msg_id: asst_msg_id.clone(),
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(UiMessage::ScriptResult {
                                result: String::new(),
                                error: Some(e.to_string()),
                                msg_id: asst_msg_id.clone(),
                            });
                        }
                    }
                });
            }
            ChatCommand::RunInline { code } => {
                // Run inline code
                let scripting = scripting_clone.clone();
                let runtime = runtime_clone.clone();
                let tx = ui_tx_clone.clone();

                std::thread::spawn(move || {
                    let result = runtime.block_on(async {
                        scripting.eval(&code).await
                    });

                    match result {
                        Ok(script_result) => {
                            let _ = tx.send(UiMessage::ScriptResult {
                                result: script_result.value,
                                error: None,
                                msg_id: asst_msg_id.clone(),
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(UiMessage::ScriptResult {
                                result: String::new(),
                                error: Some(e.to_string()),
                                msg_id: asst_msg_id.clone(),
                            });
                        }
                    }
                });
            }
            ChatCommand::Message(prompt) => {
                // Regular chat message - generate response with LLM
                let engine_for_response = engine_clone.clone();
                let runtime_for_response = runtime_clone.clone();
                let tx = ui_tx_clone.clone();

                std::thread::spawn(move || {
                    runtime_for_response.block_on(async move {
                        let engine = engine_for_response.read().await;

                        if engine.is_loaded().await {
                            // Generate response with streaming
                            match engine.generate_chat_streaming(&prompt, 512).await {
                                Ok(mut rx) => {
                                    // Stream tokens as they arrive
                                    while let Some(token) = rx.recv().await {
                                        let _ = tx.send(UiMessage::ChatToken {
                                            token: token.text,
                                            is_done: token.is_done,
                                            msg_id: asst_msg_id.clone(),
                                        });
                                        if token.is_done {
                                            break;
                                        }
                                    }
                                }
                                Err(e) => {
                                    error!("Generation error: {}", e);
                                    let _ = tx.send(UiMessage::ChatToken {
                                        token: format!("Error: {}", e),
                                        is_done: true,
                                        msg_id: asst_msg_id.clone(),
                                    });
                                }
                            }
                        } else {
                            let _ = tx.send(UiMessage::ChatToken {
                                token: "Please load a model first from the Models tab.".to_string(),
                                is_done: true,
                                msg_id: asst_msg_id.clone(),
                            });
                        }
                    });
                });
            }
        }
    });

    // Handle model selection
    let state_clone = state.clone();
    let app_weak = app.as_weak();
    let engine_clone = engine.clone();
    let runtime_clone = runtime.clone();
    let models_dir_clone = models_dir.clone();
    let ui_tx_clone = ui_tx.clone();

    app.on_select_model(move |model_id| {
        let id = model_id.to_string();
        info!("Selected model: {}", id);

        // Find the model and get its current status
        let count = state_clone.models.row_count();
        for i in 0..count {
            if let Some(mut model) = state_clone.models.row_data(i) {
                if model.id.as_str() == id {
                    let current_status = model.status.to_string();

                    if current_status == "available" {
                        // Start real download from HuggingFace
                        model.status = SharedString::from("0%");
                        state_clone.models.set_row_data(i, model.clone());

                        // Get HuggingFace repo for this model
                        let hf_repo = match get_hf_repo(&id) {
                            Some(repo) => repo.to_string(),
                            None => {
                                if let Some(app) = app_weak.upgrade() {
                                    app.set_status_text(SharedString::from(format!(
                                        "Unknown model: {}",
                                        id
                                    )));
                                }
                                return;
                            }
                        };

                        let tx = ui_tx_clone.clone();
                        let index = i;
                        let models_dir_for_download = models_dir_clone.clone();
                        let model_id_for_download = id.clone();

                        // Spawn download thread
                        std::thread::spawn(move || {
                            info!("Starting download from {}", hf_repo);

                            // Create HF client with models directory
                            let client = HFClient::with_download_dir(&models_dir_for_download)
                                .with_token_from_env();

                            // Get list of GGUF files
                            let gguf_files = match client.list_gguf_files(&hf_repo) {
                                Ok(files) => files,
                                Err(e) => {
                                    let _ = tx.send(UiMessage::DownloadError {
                                        index,
                                        error: format!("Failed to list files: {}", e),
                                    });
                                    return;
                                }
                            };

                            if gguf_files.is_empty() {
                                let _ = tx.send(UiMessage::DownloadError {
                                    index,
                                    error: "No GGUF files found".to_string(),
                                });
                                return;
                            }

                            // Filter out mmproj (multimodal projection) files - we want the main model
                            let model_files: Vec<_> = gguf_files
                                .iter()
                                .filter(|f| !f.filename.to_lowercase().contains("mmproj"))
                                .cloned()
                                .collect();

                            // Find Q4_K_M, Q4_0, Q2_K (smallest quant), or smallest file
                            let target_file = model_files
                                .iter()
                                .find(|f| f.filename.to_lowercase().contains("q4_k_m"))
                                .or_else(|| {
                                    model_files
                                        .iter()
                                        .find(|f| f.filename.to_lowercase().contains("q4_0"))
                                })
                                .or_else(|| {
                                    model_files
                                        .iter()
                                        .find(|f| f.filename.to_lowercase().contains("q2_k"))
                                })
                                .or_else(|| model_files.iter().min_by_key(|f| f.size))
                                .or_else(|| gguf_files.first())
                                .unwrap();

                            info!(
                                "Downloading {} ({})",
                                target_file.filename,
                                target_file.size_human()
                            );

                            // Set up progress callback
                            let tx_for_progress = tx.clone();
                            let model_id_progress = model_id_for_download.clone();
                            let progress_callback: clowd_inference::mullama::huggingface::ProgressCallback = Box::new(
                                move |progress| {
                                    let pct = progress.percentage();
                                    let status = format!(
                                        "Downloading {}: {:.1}% ({}/{})",
                                        model_id_progress,
                                        pct,
                                        format_bytes(progress.downloaded),
                                        format_bytes(progress.total)
                                    );
                                    let _ = tx_for_progress.send(UiMessage::DownloadProgress {
                                        index,
                                        percentage: pct,
                                        status_text: status,
                                    });
                                },
                            );

                            // Download the file
                            match client.download_gguf(&hf_repo, target_file, Some(progress_callback))
                            {
                                Ok(path) => {
                                    let _ = tx.send(UiMessage::DownloadComplete {
                                        index,
                                        model_path: path.to_string_lossy().to_string(),
                                    });
                                }
                                Err(e) => {
                                    let _ = tx.send(UiMessage::DownloadError {
                                        index,
                                        error: format!("Download failed: {}", e),
                                    });
                                }
                            }
                        });
                    } else if current_status == "ready" {
                        // Load the model - find the downloaded file
                        // Look for GGUF files in the models directory
                        let model_subdir = models_dir_clone.join(
                            get_hf_repo(&id)
                                .map(|r| r.replace('/', "_"))
                                .unwrap_or_else(|| id.clone()),
                        );

                        // Find first .gguf file in directory
                        let model_path = if model_subdir.exists() {
                            std::fs::read_dir(&model_subdir)
                                .ok()
                                .and_then(|entries| {
                                    entries
                                        .filter_map(|e| e.ok())
                                        .map(|e| e.path())
                                        .find(|p| {
                                            p.extension().map(|e| e == "gguf").unwrap_or(false)
                                        })
                                })
                        } else {
                            // Fallback to old naming
                            Some(models_dir_clone.join(format!("{}.gguf", id)))
                        };

                        let model_path = match model_path {
                            Some(p) if p.exists() => p,
                            _ => {
                                if let Some(app) = app_weak.upgrade() {
                                    app.set_status_text(SharedString::from(
                                        "Model not found. Please download first.",
                                    ));
                                }
                                warn!("Model file not found for {}", id);
                                return;
                            }
                        };

                        // Load the model
                        model.status = SharedString::from("loading");
                        state_clone.models.set_row_data(i, model.clone());

                        let engine_inner = engine_clone.clone();
                        let runtime_inner = runtime_clone.clone();
                        let model_path_str = model_path.to_string_lossy().to_string();
                        let model_id_clone = id.clone();
                        let tx = ui_tx_clone.clone();
                        let index = i;

                        std::thread::spawn(move || {
                            let result = runtime_inner.block_on(async {
                                let engine = engine_inner.write().await;
                                engine.load_model(&model_path_str).await
                            });

                            match result {
                                Ok(()) => {
                                    info!("Model loaded successfully: {}", model_id_clone);
                                    let _ = tx.send(UiMessage::ModelLoaded {
                                        index,
                                        model_id: model_id_clone,
                                    });
                                }
                                Err(e) => {
                                    error!("Failed to load model: {}", e);
                                    let _ = tx.send(UiMessage::ModelLoadError {
                                        index,
                                        error: e.to_string(),
                                    });
                                }
                            }
                        });
                    }
                    break;
                }
            }
        }
    });

    // Handle new chat
    let state_clone = state.clone();
    let app_weak = app.as_weak();
    app.on_new_chat(move || {
        info!("Creating new chat session");
        let (_id, title) = state_clone.new_session();
        if let Some(app) = app_weak.upgrade() {
            app.set_current_session_title(SharedString::from(&title));
            app.set_chat_input(SharedString::new()); // Clear any text in input
        }
    });

    // Handle session selection
    let state_clone = state.clone();
    let app_weak = app.as_weak();
    app.on_select_session(move |session_id| {
        let id = session_id.to_string();
        info!("Selecting session: {}", id);
        if let Some(title) = state_clone.load_session(&id) {
            if let Some(app) = app_weak.upgrade() {
                app.set_current_session_title(SharedString::from(&title));
                app.set_chat_input(SharedString::new()); // Clear any text in input
            }
        }
    });

    // Handle session deletion
    let state_clone = state.clone();
    let app_weak = app.as_weak();
    app.on_delete_session(move |session_id| {
        let id = session_id.to_string();
        info!("Deleting session: {}", id);
        if let Err(e) = state_clone.storage.delete_session(&id) {
            warn!("Failed to delete session: {}", e);
        }
        // If we deleted the current session, create a new one
        if state_clone.current_session_id.borrow().as_ref() == Some(&id) {
            let (_id, title) = state_clone.new_session();
            if let Some(app) = app_weak.upgrade() {
                app.set_current_session_title(SharedString::from(&title));
            }
        } else {
            state_clone.refresh_sessions();
        }
    });

    // Handle session rename
    let state_clone = state.clone();
    let app_weak = app.as_weak();
    app.on_rename_session(move |new_title| {
        let title = new_title.to_string();
        info!("Renaming session to: {}", title);
        state_clone.rename_current_session(&title);
        if let Some(app) = app_weak.upgrade() {
            app.set_current_session_title(SharedString::from(&title));
        }
    });

    // Handle navigation (for logging/future use)
    let state_for_nav = state.clone();
    let app_for_nav = app.as_weak();
    app.on_navigate(move |view| {
        info!("Navigated to: {:?}", view);
        if view == View::Documents {
            info!("Documents view active - Rust model has {} documents:", state_for_nav.documents.row_count());
            for i in 0..state_for_nav.documents.row_count() {
                if let Some(doc) = state_for_nav.documents.row_data(i) {
                    info!("  - [{}] {} ({})", i, doc.title, doc.format);
                }
            }

            // Also check what Slint sees
            if let Some(app) = app_for_nav.upgrade() {
                let slint_docs = app.get_documents();
                info!("Slint documents model has {} items", slint_docs.row_count());
                for i in 0..slint_docs.row_count() {
                    if let Some(doc) = slint_docs.row_data(i) {
                        info!("  Slint [{}] {} ({})", i, doc.title, doc.format);
                    }
                }
            }
        }
    });

    // Handle stop generation (ESC key)
    let app_weak = app.as_weak();
    app.on_stop_generation(move || {
        info!("Stop generation requested");
        // TODO: Actually cancel the generation (requires async cancellation)
        // For now, just reset the UI state
        if let Some(app) = app_weak.upgrade() {
            app.set_is_generating(false);
        }
    });

    // Handle add document
    let state_clone = state.clone();
    let app_weak = app.as_weak();
    let ui_tx_clone = ui_tx.clone();
    app.on_add_document(move || {
        info!("Add document requested");

        // Set adding state
        if let Some(app) = app_weak.upgrade() {
            app.set_is_adding_document(true);
        }

        // Open file picker using native dialog
        let tx = ui_tx_clone.clone();
        let storage = state_clone.storage.clone();

        std::thread::spawn(move || {
            // Use native-dialog for cross-platform file picker
            let result = native_dialog::FileDialog::new()
                .set_title("Select Document to Import")
                .add_filter("Documents", &["pdf", "docx", "txt", "md", "html", "htm"])
                .add_filter("Images (OCR)", &["png", "jpg", "jpeg", "tiff", "bmp", "webp"])
                .add_filter("All Files", &["*"])
                .show_open_single_file();

            match result {
                Ok(Some(path)) => {
                    info!("Selected file: {:?}", path);

                    // Get file info before processing
                    let file_size = std::fs::metadata(&path)
                        .map(|m| m.len())
                        .unwrap_or(0);

                    let title = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Unknown")
                        .to_string();

                    let format_ext = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|s| s.to_lowercase())
                        .unwrap_or_else(|| "txt".to_string());

                    let format = match format_ext.as_str() {
                        "png" | "jpg" | "jpeg" | "tiff" | "bmp" | "webp" | "gif" => "image",
                        other => other,
                    };

                    // Generate a temporary ID for the document
                    let doc_id = uuid::Uuid::new_v4();
                    let doc_id_str = doc_id.to_string();

                    // Send DocumentAdded immediately with "processing" status
                    let initial_doc = DocumentData {
                        id: SharedString::from(&doc_id_str),
                        title: SharedString::from(&title),
                        format: SharedString::from(format),
                        size: SharedString::from(format_file_size(file_size)),
                        chunks: 0,
                        added_at: SharedString::from("Just now"),
                        status: SharedString::from("processing"),
                        preview: SharedString::from("Processing..."),
                    };
                    let _ = tx.send(UiMessage::DocumentAdded { doc: initial_doc });

                    // Now process the document
                    let _ = tx.send(UiMessage::DocumentProcessing {
                        id: doc_id_str.clone(),
                        status: "parsing".to_string(),
                        chunks: 0,
                        preview: String::new(),
                    });

                    // Prepare the document (parsing + chunking)
                    match prepare_file(&path, IngestionOptions::with_source(path.to_string_lossy())) {
                        Ok(mut prepared) => {
                            // Update document with the generated ID
                            prepared.document.id = doc_id;
                            let chunk_count = prepared.chunks.len();

                            // Update chunks with the correct document ID
                            for chunk in &mut prepared.chunks {
                                chunk.document_id = doc_id;
                            }

                            let _ = tx.send(UiMessage::DocumentProcessing {
                                id: doc_id_str.clone(),
                                status: "chunking".to_string(),
                                chunks: chunk_count as i32,
                                preview: prepared.full_text.chars().take(100).collect::<String>(),
                            });

                            // Store document
                            let mut doc = prepared.document;
                            doc.status = DocumentStatus::Indexed;

                            if let Err(e) = storage.upsert_document(&doc) {
                                let _ = tx.send(UiMessage::DocumentError {
                                    error: format!("Failed to store document: {}", e),
                                });
                                return;
                            }

                            let _ = tx.send(UiMessage::DocumentProcessing {
                                id: doc_id_str.clone(),
                                status: "indexing".to_string(),
                                chunks: chunk_count as i32,
                                preview: String::new(),
                            });

                            // Store chunks
                            if let Err(e) = storage.insert_chunks(&prepared.chunks) {
                                let _ = tx.send(UiMessage::DocumentError {
                                    error: format!("Failed to store chunks: {}", e),
                                });
                                return;
                            }

                            // Final status update: ready
                            let _ = tx.send(UiMessage::DocumentProcessing {
                                id: doc_id_str.clone(),
                                status: "ready".to_string(),
                                chunks: chunk_count as i32,
                                preview: prepared.full_text.chars().take(100).collect::<String>(),
                            });

                            info!("Document {} added with {} chunks", doc.title, chunk_count);
                        }
                        Err(e) => {
                            // Update document status to error
                            let _ = tx.send(UiMessage::DocumentProcessing {
                                id: doc_id_str,
                                status: "error".to_string(),
                                chunks: 0,
                                preview: format!("Error: {}", e),
                            });
                            let _ = tx.send(UiMessage::DocumentError {
                                error: format!("Failed to process document: {}", e),
                            });
                        }
                    }
                }
                Ok(None) => {
                    // User cancelled - just reset the UI state, not an error
                    info!("Document selection cancelled");
                    let _ = tx.send(UiMessage::DocumentCancelled);
                }
                Err(e) => {
                    let _ = tx.send(UiMessage::DocumentError {
                        error: format!("File picker error: {}", e),
                    });
                }
            }
        });
    });

    // Handle delete document
    let state_clone = state.clone();
    app.on_delete_document(move |doc_id| {
        let id = doc_id.to_string();
        info!("Deleting document: {}", id);

        // Parse UUID
        if let Ok(doc_id) = uuid::Uuid::parse_str(&id) {
            if let Err(e) = state_clone.storage.delete_document(doc_id) {
                warn!("Failed to delete document: {}", e);
            } else {
                // Remove from UI list
                let docs = &state_clone.documents;
                for i in 0..docs.row_count() {
                    if let Some(d) = docs.row_data(i) {
                        if d.id.as_str() == id {
                            docs.remove(i);
                            break;
                        }
                    }
                }
            }
        }
    });

    // Handle search documents
    let state_clone = state.clone();
    app.on_search_documents(move |query| {
        let query = query.to_string();
        info!("Searching documents: {}", query);

        // For now, filter locally by title
        // TODO: Use full-text search index
        let filter = DocFilter::default();
        if let Ok(docs) = state_clone.storage.list_documents(&filter) {
            let filtered: Vec<DocumentData> = docs
                .iter()
                .filter(|d| {
                    query.is_empty() ||
                    d.title.to_lowercase().contains(&query.to_lowercase())
                })
                .map(|d| document_to_ui(d))
                .collect();
            state_clone.documents.set_vec(filtered);
        }
    });

    // Handle save settings
    let config_clone = config.clone();
    let app_weak = app.as_weak();
    app.on_save_settings(move |settings_data| {
        info!("Saving settings...");

        // Convert UI settings to Config
        let new_config = settings_data_to_config(&settings_data);

        // Save to TOML file
        match new_config.save() {
            Ok(()) => {
                info!("Settings saved to {}", Config::config_path().display());
                *config_clone.borrow_mut() = new_config;
                if let Some(app) = app_weak.upgrade() {
                    app.set_status_text(SharedString::from("Settings saved successfully"));
                }
            }
            Err(e) => {
                error!("Failed to save settings: {}", e);
                if let Some(app) = app_weak.upgrade() {
                    app.set_status_text(SharedString::from(format!("Failed to save settings: {}", e)));
                }
            }
        }
    });

    // Handle reset settings
    let config_clone = config.clone();
    let app_weak = app.as_weak();
    app.on_reset_settings(move || {
        info!("Resetting settings to defaults...");

        // Create default config
        let default_config = Config::default();

        // Update UI
        if let Some(app) = app_weak.upgrade() {
            app.set_settings(config_to_settings_data(&default_config));
            app.set_status_text(SharedString::from("Settings reset to defaults (click Save to persist)"));
        }

        // Update stored config (but don't save to disk yet - user needs to click Save)
        *config_clone.borrow_mut() = default_config;
    });

    // Handle attach file in chat
    let app_weak = app.as_weak();
    let _ui_tx_clone = ui_tx.clone();
    app.on_attach_file(move || {
        info!("Attach file requested");

        let app_weak_clone = app_weak.clone();

        std::thread::spawn(move || {
            // Open file picker
            let result = native_dialog::FileDialog::new()
                .set_title("Attach File to Message")
                .add_filter("Documents", &["pdf", "docx", "txt", "md", "html"])
                .add_filter("Images", &["png", "jpg", "jpeg", "gif", "bmp", "webp"])
                .add_filter("All Files", &["*"])
                .show_open_single_file();

            match result {
                Ok(Some(path)) => {
                    info!("Attached file: {:?}", path);

                    let filename = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Unknown")
                        .to_string();

                    let format_ext = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|s| s.to_lowercase())
                        .unwrap_or_else(|| "txt".to_string());

                    let format = match format_ext.as_str() {
                        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" => "image",
                        "pdf" => "pdf",
                        _ => "txt",
                    };

                    let file_size = std::fs::metadata(&path)
                        .map(|m| m.len())
                        .unwrap_or(0);

                    // Update UI with pending attachment
                    slint::invoke_from_event_loop(move || {
                        if let Some(app) = app_weak_clone.upgrade() {
                            app.set_has_pending_attachment(true);
                            app.set_pending_attachment(ChatAttachment {
                                filename: SharedString::from(&filename),
                                format: SharedString::from(format),
                                preview: SharedString::from(""),
                                size: SharedString::from(format_file_size(file_size)),
                                processing: false,
                            });
                            // Store path for later processing
                            app.set_status_text(SharedString::from(format!("Attached: {}", filename)));
                        }
                    }).ok();

                    // Store the path in a global or pass it somehow
                    // For now, we'll store it in an environment variable hack or use a RefCell
                    // Better approach: store path as part of pending attachment preview
                    std::env::set_var("CLOWD_PENDING_ATTACHMENT_PATH", path.to_string_lossy().to_string());
                }
                Ok(None) => {
                    info!("File attachment cancelled");
                }
                Err(e) => {
                    error!("File picker error: {}", e);
                }
            }
        });
    });

    // Handle remove attachment
    let app_weak = app.as_weak();
    app.on_remove_attachment(move || {
        info!("Remove attachment requested");
        if let Some(app) = app_weak.upgrade() {
            app.set_has_pending_attachment(false);
            app.set_pending_attachment(ChatAttachment::default());
        }
        std::env::remove_var("CLOWD_PENDING_ATTACHMENT_PATH");
    });

    // Animation timer for spinners (updates 20 times per second)
    let app_weak_for_anim = app.as_weak();
    let animation_timer = slint::Timer::default();
    animation_timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(50),
        move || {
            if let Some(app) = app_weak_for_anim.upgrade() {
                // Increment animation tick (wraps around at 1.0 for smooth looping)
                let current = AnimationTimer::get(&app).get_animation_tick();
                let next = (current + 0.05) % 1.0;
                AnimationTimer::get(&app).set_animation_tick(next);
            }
        },
    );

    // Live system stats refresh timer (updates every 2 seconds)
    let app_weak_for_stats = app.as_weak();
    let stats_timer = slint::Timer::default();
    stats_timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_secs(2),
        move || {
            // Get live stats in a thread to avoid blocking UI
            let app_weak = app_weak_for_stats.clone();
            std::thread::spawn(move || {
                let stats = get_live_stats();
                slint::invoke_from_event_loop(move || {
                    if let Some(app) = app_weak.upgrade() {
                        app.set_cpu_usage(SharedString::from(format!("{:.0}%", stats.cpu_percent)));
                        app.set_ram_usage(SharedString::from(format!(
                            "{} / {}",
                            format_bytes(stats.ram_used_bytes),
                            format_bytes(stats.ram_total_bytes)
                        )));
                        app.set_storage_free(SharedString::from(format!(
                            "{} free",
                            format_bytes(stats.storage_available_bytes)
                        )));
                    }
                }).ok();
            });
        },
    );

    // Run the application
    info!("UI initialized, running application...");
    app.run()?;

    info!("Application exited");
    Ok(())
}

/// Get compatibility text based on RAM requirements
fn compatibility_text(system_info: &clowd_core::SystemInfo, ram_required: u64) -> &'static str {
    let available = system_info.ram_available_bytes;

    if ram_required > available {
        "Won't fit"
    } else if ram_required > available * 80 / 100 {
        "May be slow"
    } else {
        "Runs well"
    }
}
