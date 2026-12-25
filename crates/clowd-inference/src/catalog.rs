//! Model catalog for HuggingFace integration.

use clowd_core::{clowd_home, ClowdError, CompatibilityTier, ModelType, Result, SystemInfo};
use mullama::hf::{DownloadProgress as HFDownloadProgress, GGUFFile, HFClient};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;
use tracing::info;

/// Information about an available model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    /// Unique identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// HuggingFace repository (e.g., "TheBloke/Llama-2-7B-GGUF").
    pub hf_repo: String,
    /// Model file name within the repo.
    pub hf_file: String,
    /// Model type.
    pub model_type: ModelType,
    /// Size in bytes.
    pub size_bytes: u64,
    /// RAM required for inference.
    pub ram_required: u64,
    /// Available quantizations.
    pub quantizations: Vec<String>,
    /// Tags for categorization.
    pub tags: Vec<String>,
    /// Description.
    pub description: Option<String>,
}

/// An installed model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledModel {
    /// Model information.
    pub info: ModelInfo,
    /// Local file path.
    pub local_path: String,
    /// Selected quantization.
    pub quantization: String,
    /// Compatibility tier for this system.
    pub compatibility: CompatibilityTier,
}

/// Model download progress.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub model_id: String,
    pub bytes_downloaded: u64,
    pub total_bytes: u64,
    pub percentage: f32,
}

/// Model catalog for browsing and downloading models.
pub struct ModelCatalog {
    /// Available models from HuggingFace.
    available: Vec<ModelInfo>,
    /// Locally installed models.
    installed: Vec<InstalledModel>,
    /// System information for compatibility checking.
    system_info: Option<SystemInfo>,
    /// HuggingFace client.
    hf_client: HFClient,
    /// Models directory.
    models_dir: PathBuf,
}

impl ModelCatalog {
    /// Create a new model catalog with a models directory.
    pub fn new(models_dir: impl AsRef<Path>) -> Self {
        let models_dir = models_dir.as_ref().to_path_buf();
        Self {
            available: Vec::new(),
            installed: Vec::new(),
            system_info: None,
            hf_client: HFClient::with_download_dir(&models_dir).with_token_from_env(),
            models_dir,
        }
    }

    /// Set system information for compatibility calculation.
    pub fn with_system_info(mut self, info: SystemInfo) -> Self {
        self.system_info = Some(info);
        self
    }

    /// Get the models directory.
    pub fn models_dir(&self) -> &Path {
        &self.models_dir
    }

    /// Refresh the available models list from HuggingFace.
    pub async fn refresh_available(&mut self) -> Result<()> {
        // TODO: Integrate with mullama's HuggingFace API
        // For now, add some example models
        self.available = vec![
            ModelInfo {
                id: "llama-3.2-3b".to_string(),
                name: "Llama 3.2 3B".to_string(),
                hf_repo: "meta-llama/Llama-3.2-3B-Instruct-GGUF".to_string(),
                hf_file: "Llama-3.2-3B-Instruct-Q4_K_M.gguf".to_string(),
                model_type: ModelType::Chat,
                size_bytes: 2 * 1024 * 1024 * 1024,
                ram_required: 4 * 1024 * 1024 * 1024,
                quantizations: vec!["Q4_K_M".to_string(), "Q5_K_M".to_string()],
                tags: vec!["chat".to_string(), "fast".to_string()],
                description: Some("Compact and efficient chat model".to_string()),
            },
            ModelInfo {
                id: "potion-base-8M".to_string(),
                name: "Potion Base 8M".to_string(),
                hf_repo: "minishlab/potion-base-8M".to_string(),
                hf_file: "model.safetensors".to_string(),
                model_type: ModelType::Embedding,
                size_bytes: 30 * 1024 * 1024,    // ~30 MB
                ram_required: 60 * 1024 * 1024,  // ~60 MB RAM
                quantizations: vec!["f32".to_string()],
                tags: vec![
                    "embedding".to_string(),
                    "static".to_string(),
                    "model2vec".to_string(),
                    "cpu".to_string(),
                    "default".to_string(),
                ],
                description: Some(
                    "Potion (Model2Vec) static embeddings — 256 dims, CPU-only, no llama.cpp. Default embedder."
                        .to_string(),
                ),
            },
            ModelInfo {
                id: "whisper-small".to_string(),
                name: "Whisper Small".to_string(),
                hf_repo: "ggerganov/whisper.cpp".to_string(),
                hf_file: "ggml-small.bin".to_string(),
                model_type: ModelType::Audio,
                size_bytes: 466 * 1024 * 1024,
                ram_required: 1024 * 1024 * 1024,
                quantizations: vec!["default".to_string()],
                tags: vec!["audio".to_string(), "transcription".to_string()],
                description: Some("Balanced speech-to-text model".to_string()),
            },
        ];

        for (size, size_bytes, ram_gib) in [
            (3, 2_147_023_008, 3u64),
            (8, 5_198_911_904, 6),
            (14, 8_239_593_024, 10),
        ] {
            let base = format!("Ministral-3-{size}B-Instruct-2512");
            self.available.push(ModelInfo {
                id: format!("ministral-3-{size}b"),
                name: format!("Ministral 3 {size}B Instruct"),
                hf_repo: format!("mistralai/{base}-GGUF"),
                hf_file: format!("{base}-Q4_K_M.gguf"),
                model_type: ModelType::Chat,
                size_bytes,
                ram_required: ram_gib << 30,
                quantizations: vec!["Q4_K_M".into(), "Q5_K_M".into(), "Q8_0".into()],
                tags: vec!["chat".into(), "mistral".into(), "multilingual".into()],
                description: Some("Image input requires the matching BF16-mmproj GGUF.".into()),
            });
        }
        info!("Loaded {} available models", self.available.len());
        Ok(())
    }

