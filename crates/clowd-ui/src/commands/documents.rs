//! Document management commands

use std::sync::Arc;

use serde::Serialize;
use tauri::{Emitter, State, Window};
use uuid::Uuid;

use clowd_core::{prepare_file, DocFilter, DocumentStatus, IngestionOptions};
use clowd_storage::Storage;

use crate::error::{CommandError, CommandResult};
use crate::events::{ProcessingCompleteEvent, ProcessingProgressEvent};
use crate::state::AppState;

/// Document information for the frontend
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentInfo {
    #[cfg(windows)]
    pub source: Option<String>,
    pub id: String,
    pub title: String,
    pub format: String,
    pub size: String,
    pub chunks: i32,
    pub added_at: String,
    pub status: String,
    pub error_message: Option<String>,
    pub preview: Option<String>,
}

/// Chunk information
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChunkInfo {
    pub id: String,
    pub document_id: String,
    pub text: String,
    pub position: i32,
}

/// List all documents
#[tauri::command]
pub async fn list_documents(state: State<'_, Arc<AppState>>) -> CommandResult<Vec<DocumentInfo>> {
    let documents = state
        .storage
        .list_documents(&DocFilter::default())
        .map_err(|e| CommandError::storage(e.to_string()))?;

    let mut result = Vec::new();
    for doc in documents {
        let sections = state.storage.get_chunks(doc.id).unwrap_or_default();
        let chunks = sections.len() as i32;
        let preview = sections.first().map(|c| {
            // Truncate on a char boundary (byte slicing panics on UTF-8).
            if c.text.chars().count() > 150 {
                format!("{}...", c.text.chars().take(150).collect::<String>())
            } else {
                c.text.clone()
            }
        });

        let status = match doc.status {
            DocumentStatus::Indexed => "ready",
            DocumentStatus::Processing => "processing",
            DocumentStatus::Failed => "error",
            _ => "processing",
        };

        let format = doc
            .source
            .as_ref()
            .and_then(|s| std::path::Path::new(s).extension())
            .and_then(|e| e.to_str())
            .map(|e| e.to_uppercase())
            .unwrap_or("DOC".to_string());

        result.push(DocumentInfo {
            #[cfg(windows)]
            source: doc.source,
            id: doc.id.to_string(),
            title: doc.title,
            format,
            size: "N/A".to_string(),
            chunks,
            added_at: doc.created_at.format("%Y-%m-%d").to_string(),
            status: status.to_string(),
            error_message: None,
            preview,
        });
    }

    Ok(result)
}

/// Get chunks for a document
#[tauri::command]
pub async fn get_document_chunks(
    state: State<'_, Arc<AppState>>,
    doc_id: String,
) -> CommandResult<Vec<ChunkInfo>> {
    let uuid =
        Uuid::parse_str(&doc_id).map_err(|_| CommandError::invalid_input("Invalid document ID"))?;

    let chunks = state
        .storage
        .get_chunks(uuid)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    Ok(chunks
        .into_iter()
        .map(|c| ChunkInfo {
            id: c.id.to_string(),
            document_id: c.document_id.to_string(),
            text: c.text,
            position: c.position as i32,
        })
        .collect())
}

/// Delete a document
#[tauri::command]
pub async fn delete_document(state: State<'_, Arc<AppState>>, doc_id: String) -> CommandResult<()> {
    let uuid =
        Uuid::parse_str(&doc_id).map_err(|_| CommandError::invalid_input("Invalid document ID"))?;

    // Delete from search index
    match state.search_index.writer(50_000_000) {
        Ok(mut writer) => {
            if let Err(e) = state.search_index.delete_document(&mut writer, uuid) {
                tracing::warn!("Failed to delete from search index: {}", e);
            } else if let Err(e) = state.search_index.commit(&mut writer) {
                tracing::warn!("Failed to commit search index: {}", e);
            }
        }
        Err(e) => tracing::warn!("Failed to get search writer: {}", e),
    }

    // Delete from storage
    state
        .storage
        .delete_document(uuid)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    Ok(())
}

