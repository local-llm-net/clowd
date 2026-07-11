//! Embedding generation engine.
//!
//! Provides text-to-embedding generation using the **potion** family of
//! [Model2Vec](https://github.com/MinishLab/model2vec) static embeddings.
//!
//! Unlike transformer embedders, potion models are static: a token → vector
//! lookup table with mean pooling. They run entirely on CPU with no llama.cpp
//! or GPU, load in milliseconds, and are a good fit for Clowd's CPU-first,
//! local-only retrieval pipeline. The model is fetched from the HuggingFace
//! hub on first use and cached by `hf-hub`.

use clowd_core::{ClowdError, Result};
use model2vec_rs::model::StaticModel;
use tracing::info;

/// The default potion model used when none is specified.
pub const DEFAULT_POTION_MODEL: &str = "minishlab/potion-base-8M";

/// Embedding generation engine backed by a potion (Model2Vec) static model.
pub struct EmbeddingEngine {
    /// Dimension of the embeddings (updated to the real value once loaded).
    dimension: usize,
    /// The loaded static model, if any.
    model: Option<StaticModel>,
}

impl EmbeddingEngine {
    /// Create a new, unloaded embedding engine.
    ///
    /// `dimension` is a hint used before a model is loaded; the true dimension
    /// is derived from the model once [`init`](Self::init) succeeds.
    pub fn new(dimension: usize) -> Self {
        Self {
            dimension,
            model: None,
        }
    }

    /// Initialize the engine with a potion model.
    ///
    /// # Arguments
    /// * `model_ref` - Either a HuggingFace repo id (e.g.
    ///   `"minishlab/potion-base-8M"`) or a path to a local model directory.
    ///
    /// Loading is synchronous and performs blocking network/disk I/O on first
    /// run, so it is dispatched to the blocking pool.
    ///
    /// # Example
    /// ```rust,no_run
    /// use clowd_inference::EmbeddingEngine;
    ///
    /// # async fn example() -> clowd_core::Result<()> {
    /// let mut engine = EmbeddingEngine::new(256);
    /// engine.init("minishlab/potion-base-8M").await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn init(&mut self, model_ref: &str) -> Result<()> {
        info!("Loading potion embedding model: {}", model_ref);

        let model_ref = model_ref.to_string();
        let model = tokio::task::spawn_blocking(move || {
            StaticModel::from_pretrained(&model_ref, None, None, None)
        })
        .await
        .map_err(|e| ClowdError::inference(format!("Embedding load task panicked: {}", e)))?
        .map_err(|e| ClowdError::inference(format!("Failed to load embedding model: {}", e)))?;

        // model2vec-rs 0.2.1 exposes no dimension accessor; derive it from a probe.
        self.dimension = model.encode_single("dimension probe").len();
        self.model = Some(model);

        info!(
            "Embedding engine initialized with dimension {}",
            self.dimension
        );
        Ok(())
    }

    /// Generate a normalized embedding for a single piece of text.
    pub async fn embed(&self, text: &str) -> Result<Vec<f32>> {
        let model = self
            .model
            .as_ref()
            .ok_or_else(|| ClowdError::inference("Embedding engine not initialized"))?;

        if text.is_empty() {
            return Err(ClowdError::inference("Cannot embed empty text"));
        }

        // Static-embedding encode is a token-lookup + mean-pool: sub-millisecond
        // even for long text, so it runs inline without blocking the executor.
        Ok(model.encode_single(text))
    }

    /// Generate embeddings for multiple texts in a single batch.
    pub async fn embed_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        let model = self
            .model
            .as_ref()
            .ok_or_else(|| ClowdError::inference("Embedding engine not initialized"))?;

        if texts.is_empty() {
            return Ok(Vec::new());
        }

        let owned: Vec<String> = texts.iter().map(|s| s.to_string()).collect();
        Ok(model.encode(&owned))
    }

    /// Get the embedding dimension.
    pub fn dimension(&self) -> usize {
        self.dimension
    }

    /// Check whether a model has been loaded.
    pub fn is_initialized(&self) -> bool {
        self.model.is_some()
    }
}

impl Default for EmbeddingEngine {
    fn default() -> Self {
        // potion-base-8M is 256-dimensional.
        Self::new(256)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_embedding_engine_uninitialized() {
        let engine = EmbeddingEngine::new(256);
        assert!(!engine.is_initialized());
        assert_eq!(engine.dimension(), 256);

        // Should fail when not initialized.
        let result = engine.embed("Hello").await;
        assert!(result.is_err());
    }

    // Integration test - downloads potion-base-8M from HuggingFace.
    #[tokio::test]
    #[ignore] // Run with: cargo test --ignored
    async fn test_embedding_with_model() {
        let mut engine = EmbeddingEngine::new(256);
        engine.init(DEFAULT_POTION_MODEL).await.unwrap();
        assert!(engine.is_initialized());
        assert_eq!(engine.dimension(), 256);

        let embedding = engine.embed("Hello, world!").await.unwrap();
        assert_eq!(embedding.len(), engine.dimension());

        let texts = &["First text", "Second text", "Third text"];
        let embeddings = engine.embed_batch(texts).await.unwrap();
        assert_eq!(embeddings.len(), 3);
        for emb in &embeddings {
            assert_eq!(emb.len(), engine.dimension());
        }
    }
}