    /// Get all available models.
    pub fn available_models(&self) -> &[ModelInfo] {
        &self.available
    }

    /// Get models filtered by type.
    pub fn models_by_type(&self, model_type: ModelType) -> Vec<&ModelInfo> {
        self.available
            .iter()
            .filter(|m| m.model_type == model_type)
            .collect()
    }

    /// Get installed models.
    pub fn installed_models(&self) -> &[InstalledModel] {
        &self.installed
    }

    /// Get a model by ID.
    pub fn get_model(&self, model_id: &str) -> Option<&ModelInfo> {
        self.available.iter().find(|m| m.id == model_id)
    }

    /// Get the default embedding model.
    pub fn default_embedding_model() -> &'static str {
        "potion-base-8M"
    }

    /// Get the default embedding model dimensions.
    pub fn default_embedding_dimensions() -> usize {
        256
    }

    /// Calculate compatibility tier for a model.
    pub fn calculate_compatibility(&self, model: &ModelInfo) -> CompatibilityTier {
        if let Some(ref system_info) = self.system_info {
            let available_memory = system_info.ram_available_bytes;

            if model.ram_required > available_memory {
                CompatibilityTier::WontFit
            } else if model.ram_required > available_memory / 2 {
                CompatibilityTier::MayBeSlow
            } else {
                CompatibilityTier::RunsWell
            }
        } else {
            // If no system info, assume it runs well
            CompatibilityTier::RunsWell
        }
    }

    /// Download a model from HuggingFace.
    pub async fn download_model(
        &mut self,
        model_id: &str,
        quantization: &str,
        progress_tx: Option<mpsc::Sender<DownloadProgress>>,
    ) -> Result<InstalledModel> {
        let model = self
            .available
            .iter()
            .find(|m| m.id == model_id)
            .ok_or_else(|| ClowdError::ModelNotFound(model_id.to_string()))?
            .clone();

        info!(
            "Downloading model {} ({}) from {}",
            model_id, quantization, model.hf_repo
        );

        // Get the list of GGUF files from the repo
        let gguf_files = self
            .hf_client
            .list_gguf_files(&model.hf_repo)
            .map_err(|e| ClowdError::inference(format!("Failed to list GGUF files: {}", e)))?;

        // Find the file matching the requested quantization
        let mut weights = gguf_files
            .iter()
            .filter(|f| !f.filename.to_ascii_lowercase().contains("mmproj"));
        let gguf_file = weights
            .clone()
            .find(|f| {
                !quantization.is_empty()
                    && f.filename
                        .to_lowercase()
                        .contains(&quantization.to_lowercase())
            })
            .or_else(|| weights.clone().find(|f| f.filename == model.hf_file))
            .or_else(|| weights.next())
            .ok_or_else(|| ClowdError::inference("No GGUF files found in repository"))?;

        info!(
            "Found file: {} ({})",
            gguf_file.filename,
            gguf_file.size_human()
        );

        // Set up progress callback
        let model_id_clone = model_id.to_string();
        let progress_callback: Option<mullama::hf::ProgressCallback> = if let Some(tx) = progress_tx
        {
            Some(Box::new(move |hf_progress: HFDownloadProgress| {
                let progress = DownloadProgress {
                    model_id: model_id_clone.clone(),
                    bytes_downloaded: hf_progress.downloaded,
                    total_bytes: hf_progress.total,
                    percentage: hf_progress.percentage(),
                };
                // Try to send, ignore if receiver dropped
                let _ = tx.blocking_send(progress);
            }))
        } else {
            None
        };

        // Download the file
        let local_path = self
            .hf_client
            .download_gguf(&model.hf_repo, gguf_file, progress_callback)
            .map_err(|e| ClowdError::inference(format!("Download failed: {}", e)))?;

        info!("Downloaded to: {:?}", local_path);

        let compatibility = self.calculate_compatibility(&model);

        let installed = InstalledModel {
            info: model,
            local_path: local_path.to_string_lossy().to_string(),
            quantization: quantization.to_string(),
            compatibility,
        };

        self.installed.push(installed.clone());
        Ok(installed)
    }

    /// List GGUF files available for a model.
    pub fn list_model_files(&self, hf_repo: &str) -> Result<Vec<GGUFFile>> {
        self.hf_client
            .list_gguf_files(hf_repo)
            .map_err(|e| ClowdError::inference(format!("Failed to list files: {}", e)))
    }

    /// Scan the models directory for locally installed models.
    pub fn scan_local_models(&mut self) -> Result<()> {
        let local_models = self
            .hf_client
            .list_local_models()
            .map_err(|e| ClowdError::inference(format!("Failed to scan local models: {}", e)))?;

        info!("Found {} local model files", local_models.len());

        // Update installed list based on what's on disk
        for path in local_models {
            let filename = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("unknown");

            // Check if already tracked
            if !self
                .installed
                .iter()
                .any(|m| m.local_path == path.to_string_lossy())
            {
                // Create a basic entry for untracked local models
                let info = ModelInfo {
                    id: filename.to_string(),
                    name: filename.to_string(),
                    hf_repo: "local".to_string(),
                    hf_file: path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string(),
                    model_type: ModelType::Chat,
                    size_bytes: std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
                    ram_required: std::fs::metadata(&path)
                        .map(|m| m.len() + m.len() / 4)
                        .unwrap_or(0),
                    quantizations: vec![],
                    tags: vec!["local".to_string()],
                    description: Some("Locally installed model".to_string()),
                };

                let compatibility = self.calculate_compatibility(&info);

                self.installed.push(InstalledModel {
                    info,
                    local_path: path.to_string_lossy().to_string(),
                    quantization: "unknown".to_string(),
                    compatibility,
                });
            }
        }

        Ok(())
    }

    /// Delete an installed model.
    pub fn delete_model(&mut self, model_id: &str) -> Result<()> {
        self.installed.retain(|m| m.info.id != model_id);
        info!("Deleted model {}", model_id);
        Ok(())
    }
}

