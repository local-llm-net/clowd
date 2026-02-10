//! Search commands

use std::sync::Arc;

use serde::Serialize;
use tauri::State;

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

/// Search documents using hybrid search
#[tauri::command]
pub async fn search_documents(
    state: State<'_, Arc<AppState>>,
    query: String,
    limit: usize,
) -> CommandResult<Vec<SearchResult>> {
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }

    tracing::info!("Searching for: {}", query);

    let mut results = Vec::new();

    // Keyword search using Tantivy - use search_chunks for chunk-level results
    let keyword_results = state.search_index.search_chunks(&query, limit)
        .map_err(|e| CommandError::search(e.to_string()))?;

    // Build results from keyword search
    for chunk_result in keyword_results {
        results.push(SearchResult {
            document_id: chunk_result.document_id.to_string(),
            document_title: chunk_result.title,
            chunk_text: chunk_result.chunk_text,
            score: chunk_result.chunk_position as f32, // Use position as score proxy
            match_type: "keyword".to_string(),
        });
    }

    // Try semantic search if embedding model is loaded
    let embedding_loaded = *state.embedding_loaded.read().await;
    if embedding_loaded {
        let embedding_engine = state.embedding_engine.read().await;
        if let Ok(query_embedding) = embedding_engine.embed(&query).await {
            if let Ok(semantic_results) = state.vector_storage.search_similar(&query_embedding, limit) {
                for sim_result in semantic_results {
                    // Skip if chunk already in results
                    let chunk_id_str = sim_result.chunk_id.to_string();
                    if results.iter().any(|r| r.document_id == chunk_id_str) {
                        continue;
                    }

                    // Find the chunk and its document
                    if let Ok(docs) = state.storage.list_documents(&clowd_core::DocFilter::default()) {
                        'doc_loop: for doc in docs {
                            if let Ok(chunks) = state.storage.get_chunks(doc.id) {
                                for chunk in chunks {
                                    if chunk.id == sim_result.chunk_id {
                                        results.push(SearchResult {
                                            document_id: doc.id.to_string(),
                                            document_title: doc.title.clone(),
                                            chunk_text: chunk.text,
                                            score: sim_result.score,
                                            match_type: "semantic".to_string(),
                                        });
                                        break 'doc_loop;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Sort by score and limit
    results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    results.truncate(limit);

    Ok(results)
}

/// Retrieve context for RAG
#[tauri::command]
pub async fn retrieve_context(
    state: State<'_, Arc<AppState>>,
    query: String,
    top_k: usize,
) -> CommandResult<Vec<RagContextItem>> {
    let results = search_documents(state, query, top_k).await?;

    Ok(results.into_iter().map(|r| RagContextItem {
        document_title: r.document_title,
        chunk_text: r.chunk_text,
        score: r.score,
        match_type: r.match_type,
    }).collect())
}
