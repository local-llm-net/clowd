//! Search commands

use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use std::collections::{HashMap, HashSet};

use clowd_core::ChunkId;
use clowd_search::{ChunkMetadata, HybridConfig, HybridRetriever};
use clowd_storage::{Storage, VectorStorage};

use crate::error::{CommandError, CommandResult};
use crate::state::AppState;

/// Search result for the frontend
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub document_id: String,
    pub document_title: String,
    pub chunk_text: String,
    pub score: f32,
    pub match_type: String,
}

/// RAG context item
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RagContextItem {
    pub document_title: String,
    pub chunk_text: String,
    pub score: f32,
    pub match_type: String,
}

/// Search documents with hybrid retrieval: BM25 (Tantivy) and embedding
/// similarity, merged by weighted Reciprocal Rank Fusion using the weights,
/// `rrf_k` and top-k from Settings -> Retrieval.
#[tauri::command]
pub async fn search_documents(
    state: State<'_, Arc<AppState>>,
    query: String,
    limit: usize,
) -> CommandResult<Vec<SearchResult>> {
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }
    let limit = limit.clamp(1, 50);
    let config = {
        let r = &state.settings.read().await.retrieval;
        HybridConfig {
            keyword_weight: r.keyword_weight.max(0.0),
            semantic_weight: r.semantic_weight.max(0.0),
            candidates_per_source: (limit * 4).max(20),
            top_k: limit,
            rrf_k: (r.rrf_k as f32).max(1.0),
        }
    };
    tracing::debug!("Searching for: {}", query);

    let keyword_results = if config.keyword_weight > 0.0 {
        state
            .search_index
            .search_chunks(&query, config.candidates_per_source)
            .map_err(|e| CommandError::search(e.to_string()))?
    } else {
        Vec::new()
    };

    let mut semantic_results = Vec::new();
    if config.semantic_weight > 0.0 && *state.embedding_loaded.read().await {
        let embedding_engine = state.embedding_engine.read().await;
        if let Ok(query_embedding) = embedding_engine.embed(&query).await {
            semantic_results = state
                .vector_storage
                .search_similar(&query_embedding, config.candidates_per_source)
                .unwrap_or_default();
        }
    }

    // Metadata for chunks found only by the vector search.
    let mut lookup: HashMap<ChunkId, ChunkMetadata> = HashMap::new();
    let keyword_ids: HashSet<ChunkId> = keyword_results.iter().map(|r| r.chunk_id).collect();
    if semantic_results
        .iter()
        .any(|r| !keyword_ids.contains(&r.chunk_id))
    {
        let wanted: HashSet<ChunkId> = semantic_results.iter().map(|r| r.chunk_id).collect();
        let docs = state
            .storage
            .list_documents(&clowd_core::DocFilter::default())
            .unwrap_or_default();
        for doc in docs {
            for chunk in state.storage.get_chunks(doc.id).unwrap_or_default() {
                if wanted.contains(&chunk.id) {
                    lookup.insert(
                        chunk.id,
                        ChunkMetadata {
                            document_id: doc.id,
                            title: doc.title.clone(),
                            chunk_text: chunk.text,
                            chunk_position: chunk.position as u32,
                        },
                    );
                }
            }
        }
    }

    let merged =
        HybridRetriever::new(config).merge_results(keyword_results, semantic_results, |id| {
            lookup.get(&id).cloned()
        });

    Ok(merged
        .into_iter()
        .filter(|r| !r.chunk_text.is_empty())
        .map(|r| SearchResult {
            document_id: r.document_id.to_string(),
            document_title: r.title,
            chunk_text: r.chunk_text,
            score: r.combined_score,
            match_type: match (r.keyword_score.is_some(), r.semantic_score.is_some()) {
                (true, true) => "hybrid",
                (true, false) => "keyword",
                _ => "semantic",
            }
            .to_string(),
        })
        .collect())
}

/// Retrieve context for RAG
#[tauri::command]
pub async fn retrieve_context(
    state: State<'_, Arc<AppState>>,
    query: String,
    top_k: usize,
) -> CommandResult<Vec<RagContextItem>> {
    let results = search_documents(state, query, top_k).await?;

    Ok(results
        .into_iter()
        .map(|r| RagContextItem {
            document_title: r.document_title,
            chunk_text: r.chunk_text,
            score: r.score,
            match_type: r.match_type,
        })
        .collect())
}
