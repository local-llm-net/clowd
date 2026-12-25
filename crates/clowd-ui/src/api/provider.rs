//! `InferenceProvider` impl backed by `AppState`.

use std::collections::BTreeSet;
use std::sync::Arc;

use async_trait::async_trait;
use clowd_api::{
    FinishReason, GenerationParams, GenerationStream, InferenceProvider, Message, ProviderError,
    ProviderResult, StreamItem, Usage,
};
use clowd_inference::{ChatToken, ChatTurn, SamplingOptions, StopReason};
use tokio::sync::mpsc;

use crate::state::AppState;

/// Wraps `AppState` so it can be plugged into the HTTP API server.
pub struct AppStateProvider {
    state: Arc<AppState>,
}

impl AppStateProvider {
    pub fn new(state: Arc<AppState>) -> Self {
        Self { state }
    }

    /// The user's sampling settings, overridden by whatever the request set.
    async fn sampling(&self, p: &GenerationParams) -> SamplingOptions {
        let mut o = self.state.settings.read().await.sampling_options();
        if let Some(v) = p.max_tokens {
            o.max_tokens = v.max(1) as usize;
        }
        if let Some(v) = p.temperature {
            o.temperature = v.max(0.0);
        }
        if let Some(v) = p.top_p {
            o.top_p = v.clamp(0.0, 1.0);
        }
        if let Some(v) = p.top_k {
            o.top_k = v.max(0);
        }
        if let Some(v) = p.min_p {
            o.min_p = v.clamp(0.0, 1.0);
        }
        if let Some(v) = p.repeat_penalty {
            o.repeat_penalty = v;
        }
        if let Some(v) = p.presence_penalty {
            o.presence_penalty = v;
        }
        if let Some(v) = p.frequency_penalty {
            o.frequency_penalty = v;
        }
        o.seed = p.seed;
        o.stop = p.stop.clone();
        o
    }
}

/// Engine tokens -> API stream items.
fn adapt(mut inner: mpsc::Receiver<ChatToken>) -> GenerationStream {
    let (tx, rx) = mpsc::channel::<StreamItem>(64);
    tokio::spawn(async move {
        while let Some(tok) = inner.recv().await {
            let item = if tok.is_done {
                match tok.stats {
                    Some(stats) => StreamItem::Done(Usage {
                        prompt_tokens: stats.prompt_tokens as u32,
                        completion_tokens: stats.completion_tokens as u32,
                        finish_reason: if stats.stop_reason == StopReason::Length {
                            FinishReason::Length
                        } else {
                            FinishReason::Stop
                        },
                    }),
                    None => StreamItem::Error(tok.text),
                }
            } else {
                StreamItem::Token(tok.text)
            };
            let last = !matches!(item, StreamItem::Token(_));
            if tx.send(item).await.is_err() || last {
                break;
            }
        }
    });
    rx
}

#[async_trait]
impl InferenceProvider for AppStateProvider {
    #[cfg(windows)]
    async fn companion_enabled(&self) -> bool {
        let settings = self.state.settings.read().await;
        settings.remote.enabled && !settings.api.auth_token.trim().is_empty()
    }

    #[cfg(windows)]
    async fn companion(
        &self,
        action: String,
        value: String,
        image: Option<Vec<u8>>,
    ) -> ProviderResult<String> {
        super::companion::run(&self.state, action, value, image)
            .await
            .map_err(ProviderError::InvalidRequest)
    }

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
                    if name.ends_with(".gguf") && !name.to_ascii_lowercase().contains("mmproj") {
                        let id = name.trim_end_matches(".gguf").to_string();
                        if seen.insert(id.clone()) {
                            out.push(id);
                        }
                    }
                }
            }
        }
        // Models pulled from the Ollama registry (mullama's cache).
        if let Ok(client) = mullama::daemon::OllamaClient::new() {
            for m in client.list_cached() {
                let id = if m.name.contains(':') {
                    m.name.clone()
                } else {
                    format!("{}:{}", m.name, m.tag)
                };
                if m.gguf_path.exists() && seen.insert(id.clone()) {
                    out.push(id);
                }
            }
        }
        out
    }

    async fn chat(
        &self,
        messages: Vec<Message>,
        params: GenerationParams,
    ) -> ProviderResult<GenerationStream> {
        if messages.is_empty() {
            return Err(ProviderError::InvalidRequest(
                "messages must not be empty".into(),
            ));
        }
        let options = self.sampling(&params).await;
        let turns = messages
            .into_iter()
            .map(|m| ChatTurn::new(m.role, m.content))
            .collect();
        let engine = self.state.engine.read().await;
        #[cfg(windows)]
        if let Some(required) = params.required_model {
            if self.state.loaded_model_name.read().await.as_ref() != Some(&required) {
                return Err(ProviderError::InvalidRequest(
                    "The desktop model changed. Pick the model again or select clowd.".into(),
                ));
            }
        }
        let rx = engine
            .chat_stream(turns, options)
            .await
            .map_err(|e| ProviderError::inference(e.to_string()))?;
        Ok(adapt(rx))
    }

    async fn complete(
        &self,
        prompt: String,
        params: GenerationParams,
    ) -> ProviderResult<GenerationStream> {
        let options = self.sampling(&params).await;
        let engine = self.state.engine.read().await;
        let rx = engine
            .complete_stream(&prompt, options)
            .await
            .map_err(|e| ProviderError::inference(e.to_string()))?;
        Ok(adapt(rx))
    }

    async fn embed(&self, text: &str) -> ProviderResult<Vec<f32>> {
        let engine = self.state.embedding_engine.read().await;
        engine
            .embed(text)
            .await
            .map_err(|e| ProviderError::embedding(e.to_string()))
    }
}
