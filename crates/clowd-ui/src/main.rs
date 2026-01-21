//! Clowd - Local LLM Desktop Application
//!
//! A desktop application for running local LLMs with RAG capabilities,
//! built with Iced GUI framework.

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// Embedded Nerd Font for icons
const NERD_FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/JetBrainsMonoNerdFont-Regular.ttf");

mod app;
mod messages;
mod state;
mod subscriptions;
mod theme;
mod utils;
mod views;
mod widgets;

use std::sync::Arc;

use iced::{Settings, Size, Task};
use tokio::runtime::Runtime;
use tokio::sync::RwLock;
use tracing::{error, info};

use clowd_core::hardware::detect_system_info;
use clowd_core::ocr::is_ocr_available;
use clowd_inference::{EmbeddingEngine, InferenceEngine, ModelCatalog};
use clowd_scripting::ScriptingEngine;
use clowd_search::SearchIndex;
use clowd_storage::{SqliteStorage, SqliteVecStorage, Storage, VectorStorage};

use app::ClowdApp;
use messages::Message;
use state::{LiveStats, ModelInfoData, ModelStatus, SystemInfo};

/// Get the clowd home directory
fn clowd_home() -> std::path::PathBuf {
    dirs::home_dir()
        .map(|h| h.join(".clowd"))
        .expect("Could not determine home directory")
}

