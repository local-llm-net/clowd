//! Chat completion engine.

use crate::model::InferenceEngine;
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
            temperature: Some(0.7),
            top_p: Some(0.9),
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

    /// Generate a chat completion (non-streaming).
    pub async fn complete(&self, request: ChatRequest) -> Result<ChatResponse> {
        if request.messages.is_empty() {
            return Err(ClowdError::inference("No messages provided"));
        }

        let engine = self.engine.read().await;

        // Check if model is loaded
        if !engine.is_loaded().await {
            return Err(ClowdError::inference(
                "No model loaded. Please load a model first.",
            ));
        }

        // Format messages into a prompt
        let prompt = self.format_prompt(&request.messages);
        let max_tokens = request.max_tokens.unwrap_or(self.max_tokens);

        // Generate response
        let generated = engine.generate(&prompt, max_tokens).await?;

        Ok(ChatResponse {
            message: ChatMessage {
                role: Role::Assistant,
                content: generated,
            },
            tokens_used: max_tokens,
            finish_reason: FinishReason::Stop,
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

        // For now, return an empty stream until we implement streaming
        // This will be enhanced once mullama's streaming feature is integrated
        let stream = futures::stream::empty();
        Ok(Box::pin(stream))
    }

    /// Format messages into a prompt string for the model.
    pub fn format_prompt(&self, messages: &[ChatMessage]) -> String {
        let mut prompt = String::new();

        for message in messages {
            match message.role {
                Role::System => {
                    prompt.push_str("<|system|>\n");
                    prompt.push_str(&message.content);
                    prompt.push_str("\n<|end|>\n");
                }
                Role::User => {
                    prompt.push_str("<|user|>\n");
                    prompt.push_str(&message.content);
                    prompt.push_str("\n<|end|>\n");
                }
                Role::Assistant => {
                    prompt.push_str("<|assistant|>\n");
                    prompt.push_str(&message.content);
                    prompt.push_str("\n<|end|>\n");
                }
            }
        }

        prompt.push_str("<|assistant|>\n");
        prompt
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_prompt() {
        let engine = ChatEngine::new_standalone();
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

        let prompt = engine.format_prompt(&messages);
        assert!(prompt.contains("You are a helpful assistant."));
        assert!(prompt.contains("Hello!"));
    }
}
