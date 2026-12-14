//! Core data types shared across the clowd application.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Unique identifier for documents.
pub type DocumentId = Uuid;

/// Unique identifier for chunks.
pub type ChunkId = Uuid;

/// Unique identifier for models.
pub type ModelId = Uuid;

/// Unique identifier for jobs.
pub type JobId = Uuid;

/// Document status in the ingestion pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentStatus {
    /// Document has been created but not yet processed.
    Pending,
    /// Document is currently being processed.
    Processing,
    /// Document has been fully indexed and is searchable.
    Indexed,
    /// Document processing failed.
    Failed,
}

/// A document in the system.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Document {
    pub id: DocumentId,
    pub title: String,
    pub source: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub status: DocumentStatus,
}

impl Document {
    pub fn new(title: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            title: title.into(),
            source: None,
            created_at: now,
            updated_at: now,
            status: DocumentStatus::Pending,
        }
    }
}

/// A chunk of text from a document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chunk {
    pub id: ChunkId,
    pub document_id: DocumentId,
    pub text: String,
    pub position: u32,
}

impl Chunk {
    pub fn new(document_id: DocumentId, text: impl Into<String>, position: u32) -> Self {
        Self {
            id: Uuid::new_v4(),
            document_id,
            text: text.into(),
            position,
        }
    }
}

/// Model status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelStatus {
    /// Model is available for download.
    Available,
    /// Model is currently downloading.
    Downloading,
    /// Model is downloaded and ready to use.
    Ready,
    /// Model is currently loaded in memory.
    Loaded,
    /// Model download or loading failed.
    Failed,
}

/// Model type classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelType {
    /// Chat/SLM for conversational AI.
    Chat,
    /// Embedding model for vectorization.
    Embedding,
    /// Vision model for image understanding.
    Vision,
    /// Audio model for speech-to-text.
    Audio,
}

/// A local model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Model {
    pub id: ModelId,
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub quantization: Option<String>,
    pub model_type: ModelType,
    pub status: ModelStatus,
}

/// Job state in the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    /// Job is waiting to be processed.
    Pending,
    /// Job is currently running.
    Running,
    /// Job completed successfully.
    Completed,
    /// Job failed.
    Failed,
    /// Job was cancelled.
    Cancelled,
}

/// Job type classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobType {
    /// Document ingestion job.
    Ingest,
    /// Embedding generation job.
    Embed,
    /// Model download job.
    Download,
    /// Index rebuild job.
    Reindex,
}

/// A background job.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub id: JobId,
    pub job_type: JobType,
    pub state: JobState,
    pub payload: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Job {
    pub fn new(job_type: JobType, payload: Option<serde_json::Value>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            job_type,
            state: JobState::Pending,
            payload,
            created_at: now,
            updated_at: now,
        }
    }
}

/// Filter for querying documents.
#[derive(Debug, Default, Clone)]
pub struct DocFilter {
    pub status: Option<DocumentStatus>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

/// Filter for querying jobs.
#[derive(Debug, Default, Clone)]
pub struct JobFilter {
    pub state: Option<JobState>,
    pub job_type: Option<JobType>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

/// Result of a similarity search.
#[derive(Debug, Clone)]
pub struct SimilarityResult {
    pub chunk_id: ChunkId,
    pub score: f32,
}

/// Hardware compatibility tier for models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompatibilityTier {
    /// Model runs well on this hardware.
    RunsWell,
    /// Model will run but may be slower.
    MayBeSlow,
    /// Model won't fit in available memory.
    WontFit,
}

/// Detected GPU vendor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GpuVendor {
    Nvidia,
    Amd,
    AppleSilicon,
    IntelArc,
    None,
}

/// System hardware information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemInfo {
    pub ram_bytes: u64,
    pub ram_available_bytes: u64,
    pub cpu_cores: u32,
    pub cpu_name: String,
    pub gpu_vendor: GpuVendor,
    pub vram_bytes: Option<u64>,
    pub storage_available_bytes: u64,
}

/// Unique identifier for chat sessions.
pub type SessionId = String;

/// A chat session containing multiple messages.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatSession {
    pub id: SessionId,
    pub title: String,
    pub model_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub is_archived: bool,
}

impl ChatSession {
    pub fn new(title: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4().to_string(),
            title: title.into(),
            model_id: None,
            created_at: now,
            updated_at: now,
            is_archived: false,
        }
    }
}

/// A chat message stored in the database.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredMessage {
    pub id: String,
    pub session_id: SessionId,
    pub role: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
    pub position: i32,
}

impl StoredMessage {
    pub fn new(
        session_id: SessionId,
        role: impl Into<String>,
        content: impl Into<String>,
        position: i32,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            session_id,
            role: role.into(),
            content: content.into(),
            created_at: Utc::now(),
            position,
        }
    }
}
