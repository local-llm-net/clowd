# Architecture

## High-level overview
Clowd is a native desktop application with a Rust core and a Slint UI. The runtime provides local model execution, indexing, retrieval, and storage. The UI talks to the core over in-process APIs, and optional local HTTP endpoints can be added later for integrations.

## Components
- UI Layer (Slint): user interaction, settings, onboarding, and status.
- Core Service Layer (Rust): orchestration, job scheduling, and API boundary.
- Inference Engine (Mullama): model loading, token streaming, and benchmarking.
- Storage Layer (SQLite): operational data, metadata, and document store.
- Analytics Layer (DuckDB): aggregates, stats, and reporting queries.
- Search Layer (Tantivy): full-text indexing and keyword retrieval.
- Embedding Layer: embedding generation and vector storage.

## Data flow
1. Document ingestion creates a record in SQLite.
2. Chunks are generated and embedded.
3. Tantivy indexes text fields for keyword search.
4. Embeddings are stored and used for semantic retrieval.
5. Queries use hybrid ranking and return ranked results.
6. UI renders results and streams model responses.

## Process model
- Single desktop process with async tasks for ingestion and indexing.
- Background jobs are queued and tracked in SQLite.
- Long-running inference runs on dedicated worker threads.

## Module boundaries (suggested crates)
- `clowd-core`: orchestration, queues, core data types.
- `clowd-ui`: Slint UI and view models.
- `clowd-storage`: SQLite implementations and storage traits.
- `clowd-analytics`: DuckDB implementations and analytics traits.
- `clowd-search`: Tantivy index, query parsing, ranking.
- `clowd-inference`: Mullama integration and model management.

## API boundaries
- Core services expose trait-based interfaces for storage, search, and analytics.
- UI uses a narrow API to avoid leaking internal complexity.
- Integration points remain internal until a local API is stabilized.
