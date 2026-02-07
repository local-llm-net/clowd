//! Model management commands

use serde::Serialize;
use tauri::{Emitter, State, Window};
use walkdir::WalkDir;

use crate::error::{CommandError, CommandResult};
use crate::events::DownloadProgressEvent;
use crate::state::AppState;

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
pub async fn list_local_models(state: State<'_, AppState>) -> CommandResult<Vec<ModelInfo>> {
    let mut models = Vec::new();
    let loaded_name = state.loaded_model_name.read().await.clone();

    for entry in WalkDir::new(&state.models_dir)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        if path.extension().map(|e| e == "gguf").unwrap_or(false) {
            if let Some(name) = path.file_stem().and_then(|n| n.to_str()) {
                let size = std::fs::metadata(path)
                    .map(|m| m.len())
                    .unwrap_or(0);

                let is_loaded = loaded_name.as_ref()
                    .map(|n| n == name || path.to_string_lossy().contains(n))
                    .unwrap_or(false);

                models.push(ModelInfo {
                    id: path.to_string_lossy().to_string(),
                    name: name.to_string(),
                    size: format_file_size(size),
                    status: if is_loaded { ModelStatus::Loaded } else { ModelStatus::Ready },
                    compatibility: "Compatible".to_string(),
                    download_progress: None,
                });
            }
        }
    }

    Ok(models)
}

/// Load a model
#[tauri::command]
pub async fn load_model(
    state: State<'_, AppState>,
    model_path: String,
) -> CommandResult<()> {
    tracing::info!("Loading model: {}", model_path);

    let path = std::path::PathBuf::from(&model_path);
    if !path.exists() {
        return Err(CommandError::not_found("Model file not found"));
    }

    let model_name = path.file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string();

    // Load the model
    let engine = state.engine.write().await;
    engine.load_model(&path)
        .await
        .map_err(|e| CommandError::inference(e.to_string()))?;

    // Update state
    *state.model_loaded.write().await = true;
    *state.loaded_model_name.write().await = Some(model_name);

    tracing::info!("Model loaded successfully");
    Ok(())
}

/// Unload the current model
#[tauri::command]
pub async fn unload_model(state: State<'_, AppState>) -> CommandResult<()> {
    tracing::info!("Unloading model");

    // Note: mullama/InferenceEngine may not have an explicit unload method
    // For now we just clear our state - the model will be dropped when a new one loads
    *state.model_loaded.write().await = false;
    *state.loaded_model_name.write().await = None;

    Ok(())
}

/// Get the name of the currently loaded model
#[tauri::command]
pub async fn get_loaded_model(state: State<'_, AppState>) -> CommandResult<Option<String>> {
    Ok(state.loaded_model_name.read().await.clone())
}

/// Download a model from HuggingFace
#[tauri::command]
pub async fn download_model(
    window: Window,
    state: State<'_, AppState>,
    model_id: String,
    quantization: String,
) -> CommandResult<String> {
    use clowd_inference::{ModelCatalog, DownloadProgress};
    use tokio::sync::mpsc;

    tracing::info!("Downloading model: {} ({})", model_id, quantization);

    // Create progress channel
    let (tx, mut rx) = mpsc::channel::<DownloadProgress>(32);
    let window_clone = window.clone();
    let model_id_clone = model_id.clone();

    // Spawn task to forward progress events
    tokio::spawn(async move {
        while let Some(progress) = rx.recv().await {
            let _ = window_clone.emit("model:download", DownloadProgressEvent {
                model_id: model_id_clone.clone(),
                downloaded_bytes: progress.bytes_downloaded,
                total_bytes: progress.total_bytes,
                percentage: progress.percentage,
            });
        }
    });

    // Create catalog and download
    let mut catalog = ModelCatalog::new(state.models_dir.clone());

    let installed = catalog.download_model(&model_id, &quantization, Some(tx))
        .await
        .map_err(|e| CommandError::inference(e.to_string()))?;

    // Emit completion event
    let _ = window.emit("model:download", DownloadProgressEvent {
        model_id: model_id.clone(),
        downloaded_bytes: 0,
        total_bytes: 0,
        percentage: 100.0,
    });

    Ok(installed.local_path)
}

/// Check if a model is loaded
#[tauri::command]
pub async fn is_model_loaded(state: State<'_, AppState>) -> CommandResult<bool> {
    Ok(*state.model_loaded.read().await)
}

/// Check if embedding model is loaded
#[tauri::command]
pub async fn is_embedding_model_loaded(state: State<'_, AppState>) -> CommandResult<bool> {
    Ok(*state.embedding_loaded.read().await)
}

/// Format file size to human readable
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
