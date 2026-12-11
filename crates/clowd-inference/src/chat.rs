//! Chat completion engine.

use crate::model::{ChatTurn, InferenceEngine, SamplingOptions, StopReason};
use clowd_core::{ClowdError, Result};
use futures::Stream;
use serde::{Deserialize, Serialize};
use std::pin::Pin;
use std::sync::Arc;
use tokio::sync::RwLock;

/// A chat message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: Role,
    pub content: String,
}

/// Message role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
}

/// Chat completion request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub messages: Vec<ChatMessage>,
    pub max_tokens: Option<usize>,
    pub temperature: Option<f32>,
    pub top_p: Option<f32>,
    pub stream: bool,
}

impl Default for ChatRequest {
    fn default() -> Self {
        Self {
            messages: Vec::new(),
            max_tokens: Some(2048),
            temperature: None,
            top_p: None,
            stream: false,
        }
    }
}

/// Chat completion response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatResponse {
    pub message: ChatMessage,
    pub tokens_used: usize,
    pub finish_reason: FinishReason,
}

/// Reason for completion finishing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FinishReason {
    Stop,
    Length,
    Error,
}

/// A streamed token.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamToken {
    pub token: String,
    pub done: bool,
}

/// Chat completion engine.
pub struct ChatEngine {
    engine: Arc<RwLock<InferenceEngine>>,
    max_tokens: usize,
}

impl ChatEngine {
    /// Create a new chat engine with a shared inference engine.
    pub fn new(engine: Arc<RwLock<InferenceEngine>>) -> Self {
        Self {
            engine,
            max_tokens: 2048,
        }
    }

    /// Create a new chat engine with a fresh inference engine.
    pub fn new_standalone() -> Self {
        Self {
            engine: Arc::new(RwLock::new(InferenceEngine::new())),
            max_tokens: 2048,
        }
    }

    /// Set maximum tokens for generation.
    pub fn with_max_tokens(mut self, max_tokens: usize) -> Self {
        self.max_tokens = max_tokens;
        self
    }

    /// Get the underlying inference engine.
    pub fn engine(&self) -> &Arc<RwLock<InferenceEngine>> {
        &self.engine
    }

    /// Generate a chat completion (non-streaming) with the model's chat template.
    pub async fn complete(&self, request: ChatRequest) -> Result<ChatResponse> {
        if request.messages.is_empty() {
            return Err(ClowdError::inference("No messages provided"));
        }

        let engine = self.engine.read().await;
        if !engine.is_loaded().await {
            return Err(ClowdError::inference(
                "No model loaded. Please load a model first.",
            ));
        }

        let defaults = SamplingOptions::default();
        let options = SamplingOptions {
            max_tokens: request.max_tokens.unwrap_or(self.max_tokens),
            temperature: request.temperature.unwrap_or(defaults.temperature),
            top_p: request.top_p.unwrap_or(defaults.top_p),
            ..defaults
        };
        let output = engine.chat(to_turns(&request.messages), options).await?;
        let (tokens_used, finish_reason) = match &output.stats {
            Some(s) => (
                s.completion_tokens,
                if s.stop_reason == StopReason::Length {
                    FinishReason::Length
                } else {
                    FinishReason::Stop
                },
            ),
            None => (0, FinishReason::Stop),
        };

        Ok(ChatResponse {
            message: ChatMessage {
                role: Role::Assistant,
                content: output.text,
            },
            tokens_used,
            finish_reason,
        })
    }

    /// Generate a streaming chat completion.
    pub async fn complete_stream(
        &self,
        request: ChatRequest,
    ) -> Result<Pin<Box<dyn Stream<Item = Result<StreamToken>> + Send>>> {
        if request.messages.is_empty() {
            return Err(ClowdError::inference("No messages provided"));
        }
        let defaults = SamplingOptions::default();
        let options = SamplingOptions {
            max_tokens: request.max_tokens.unwrap_or(self.max_tokens),
            temperature: request.temperature.unwrap_or(defaults.temperature),
            top_p: request.top_p.unwrap_or(defaults.top_p),
            ..defaults
        };
        let rx = self
            .engine
            .read()
            .await
            .chat_stream(to_turns(&request.messages), options)
            .await?;
        let stream = futures::stream::unfold(rx, |mut rx| async move {
            let tok = rx.recv().await?;
            let item = if tok.is_done && tok.stats.is_none() && tok.text.starts_with("Error") {
                Err(ClowdError::inference(tok.text))
            } else {
                Ok(StreamToken {
                    token: tok.text,
                    done: tok.is_done,
                })
            };
            Some((item, rx))
        });
        Ok(Box::pin(stream))
    }

    /// Render messages with the loaded model's chat template.
    pub async fn format_prompt(&self, messages: &[ChatMessage]) -> Result<String> {
        self.engine
            .read()
            .await
            .render_chat_prompt(&to_turns(messages))
            .await
    }
}

fn to_turns(messages: &[ChatMessage]) -> Vec<ChatTurn> {
    messages
        .iter()
        .map(|m| {
            let role = match m.role {
                Role::System => "system",
                Role::User => "user",
                Role::Assistant => "assistant",
            };
            ChatTurn::new(role, m.content.clone())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_to_turns() {
        let messages = vec![
            ChatMessage {
                role: Role::System,
                content: "You are a helpful assistant.".to_string(),
            },
            ChatMessage {
                role: Role::User,
                content: "Hello!".to_string(),
            },
        ];
        let turns = to_turns(&messages);
        assert_eq!(turns[0], ChatTurn::system("You are a helpful assistant."));
        assert_eq!(turns[1], ChatTurn::user("Hello!"));
    }

    #[tokio::test]
    async fn test_complete_without_model_fails() {
        let engine = ChatEngine::new_standalone();
        let request = ChatRequest {
            messages: vec![ChatMessage {
                role: Role::User,
                content: "hi".into(),
            }],
            ..Default::default()
        };
        assert!(engine.complete(request).await.is_err());
    }
}
