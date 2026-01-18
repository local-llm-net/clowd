//! Embedding generation engine.
//!
//! Provides text-to-embedding generation using mullama's embedding capabilities.

use clowd_core::{ClowdError, Result};
use mullama::embedding::{EmbeddingConfig, EmbeddingGenerator, PoolingStrategy};
use mullama::Model;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{debug, info};

/// Embedding generation engine.
///
/// Wraps mullama's EmbeddingGenerator to provide async embedding generation
/// for use in the retrieval pipeline.
pub struct EmbeddingEngine {
    /// Dimension of the embeddings.
    dimension: usize,
    /// Whether the engine is initialized.
    initialized: bool,
    /// The underlying model.
    model: Option<Arc<Model>>,
    /// The embedding generator (wrapped in Mutex for interior mutability).
    generator: Option<Mutex<EmbeddingGenerator>>,
}

impl EmbeddingEngine {
    /// Create a new embedding engine with the given dimension.
    ///
    /// The dimension is used as a default until a model is loaded,
    /// at which point it will be updated to match the model's embedding dimension.
    pub fn new(dimension: usize) -> Self {
        Self {
            dimension,
            initialized: false,
            model: None,
            generator: None,
        }
    }

    /// Initialize the embedding engine with a model.
    ///
    /// # Arguments
    /// * `model_path` - Path to the GGUF model file
    ///
    /// # Example
    /// ```rust,no_run
    /// use clowd_inference::EmbeddingEngine;
    ///
    /// # async fn example() -> clowd_core::Result<()> {
    /// let mut engine = EmbeddingEngine::new(384);
    /// engine.init("/path/to/embedding-model.gguf").await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn init(&mut self, model_path: &str) -> Result<()> {
        info!("Loading embedding model from: {}", model_path);

        // Load the model
        let model = Model::load(model_path)
            .map_err(|e| ClowdError::inference(format!("Failed to load embedding model: {}", e)))?;

        let model = Arc::new(model);

        // Configure embedding generation
        let config = EmbeddingConfig {
            pooling: PoolingStrategy::Native, // Use model's default pooling
            normalize: true,                  // Normalize to unit length for cosine similarity
            batch_size: 32,
        };

        // Create the generator
        let generator = EmbeddingGenerator::new(model.clone(), config)
            .map_err(|e| ClowdError::inference(format!("Failed to create embedding generator: {}", e)))?;

        // Update dimension from the actual model
        self.dimension = generator.embedding_dim();
        self.model = Some(model);
        self.generator = Some(Mutex::new(generator));
        self.initialized = true;

