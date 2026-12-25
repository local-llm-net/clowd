//! Model management commands

use std::sync::Arc;

use serde::Serialize;
use tauri::{Emitter, State, Window};
use walkdir::WalkDir;

use crate::error::{CommandError, CommandResult};
use crate::events::DownloadProgressEvent;
use crate::state::{AppState, DefaultModelConfig};
use crate::utils::format_file_size;

// Re-import from the models module (not commands::models)
use crate::models::catalog::{
    get_catalog, get_compatibility, get_models_by_type, CatalogModel, CompatibilityTier, ModelType,
};

/// Model status
#[derive(Clone, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelStatus {
    Available,
    Downloading,
    Ready,
    Loading,
    Loaded,
    Failed,
}

/// Model information
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub size: String,
    pub status: ModelStatus,
    pub compatibility: String,
    pub download_progress: Option<f32>,
}

/// List all local models
#[tauri::command]
pub async fn list_local_models(state: State<'_, Arc<AppState>>) -> CommandResult<Vec<ModelInfo>> {
    let mut models = Vec::new();
    let active = state.engine.read().await.loaded_model_path().await;

    for entry in WalkDir::new(&state.models_dir)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        if path.extension().map(|e| e == "gguf").unwrap_or(false) {
            if let Some(name) = path.file_stem().and_then(|n| n.to_str()) {
                let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);

                #[cfg(windows)]
                if name.to_ascii_lowercase().contains("mmproj") {
                    continue;
                }
                let is_loaded = active.as_deref().map(std::path::Path::new) == Some(path);

                models.push(ModelInfo {
                    id: path.to_string_lossy().to_string(),
                    name: name.to_string(),
                    size: format_file_size(size),
                    status: if is_loaded {
                        ModelStatus::Loaded
                    } else {
                        ModelStatus::Ready
                    },
                    compatibility: "Compatible".to_string(),
                    download_progress: None,
                });
            }
        }
    }

    // Models pulled from the Ollama registry live in mullama's shared cache
    // (blobs without a .gguf extension), not in the models directory.
    if let Ok(client) = mullama::daemon::OllamaClient::new() {
        for cached in client.list_cached() {
            if !cached.gguf_path.exists() {
                continue;
            }
            let id = cached.gguf_path.to_string_lossy().to_string();
            if models.iter().any(|m| m.id == id) {
                continue;
            }
            let name = ollama_display_name(&cached.name, &cached.tag);
            let size = std::fs::metadata(&cached.gguf_path)
                .map(|m| m.len())
                .unwrap_or(0);
            let is_loaded = active.as_ref() == Some(&id);
            models.push(ModelInfo {
                id,
                name,
                size: format_file_size(size),
                status: if is_loaded {
                    ModelStatus::Loaded
                } else {
                    ModelStatus::Ready
                },
                compatibility: "Compatible".to_string(),
                download_progress: None,
            });
        }
    }

    #[cfg(windows)]
    if let Some(id) = active.filter(|id| !models.iter().any(|m| &m.id == id)) {
        let path = std::path::Path::new(&id);
        models.push(ModelInfo {
            name: model_display_name(path),
            size: format_file_size(path.metadata().map(|m| m.len()).unwrap_or(0)),
            compatibility: "External GGUF".into(),
            status: ModelStatus::Loaded,
            download_progress: None,
            id,
        });
    }
    Ok(models)
}

/// "qwen3.5" + "4b" -> "qwen3.5:4b" (names may already carry the tag).
fn ollama_display_name(name: &str, tag: &str) -> String {
    if name.contains(':') || tag.is_empty() {
        name.to_string()
    } else {
        format!("{}:{}", name, tag)
    }
}

/// Human-readable name for a model file: the Ollama name for pulled blobs,
/// otherwise the file stem.
fn model_display_name(path: &std::path::Path) -> String {
    if let Ok(client) = mullama::daemon::OllamaClient::new() {
        if let Some(m) = client
            .list_cached()
            .into_iter()
            .find(|m| m.gguf_path == path)
        {
            return ollama_display_name(&m.name, &m.tag);
        }
    }
    path.file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string()
}

