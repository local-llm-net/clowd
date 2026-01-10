# Data Layer

## Goals
- Provide a clean abstraction between the core and data backends.
- Use SQLite for operational data and quick lookups.
- Use DuckDB for analytics, statistics, and reporting.
- Keep migrations and schema evolutions deterministic.

## Storage responsibilities (SQLite)
- Documents, chunks, and metadata.
- Job queue and ingestion state.
- Model catalog and local model metadata.
- User preferences and UI state.
- Embeddings metadata (vector storage described in `docs/search.md`).

## Analytics responsibilities (DuckDB)
- Usage statistics (tokens, latency, model performance).
- Ingestion throughput and indexing metrics.
- Query effectiveness and retrieval quality signals.
- Time-series summaries for diagnostics.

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
```

## Schema direction (SQLite)
Tables are intentionally small and indexed for fast local access.

- `documents`: id, title, source, created_at, updated_at, status
- `chunks`: id, document_id, text, position, embedding_id
- `embeddings`: id, model_id, dims, vector_blob
- `models`: id, name, path, size_bytes, quantization, status
- `jobs`: id, type, state, payload, created_at, updated_at
- `settings`: key, value

## Migrations
- Use a versioned migration table.
- Keep migrations idempotent.
- Perform migrations on app startup before any writes.

## Retention and cleanup
- Allow a document delete to cascade and remove chunks and embeddings.
- Keep analytics in DuckDB separate so operational cleanup does not affect statistics.