impl Default for ModelCatalog {
    fn default() -> Self {
        let models_dir = clowd_home().join("models");
        Self::new(models_dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_refresh_available() {
        let temp_dir = tempdir().unwrap();
        let mut catalog = ModelCatalog::new(temp_dir.path());
        catalog.refresh_available().await.unwrap();
        assert!(!catalog.available_models().is_empty());
        for size in [3, 8, 14] {
            let model = catalog.get_model(&format!("ministral-3-{size}b")).unwrap();
            assert!(model.hf_file.ends_with("-Q4_K_M.gguf"));
            assert!(model.ram_required > model.size_bytes);
        }
    }

    #[test]
    fn test_models_by_type() {
        let temp_dir = tempdir().unwrap();
        let mut catalog = ModelCatalog::new(temp_dir.path());
        catalog.available = vec![ModelInfo {
            id: "test-chat".to_string(),
            name: "Test Chat".to_string(),
            hf_repo: "test/test".to_string(),
            hf_file: "test.gguf".to_string(),
            model_type: ModelType::Chat,
            size_bytes: 1000,
            ram_required: 2000,
            quantizations: vec![],
            tags: vec![],
            description: None,
        }];

        let chat_models = catalog.models_by_type(ModelType::Chat);
        assert_eq!(chat_models.len(), 1);

        let embedding_models = catalog.models_by_type(ModelType::Embedding);
        assert!(embedding_models.is_empty());
    }
}
