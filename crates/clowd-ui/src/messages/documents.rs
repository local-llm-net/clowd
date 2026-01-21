use std::path::PathBuf;

use crate::state::{ChunkData, DocumentData, ProcessingProgress};

/// Match type for search results
#[derive(Debug, Clone, PartialEq)]
pub enum MatchType {
    /// Only matched via keyword search
    Keyword,
    /// Only matched via semantic search
    Semantic,
    /// Matched via both keyword and semantic search
    Hybrid,
}

/// Search result data for display
#[derive(Debug, Clone)]
pub struct SearchResultData {
    /// Chunk ID
    pub chunk_id: String,
    /// Parent document ID
    pub document_id: String,
    /// Document title
    pub document_title: String,
    /// Chunk text content
    pub chunk_text: String,
    /// Combined relevance score (0-1)
    pub score: f32,
    /// Type of match
    pub match_type: MatchType,
}

/// Document-related messages
#[derive(Debug, Clone)]
pub enum DocumentMessage {
    // Actions
    /// Open file picker to add a document
    AddDocument,
    /// Delete a document by ID
    DeleteDocument(String),
    /// Search query changed
    SearchChanged(String),
    /// Execute search
    Search,
    /// Clear search results and query
    ClearSearch,

    // File picker
    /// File was selected from picker
    FileSelected(PathBuf),
    /// File selection was cancelled
    FileCancelled,

    // Processing updates
    /// Document was added successfully
    DocumentAdded(DocumentData),
    /// Processing progress update
    ProcessingUpdate {
        id: String,
        progress: ProcessingProgress,
    },
    /// Processing completed
    ProcessingComplete {
        id: String,
        chunks: i32,
    },
    /// Document processing error
    DocumentError {
        id: Option<String>,
        error: String,
    },

    // Search results
    /// Search results returned
    SearchResults(Vec<SearchResultData>),
    /// Search error
    SearchError(String),

    // Data loaded
    /// Documents loaded from storage
    DocumentsLoaded(Vec<DocumentData>),

    // Detail view
    /// View a document's details
    ViewDocument(String),
    /// Go back to document list
    BackToList,
    /// Chunks loaded for detail view
    ChunksLoaded {
        document_id: String,
        chunks: Vec<ChunkData>,
    },
}
