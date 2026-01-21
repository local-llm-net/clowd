use std::sync::Arc;

use iced::Subscription;
use tokio::sync::RwLock;

use clowd_core::ingest::{prepare_file, IngestionOptions};
use clowd_inference::{EmbeddingEngine, InferenceEngine};
use clowd_search::SearchIndex;
use clowd_storage::{SqliteStorage, SqliteVecStorage, Storage, VectorStorage};

use crate::messages::DocumentMessage;
use crate::state::{PendingDocumentProcessing, ProcessingProgress, ProcessingStage};

/// Subscription for document processing progress
pub fn document_processing_subscription(
    pending: Option<PendingDocumentProcessing>,
    storage: Arc<SqliteStorage>,
    engine: Arc<RwLock<InferenceEngine>>,
    embedding_engine: Arc<RwLock<EmbeddingEngine>>,
    vector_storage: Arc<SqliteVecStorage>,
    search_index: Arc<SearchIndex>,
) -> Subscription<DocumentMessage> {
    match pending {
        Some(req) => {
            let id = req.request_id;

            Subscription::run_with_id(
                id,
                create_processing_stream(req, storage, engine, embedding_engine, vector_storage, search_index),
            )
        }
        None => Subscription::none(),
    }
}

/// Create a stream that processes the document and yields progress messages
fn create_processing_stream(
    req: PendingDocumentProcessing,
    storage: Arc<SqliteStorage>,
    _engine: Arc<RwLock<InferenceEngine>>,
    embedding_engine: Arc<RwLock<EmbeddingEngine>>,
    vector_storage: Arc<SqliteVecStorage>,
    search_index: Arc<SearchIndex>,
) -> impl iced::futures::Stream<Item = DocumentMessage> {
    let doc_id = req.doc_id.clone();
    let path = req.path.clone();

    async_stream::stream! {
        tracing::info!("Starting document processing for: {:?}", path);

        // Signal parsing stage
        yield DocumentMessage::ProcessingUpdate {
            id: doc_id.clone(),
            progress: ProcessingProgress {
                stage: ProcessingStage::Parsing,
                chunks_processed: 0,
            },
        };

        // Prepare the document (parse and chunk)
        let options = IngestionOptions::default();
        let prepared = match prepare_file(&path, options) {
            Ok(p) => p,
            Err(e) => {
                tracing::error!("Failed to prepare document: {}", e);
                yield DocumentMessage::DocumentError {
                    id: Some(doc_id.clone()),
                    error: e.to_string(),
                };
                return;
            }
        };

        let chunk_count = prepared.chunk_count() as i32;
        tracing::info!("Document parsed: {} chunks", chunk_count);

        // Signal chunking complete
        yield DocumentMessage::ProcessingUpdate {
            id: doc_id.clone(),
            progress: ProcessingProgress {
                stage: ProcessingStage::Chunking,
                chunks_processed: chunk_count,
            },
        };

        // Get the document title
        let doc_title = if prepared.document.title.is_empty() {
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Untitled")
                .to_string()
        } else {
            prepared.document.title.clone()
        };

        // Signal embedding stage
        yield DocumentMessage::ProcessingUpdate {
            id: doc_id.clone(),
            progress: ProcessingProgress {
                stage: ProcessingStage::Embedding,
                chunks_processed: 0,
            },
        };

        // Generate embeddings if engine is ready
        // Process in small batches to avoid blocking too long
        const BATCH_SIZE: usize = 8;

        {
            let embed_engine = embedding_engine.read().await;
            if embed_engine.is_initialized() {
                let total_chunks = prepared.chunks.len();
                let mut processed = 0;

                for batch_start in (0..total_chunks).step_by(BATCH_SIZE) {
                    let batch_end = (batch_start + BATCH_SIZE).min(total_chunks);
                    let batch_chunks = &prepared.chunks[batch_start..batch_end];

                    // Collect chunk texts for this batch
                    let chunk_texts: Vec<&str> = batch_chunks.iter()
                        .map(|c| c.text.as_str())
                        .collect();

                    match embed_engine.embed_batch(&chunk_texts).await {
                        Ok(embeddings) => {
                            for (chunk, embedding) in batch_chunks.iter().zip(embeddings.iter()) {
                                // Store in vector DB
                                if let Err(e) = vector_storage.insert_embedding(chunk.id, embedding) {
                                    tracing::warn!("Failed to store embedding for chunk {}: {}", chunk.id, e);
                                }
                                processed += 1;
                            }

                            tracing::debug!("Embedded batch {}-{} of {}", batch_start, batch_end, total_chunks);
                        }
                        Err(e) => {
                            tracing::warn!("Batch embedding failed: {}. Skipping batch.", e);
                            processed += batch_chunks.len();
                        }
                    }

                    // Yield progress after each batch
                    yield DocumentMessage::ProcessingUpdate {
                        id: doc_id.clone(),
                        progress: ProcessingProgress {
                            stage: ProcessingStage::Embedding,
                            chunks_processed: processed as i32,
                        },
                    };
                }

                tracing::info!("Generated embeddings for {} chunks", processed);
            } else {
                tracing::info!("Embedding engine not initialized, skipping embeddings");
            }
        } // Release the read lock here

        // Signal indexing stage
        yield DocumentMessage::ProcessingUpdate {
            id: doc_id.clone(),
            progress: ProcessingProgress {
                stage: ProcessingStage::Indexing,
                chunks_processed: 0,
            },
        };

        // Index chunks in Tantivy for keyword search
        let doc_uuid = prepared.document.id;
        match search_index.writer(50_000_000) {
            Ok(mut writer) => {
                for (i, chunk) in prepared.chunks.iter().enumerate() {
                    if let Err(e) = search_index.index_chunk(
                        &mut writer,
                        doc_uuid,
                        chunk.id,
                        &chunk.text,
                        chunk.position as u32,
                        &doc_title,
                    ) {
                        tracing::warn!("Failed to index chunk {}: {}", chunk.id, e);
                    }

                    // Yield progress every 10 chunks
                    if i % 10 == 0 || i == prepared.chunks.len() - 1 {
                        yield DocumentMessage::ProcessingUpdate {
                            id: doc_id.clone(),
                            progress: ProcessingProgress {
                                stage: ProcessingStage::Indexing,
                                chunks_processed: (i + 1) as i32,
                            },
                        };
                    }
                }

                // Commit the index
                if let Err(e) = search_index.commit(&mut writer) {
                    tracing::error!("Failed to commit search index: {}", e);
                } else {
                    tracing::info!("Search index committed with {} chunks", prepared.chunks.len());
                }
            }
            Err(e) => {
                tracing::error!("Failed to create search index writer: {}", e);
            }
        }

        // Persist document to SQLite storage
        let core_doc = clowd_core::Document {
            id: doc_uuid,
            title: doc_title.clone(),
            source: Some(path.to_string_lossy().to_string()),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            status: clowd_core::DocumentStatus::Indexed,
        };

        if let Err(e) = storage.upsert_document(&core_doc) {
            tracing::error!("Failed to persist document to storage: {}", e);
        } else {
            tracing::info!("Document persisted to storage: {}", doc_uuid);
        }

        // Persist chunks to SQLite storage
        let core_chunks: Vec<clowd_core::Chunk> = prepared.chunks.iter().map(|c| {
            clowd_core::Chunk {
                id: c.id,
                document_id: doc_uuid,
                text: c.text.clone(),
                position: c.position,
            }
        }).collect();

        if let Err(e) = storage.insert_chunks(&core_chunks) {
            tracing::error!("Failed to persist chunks to storage: {}", e);
        } else {
            tracing::info!("Persisted {} chunks to storage", core_chunks.len());
        }

        // Signal completion
        tracing::info!("Document processing complete: {} chunks", chunk_count);
        yield DocumentMessage::ProcessingComplete {
            id: doc_id.clone(),
            chunks: chunk_count,
        };
    }
}
