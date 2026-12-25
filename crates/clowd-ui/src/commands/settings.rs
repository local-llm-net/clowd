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
///
/// Fields added after 0.2.0 carry `serde(default)` so older settings files
/// keep loading.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InferenceSettings {
    pub prefer_gpu: bool,
    pub use_mmap: bool,
    /// CPU threads; 0 = auto (physical performance cores).
    pub n_threads: u32,
    pub default_context_size: u32,
    pub max_tokens: u32,
    /// Logical batch size for prompt processing.
    pub batch_size: u32,
    pub temperature: f32,
    pub top_p: f32,
    pub top_k: u32,
    #[serde(default = "default_min_p")]
    pub min_p: f32,
    #[serde(default = "default_repeat_penalty")]
    pub repeat_penalty: f32,
    #[serde(default = "default_true")]
    pub flash_attention: bool,
    /// "q8_0" or "f16".
    #[serde(default = "default_kv_cache_type")]
    pub kv_cache_type: String,
}

fn default_min_p() -> f32 {
    0.05
}
fn default_repeat_penalty() -> f32 {
    1.0
}
fn default_kv_cache_type() -> String {
    "q8_0".to_string()
}

/// Models settings
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelsSettings {
    pub embedding_model_id: String,
    pub custom_embedding_path: String,
    pub auto_download_embedding: bool,
    /// Path of the chat model loaded last (reloaded at startup).
    #[serde(default)]
    pub last_chat_model: String,
    #[serde(default = "default_true")]
    pub auto_load_last_model: bool,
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

/// Remote access (beta): lets the phone companion app reach the API over
/// the local network and/or Tailscale. Off by default; fields carry serde
/// defaults so settings files without this section keep loading.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RemoteSettings {
    /// Master switch. Turning it on also runs the API server.
    #[serde(default)]
    pub enabled: bool,
    /// Local network mode: listen on 0.0.0.0 and advertise over mDNS.
    #[serde(default = "default_true")]
    pub lan: bool,
    /// Tailscale mode: listen on the Tailscale IP (when LAN mode is off) and
    /// include Tailscale URLs in the pairing link.
    #[serde(default = "default_true")]
    pub tailscale: bool,
    /// The user opted in to `tailscale serve --https=443` for this port.
    #[serde(default)]
    pub tailscale_https: bool,
}

impl Default for RemoteSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            lan: true,
            tailscale: true,
            tailscale_https: false,
        }
    }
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
    /// Seconds to wait for each request to this server, `tools/call` included.
    /// Unset means 30.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<u64>,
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
    /// Block every network request Clowd itself makes (model pulls, the
    /// embedder's first download, web search). Off by default: nothing is
    /// sent without a user action, and first-run model downloads must work.
    #[serde(default)]
    pub offline_mode: bool,
}

/// All settings combined
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsData {
    /// Schema version of the saved file (absent = 0.2.0 or older).
    #[serde(default)]
    pub version: u32,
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
    #[serde(default)]
    pub remote: RemoteSettings,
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
        offline_mode: false,
    }
}

/// Current settings schema version.
pub const SETTINGS_VERSION: u32 = 2;

impl Default for SettingsData {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            inference: InferenceSettings {
                prefer_gpu: true,
                use_mmap: true,
                n_threads: 0,
                default_context_size: 8192,
                max_tokens: 2048,
                batch_size: 2048,
                temperature: 0.7,
                top_p: 0.95,
                top_k: 40,
                min_p: default_min_p(),
                repeat_penalty: default_repeat_penalty(),
                flash_attention: true,
                kv_cache_type: default_kv_cache_type(),
            },
            models: ModelsSettings {
                embedding_model_id: "potion-base-8M".to_string(),
                custom_embedding_path: String::new(),
                auto_download_embedding: true,
                last_chat_model: String::new(),
                auto_load_last_model: true,
            },
            storage: StorageSettings {
                sqlite_filename: "clowd.db".to_string(),
                duckdb_filename: "analytics.duckdb".to_string(),
                data_directory: "~/.clowd".to_string(),
                models_directory: "~/.clowd/models".to_string(),
            },
            chunking: ChunkingSettings {
                chunk_size: 1000,
                chunk_overlap: 150,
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
                api_port: clowd_api::DEFAULT_PORT as u32,
                api_host: "127.0.0.1".to_string(),
                auth_token: String::new(),
                cors_origins: default_cors_origins(),
            },
            appearance: AppearanceSettings {
                theme: "system".to_string(),
                font_size: 14,
            },
            tools: default_tools(),
            privacy: default_privacy(),
            remote: RemoteSettings::default(),
        }
    }
}

