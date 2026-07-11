//! `InferenceProvider` impl backed by `AppState`.

use std::collections::BTreeSet;
use std::sync::Arc;

use async_trait::async_trait;
use clowd_api::{GenerationStream, InferenceProvider, ProviderError, ProviderResult};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tokio_stream::StreamExt;

use crate::state::AppState;

/// Wraps `AppState` so it can be plugged into the HTTP API server.
pub struct AppStateProvider {
    state: Arc<AppState>,
}

impl AppStateProvider {
    pub fn new(state: Arc<AppState>) -> Self {
        Self { state }
    }
}

#[async_trait]
impl InferenceProvider for AppStateProvider {
    async fn loaded_model(&self) -> Option<String> {
        self.state.loaded_model_name.read().await.clone()
    }

    async fn is_chat_ready(&self) -> bool {
        *self.state.model_loaded.read().await
    }

    async fn is_embedding_ready(&self) -> bool {
        self.state.embedding_engine.read().await.is_initialized()
    }

    async fn list_models(&self) -> Vec<String> {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut out: Vec<String> = Vec::new();

        if let Some(loaded) = self.state.loaded_model_name.read().await.clone() {
            if seen.insert(loaded.clone()) {
                out.push(loaded);
            }
        }
        if seen.insert("clowd".to_string()) {
            out.push("clowd".into());
        }
        if let Ok(entries) = std::fs::read_dir(&self.state.models_dir) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    if name.ends_with(".gguf") {
                        let id = name.trim_end_matches(".gguf").to_string();
                        if seen.insert(id.clone()) {
                            out.push(id);
                        }
                    }
                }
            }
        }
        out
    }

    async fn generate(&self, prompt: &str, max_tokens: usize) -> ProviderResult<String> {
        let engine = self.state.engine.read().await;
        engine
            .generate(prompt, max_tokens)
            .await
            .map_err(|e| ProviderError::inference(e.to_string()))
    }

    async fn generate_streaming(
        &self,
        prompt: &str,
        max_tokens: usize,
    ) -> ProviderResult<GenerationStream> {
        let engine = self.state.engine.read().await;
        let inner = engine
            .generate_chat_streaming(prompt, max_tokens)
            .await
            .map_err(|e| ProviderError::inference(e.to_string()))?;

        // Adapt mullama's ChatToken receiver into a plain String stream by
        // ignoring the is_done sentinel and stopping at end-of-channel.
        let (tx, rx) = mpsc::channel::<String>(32);
        tokio::spawn(async move {
            let mut stream = ReceiverStream::new(inner);
            while let Some(tok) = stream.next().await {
                if tok.is_done {
                    break;
                }
                if tx.send(tok.text).await.is_err() {
                    break;
                }
            }
        });
        Ok(rx)
    }

    async fn embed(&self, text: &str) -> ProviderResult<Vec<f32>> {
        let engine = self.state.embedding_engine.read().await;
        engine
            .embed(text)
            .await
            .map_err(|e| ProviderError::embedding(e.to_string()))
    }
}