/// Load a chat model file and make it the active model. With `remember`,
/// it is saved as the model to reload at the next start.
pub async fn load_model_path(
    state: &Arc<AppState>,
    model_path: &str,
    remember: bool,
) -> CommandResult<String> {
    tracing::info!("Loading model: {}", model_path);

    let path = std::path::PathBuf::from(model_path);
    #[cfg(windows)]
    if path
        .file_name()
        .is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().contains("mmproj"))
    {
        return Err(CommandError::invalid_input(
            "Load the chat GGUF first. Choose its mmproj file when attaching an image.",
        ));
    }
    #[cfg(windows)]
    super::windows::retry_locked(|| std::fs::File::open(&path))
        .map_err(super::windows::file_error)?;
    #[cfg(not(windows))]
    if !path.exists() {
        return Err(CommandError::not_found("Model file not found"));
    }
    let model_name = model_display_name(&path);

    // Apply the current runtime settings before loading (mmap / GPU).
    let runtime = state.settings.read().await.runtime_options();
    let engine = state.engine.write().await;
    engine.set_runtime_options(runtime);
    engine
        .load_model(&path)
        .await
        .map_err(|e| CommandError::inference(e.to_string()))?;

    *state.model_loaded.write().await = true;
    *state.loaded_model_name.write().await = Some(model_name.clone());

    if remember {
        let settings = {
            let mut s = state.settings.write().await;
            s.models.last_chat_model = model_path.to_string();
            s.clone()
        };
        if let Err(e) = settings.save(&state.data_dir) {
            tracing::warn!("Could not remember last model: {}", e);
        }
    }
    tracing::info!("Model loaded successfully: {}", model_name);
    Ok(model_name)
}

/// Load a model
#[tauri::command]
pub async fn load_model(state: State<'_, Arc<AppState>>, model_path: String) -> CommandResult<()> {
    load_model_path(state.inner(), &model_path, true)
        .await
        .map(|_| ())
}

/// Unload the current model
#[tauri::command]
pub async fn unload_model(state: State<'_, Arc<AppState>>) -> CommandResult<()> {
    tracing::info!("Unloading model");

    // Free the weights and the KV cache now rather than on the next load.
    let engine = state.engine.write().await;
    engine.unload().await;
    *state.model_loaded.write().await = false;
    *state.loaded_model_name.write().await = None;

    // An explicit unload means "don't bring it back at the next start".
    let settings = {
        let mut s = state.settings.write().await;
        s.models.last_chat_model.clear();
        s.clone()
    };
    let _ = settings.save(&state.data_dir);
    Ok(())
}

/// Get the name of the currently loaded model
#[tauri::command]
pub async fn get_loaded_model(state: State<'_, Arc<AppState>>) -> CommandResult<Option<String>> {
    Ok(state.loaded_model_name.read().await.clone())
}

/// Download a model from HuggingFace
#[tauri::command]
pub async fn download_model(
    window: Window,
    state: State<'_, Arc<AppState>>,
    model_id: String,
    quantization: String,
) -> CommandResult<String> {
    use clowd_inference::{DownloadProgress, ModelCatalog};
    use tokio::sync::mpsc;

    tracing::info!("Downloading model: {} ({})", model_id, quantization);
    if state.settings.read().await.privacy.offline_mode {
        return Err(CommandError::invalid_input(
            "Offline mode is on (Settings -> Privacy); model downloads are blocked",
        ));
    }

    // Create progress channel
    let (tx, mut rx) = mpsc::channel::<DownloadProgress>(32);
    let window_clone = window.clone();
    let model_id_clone = model_id.clone();

    // Spawn task to forward progress events
    tokio::spawn(async move {
        while let Some(progress) = rx.recv().await {
            let _ = window_clone.emit(
                "model:download",
                DownloadProgressEvent {
                    model_id: model_id_clone.clone(),
                    downloaded_bytes: progress.bytes_downloaded,
                    total_bytes: progress.total_bytes,
                    percentage: progress.percentage,
                },
            );
        }
    });

    // Create catalog and download
    let mut catalog = ModelCatalog::new(state.models_dir.clone());

    let installed = catalog
        .download_model(&model_id, &quantization, Some(tx))
        .await
        .map_err(|e| CommandError::inference(e.to_string()))?;

    // Emit completion event
    let _ = window.emit(
        "model:download",
        DownloadProgressEvent {
            model_id: model_id.clone(),
            downloaded_bytes: 0,
            total_bytes: 0,
            percentage: 100.0,
        },
    );

    Ok(installed.local_path)
}

/// Check if a model is loaded
#[tauri::command]
pub async fn is_model_loaded(state: State<'_, Arc<AppState>>) -> CommandResult<bool> {
    Ok(*state.model_loaded.read().await)
}

/// Check if embedding model is loaded
#[tauri::command]
pub async fn is_embedding_model_loaded(state: State<'_, Arc<AppState>>) -> CommandResult<bool> {
    Ok(*state.embedding_loaded.read().await)
}