impl SettingsData {
    /// Upgrade a settings file written by an older Clowd.
    ///
    /// Up to 0.2.0 the inference, chunking, retrieval and offline-mode values
    /// were saved but never used (generation had hard-coded parameters), so a
    /// value still equal to the old default was never a deliberate choice:
    /// move it to the new default. Values the user changed are kept, and so
    /// are settings that did take effect (API port/host/token, theme).
    pub fn migrate(&mut self) {
        if self.version >= SETTINGS_VERSION {
            return;
        }
        let new = Self::default();
        let inf = &mut self.inference;
        if inf.n_threads == 4 {
            inf.n_threads = new.inference.n_threads;
        }
        if inf.default_context_size == 4096 {
            inf.default_context_size = new.inference.default_context_size;
        }
        if inf.batch_size == 512 {
            inf.batch_size = new.inference.batch_size;
        }
        if (inf.top_p - 0.9).abs() < f32::EPSILON {
            inf.top_p = new.inference.top_p;
        }
        let ch = &mut self.chunking;
        if ch.chunk_size == 512 && ch.chunk_overlap == 50 {
            ch.chunk_size = new.chunking.chunk_size;
            ch.chunk_overlap = new.chunking.chunk_overlap;
        }
        if self.privacy.offline_mode {
            self.privacy.offline_mode = false;
        }
        tracing::info!(
            "Migrated settings from v{} to v{}",
            self.version,
            SETTINGS_VERSION
        );
        self.version = SETTINGS_VERSION;
    }

    /// Engine runtime options derived from these settings.
    pub fn runtime_options(&self) -> clowd_inference::RuntimeOptions {
        let mut r = clowd_inference::RuntimeOptions::default();
        let inf = &self.inference;
        #[cfg(windows)]
        if inf.n_threads == 0 {
            r.n_threads =
                super::windows::auto_threads(r.n_threads, super::windows::conserve_power());
            r.n_threads_batch = r.n_threads;
        }
        if inf.n_threads > 0 {
            r.n_threads = inf.n_threads as i32;
            r.n_threads_batch = inf.n_threads as i32;
        }
        r.n_ctx = inf.default_context_size.clamp(512, 262_144);
        r.n_batch = inf.batch_size.clamp(64, 8192);
        r.n_ubatch = r.n_ubatch.min(r.n_batch);
        r.flash_attention = inf.flash_attention;
        r.kv_cache = if inf.kv_cache_type.eq_ignore_ascii_case("f16") {
            clowd_inference::KvCachePrecision::F16
        } else {
            clowd_inference::KvCachePrecision::Q8_0
        };
        r.use_mmap = inf.use_mmap;
        r.gpu_offload = inf.prefer_gpu;
        r
    }

    /// Default sampling options derived from these settings (API requests
    /// may override individual values).
    pub fn sampling_options(&self) -> clowd_inference::SamplingOptions {
        let inf = &self.inference;
        clowd_inference::SamplingOptions {
            max_tokens: inf.max_tokens.max(1) as usize,
            temperature: inf.temperature.max(0.0),
            top_p: inf.top_p.clamp(0.0, 1.0),
            top_k: inf.top_k as i32,
            min_p: inf.min_p.clamp(0.0, 1.0),
            repeat_penalty: if inf.repeat_penalty > 0.0 {
                inf.repeat_penalty
            } else {
                1.0
            },
            ..Default::default()
        }
    }

    /// API server configuration derived from these settings, without a
    /// Tailscale address (see [`Self::api_config_with`]).
    pub fn api_config(&self) -> clowd_api::ApiServerConfig {
        self.api_config_with(None)
    }

    /// API server configuration derived from these settings.
    ///
    /// Remote access changes where the server listens:
    /// - Local network mode: `0.0.0.0` (all interfaces; includes localhost
    ///   and the Tailscale IP).
    /// - Tailscale mode only: `127.0.0.1` plus `tailscale_ip`.
    /// - Off: the API host from Settings -> API.
    ///
    /// The server is on when the API is enabled or remote access is.
    pub fn api_config_with(
        &self,
        tailscale_ip: Option<std::net::IpAddr>,
    ) -> clowd_api::ApiServerConfig {
        let remote = &self.remote;
        let (host, extra_hosts) = if remote.enabled && remote.lan {
            ("0.0.0.0".to_string(), Vec::new())
        } else if remote.enabled && remote.tailscale {
            let local = if clowd_api::config::host_is_loopback(&self.api.api_host) {
                self.api.api_host.clone()
            } else {
                "127.0.0.1".to_string()
            };
            (
                local,
                tailscale_ip.map(|ip| ip.to_string()).into_iter().collect(),
            )
        } else {
            (self.api.api_host.clone(), Vec::new())
        };
        clowd_api::ApiServerConfig {
            enabled: self.api.api_enabled || remote.enabled,
            port: self.api_port(),
            host,
            extra_hosts,
            api_key: if self.api.auth_token.trim().is_empty() {
                None
            } else {
                Some(self.api.auth_token.trim().to_string())
            },
            cors_origins: self.api.cors_origins.clone(),
        }
    }

