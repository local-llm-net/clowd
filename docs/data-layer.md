# Data Layer

## Goals
- Provide a clean abstraction between the core and data backends.
- Use SQLite for operational data and quick lookups.
- Use sqlite-vec for vector storage and similarity search.
- Use DuckDB for analytics, statistics, and reporting.
- Keep migrations and schema evolutions deterministic.

## Storage responsibilities (SQLite)
- Documents, chunks, and metadata.
- Job queue and ingestion state.
- Model catalog and local model metadata.
- User preferences and UI state.
- Embeddings stored via sqlite-vec for vector similarity search.

## Analytics responsibilities (DuckDB)
- Usage statistics (tokens, latency, model performance).
- Ingestion throughput and indexing metrics.
- Query effectiveness and retrieval quality signals.
- Time-series summaries for diagnostics.

## Vector search (sqlite-vec)
- Store embeddings as vectors using sqlite-vec virtual tables.
- Support cosine similarity and KNN queries.
- Keep vector storage co-located with document metadata in SQLite.

## Traits and interfaces
The core should depend only on traits. Concrete SQLite and DuckDB implementations live behind these interfaces.

```rust
pub trait Storage {
    fn init(&self) -> Result<()>;
    fn upsert_document(&self, doc: Document) -> Result<()>;
    fn list_documents(&self, filter: DocFilter) -> Result<Vec<Document>>;
    fn insert_chunks(&self, chunks: Vec<Chunk>) -> Result<()>;
    fn upsert_job(&self, job: Job) -> Result<()>;
    fn list_jobs(&self, filter: JobFilter) -> Result<Vec<Job>>;
    fn put_kv(&self, key: &str, value: &[u8]) -> Result<()>;
    fn get_kv(&self, key: &str) -> Result<Option<Vec<u8>>>;
}

pub trait Analytics {
    fn init(&self) -> Result<()>;
    fn record_event(&self, event: MetricEvent) -> Result<()>;
    fn query_usage(&self, filter: UsageFilter) -> Result<Vec<UsageRow>>;
    fn query_latency(&self, filter: LatencyFilter) -> Result<Vec<LatencyRow>>;
}

pub trait VectorStorage {
    fn init(&self) -> Result<()>;
    fn insert_embedding(&self, chunk_id: ChunkId, vector: &[f32]) -> Result<()>;
    fn search_similar(&self, vector: &[f32], limit: usize) -> Result<Vec<SimilarityResult>>;
    fn delete_embedding(&self, chunk_id: ChunkId) -> Result<()>;
}
```

## Schema direction (SQLite)
Tables are intentionally small and indexed for fast local access.

- `documents`: id, title, source, created_at, updated_at, status
- `chunks`: id, document_id, text, position
- `models`: id, name, path, size_bytes, quantization, status
- `jobs`: id, type, state, payload, created_at, updated_at
- `settings`: key, value

## Vector schema (sqlite-vec)
Embeddings use sqlite-vec virtual tables, separate from the core SQLite schema.

- `vec_embeddings`: virtual table storing chunk_id and vector data
- Vectors are indexed for KNN queries via sqlite-vec internals

## Migrations
- Use a versioned migration table.
- Keep migrations idempotent.
- Perform migrations on app startup before any writes.

## Configuration storage
- MCP server configurations stored in `settings` table as JSON.
- API authentication tokens stored securely (OS keychain when available, encrypted in SQLite otherwise).
- External service API keys (web search providers) stored with encryption.
- Configuration exportable but secrets require re-entry on import.

## Import and export
- Export settings and raw data (documents, chunks, embeddings, preferences).
- Do not export Tantivy indexes or sqlite-vec indexes; regenerate on import.
- Do not export API keys or tokens; user re-enters secrets after import.
- Use a portable format (JSON or SQLite dump) for cross-machine transfer.
- Import validates schema version and migrates if needed.

## Retention and cleanup
- Allow a document delete to cascade and remove chunks and embeddings.
- Keep analytics in DuckDB separate so operational cleanup does not affect statistics.