// ===================== CATALOG COMMANDS =====================

/// Catalog model info for frontend
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogModelInfo {
    pub ollama_name: String,
    pub display_name: String,
    pub description: String,
    pub params: String,
    pub model_type: String,
    pub size_tier: String,
    pub is_default: bool,
    pub tags: Vec<String>,
    pub compatibility: String,
    pub estimated_ram_mb: u64,
}

impl From<&CatalogModel> for CatalogModelInfo {
    fn from(model: &CatalogModel) -> Self {
        Self {
            ollama_name: model.ollama_name.clone(),
            display_name: model.display_name.clone(),
            description: model.description.clone(),
            params: model.params.clone(),
            model_type: format!("{:?}", model.model_type).to_lowercase(),
            size_tier: format!("{:?}", model.size_tier).to_lowercase(),
            is_default: model.is_default,
            tags: model.tags.clone(),
            compatibility: "unknown".to_string(), // Will be set with budget
            estimated_ram_mb: model.size_tier.estimated_ram() / (1024 * 1024),
        }
    }
}

/// Get the curated model catalog
#[tauri::command]
pub async fn get_model_catalog(
    state: State<'_, Arc<AppState>>,
) -> CommandResult<Vec<CatalogModelInfo>> {
    let catalog = get_catalog();
    let manager = state.model_manager.read().await;
    let budget = manager.budget();

    let models: Vec<CatalogModelInfo> = catalog
        .iter()
        .map(|model| {
            let compat = get_compatibility(model, budget);
            let mut info = CatalogModelInfo::from(model);
            info.compatibility = match compat {
                CompatibilityTier::RunsWell => "runs_well".to_string(),
                CompatibilityTier::MayBeSlow => "may_be_slow".to_string(),
                CompatibilityTier::WontFit => "wont_fit".to_string(),
            };
            info
        })
        .collect();

    Ok(models)
}

/// Get models by type (chat, embedding, vision)
#[tauri::command]
pub async fn get_models_by_type_cmd(
    state: State<'_, Arc<AppState>>,
    model_type: String,
) -> CommandResult<Vec<CatalogModelInfo>> {
    let mtype = match model_type.to_lowercase().as_str() {
        "chat" => ModelType::Chat,
        "embedding" => ModelType::Embedding,
        "vision" => ModelType::Vision,
        _ => return Err(CommandError::invalid_input("Invalid model type")),
    };

    let models = get_models_by_type(mtype);
    let manager = state.model_manager.read().await;
    let budget = manager.budget();

    let infos: Vec<CatalogModelInfo> = models
        .iter()
        .map(|model| {
            let compat = get_compatibility(model, budget);
            let mut info = CatalogModelInfo::from(model);
            info.compatibility = match compat {
                CompatibilityTier::RunsWell => "runs_well".to_string(),
                CompatibilityTier::MayBeSlow => "may_be_slow".to_string(),
                CompatibilityTier::WontFit => "wont_fit".to_string(),
            };
            info
        })
        .collect();

    Ok(infos)
}

// ===================== MODEL MANAGER COMMANDS =====================

/// Manager stats for frontend
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagerStatsInfo {
    /// RAM budget, used and available in bytes (what the UI reads).
    pub budget: u64,
    pub used: u64,
    pub available: u64,
    pub ram_budget_mb: u64,
    pub ram_used_mb: u64,
    pub ram_available_mb: u64,
    pub ram_budget_percent: f32,
    pub loaded_count: usize,
    pub chat_loaded: bool,
    pub embedding_loaded: bool,
    pub vision_loaded: bool,
}

/// Get model manager statistics
#[tauri::command]
pub async fn get_model_manager_stats(
    state: State<'_, Arc<AppState>>,
) -> CommandResult<ManagerStatsInfo> {
    let manager = state.model_manager.read().await;
    let stats = manager.get_stats();

    // The loaded chat model's weights dominate memory use; the KV cache is
    // small next to them with the 8-bit cache.
    let mut used = stats.ram_used;
    if let Some(path) = state.engine.read().await.loaded_model_path().await {
        used = used.max(std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0));
    }
    let budget = stats.ram_budget;
    let chat_loaded = stats.chat_loaded || *state.model_loaded.read().await;

    Ok(ManagerStatsInfo {
        budget,
        used,
        available: budget.saturating_sub(used),
        ram_budget_mb: budget / (1024 * 1024),
        ram_used_mb: used / (1024 * 1024),
        ram_available_mb: budget.saturating_sub(used) / (1024 * 1024),
        ram_budget_percent: if budget > 0 {
            (used as f32 / budget as f32) * 100.0
        } else {
            0.0
        },
        loaded_count: stats.loaded_count.max(chat_loaded as usize),
        chat_loaded,
        embedding_loaded: stats.embedding_loaded,
        vision_loaded: stats.vision_loaded,
    })
}

