//! Model loading and management using mullama.

use clowd_core::{
    calculate_compatibility, detect_system_info, ClowdError, CompatibilityTier, Result, SystemInfo,
};
use mullama::async_support::AsyncModel;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};
use tracing::{info, warn};

/// Token received during streaming generation.
#[derive(Debug, Clone)]
pub struct ChatToken {
    /// The token text.
    pub text: String,
    /// Whether generation is complete.
    pub is_done: bool,
}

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

        // Offload layers to the GPU only when this mullama build actually
        // supports it (e.g. Metal on Apple Silicon). `supports_gpu_offload()`
        // is false on CPU-only builds, so we stay on CPU there.
        // `default_gpu_layers()` is -1 ("all layers") on macOS and 0 elsewhere,
        // matching mullama's own daemon defaults; -1 is translated to
        // llama.cpp's "all layers" sentinel inside mullama.
        let n_gpu_layers = if mullama::supports_gpu_offload() {
            mullama::default_gpu_layers()
        } else {
            0
        };
        if n_gpu_layers != 0 {
            info!("GPU offload enabled (n_gpu_layers={})", n_gpu_layers);
        }
        let params = mullama::ModelParams {
            n_gpu_layers,
            ..Default::default()
        };

        // Load the model with mullama
        let async_model = AsyncModel::load_with_params(path_str.clone(), params)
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

    /// Generate a chat response with streaming.
    /// Returns a receiver that yields tokens as they're generated.
    pub async fn generate_chat_streaming(
        &self,
        user_message: &str,
        max_tokens: usize,
    ) -> Result<mpsc::Receiver<ChatToken>> {
        let model_guard = self.model.read().await;
        let loaded = model_guard
            .as_ref()
            .ok_or_else(|| ClowdError::inference("No model loaded"))?;

        // Format with chat template
        let messages = vec![("user", user_message)];
        let model = loaded.inner.model();

        let formatted_prompt = match model.apply_chat_template(None, &messages, true) {
            Ok(formatted) => formatted,
            Err(e) => {
                warn!("Chat template failed: {}. Using fallback.", e);
                format!("User: {}\n\nAssistant:", user_message)
            }
        };

        // Get stop sequences from the model's chat template
        let stop_sequences = model.get_chat_stop_sequences();

        info!(
            "Streaming {} tokens from chat (template applied, {} chars, {} stop sequences)",
            max_tokens,
            formatted_prompt.len(),
            stop_sequences.len()
        );

        // Create channel for streaming tokens
        let (tx, rx) = mpsc::channel::<ChatToken>(32);
        let model_arc = model.clone();
        let prompt = formatted_prompt;
        let max_tokens = max_tokens;

        // Spawn blocking task for generation
        tokio::task::spawn_blocking(move || {
            use mullama::{Context, ContextParams, SamplerParams};

            // Create context
            let mut ctx_params = ContextParams::default();
            ctx_params.n_ctx = 2048;
            let mut context = match Context::new(model_arc.clone(), ctx_params) {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.blocking_send(ChatToken {
                        text: format!("Error creating context: {}", e),
                        is_done: true,
                    });
                    return;
                }
            };

            // Clear KV cache
            context.kv_cache_clear();

            // Setup sampler
            let mut sampler_params = SamplerParams::default();
            sampler_params.temperature = 0.7;
            sampler_params.top_p = 0.9;
            sampler_params.top_k = 40;

            let mut sampler = match sampler_params.build_chain(model_arc.clone()) {
                Ok(s) => s,
                Err(e) => {
                    let _ = tx.blocking_send(ChatToken {
                        text: format!("Error creating sampler: {}", e),
                        is_done: true,
                    });
                    return;
                }
            };

            // Tokenize prompt
            let add_bos = model_arc.add_bos_token();
            let tokens = match model_arc.tokenize(&prompt, add_bos, false) {
                Ok(t) => t,
                Err(e) => {
                    let _ = tx.blocking_send(ChatToken {
                        text: format!("Error tokenizing: {}", e),
                        is_done: true,
                    });
                    return;
                }
            };

            // Debug: log token IDs
            tracing::info!("Tokenized prompt ({} tokens): {:?}", tokens.len(), &tokens[..tokens.len().min(20)]);

            // Validate tokens before decode
            let vocab_size = model_arc.n_vocab() as i32;
            for (i, &token) in tokens.iter().enumerate() {
                if token < 0 || token >= vocab_size {
                    tracing::error!("Invalid token at position {}: {} (vocab_size: {})", i, token, vocab_size);
                }
            }

            // Decode prompt
            if let Err(e) = context.decode(&tokens) {
                let _ = tx.blocking_send(ChatToken {
                    text: format!("Error decoding prompt: {}", e),
                    is_done: true,
                });
                return;
            }

            // Track accumulated text for stop sequence detection
            let mut generated = String::new();

            // Generate tokens
            for _ in 0..max_tokens {
                let next_token = sampler.sample(&mut context, -1);

                // Check for end of generation
                if model_arc.vocab_is_eog(next_token) {
                    break;
                }

                // Convert token to text
                if let Ok(text) = model_arc.token_to_str(next_token, 0, false) {
                    generated.push_str(&text);

                    // Check for stop sequences BEFORE sending
                    let mut should_stop = false;
                    for stop in &stop_sequences {
                        if generated.contains(stop) {
                            should_stop = true;
                            break;
                        }
                    }

                    if should_stop {
                        break;
                    }

                    // Send token - if receiver dropped, stop generation
                    if tx
                        .blocking_send(ChatToken {
                            text,
                            is_done: false,
                        })
                        .is_err()
                    {
                        break;
                    }
                }

                // Accept token and decode for next iteration
                sampler.accept(next_token);
                if context.decode_single(next_token).is_err() {
                    break;
                }
            }

            // Send done signal
            let _ = tx.blocking_send(ChatToken {
                text: String::new(),
                is_done: true,
            });
        });

        Ok(rx)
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
