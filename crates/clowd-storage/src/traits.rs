//! Storage traits defining the interface for data persistence.

use clowd_core::{
    ChatSession, Chunk, ChunkId, Document, DocFilter, Job, JobFilter, Result, SessionId,
    SimilarityResult, StoredMessage,
};

/// Main storage trait for operational data.
pub trait Storage: Send + Sync {
    /// Initialize the storage backend.
    fn init(&self) -> Result<()>;

    /// Insert or update a document.
    fn upsert_document(&self, doc: &Document) -> Result<()>;

    /// Get a document by ID.
    fn get_document(&self, id: clowd_core::DocumentId) -> Result<Option<Document>>;

    /// List documents matching a filter.
    fn list_documents(&self, filter: &DocFilter) -> Result<Vec<Document>>;

    /// Delete a document and its chunks.
    fn delete_document(&self, id: clowd_core::DocumentId) -> Result<()>;

    /// Insert chunks for a document.
    fn insert_chunks(&self, chunks: &[Chunk]) -> Result<()>;

    /// Get chunks for a document.
    fn get_chunks(&self, document_id: clowd_core::DocumentId) -> Result<Vec<Chunk>>;

    /// Insert or update a job.
    fn upsert_job(&self, job: &Job) -> Result<()>;

    /// Get a job by ID.
    fn get_job(&self, id: clowd_core::JobId) -> Result<Option<Job>>;

    /// List jobs matching a filter.
    fn list_jobs(&self, filter: &JobFilter) -> Result<Vec<Job>>;

    /// Store a key-value pair.
    fn put_kv(&self, key: &str, value: &[u8]) -> Result<()>;

    /// Retrieve a key-value pair.
    fn get_kv(&self, key: &str) -> Result<Option<Vec<u8>>>;

    /// Delete a key-value pair.
    fn delete_kv(&self, key: &str) -> Result<()>;

    // ---- Chat session methods ----

    /// Create a new chat session.
    fn create_session(&self, session: &ChatSession) -> Result<()>;

    /// Update an existing chat session.
    fn update_session(&self, session: &ChatSession) -> Result<()>;

    /// Get a chat session by ID.
    fn get_session(&self, id: &SessionId) -> Result<Option<ChatSession>>;

    /// List chat sessions, ordered by most recently updated.
    fn list_sessions(&self, limit: usize) -> Result<Vec<ChatSession>>;

    /// Delete a chat session and all its messages.
    fn delete_session(&self, id: &SessionId) -> Result<()>;

    // ---- Chat message methods ----

    /// Append a message to a chat session.
    fn append_message(&self, msg: &StoredMessage) -> Result<()>;

    /// Get all messages for a chat session, ordered by position.
    fn get_messages(&self, session_id: &SessionId) -> Result<Vec<StoredMessage>>;

    /// Update the content of a message (for streaming updates).
    fn update_message_content(&self, message_id: &str, content: &str) -> Result<()>;
}

/// Vector storage trait for embeddings and similarity search.
pub trait VectorStorage: Send + Sync {
    /// Initialize the vector storage backend.
    fn init(&self) -> Result<()>;

    /// Insert an embedding for a chunk.
    fn insert_embedding(&self, chunk_id: ChunkId, vector: &[f32]) -> Result<()>;

    /// Search for similar vectors.
    fn search_similar(&self, vector: &[f32], limit: usize) -> Result<Vec<SimilarityResult>>;

    /// Delete an embedding.
    fn delete_embedding(&self, chunk_id: ChunkId) -> Result<()>;

    /// Delete all embeddings for a document's chunks.
    fn delete_embeddings_for_document(&self, chunk_ids: &[ChunkId]) -> Result<()>;
}
