//! Settings management commands
//!
//! Settings are persisted to `<data_dir>/settings.json` via atomic write
//! (temp file + rename). On startup `SettingsData::load_or_default` reads
//! the file; if it's missing or unparseable, the corrupt file (if any) is
//! backed up to `settings.json.bak` and defaults are used.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::error::{CommandError, CommandResult};
use crate::state::AppState;

/// Inference settings
#[derive(Clone, Debug, Serialize, Deserialize)]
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
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelsSettings {
    pub embedding_model_id: String,
    pub custom_embedding_path: String,
    pub auto_download_embedding: bool,
}

/// Storage settings
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageSettings {
    pub sqlite_filename: String,
    pub duckdb_filename: String,
    pub data_directory: String,
    pub models_directory: String,
}

/// Chunking settings
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChunkingSettings {
    pub chunk_size: u32,
    pub chunk_overlap: u32,
    pub min_chunk_size: u32,
}

/// Retrieval settings
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RetrievalSettings {
    pub keyword_weight: f32,
    pub semantic_weight: f32,
    pub retrieval_top_k: u32,
    pub rrf_k: u32,
}

/// API settings
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiSettings {
    pub api_enabled: bool,
    pub api_port: u32,
    pub api_host: String,
    #[serde(default)]
    pub auth_token: String,
    #[serde(default = "default_cors_origins")]
    pub cors_origins: Vec<String>,
}

fn default_cors_origins() -> Vec<String> {
    vec!["http://localhost:*".into(), "http://127.0.0.1:*".into()]
}

/// Appearance settings
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppearanceSettings {
    pub theme: String,
    pub font_size: u32,
}

/// MCP server entry (user-configurable)
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServer {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: std::collections::HashMap<String, String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

/// Tools / agent settings
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsSettings {
    #[serde(default)]
    pub mcp_servers: Vec<McpServer>,
    #[serde(default)]
    pub enable_web_search: bool,
    #[serde(default)]
    pub brave_api_key: String,
    #[serde(default = "default_true")]
    pub enable_calculator: bool,
    #[serde(default)]
    pub enable_file_tools: bool,
    #[serde(default = "default_tool_turns")]
    pub max_tool_turns: u32,
}

fn default_tool_turns() -> u32 {
    5
}

/// Privacy / telemetry settings (off by default)
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivacySettings {
    #[serde(default)]
    pub telemetry_enabled: bool,
    #[serde(default = "default_true")]
    pub offline_mode: bool,
}

/// All settings combined
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsData {
    pub inference: InferenceSettings,
    pub models: ModelsSettings,
    pub storage: StorageSettings,
    pub chunking: ChunkingSettings,
    pub retrieval: RetrievalSettings,
    pub api: ApiSettings,
    pub appearance: AppearanceSettings,
    #[serde(default = "default_tools")]
    pub tools: ToolsSettings,
    #[serde(default = "default_privacy")]
    pub privacy: PrivacySettings,
}

fn default_tools() -> ToolsSettings {
    ToolsSettings {
        mcp_servers: Vec::new(),
        enable_web_search: false,
        brave_api_key: String::new(),
        enable_calculator: true,
        enable_file_tools: false,
        max_tool_turns: 5,
    }
}

fn default_privacy() -> PrivacySettings {
    PrivacySettings {
        telemetry_enabled: false,
        offline_mode: true,
    }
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
                embedding_model_id: "potion-base-8M".to_string(),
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
                auth_token: String::new(),
                cors_origins: default_cors_origins(),
            },
            appearance: AppearanceSettings {
                theme: "dark".to_string(),
                font_size: 14,
            },
            tools: default_tools(),
            privacy: default_privacy(),
        }
    }
}

impl SettingsData {
    /// Path of the settings file inside the data directory.
    pub fn path_in(data_dir: &Path) -> PathBuf {
        data_dir.join("settings.json")
    }

    /// Load settings from `data_dir/settings.json`, falling back to defaults
    /// if missing or unparseable. A corrupt file is backed up to
    /// `settings.json.bak` before defaults are returned.
    pub fn load_or_default(data_dir: &Path) -> Self {
        let path = Self::path_in(data_dir);
        if !path.exists() {
            tracing::info!("No settings file at {}, using defaults", path.display());
            return Self::default_with_paths(data_dir);
        }
        match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Self>(&text) {
                Ok(mut s) => {
                    s.storage.data_directory = data_dir.to_string_lossy().into_owned();
                    s.storage.models_directory =
                        data_dir.join("models").to_string_lossy().into_owned();
                    tracing::info!("Loaded settings from {}", path.display());
                    s
                }
                Err(e) => {
                    tracing::warn!("Failed to parse settings ({}); backing up and using defaults", e);
                    let backup = path.with_extension("json.bak");
                    let _ = std::fs::rename(&path, &backup);
                    Self::default_with_paths(data_dir)
                }
            },
            Err(e) => {
                tracing::warn!("Failed to read settings ({}); using defaults", e);
                Self::default_with_paths(data_dir)
            }
        }
    }

    fn default_with_paths(data_dir: &Path) -> Self {
        let mut s = Self::default();
        s.storage.data_directory = data_dir.to_string_lossy().into_owned();
        s.storage.models_directory = data_dir.join("models").to_string_lossy().into_owned();
        s
    }

    /// Persist settings atomically: write to a temp file then rename.
    pub fn save(&self, data_dir: &Path) -> std::io::Result<()> {
        let path = Self::path_in(data_dir);
        let tmp = path.with_extension("json.tmp");
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }
}

/// Get current settings
#[tauri::command]
pub async fn get_settings(state: State<'_, Arc<AppState>>) -> CommandResult<SettingsData> {
    Ok(state.settings.read().await.clone())
}

/// Save settings to disk and apply runtime fields
#[tauri::command]
pub async fn save_settings(
    state: State<'_, Arc<AppState>>,
    settings: SettingsData,
) -> CommandResult<()> {
    settings
        .save(&state.data_dir)
        .map_err(|e| CommandError::internal(format!("Failed to write settings: {}", e)))?;
    *state.settings.write().await = settings;
    tracing::info!("Settings saved to {}", SettingsData::path_in(&state.data_dir).display());
    Ok(())
}

/// Reset settings to defaults (deletes settings.json)
#[tauri::command]
pub async fn reset_settings(state: State<'_, Arc<AppState>>) -> CommandResult<SettingsData> {
    let path = SettingsData::path_in(&state.data_dir);
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    let fresh = SettingsData::load_or_default(&state.data_dir);
    *state.settings.write().await = fresh.clone();
    Ok(fresh)
}