/// Process and ingest a document
#[tauri::command]
pub async fn process_document(
    window: Window,
    state: State<'_, Arc<AppState>>,
    file_path: String,
) -> CommandResult<String> {
    tracing::info!("Processing document: {}", file_path);

    let path = std::path::PathBuf::from(&file_path);
    if !path.exists() {
        return Err(CommandError::not_found("File not found"));
    }

    // Emit initial progress
    let temp_id = Uuid::new_v4().to_string();
    let _ = window.emit(
        "doc:progress",
        ProcessingProgressEvent {
            doc_id: temp_id.clone(),
            stage: "parsing".to_string(),
            chunks_processed: 0,
            total_chunks: None,
        },
    );

    // Prepare the document (convert and chunk) with Settings -> Documents.
    let prepared = prepare_file(&path, options(&state).await)
        .map_err(|e| CommandError::storage(format!("Failed to prepare document: {}", e)))?;
    store_prepared(window, state, prepared).await
}

pub(super) async fn options(state: &AppState) -> IngestionOptions {
    let mut options = IngestionOptions::default();
    {
        let c = &state.settings.read().await.chunking;
        options.chunking_config.chunk_size = (c.chunk_size as usize).max(64);
        options.chunking_config.chunk_overlap =
            (c.chunk_overlap as usize).min(options.chunking_config.chunk_size / 2);
        options.chunking_config.min_chunk_size = c.min_chunk_size as usize;
    }
    options
}

pub(super) async fn store_prepared(
    window: Window,
    state: State<'_, Arc<AppState>>,
    prepared: clowd_core::PreparedDocument,
) -> CommandResult<String> {
    use clowd_storage::VectorStorage;

    let doc_id = prepared.document.id;

    // Emit chunking progress
    let _ = window.emit(
        "doc:progress",
        ProcessingProgressEvent {
            doc_id: doc_id.to_string(),
            stage: "chunking".to_string(),
            chunks_processed: 0,
            total_chunks: Some(prepared.chunks.len() as i32),
        },
    );

    // Store the document
    state
        .storage
        .upsert_document(&prepared.document)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    // Store chunks
    state
        .storage
        .insert_chunks(&prepared.chunks)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    // Index chunks for full-text search
    let _ = window.emit(
        "doc:progress",
        ProcessingProgressEvent {
            doc_id: doc_id.to_string(),
            stage: "indexing".to_string(),
            chunks_processed: 0,
            total_chunks: Some(prepared.chunks.len() as i32),
        },
    );

    match state.search_index.writer(50_000_000) {
        Ok(mut writer) => {
            for chunk in &prepared.chunks {
                if let Err(e) = state.search_index.index_chunk(
                    &mut writer,
                    chunk.document_id,
                    chunk.id,
                    &chunk.text,
                    chunk.position,
                    &prepared.document.title,
                ) {
                    tracing::warn!("Failed to index chunk: {}", e);
                }
            }
            if let Err(e) = state.search_index.commit(&mut writer) {
                tracing::warn!("Failed to commit search index: {}", e);
            }
        }
        Err(e) => tracing::warn!("Failed to get search writer: {}", e),
    }

    // Generate embeddings if embedding model is loaded
    let embedding_loaded = *state.embedding_loaded.read().await;
    if embedding_loaded {
        let _ = window.emit(
            "doc:progress",
            ProcessingProgressEvent {
                doc_id: doc_id.to_string(),
                stage: "embedding".to_string(),
                chunks_processed: 0,
                total_chunks: Some(prepared.chunks.len() as i32),
            },
        );

        let embedding_engine = state.embedding_engine.read().await;
        for (i, chunk) in prepared.chunks.iter().enumerate() {
            if let Ok(embedding) = embedding_engine.embed(&chunk.text).await {
                if let Err(e) = state.vector_storage.insert_embedding(chunk.id, &embedding) {
                    tracing::warn!("Failed to store embedding: {}", e);
                }
            }

            // Emit progress
            let _ = window.emit(
                "doc:progress",
                ProcessingProgressEvent {
                    doc_id: doc_id.to_string(),
                    stage: "embedding".to_string(),
                    chunks_processed: (i + 1) as i32,
                    total_chunks: Some(prepared.chunks.len() as i32),
                },
            );
        }
    }

    // Update document status to indexed
    let mut updated_doc = prepared.document.clone();
    updated_doc.status = DocumentStatus::Indexed;
    state
        .storage
        .upsert_document(&updated_doc)
        .map_err(|e| CommandError::storage(e.to_string()))?;

    // Emit completion
    let _ = window.emit(
        "doc:complete",
        ProcessingCompleteEvent {
            doc_id: doc_id.to_string(),
            chunk_count: prepared.chunks.len() as i32,
        },
    );

    tracing::info!(
        "Document processed: {} ({} chunks)",
        doc_id,
        prepared.chunks.len()
    );
    Ok(doc_id.to_string())
}
