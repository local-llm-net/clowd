//! Model loading and management using mullama.

use clowd_core::{
    calculate_compatibility, detect_system_info, ClowdError, CompatibilityTier, Result, SystemInfo,
};
use mullama::async_support::AsyncModel;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, warn};

/// A loaded model with its metadata.
pub struct LoadedModel {
    /// The mullama async model.
    pub inner: AsyncModel,
    /// Path to the model file.
    pub path: String,
    /// Model name (derived from filename).
    pub name: String,
}

/// Inference engine for model management and execution.
pub struct InferenceEngine {
    /// Currently loaded model.
    model: Arc<RwLock<Option<LoadedModel>>>,
    /// Context size for the loaded model.
    context_size: u32,
    /// System information for resource management.
    system_info: SystemInfo,
}

impl InferenceEngine {
    /// Create a new inference engine with auto-detected system info.
    pub fn new() -> Self {
        Self {
            model: Arc::new(RwLock::new(None)),
            context_size: 4096,
            system_info: detect_system_info(),
        }
    }

    /// Set context size for model loading.
    pub fn with_context_size(mut self, size: u32) -> Self {
        self.context_size = size;
        self
    }

    /// Override system information.
    pub fn with_system_info(mut self, info: SystemInfo) -> Self {
        self.system_info = info;
        self
    }

    /// Get the detected system information.
    pub fn system_info(&self) -> &SystemInfo {
        &self.system_info
    }

    /// Load a model from the given path.
    pub async fn load_model(&self, path: impl AsRef<Path>) -> Result<()> {
        let path_ref = path.as_ref();
        let path_str = path_ref.to_string_lossy().to_string();

        // Check if file exists
        if !path_ref.exists() {
            return Err(ClowdError::inference(format!(
                "Model file not found: {}",
                path_str
            )));
        }

        // Get model size for compatibility check
        let model_size = std::fs::metadata(path_ref)
            .map(|m| m.len())
            .unwrap_or(0);

        // Estimate RAM requirement (model size + overhead)
        let ram_required = model_size + (model_size / 4); // ~25% overhead

        let tier = calculate_compatibility(ram_required, None, &self.system_info);

        match tier {
            CompatibilityTier::WontFit => {
                return Err(ClowdError::InsufficientResources(
                    "Model is too large for available memory".to_string(),
                ));
            }
            CompatibilityTier::MayBeSlow => {
                warn!("Model may run slowly on this hardware");
            }
            CompatibilityTier::RunsWell => {
                info!("Model should run well on this hardware");
            }
        }

        info!("Loading model: {}", path_str);

        // Load the model with mullama
        let async_model = AsyncModel::load(path_str.clone())
            .await
            .map_err(|e| ClowdError::inference(format!("Failed to load model: {}", e)))?;

        // Extract model name from path
        let name = path_ref
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();

        let loaded = LoadedModel {
            inner: async_model,
            path: path_str.clone(),
            name,
        };

        // Store the loaded model
        let mut model_guard = self.model.write().await;
        *model_guard = Some(loaded);

        info!("Model loaded successfully: {}", path_str);
        Ok(())
    }

    /// Check if a model is currently loaded.
    pub async fn is_loaded(&self) -> bool {
        self.model.read().await.is_some()
    }

    /// Get the path of the currently loaded model.
    pub async fn loaded_model_path(&self) -> Option<String> {
        self.model.read().await.as_ref().map(|m| m.path.clone())
    }

    /// Get the name of the currently loaded model.
    pub async fn loaded_model_name(&self) -> Option<String> {
        self.model.read().await.as_ref().map(|m| m.name.clone())
    }

    /// Generate text from a prompt (raw, no chat template).
    pub async fn generate(&self, prompt: &str, max_tokens: usize) -> Result<String> {
        let model_guard = self.model.read().await;
        let model = model_guard
            .as_ref()
            .ok_or_else(|| ClowdError::inference("No model loaded"))?;

        info!("Generating {} tokens from prompt", max_tokens);

        let result = model
            .inner
            .generate_async(prompt, max_tokens)
            .await
            .map_err(|e| ClowdError::inference(format!("Generation failed: {}", e)))?;

        Ok(result)
    }

    /// Generate a chat response with proper chat template formatting.
    pub async fn generate_chat(&self, user_message: &str, max_tokens: usize) -> Result<String> {
        let model_guard = self.model.read().await;
        let loaded = model_guard
            .as_ref()
            .ok_or_else(|| ClowdError::inference("No model loaded"))?;

        // Format with chat template (same as daemon's build_chat_prompt)
        let messages = vec![("user", user_message)];
        let model = loaded.inner.model();

        let formatted_prompt = match model.apply_chat_template(None, &messages, true) {
            Ok(formatted) => formatted,
            Err(e) => {
                warn!("Chat template failed: {}. Using fallback format.", e);
                format!("User: {}\n\nAssistant:", user_message)
            }
        };

        info!(
            "Generating {} tokens from chat (template applied, {} chars)",
            max_tokens,
            formatted_prompt.len()
        );

        // Use the existing generate_async with the formatted prompt
        let result = loaded
            .inner
            .generate_async(&formatted_prompt, max_tokens)
            .await
            .map_err(|e| ClowdError::inference(format!("Generation failed: {}", e)))?;

        Ok(result)
    }

    /// Unload the current model.
    pub async fn unload(&self) {
        let mut model_guard = self.model.write().await;
        if model_guard.is_some() {
            *model_guard = None;
            info!("Model unloaded");
        }
    }

    /// Get the context size.
    pub fn context_size(&self) -> u32 {
        self.context_size
    }

    /// Get a clone of the model Arc for shared access.
    pub fn model_handle(&self) -> Arc<RwLock<Option<LoadedModel>>> {
        self.model.clone()
    }
}

impl Default for InferenceEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_engine_creation() {
        let engine = InferenceEngine::new();
        assert!(engine.system_info().ram_bytes > 0);
    }

    #[test]
    fn test_system_info() {
        let engine = InferenceEngine::new();
        let info = engine.system_info();
        assert!(info.ram_bytes > 0);
        assert!(info.cpu_cores > 0);
    }

    #[tokio::test]
    async fn test_no_model_loaded() {
        let engine = InferenceEngine::new();
        assert!(!engine.is_loaded().await);
        assert!(engine.loaded_model_path().await.is_none());
    }
}
