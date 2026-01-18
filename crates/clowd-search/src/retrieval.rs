//! Hybrid retrieval combining keyword and semantic search.
//!
//! Uses Reciprocal Rank Fusion (RRF) to merge results from multiple
//! retrieval sources into a unified ranking.

use crate::index::ChunkSearchResult;
use clowd_core::{ChunkId, DocumentId, SimilarityResult};
use std::collections::HashMap;
use tracing::debug;

/// Configuration for hybrid retrieval.
#[derive(Debug, Clone)]
pub struct HybridConfig {
    /// Weight for keyword search results (0.0 - 1.0).
    pub keyword_weight: f32,
    /// Weight for semantic search results (0.0 - 1.0).
    pub semantic_weight: f32,
    /// Number of candidates to retrieve from each source before merging.
    pub candidates_per_source: usize,
    /// Final number of results to return after merging.
    pub top_k: usize,
    /// RRF constant k (typically 60). Higher values smooth out ranking differences.
    pub rrf_k: f32,
}

impl Default for HybridConfig {
    fn default() -> Self {
        Self {
            keyword_weight: 0.5,
            semantic_weight: 0.5,
            candidates_per_source: 20,
            top_k: 10,
            rrf_k: 60.0,
        }
    }
}

impl HybridConfig {
    /// Create a keyword-only configuration.
    pub fn keyword_only() -> Self {
        Self {
            keyword_weight: 1.0,
            semantic_weight: 0.0,
            ..Default::default()
        }
    }

    /// Create a semantic-only configuration.
    pub fn semantic_only() -> Self {
        Self {
            keyword_weight: 0.0,
            semantic_weight: 1.0,
            ..Default::default()
        }
    }

    /// Create a configuration favoring semantic search.
    pub fn favor_semantic() -> Self {
        Self {
            keyword_weight: 0.3,
            semantic_weight: 0.7,
            ..Default::default()
        }
    }

    /// Create a configuration favoring keyword search.
    pub fn favor_keyword() -> Self {
        Self {
            keyword_weight: 0.7,
            semantic_weight: 0.3,
            ..Default::default()
        }
    }
}

/// A unified retrieval result combining keyword and semantic scores.
#[derive(Debug, Clone)]
pub struct RetrievalResult {
    /// The chunk ID.
    pub chunk_id: ChunkId,
    /// Parent document ID.
    pub document_id: DocumentId,
    /// Document title.
    pub title: String,
    /// The chunk text content.
    pub chunk_text: String,
    /// Position of chunk within document.
    pub chunk_position: u32,
    /// Combined RRF score (higher is better).
    pub combined_score: f32,
    /// Original keyword search score (if matched).
    pub keyword_score: Option<f32>,
    /// Original semantic similarity score (if matched).
    pub semantic_score: Option<f32>,
}

/// Hybrid retrieval merger using Reciprocal Rank Fusion.
///
/// Combines results from keyword search (Tantivy) and semantic search
/// (vector similarity) into a unified ranking.
#[derive(Debug, Clone)]
pub struct HybridRetriever {
    config: HybridConfig,
}

impl Default for HybridRetriever {
    fn default() -> Self {
        Self::new(HybridConfig::default())
    }
}

impl HybridRetriever {
    /// Create a new hybrid retriever with the given configuration.
    pub fn new(config: HybridConfig) -> Self {
        Self { config }
    }

    /// Get the current configuration.
    pub fn config(&self) -> &HybridConfig {
        &self.config
    }

    /// Update the configuration.
    pub fn set_config(&mut self, config: HybridConfig) {
        self.config = config;
    }

