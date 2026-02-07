//! Event definitions for streaming data to the frontend

use serde::Serialize;

/// Event emitted for each token during chat generation
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenEvent {
    pub message_id: i32,
    pub token: String,
    pub is_done: bool,
}

/// Event emitted when generation encounters an error
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerationErrorEvent {
    pub message_id: i32,
    pub error: String,
}

/// Event emitted during document processing
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessingProgressEvent {
    pub doc_id: String,
    pub stage: String,
    pub chunks_processed: i32,
    pub total_chunks: Option<i32>,
}

/// Event emitted when document processing completes
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessingCompleteEvent {
    pub doc_id: String,
    pub chunk_count: i32,
}

/// Event emitted during model download
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressEvent {
    pub model_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percentage: f32,
}

/// Event emitted with live system stats
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemStatsEvent {
    pub cpu_usage: String,
    pub ram_usage: String,
    pub storage_free: String,
}