    /// The API port as a `u16`.
    pub fn api_port(&self) -> u16 {
        u16::try_from(self.api.api_port).unwrap_or(clowd_api::DEFAULT_PORT)
    }

    /// Remote access always needs a token: generate one if it is on and the
    /// token is empty. Returns whether anything changed.
    pub fn ensure_remote_token(&mut self) -> bool {
        if self.remote.enabled && self.api.auth_token.trim().is_empty() {
            self.api.auth_token = clowd_api::auth::generate_token();
            true
        } else {
            false
        }
    }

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
        #[cfg(windows)]
        let contents = super::windows::retry_locked(|| std::fs::read_to_string(&path));
        #[cfg(not(windows))]
        let contents = std::fs::read_to_string(&path);
        match contents {
            Ok(text) => match serde_json::from_str::<Self>(&text) {
                Ok(mut s) => {
                    s.migrate();
                    s.storage.data_directory = data_dir.to_string_lossy().into_owned();
                    s.storage.models_directory =
                        data_dir.join("models").to_string_lossy().into_owned();
                    tracing::info!("Loaded settings from {}", path.display());
                    s
                }
                Err(e) => {
                    tracing::warn!(
                        "Failed to parse settings ({}); backing up and using defaults",
                        e
                    );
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
        #[cfg(not(windows))]
        let tmp = path.with_extension("json.tmp");
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        #[cfg(windows)]
        {
            let tmp = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
            let result = super::windows::retry_locked(|| std::fs::write(&tmp, &json))
                .and_then(|_| super::windows::retry_locked(|| std::fs::rename(&tmp, &path)));
            if let Err(error) = result {
                let _ = std::fs::remove_file(&tmp);
                return Err(super::windows::file_error(error));
            }
        }
        #[cfg(not(windows))]
        {
            std::fs::write(&tmp, json)?;
            std::fs::rename(&tmp, &path)?;
        }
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
    let mut settings = settings;
    settings.version = SETTINGS_VERSION;
    // The settings form may predate a model switch or an explicit unload.
    #[cfg(windows)]
    {
        settings.models.last_chat_model =
            state.settings.read().await.models.last_chat_model.clone();
    }
    settings
        .save(&state.data_dir)
        .map_err(|e| CommandError::internal(format!("Failed to write settings: {}", e)))?;
    *state.settings.write().await = settings.clone();
    tracing::info!(
        "Settings saved to {}",
        SettingsData::path_in(&state.data_dir).display()
    );
    apply_settings(state.inner(), &settings).await
}

/// Push settings into the running services: engine runtime options (the
/// context is rebuilt on the next generation) and the API server (started,
/// stopped or restarted to match `api.apiEnabled` and its address/token).
pub async fn apply_settings(state: &Arc<AppState>, settings: &SettingsData) -> CommandResult<()> {
    state
        .engine
        .read()
        .await
        .set_runtime_options(settings.runtime_options());

    // Remote access is never open without a token.
    let mut settings = settings.clone();
    if settings.ensure_remote_token() {
        settings
            .save(&state.data_dir)
            .map_err(|e| CommandError::internal(format!("Failed to write settings: {}", e)))?;
        state.settings.write().await.api.auth_token = settings.api.auth_token.clone();
    }
    let settings = &settings;

    let remote = &settings.remote;
    let tailscale_ip = if remote.enabled && remote.tailscale && !remote.lan {
        let ts = clowd_remote::tailscale::status().await;
        if ts.ipv4.is_none() {
            tracing::warn!(
                "Remote access: Tailscale mode is on but no Tailscale address was found"
            );
        }
        ts.ipv4.map(std::net::IpAddr::V4)
    } else {
        None
    };
    let wanted = settings.api_config_with(tailscale_ip);
    let old_port = {
        let mut server = state.api_server.write().await;
        let running = server.is_running();
        let old_port = server.config().port;
        let changed = {
            let c = server.config();
            c.port != wanted.port
                || c.bind_hosts() != wanted.bind_hosts()
                || c.api_key != wanted.api_key
                || c.cors_origins != wanted.cors_origins
        };
        if running && (!wanted.enabled || changed) {
            let _ = server.stop().await;
        }
        server.set_config(wanted.clone());
        if wanted.enabled && !server.is_running() {
            let provider: Arc<dyn clowd_api::InferenceProvider> =
                Arc::new(crate::api::AppStateProvider::new(Arc::clone(state)));
            if let Err(e) = server.start(provider).await {
                drop(server);
                crate::remote::reconcile(state, settings, old_port).await;
                return Err(CommandError::internal(format!("API server: {}", e)));
            }
        }
        old_port
    };
    crate::remote::reconcile(state, settings, old_port).await;
    Ok(())
}

/// Reset settings to defaults (deletes settings.json)
#[tauri::command]
pub async fn reset_settings(state: State<'_, Arc<AppState>>) -> CommandResult<SettingsData> {
    let path = SettingsData::path_in(&state.data_dir);
    if path.exists() {
        #[cfg(windows)]
        super::windows::retry_locked(|| std::fs::remove_file(&path))
            .map_err(super::windows::file_error)?;
        #[cfg(not(windows))]
        let _ = std::fs::remove_file(&path);
    }
    let fresh = SettingsData::load_or_default(&state.data_dir);
    *state.settings.write().await = fresh.clone();
    apply_settings(state.inner(), &fresh).await?;
    Ok(fresh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn manual_windows_threads_override_power_adjustments() {
        let mut settings = SettingsData::default();
        settings.inference.n_threads = 4;
        let runtime = settings.runtime_options();
        assert_eq!((runtime.n_threads, runtime.n_threads_batch), (4, 4));
    }

    #[cfg(windows)]
    #[test]
    fn locked_settings_preserve_the_previous_model_and_clean_up() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let mut settings = SettingsData::default();
        settings.models.last_chat_model = "first.gguf".into();
        settings.save(&dir).unwrap();
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(SettingsData::path_in(&dir))
            .unwrap();
        settings.models.last_chat_model = "second.gguf".into();
        assert!(settings.save(&dir).is_err());
        drop(lock);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        assert_eq!(
            SettingsData::load_or_default(&dir).models.last_chat_model,
            "first.gguf"
        );
        settings.save(&dir).unwrap();
        assert_eq!(
            SettingsData::load_or_default(&dir).models.last_chat_model,
            "second.gguf"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn settings_without_remote_section_load_with_remote_off() {
        let mut v = serde_json::to_value(SettingsData::default()).unwrap();
        v.as_object_mut().unwrap().remove("remote");
        let s: SettingsData = serde_json::from_value(v).unwrap();
        assert_eq!(s.remote, RemoteSettings::default());
        assert!(!s.remote.enabled);
        let c = s.api_config();
        assert!(!c.enabled);
        assert_eq!(c.bind_hosts(), vec!["127.0.0.1"]);
    }

    #[test]
    fn remote_modes_choose_bind_addresses_and_force_a_token() {
        let ts: std::net::IpAddr = "100.101.102.103".parse().unwrap();
        let mut s = SettingsData::default();
        s.remote.enabled = true;
        assert!(s.ensure_remote_token());
        assert_eq!(s.api.auth_token.len(), 43);
        assert!(!s.ensure_remote_token());

        // Local network: all interfaces, server on even if the API toggle is off.
        let c = s.api_config_with(Some(ts));
        assert!(c.enabled);
        assert_eq!(c.bind_hosts(), vec!["0.0.0.0"]);
        assert!(c.api_key.is_some());

        // Tailscale only: loopback + the Tailscale IP.
        s.remote.lan = false;
        let c = s.api_config_with(Some(ts));
        assert_eq!(c.bind_hosts(), vec!["127.0.0.1", "100.101.102.103"]);
        assert!(!c.is_loopback());
        // ...and loopback only while Tailscale is down.
        assert_eq!(s.api_config_with(None).bind_hosts(), vec!["127.0.0.1"]);

        // A non-loopback API host is not reused in Tailscale-only mode.
        s.api.api_host = "0.0.0.0".into();
        assert_eq!(
            s.api_config_with(Some(ts)).bind_hosts(),
            vec!["127.0.0.1", "100.101.102.103"]
        );

        // Remote access off: back to the API settings.
        s.remote.enabled = false;
        let c = s.api_config_with(Some(ts));
        assert!(!c.enabled);
        assert_eq!(c.bind_hosts(), vec!["0.0.0.0"]);
    }
}