/// Loaded model info for frontend
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedModelInfo {
    pub name: String,
    pub path: String,
    pub model_type: String,
    pub ram_usage_mb: u64,
    pub loaded_at: u64,
}

/// Get all currently loaded models
#[tauri::command]
pub async fn get_loaded_models(
    state: State<'_, Arc<AppState>>,
) -> CommandResult<Vec<LoadedModelInfo>> {
    let manager = state.model_manager.read().await;

    let models: Vec<LoadedModelInfo> = manager
        .get_all_loaded()
        .iter()
        .map(|m| LoadedModelInfo {
            name: m.name.clone(),
            path: m.path.to_string_lossy().to_string(),
            model_type: format!("{:?}", m.model_type).to_lowercase(),
            ram_usage_mb: m.ram_usage / (1024 * 1024),
            loaded_at: m.loaded_at,
        })
        .collect();

    Ok(models)
}

// ===================== DEFAULT MODEL CONFIG COMMANDS =====================

/// Get the default model configuration
#[tauri::command]
pub async fn get_default_model_config(
    state: State<'_, Arc<AppState>>,
) -> CommandResult<DefaultModelConfig> {
    Ok(state.get_default_config().await)
}

/// Update the default model configuration
#[tauri::command]
pub async fn set_default_model_config(
    state: State<'_, Arc<AppState>>,
    config: DefaultModelConfig,
) -> CommandResult<()> {
    state.set_default_config(config).await;
    Ok(())
}

// ===================== OLLAMA PULL COMMAND =====================

/// Pull progress event for frontend
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullProgressEvent {
    pub ollama_name: String,
    pub status: String,
    pub message: String,
    pub is_complete: bool,
    pub is_error: bool,
}

/// Pull a model from Ollama registry
#[tauri::command]
pub async fn pull_ollama_model(
    window: Window,
    _state: State<'_, Arc<AppState>>,
    ollama_name: String,
) -> CommandResult<String> {
    use mullama::daemon::OllamaClient;

    tracing::info!("Pulling Ollama model: {}", ollama_name);
    if _state.settings.read().await.privacy.offline_mode {
        return Err(CommandError::invalid_input(
            "Offline mode is on (Settings -> Privacy); model downloads are blocked",
        ));
    }

    // Emit starting event
    let _ = window.emit(
        "model:pull",
        PullProgressEvent {
            ollama_name: ollama_name.clone(),
            status: "starting".to_string(),
            message: format!("Starting pull for {}", ollama_name),
            is_complete: false,
            is_error: false,
        },
    );

    // Create Ollama client
    let client = OllamaClient::new().map_err(|e| {
        let _ = window.emit(
            "model:pull",
            PullProgressEvent {
                ollama_name: ollama_name.clone(),
                status: "error".to_string(),
                message: format!("Failed to create Ollama client: {}", e),
                is_complete: true,
                is_error: true,
            },
        );
        CommandError::inference(format!("Failed to create Ollama client: {}", e))
    })?;

    // Emit downloading event
    let _ = window.emit(
        "model:pull",
        PullProgressEvent {
            ollama_name: ollama_name.clone(),
            status: "downloading".to_string(),
            message: format!("Downloading {}...", ollama_name),
            is_complete: false,
            is_error: false,
        },
    );

    // Pull the model (show_progress = false since we're in GUI)
    let model = client.pull(&ollama_name, false).await.map_err(|e| {
        let _ = window.emit(
            "model:pull",
            PullProgressEvent {
                ollama_name: ollama_name.clone(),
                status: "error".to_string(),
                message: format!("Failed to pull model: {}", e),
                is_complete: true,
                is_error: true,
            },
        );
        CommandError::inference(format!("Failed to pull model: {}", e))
    })?;

    let gguf_path = model.gguf_path.to_string_lossy().to_string();

    // Emit completion event
    let _ = window.emit(
        "model:pull",
        PullProgressEvent {
            ollama_name: ollama_name.clone(),
            status: "complete".to_string(),
            message: format!("Successfully pulled {}", ollama_name),
            is_complete: true,
            is_error: false,
        },
    );

    tracing::info!(
        "Model pulled successfully: {} -> {}",
        ollama_name,
        gguf_path
    );
    Ok(gguf_path)
}
