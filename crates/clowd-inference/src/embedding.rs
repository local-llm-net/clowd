//! Embedding generation engine.

use clowd_core::{ClowdError, Result};
use tracing::info;

/// Embedding generation engine.
pub struct EmbeddingEngine {
    /// Dimension of the embeddings.
    dimension: usize,
    /// Whether the engine is initialized.
    initialized: bool,
}

impl EmbeddingEngine {
    /// Create a new embedding engine with the given dimension.
    pub fn new(dimension: usize) -> Self {
        Self {
            dimension,
            initialized: false,
        }
    }

    /// Initialize the embedding engine with a model.
    pub async fn init(&mut self, _model_path: &str) -> Result<()> {
        // TODO: Integrate with mullama for embeddings
        info!("Embedding engine initialized with dimension {}", self.dimension);
        self.initialized = true;
        Ok(())
    }

    /// Generate an embedding for the given text.
    pub async fn embed(&self, text: &str) -> Result<Vec<f32>> {
        if !self.initialized {
            return Err(ClowdError::inference("Embedding engine not initialized"));
        }

        if text.is_empty() {
            return Err(ClowdError::inference("Cannot embed empty text"));
        }

        // TODO: Integrate with mullama
        // For now, return a placeholder embedding
        let embedding = vec![0.0f32; self.dimension];

        Ok(embedding)
    }

    /// Generate embeddings for multiple texts.
    pub async fn embed_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        if !self.initialized {
            return Err(ClowdError::inference("Embedding engine not initialized"));
        }

        let mut embeddings = Vec::with_capacity(texts.len());
        for text in texts {
            embeddings.push(self.embed(text).await?);
        }

        Ok(embeddings)
    }

    /// Get the embedding dimension.
    pub fn dimension(&self) -> usize {
        self.dimension
    }

    /// Check if the engine is initialized.
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }
}

impl Default for EmbeddingEngine {
    fn default() -> Self {
        // Default to 384 dimensions (common for small embedding models)
        Self::new(384)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_embedding_engine() {
        let mut engine = EmbeddingEngine::new(128);
        engine.init("test-model").await.unwrap();

        let embedding = engine.embed("Hello, world!").await.unwrap();
        assert_eq!(embedding.len(), 128);
    }
}