    /// Merge keyword and semantic search results using RRF.
    ///
    /// # Arguments
    /// * `keyword_results` - Results from Tantivy full-text search
    /// * `semantic_results` - Results from vector similarity search
    /// * `chunk_lookup` - Function to lookup chunk details by ID (for semantic results)
    ///
    /// # Returns
    /// Merged results sorted by combined RRF score.
    pub fn merge_results<F>(
        &self,
        keyword_results: Vec<ChunkSearchResult>,
        semantic_results: Vec<SimilarityResult>,
        chunk_lookup: F,
    ) -> Vec<RetrievalResult>
    where
        F: Fn(ChunkId) -> Option<ChunkMetadata>,
    {
        let mut scores: HashMap<ChunkId, MergeState> = HashMap::new();

        // Process keyword results
        if self.config.keyword_weight > 0.0 {
            for (rank, result) in keyword_results.iter().enumerate() {
                let rrf_score = self.config.keyword_weight / (self.config.rrf_k + rank as f32 + 1.0);

                let entry = scores.entry(result.chunk_id).or_insert_with(|| MergeState {
                    chunk_id: result.chunk_id,
                    document_id: result.document_id,
                    title: result.title.clone(),
                    chunk_text: result.chunk_text.clone(),
                    chunk_position: result.chunk_position,
                    combined_score: 0.0,
                    keyword_score: None,
                    semantic_score: None,
                });

                entry.combined_score += rrf_score;
                entry.keyword_score = Some(result.score);
            }
        }

        // Process semantic results
        if self.config.semantic_weight > 0.0 {
            for (rank, result) in semantic_results.iter().enumerate() {
                let rrf_score =
                    self.config.semantic_weight / (self.config.rrf_k + rank as f32 + 1.0);

                let entry = scores.entry(result.chunk_id).or_insert_with(|| {
                    // Need to lookup chunk metadata for semantic-only results
                    if let Some(meta) = chunk_lookup(result.chunk_id) {
                        MergeState {
                            chunk_id: result.chunk_id,
                            document_id: meta.document_id,
                            title: meta.title,
                            chunk_text: meta.chunk_text,
                            chunk_position: meta.chunk_position,
                            combined_score: 0.0,
                            keyword_score: None,
                            semantic_score: None,
                        }
                    } else {
                        // Fallback if lookup fails
                        MergeState {
                            chunk_id: result.chunk_id,
                            document_id: uuid::Uuid::nil(),
                            title: String::new(),
                            chunk_text: String::new(),
                            chunk_position: 0,
                            combined_score: 0.0,
                            keyword_score: None,
                            semantic_score: None,
                        }
                    }
                });

                entry.combined_score += rrf_score;
                entry.semantic_score = Some(result.score);
            }
        }

        // Convert to results and sort by combined score
        let mut results: Vec<RetrievalResult> = scores
            .into_values()
            .map(|state| RetrievalResult {
                chunk_id: state.chunk_id,
                document_id: state.document_id,
                title: state.title,
                chunk_text: state.chunk_text,
                chunk_position: state.chunk_position,
                combined_score: state.combined_score,
                keyword_score: state.keyword_score,
                semantic_score: state.semantic_score,
            })
            .collect();

        // Sort by combined score descending
        results.sort_by(|a, b| {
            b.combined_score
                .partial_cmp(&a.combined_score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        // Truncate to top_k
        results.truncate(self.config.top_k);

        debug!(
            "Merged {} keyword + {} semantic results into {} final results",
            keyword_results.len(),
            semantic_results.len(),
            results.len()
        );

        results
    }

    /// Simplified merge without chunk lookup (uses keyword results for metadata).
    ///
    /// This is useful when you have full metadata in keyword results
    /// and only need to boost scores from semantic search.
    pub fn merge_results_simple(
        &self,
        keyword_results: Vec<ChunkSearchResult>,
        semantic_results: Vec<SimilarityResult>,
    ) -> Vec<RetrievalResult> {
        // Build a map from chunk_id to metadata for lookup
        let metadata_map: HashMap<ChunkId, ChunkMetadata> = keyword_results
            .iter()
            .map(|r| {
                (
                    r.chunk_id,
                    ChunkMetadata {
                        document_id: r.document_id,
                        title: r.title.clone(),
                        chunk_text: r.chunk_text.clone(),
                        chunk_position: r.chunk_position,
                    },
                )
            })
            .collect();

        let chunk_lookup = |chunk_id: ChunkId| -> Option<ChunkMetadata> {
            metadata_map.get(&chunk_id).cloned()
        };

        self.merge_results(keyword_results, semantic_results, chunk_lookup)
    }
}

/// Internal state during merge operation.
struct MergeState {
    chunk_id: ChunkId,
    document_id: DocumentId,
    title: String,
    chunk_text: String,
    chunk_position: u32,
    combined_score: f32,
    keyword_score: Option<f32>,
    semantic_score: Option<f32>,
}

/// Chunk metadata for lookup during merge.
#[derive(Debug, Clone)]
pub struct ChunkMetadata {
    pub document_id: DocumentId,
    pub title: String,
    pub chunk_text: String,
    pub chunk_position: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_keyword_result(
        chunk_id: ChunkId,
        doc_id: DocumentId,
        score: f32,
    ) -> ChunkSearchResult {
        ChunkSearchResult {
            chunk_id,
            document_id: doc_id,
            title: format!("Doc-{}", doc_id),
            chunk_text: "Test chunk text".to_string(),
            chunk_position: 0,
            score,
        }
    }

    fn make_semantic_result(chunk_id: ChunkId, score: f32) -> SimilarityResult {
        SimilarityResult { chunk_id, score }
    }

    #[test]
    fn test_rrf_merge_basic() {
        let retriever = HybridRetriever::default();

        let doc_id = uuid::Uuid::new_v4();
        let chunk1 = uuid::Uuid::new_v4();
        let chunk2 = uuid::Uuid::new_v4();

        // chunk1 appears in both keyword and semantic
        // chunk2 appears only in keyword
        let keyword_results = vec![
            make_keyword_result(chunk1, doc_id, 5.0),
            make_keyword_result(chunk2, doc_id, 4.0),
        ];

        let semantic_results = vec![make_semantic_result(chunk1, 0.95)];

        let results = retriever.merge_results_simple(keyword_results, semantic_results);

        assert_eq!(results.len(), 2);
        // chunk1 should be ranked higher (appears in both)
        assert_eq!(results[0].chunk_id, chunk1);
        assert!(results[0].keyword_score.is_some());
        assert!(results[0].semantic_score.is_some());

        // chunk2 has only keyword score
        assert_eq!(results[1].chunk_id, chunk2);
        assert!(results[1].keyword_score.is_some());
        assert!(results[1].semantic_score.is_none());
    }

    #[test]
    fn test_keyword_only_mode() {
        let retriever = HybridRetriever::new(HybridConfig::keyword_only());

        let doc_id = uuid::Uuid::new_v4();
        let chunk1 = uuid::Uuid::new_v4();
        let chunk2 = uuid::Uuid::new_v4();

        let keyword_results = vec![
            make_keyword_result(chunk1, doc_id, 5.0),
            make_keyword_result(chunk2, doc_id, 4.0),
        ];

        // Semantic results should be ignored
        let semantic_results = vec![
            make_semantic_result(chunk2, 0.99), // Higher semantic score for chunk2
        ];

        let results = retriever.merge_results_simple(keyword_results, semantic_results);

        // Order should follow keyword ranking (chunk1 first)
        assert_eq!(results[0].chunk_id, chunk1);
        assert_eq!(results[1].chunk_id, chunk2);
    }

    #[test]
    fn test_semantic_only_mode() {
        let retriever = HybridRetriever::new(HybridConfig::semantic_only());

        let doc_id = uuid::Uuid::new_v4();
        let chunk1 = uuid::Uuid::new_v4();
        let chunk2 = uuid::Uuid::new_v4();

        let keyword_results = vec![
            make_keyword_result(chunk1, doc_id, 5.0), // chunk1 ranked first in keyword
            make_keyword_result(chunk2, doc_id, 4.0),
        ];

        let semantic_results = vec![
            make_semantic_result(chunk2, 0.99), // chunk2 ranked first in semantic
            make_semantic_result(chunk1, 0.80),
        ];

        let results = retriever.merge_results_simple(keyword_results, semantic_results);

        // Order should follow semantic ranking (chunk2 first)
        assert_eq!(results[0].chunk_id, chunk2);
        assert_eq!(results[1].chunk_id, chunk1);
    }

    #[test]
    fn test_top_k_limit() {
        let config = HybridConfig {
            top_k: 2,
            ..Default::default()
        };
        let retriever = HybridRetriever::new(config);

        let doc_id = uuid::Uuid::new_v4();
        let chunks: Vec<ChunkId> = (0..5).map(|_| uuid::Uuid::new_v4()).collect();

        let keyword_results: Vec<ChunkSearchResult> = chunks
            .iter()
            .enumerate()
            .map(|(i, &id)| make_keyword_result(id, doc_id, 5.0 - i as f32))
            .collect();

        let results = retriever.merge_results_simple(keyword_results, vec![]);

        assert_eq!(results.len(), 2); // Limited to top_k
    }

    #[test]
    fn test_rrf_score_calculation() {
        let config = HybridConfig {
            keyword_weight: 0.5,
            semantic_weight: 0.5,
            rrf_k: 60.0,
            top_k: 10,
            candidates_per_source: 20,
        };
        let retriever = HybridRetriever::new(config);

        let doc_id = uuid::Uuid::new_v4();
        let chunk_id = uuid::Uuid::new_v4();

        // Chunk at rank 0 in both keyword and semantic
        let keyword_results = vec![make_keyword_result(chunk_id, doc_id, 5.0)];
        let semantic_results = vec![make_semantic_result(chunk_id, 0.95)];

        let results = retriever.merge_results_simple(keyword_results, semantic_results);

        assert_eq!(results.len(), 1);

        // Expected score: 0.5/(60+0+1) + 0.5/(60+0+1) = 1.0/61 ≈ 0.0164
        let expected = 0.5 / 61.0 + 0.5 / 61.0;
        assert!(
            (results[0].combined_score - expected).abs() < 0.0001,
            "Expected {}, got {}",
            expected,
            results[0].combined_score
        );
    }

    #[test]
    fn test_empty_inputs() {
        let retriever = HybridRetriever::default();

        let results = retriever.merge_results_simple(vec![], vec![]);
        assert!(results.is_empty());

        let doc_id = uuid::Uuid::new_v4();
        let chunk_id = uuid::Uuid::new_v4();

        // Only keyword results
        let results = retriever.merge_results_simple(
            vec![make_keyword_result(chunk_id, doc_id, 5.0)],
            vec![],
        );
        assert_eq!(results.len(), 1);

        // Only semantic results (needs lookup function)
        let retriever2 = HybridRetriever::new(HybridConfig::semantic_only());
        let results = retriever2.merge_results(
            vec![],
            vec![make_semantic_result(chunk_id, 0.95)],
            |_| {
                Some(ChunkMetadata {
                    document_id: doc_id,
                    title: "Test".to_string(),
                    chunk_text: "Test text".to_string(),
                    chunk_position: 0,
                })
            },
        );
        assert_eq!(results.len(), 1);
    }
}
