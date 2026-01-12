//! clowd: Local AI assistant with hardware-adaptive inference.

use mimalloc::MiMalloc;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

use anyhow::Result;
use clowd_core::{clowd_home, detect_system_info, format_bytes, GpuVendor};
use clowd_inference::{HFClient, InferenceEngine};
use slint::{Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use tokio::runtime::Runtime;
use tokio::sync::RwLock;
use tracing::{error, info, warn};
use walkdir::WalkDir;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

slint::include_modules!();

/// Messages from async tasks to the UI
enum UiMessage {
    /// Streaming chat token received
    ChatToken { token: String, is_done: bool },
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
    next_message_id: RefCell<i32>,
    data_dir: PathBuf,
}

impl AppState {
    fn new(data_dir: PathBuf) -> Self {
        Self {
            messages: Rc::new(VecModel::default()),
            models: Rc::new(VecModel::default()),
            next_message_id: RefCell::new(0),
            data_dir,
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
        };
        self.messages.push(msg);
        msg_id
    }

    fn models_dir(&self) -> PathBuf {
        self.data_dir.join("models")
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

    // Create channel for UI messages
    let (ui_tx, ui_rx): (Sender<UiMessage>, Receiver<UiMessage>) = mpsc::channel();

    // Detect system hardware
    let system_info = detect_system_info();

    // Create application state
    let state = Rc::new(AppState::new(data_dir.clone()));

    // Add welcome message
    state.add_message(
        "assistant",
        "Hello! I'm clowd, your local AI assistant. To get started, go to the Models tab and download a model.",
    );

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
                    UiMessage::ChatToken { token, is_done } => {
                        // Append token to the last message (assistant's response)
                        if let Some(last_idx) = state_for_timer.messages.row_count().checked_sub(1)
                        {
                            if let Some(mut last_msg) = state_for_timer.messages.row_data(last_idx) {
                                if !last_msg.is_user {
                                    // Append token to existing content
                                    let mut content = last_msg.content.to_string();
                                    content.push_str(&token);
                                    last_msg.content = SharedString::from(content);
                                    state_for_timer.messages.set_row_data(last_idx, last_msg);
                                }
                            }
                        }

                        if is_done {
                            if let Some(app) = app_weak_for_timer.upgrade() {
                                app.set_is_generating(false);
                            }
                        }
                    }
                    UiMessage::ModelLoaded { index, model_id } => {
                        if let Some(mut m) = state_for_timer.models.row_data(index) {
                            m.status = SharedString::from("loaded");
                            state_for_timer.models.set_row_data(index, m);
                        }
                        if let Some(app) = app_weak_for_timer.upgrade() {
                            app.set_model_loaded(true);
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

    app.on_send_message(move |msg| {
        let message = msg.to_string();
        if message.is_empty() {
            return;
        }

        info!("User sent: {}", message);

        // Add user message
        state_clone.add_message("user", &message);

        // Add empty assistant message that will be filled with streaming tokens
        state_clone.add_message("assistant", "");

        // Clear input and set generating state
        if let Some(app) = app_weak.upgrade() {
            app.set_chat_input(SharedString::new());
            app.set_is_generating(true);
        }

        // Generate response asynchronously with streaming
        let engine_for_response = engine_clone.clone();
        let runtime_for_response = runtime_clone.clone();
        let tx = ui_tx_clone.clone();
        let prompt = message.clone();

        // Spawn a thread to run async code
        std::thread::spawn(move || {
            runtime_for_response.block_on(async {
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
                            });
                        }
                    }
                } else {
                    let _ = tx.send(UiMessage::ChatToken {
                        token: "Please load a model first from the Models tab.".to_string(),
                        is_done: true,
                    });
                }
            });
        });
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

    // Handle navigation (for logging/future use)
    app.on_navigate(move |view| {
        info!("Navigated to: {:?}", view);
    });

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