fn main() -> iced::Result {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "clowd=info,clowd_ui=info".into()),
        )
        .init();

    info!("Starting clowd...");

    // Setup data directory
    let data_dir = clowd_home();
    if !data_dir.exists() {
        std::fs::create_dir_all(&data_dir).expect("Failed to create data directory");
    }
    info!("Data directory: {}", data_dir.display());

    // Create models directory
    let models_dir = data_dir.join("models");
    if !models_dir.exists() {
        std::fs::create_dir_all(&models_dir).expect("Failed to create models directory");
    }

    // Create tokio runtime
    let runtime = Arc::new(
        Runtime::new().expect("Failed to create tokio runtime")
    );

    // Initialize storage
    let db_path = data_dir.join("clowd.db");
    let storage = SqliteStorage::new(&db_path).expect("Failed to create storage");
    storage.init().expect("Failed to initialize storage");
    let storage = Arc::new(storage);
    info!("Storage initialized at: {}", db_path.display());

    // Initialize inference engine
    let engine = runtime.block_on(async {
        InferenceEngine::new()
    });
    let engine = Arc::new(RwLock::new(engine));
    info!("Inference engine initialized");

    // Initialize scripting engine
    let scripting = Arc::new(ScriptingEngine::new(engine.clone()));
    info!("Scripting engine initialized");

    // Initialize search index (Tantivy)
    let index_dir = data_dir.join("search_index");
    let search_index = SearchIndex::new(&index_dir)
        .expect("Failed to create search index");
    let search_index = Arc::new(search_index);
    info!("Search index initialized at: {}", index_dir.display());

    // Initialize vector storage for embeddings
    // Using 384 dimensions for Snowflake Arctic Embed XS (default embedding model)
    let embedding_dims = clowd_inference::ModelCatalog::default_embedding_dimensions();
    let vector_db_path = data_dir.join("vectors.db");
    let vector_conn = rusqlite::Connection::open(&vector_db_path)
        .expect("Failed to open vector database");
    let vector_storage = SqliteVecStorage::new(vector_conn, embedding_dims);
    vector_storage.init().expect("Failed to initialize vector storage");
    let vector_storage = Arc::new(vector_storage);
    info!("Vector storage initialized at: {} ({} dims)", vector_db_path.display(), embedding_dims);

    // Initialize embedding engine (model loaded later via message)
    let embedding_engine = Arc::new(RwLock::new(EmbeddingEngine::new(embedding_dims)));
    info!("Embedding engine initialized (model not yet loaded)");

    // Get system info
    let sys_info = detect_system_info();
    let system_info = SystemInfo {
        cpu_name: sys_info.cpu_name.clone(),
        ram_total: format!("{:.1} GB", sys_info.ram_bytes as f64 / 1024.0 / 1024.0 / 1024.0),
        ram_available: format!("{:.1} GB", sys_info.ram_available_bytes as f64 / 1024.0 / 1024.0 / 1024.0),
        gpu_name: format!("{:?}", sys_info.gpu_vendor),
        storage_available: format!("{:.1} GB", sys_info.storage_available_bytes as f64 / 1024.0 / 1024.0 / 1024.0),
    };

    // Check OCR availability
    let ocr_status = if is_ocr_available() {
        "available"
    } else {
        "not available"
    };
    info!("OCR status: {}", ocr_status);

    // Run the application
    info!("UI initialized, running application...");

    iced::application("clowd", ClowdApp::update, ClowdApp::view)
        .subscription(ClowdApp::subscription)
        .theme(ClowdApp::theme)
        .font(NERD_FONT_BYTES)
        .window_size(Size::new(1100.0, 700.0))
        .antialiasing(true)
        .run_with(move || {
            let (mut app, task) = ClowdApp::new(
                storage.clone(),
                engine.clone(),
                scripting.clone(),
                runtime.clone(),
                embedding_engine.clone(),
                search_index.clone(),
                vector_storage.clone(),
                models_dir.clone(),
            );

            // Set initial system info
            app.state.system_info = system_info.clone();
            app.state.documents.ocr_status = ocr_status.to_string();

            // Scan for available models (recursively)
            for entry in walkdir::WalkDir::new(&models_dir)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                let path = entry.path();
                if path.extension().map(|e| e == "gguf").unwrap_or(false) {
                    if let Some(name) = path.file_stem().and_then(|n| n.to_str()) {
                        let size = std::fs::metadata(path)
                            .map(|m| m.len())
                            .unwrap_or(0);
                        app.state.models.models.push(ModelInfoData {
                            id: path.to_string_lossy().to_string(),
                            name: name.to_string(),
                            size: format_file_size(size),
                            status: ModelStatus::Ready,
                            compatibility: "Runs well".to_string(),
                        });
                        info!("Found model: {} ({})", name, format_file_size(size));
                    }
                }
            }

            // Load chat sessions from storage
            if let Ok(sessions) = storage.list_sessions(100) {
                for session in sessions {
                    app.state.chat.sessions.push(state::SessionData {
                        id: session.id,
                        title: session.title,
                        updated_at: session.updated_at.format("%Y-%m-%d %H:%M").to_string(),
                        is_active: false,
                    });
                }
                info!("Loaded {} chat sessions", app.state.chat.sessions.len());
            }

            // Load documents from storage
            if let Ok(documents) = storage.list_documents(&clowd_core::DocFilter::default()) {
                for doc in documents {
                    let chunk_count = storage.get_chunks(doc.id)
                        .map(|chunks| chunks.len() as i32)
                        .unwrap_or(0);

                    let ui_status = match doc.status {
                        clowd_core::DocumentStatus::Indexed => state::DocumentStatus::Ready,
                        clowd_core::DocumentStatus::Processing => state::DocumentStatus::Processing,
                        clowd_core::DocumentStatus::Failed => state::DocumentStatus::Error("Failed".to_string()),
                        _ => state::DocumentStatus::Processing,
                    };

                    let preview = storage.get_chunks(doc.id)
                        .ok()
                        .and_then(|chunks| chunks.first().map(|c| {
                            if c.text.len() > 150 {
                                format!("{}...", &c.text[..150])
                            } else {
                                c.text.clone()
                            }
                        }))
                        .unwrap_or_default();

                    app.state.documents.documents.push(state::DocumentData {
                        id: doc.id.to_string(),
                        title: doc.title,
                        format: doc.source.as_deref()
                            .and_then(|s| std::path::Path::new(s).extension())
                            .and_then(|e| e.to_str())
                            .map(|e| e.to_uppercase())
                            .unwrap_or("DOC".to_string()),
                        size: "N/A".to_string(),
                        chunks: chunk_count,
                        added_at: doc.created_at.format("%Y-%m-%d").to_string(),
                        status: ui_status,
                        preview,
                    });
                }
                info!("Loaded {} documents", app.state.documents.documents.len());
            }

            // Auto-enable RAG if documents exist
            if !app.state.documents.documents.is_empty() {
                app.state.chat.rag_enabled = true;
            }

            (app, task)
        })
}

/// Format a file size in bytes to a human-readable string
fn format_file_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}