        info!(
            "Embedding engine initialized with dimension {}",
            self.dimension
        );
        Ok(())
    }

    /// Initialize the embedding engine with an already-loaded model.
    ///
    /// This is useful when sharing a model between inference and embedding.
    pub async fn init_with_model(&mut self, model: Arc<Model>) -> Result<()> {
        info!("Initializing embedding engine with existing model");

        let config = EmbeddingConfig {
            pooling: PoolingStrategy::Native,
            normalize: true,
            batch_size: 32,
        };

        let generator = EmbeddingGenerator::new(model.clone(), config)
            .map_err(|e| ClowdError::inference(format!("Failed to create embedding generator: {}", e)))?;

        self.dimension = generator.embedding_dim();
        self.model = Some(model);
        self.generator = Some(Mutex::new(generator));
        self.initialized = true;

        info!(
            "Embedding engine initialized with dimension {}",
            self.dimension
        );
        Ok(())
    }

    /// Generate an embedding for the given text.
    ///
    /// # Arguments
    /// * `text` - The text to embed
    ///
    /// # Returns
    /// A normalized embedding vector of `dimension()` floats.
    pub async fn embed(&self, text: &str) -> Result<Vec<f32>> {
        if !self.initialized {
            return Err(ClowdError::inference("Embedding engine not initialized"));
        }

        if text.is_empty() {
            return Err(ClowdError::inference("Cannot embed empty text"));
        }

        let generator = self
            .generator
            .as_ref()
            .ok_or_else(|| ClowdError::inference("Generator not available"))?;

        let text_owned = text.to_string();

        // Lock the generator and run embedding in a blocking context
        // (mullama's embedding is sync, so we use spawn_blocking)
        let mut gen = generator.lock().await;

        debug!("Generating embedding for text ({} chars)", text_owned.len());

        // EmbeddingGenerator::embed_text takes &mut self, so we need to move it
        let embedding = tokio::task::block_in_place(|| gen.embed_text(&text_owned))
            .map_err(|e| ClowdError::inference(format!("Embedding failed: {}", e)))?;

        debug!("Generated embedding with {} dimensions", embedding.len());

        Ok(embedding)
    }

    /// Generate embeddings for multiple texts.
    ///
    /// This is more efficient than calling `embed()` multiple times
    /// as it batches the operations.
    ///
    /// # Arguments
    /// * `texts` - The texts to embed
    ///
    /// # Returns
    /// A vector of normalized embedding vectors.
    pub async fn embed_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        if !self.initialized {
            return Err(ClowdError::inference("Embedding engine not initialized"));
        }

        if texts.is_empty() {
            return Ok(Vec::new());
        }

        let generator = self
            .generator
            .as_ref()
            .ok_or_else(|| ClowdError::inference("Generator not available"))?;

        let texts_owned: Vec<String> = texts.iter().map(|s| s.to_string()).collect();
        let mut gen = generator.lock().await;

        debug!("Generating batch embeddings for {} texts", texts_owned.len());

        // Convert owned strings to string slices for mullama API
        let embeddings = tokio::task::block_in_place(|| {
            let text_refs: Vec<&str> = texts_owned.iter().map(|s| s.as_str()).collect();
            gen.embed_batch(&text_refs)
        })
        .map_err(|e| ClowdError::inference(format!("Batch embedding failed: {}", e)))?;

        debug!("Generated {} embeddings", embeddings.len());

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

    /// Get the underlying model, if loaded.
    pub fn model(&self) -> Option<&Arc<Model>> {
        self.model.as_ref()
    }
}

impl Default for EmbeddingEngine {
    fn default() -> Self {
        // Default to 384 dimensions (common for small embedding models like all-MiniLM-L6)
        Self::new(384)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_embedding_engine_uninitialized() {
        let engine = EmbeddingEngine::new(128);
        assert!(!engine.is_initialized());
        assert_eq!(engine.dimension(), 128);

        // Should fail when not initialized
        let result = engine.embed("Hello").await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_embedding_engine_empty_text() {
        let mut engine = EmbeddingEngine::new(128);
        // Fake initialization for testing
        engine.initialized = true;

        let result = engine.embed("").await;
        assert!(result.is_err());
    }

    // Integration test - requires actual model file
    #[tokio::test]
    #[ignore] // Run with: cargo test --ignored
    async fn test_embedding_with_model() {
        let mut engine = EmbeddingEngine::new(384);

        // This test requires an actual embedding model
        // Example: nomic-embed-text-v1.5.Q4_K_M.gguf
        let model_path = std::env::var("TEST_EMBEDDING_MODEL")
            .unwrap_or_else(|_| "/path/to/embedding-model.gguf".to_string());

        if std::path::Path::new(&model_path).exists() {
            engine.init(&model_path).await.unwrap();
            assert!(engine.is_initialized());

            let embedding = engine.embed("Hello, world!").await.unwrap();
            assert_eq!(embedding.len(), engine.dimension());

            // Verify normalized (magnitude ≈ 1.0)
            let magnitude: f32 = embedding.iter().map(|x| x * x).sum::<f32>().sqrt();
            assert!(
                (magnitude - 1.0).abs() < 0.01,
                "Embedding should be normalized, got magnitude {}",
                magnitude
            );
        }
    }

    #[tokio::test]
    #[ignore]
    async fn test_batch_embedding() {
        let mut engine = EmbeddingEngine::new(384);

        let model_path = std::env::var("TEST_EMBEDDING_MODEL")
            .unwrap_or_else(|_| "/path/to/embedding-model.gguf".to_string());

        if std::path::Path::new(&model_path).exists() {
            engine.init(&model_path).await.unwrap();

            let texts = &["First text", "Second text", "Third text"];
            let embeddings = engine.embed_batch(texts).await.unwrap();

            assert_eq!(embeddings.len(), 3);
            for emb in &embeddings {
                assert_eq!(emb.len(), engine.dimension());
            }
        }
    }
}
