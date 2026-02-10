//! Settings management commands

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::error::{CommandError, CommandResult};
use crate::state::AppState;

/// Inference settings
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InferenceSettings {
    pub prefer_gpu: bool,
    pub use_mmap: bool,
    pub n_threads: u32,
    pub default_context_size: u32,
    pub max_tokens: u32,
    pub batch_size: u32,
    pub temperature: f32,
    pub top_p: f32,
    pub top_k: u32,
}

/// Models settings
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelsSettings {
    pub embedding_model_id: String,
    pub custom_embedding_path: String,
    pub auto_download_embedding: bool,
}

/// Storage settings
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageSettings {
    pub sqlite_filename: String,
    pub duckdb_filename: String,
    pub data_directory: String,
    pub models_directory: String,
}

/// Chunking settings
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChunkingSettings {
    pub chunk_size: u32,
    pub chunk_overlap: u32,
    pub min_chunk_size: u32,
}

/// Retrieval settings
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RetrievalSettings {
    pub keyword_weight: f32,
    pub semantic_weight: f32,
    pub retrieval_top_k: u32,
    pub rrf_k: u32,
}

/// API settings
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiSettings {
    pub api_enabled: bool,
    pub api_port: u32,
    pub api_host: String,
}

/// Appearance settings
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppearanceSettings {
    pub theme: String,
    pub font_size: u32,
}

/// All settings combined
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsData {
    pub inference: InferenceSettings,
    pub models: ModelsSettings,
    pub storage: StorageSettings,
    pub chunking: ChunkingSettings,
    pub retrieval: RetrievalSettings,
    pub api: ApiSettings,
    pub appearance: AppearanceSettings,
}

impl Default for SettingsData {
    fn default() -> Self {
        Self {
            inference: InferenceSettings {
                prefer_gpu: true,
                use_mmap: true,
                n_threads: 4,
                default_context_size: 4096,
                max_tokens: 2048,
                batch_size: 512,
                temperature: 0.7,
                top_p: 0.9,
                top_k: 40,
            },
            models: ModelsSettings {
                embedding_model_id: "snowflake-arctic-embed-xs".to_string(),
                custom_embedding_path: String::new(),
                auto_download_embedding: true,
            },
            storage: StorageSettings {
                sqlite_filename: "clowd.db".to_string(),
                duckdb_filename: "analytics.duckdb".to_string(),
                data_directory: "~/.clowd".to_string(),
                models_directory: "~/.clowd/models".to_string(),
            },
            chunking: ChunkingSettings {
                chunk_size: 512,
                chunk_overlap: 50,
                min_chunk_size: 100,
            },
            retrieval: RetrievalSettings {
                keyword_weight: 0.5,
                semantic_weight: 0.5,
                retrieval_top_k: 5,
                rrf_k: 60,
            },
            api: ApiSettings {
                api_enabled: false,
                api_port: 3000,
                api_host: "127.0.0.1".to_string(),
            },
            appearance: AppearanceSettings {
                theme: "dark".to_string(),
                font_size: 14,
            },
        }
    }
}

/// Get current settings
#[tauri::command]
pub async fn get_settings(state: State<'_, Arc<AppState>>) -> CommandResult<SettingsData> {
    // For now, return defaults with actual paths
    let mut settings = SettingsData::default();
    settings.storage.data_directory = state.data_dir.to_string_lossy().to_string();
    settings.storage.models_directory = state.models_dir.to_string_lossy().to_string();
    Ok(settings)
}

/// Save settings
#[tauri::command]
pub async fn save_settings(
    _state: State<'_, Arc<AppState>>,
    settings: SettingsData,
) -> CommandResult<()> {
    // TODO: Persist settings to storage
    tracing::info!("Saving settings: {:?}", serde_json::to_string(&settings));
    Ok(())
}

/// Reset settings to defaults
#[tauri::command]
pub async fn reset_settings(state: State<'_, Arc<AppState>>) -> CommandResult<SettingsData> {
    let mut settings = SettingsData::default();
    settings.storage.data_directory = state.data_dir.to_string_lossy().to_string();
    settings.storage.models_directory = state.models_dir.to_string_lossy().to_string();
    Ok(settings)
}
