use std::collections::HashMap;
use std::path::PathBuf;

use crate::messages::SearchResultData;

/// Pending document processing request
#[derive(Debug, Clone)]
pub struct PendingDocumentProcessing {
    /// Document ID
    pub doc_id: String,
    /// Path to the file
    pub path: PathBuf,
    /// Unique request ID
    pub request_id: u64,
}

/// Document data for display
#[derive(Debug, Clone)]
pub struct DocumentData {
    pub id: String,
    pub title: String,
    pub format: String,
    pub size: String,
    pub chunks: i32,
    pub added_at: String,
    pub status: DocumentStatus,
    pub preview: String,
}

/// Document processing status
#[derive(Debug, Clone, PartialEq)]
pub enum DocumentStatus {
    Processing,
    Ready,
    Error(String),
}

/// Chunk data for detail view
#[derive(Debug, Clone)]
pub struct ChunkData {
    pub id: String,
    pub position: u32,
    pub text: String,
}

impl Default for DocumentStatus {
    fn default() -> Self {
        Self::Ready
    }
}

/// Processing progress for active document ingestion
#[derive(Debug, Clone)]
pub struct ProcessingProgress {
    pub stage: ProcessingStage,
    pub chunks_processed: i32,
}

/// Stages of document processing
#[derive(Debug, Clone)]
pub enum ProcessingStage {
    Parsing,
    Chunking,
    Embedding,
    Indexing,
}

/// Documents-related state
#[derive(Debug, Clone, Default)]
pub struct DocumentsState {
    /// All documents
    pub documents: Vec<DocumentData>,

    /// Current search query
    pub search_query: String,

    /// Whether a document is being added
    pub is_adding: bool,

    /// OCR availability status
    pub ocr_status: String,

    /// Active processing operations
    pub processing: HashMap<String, ProcessingProgress>,

    /// Pending document processing request (for subscription to pick up)
    pub pending_processing: Option<PendingDocumentProcessing>,

    /// Counter for generating unique request IDs
    pub request_counter: u64,

    /// Search results from hybrid search
    pub search_results: Vec<SearchResultData>,

    /// Whether a search is currently in progress
    pub is_searching: bool,

    /// Currently selected document for detail view
    pub selected_document_id: Option<String>,

    /// Chunks for the selected document
    pub selected_document_chunks: Vec<ChunkData>,

    /// Whether showing the detail view
    pub show_detail_view: bool,
}

impl DocumentsState {
    /// Filter documents by search query
    pub fn filtered_documents(&self) -> impl Iterator<Item = &DocumentData> {
        let query = self.search_query.to_lowercase();
        self.documents.iter().filter(move |d| {
            query.is_empty()
                || d.title.to_lowercase().contains(&query)
                || d.format.to_lowercase().contains(&query)
        })
    }

    /// Get the count of documents
    pub fn document_count(&self) -> usize {
        self.documents.len()
    }

    /// Add a document
    pub fn add_document(&mut self, doc: DocumentData) {
        self.documents.push(doc);
    }

    /// Remove a document by ID
    pub fn remove_document(&mut self, id: &str) {
        self.documents.retain(|d| d.id != id);
    }

    /// Update a document's status
    pub fn update_status(&mut self, id: &str, status: DocumentStatus) {
        if let Some(doc) = self.documents.iter_mut().find(|d| d.id == id) {
            doc.status = status;
        }
    }
}
