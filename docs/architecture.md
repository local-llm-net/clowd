# Architecture

## High-level overview
clowd is a native desktop application with a Rust core and a Slint UI. The runtime provides local model execution, indexing, retrieval, and storage. The UI talks to the core over in-process APIs, and optional local HTTP endpoints can be added later for integrations.

## Components
- UI Layer (Slint): user interaction, settings, onboarding, and status.
- Core Service Layer (Rust): orchestration, job scheduling, and API boundary.
- Inference Engine (Mullama): model loading, token streaming, embedding generation, vision, benchmarking, and Hugging Face integration for model discovery/downloads.
- Audio Layer (Whisper): local speech-to-text transcription for voice input.
- Tools Layer: extensible tools (web search, calculator, code interpreter, URL fetch).
- Storage Layer (SQLite + sqlite-vec): operational data, metadata, document store, and vector search.
- Analytics Layer (DuckDB): aggregates, stats, and reporting queries.
- Search Layer (Tantivy): full-text indexing and keyword retrieval.

## Data flow
1. Document ingestion creates a record in SQLite.
2. Chunks are generated and embedded.
3. Tantivy indexes text fields for keyword search.
4. Embeddings are stored and used for semantic retrieval.
5. Queries use hybrid ranking and return ranked results.
6. UI renders results and streams model responses.

## Multimodal and tools flow
1. Audio input is transcribed locally via Whisper, then sent to chat.
2. Image input is processed by vision-capable models alongside text.
3. Tools are invoked by the model or user; results are injected into context.
4. Web search fetches external data, caches results, and cites sources.
5. All multimodal inputs and tool results are stored locally.

## Process model
- Single desktop process with async tasks for ingestion and indexing.
- Background jobs are queued and tracked in SQLite.
- Long-running inference runs on dedicated worker threads.

## Resource management
- Detect system RAM, CPU cores, GPU (if available), and storage on startup.
- Identify GPU vendor (NVIDIA/AMD/Apple Silicon) and VRAM capacity.
- Calculate model compatibility based on RAM/VRAM requirements.
- Estimate tok/s based on CPU/GPU benchmark and model parameters.
- Prefer GPU inference when available; fall back to CPU gracefully.
- Monitor memory pressure during inference; warn if performance degrades.
- Prevent downloads of models that won't fit in available memory.
- Provide clear guidance: "Runs well" / "May be slow" / "Won't fit".

## Local API
- Expose OpenAI-compatible HTTP API on localhost (opt-in).
- Support `/v1/chat/completions`, `/v1/embeddings`, `/v1/models` endpoints.
- Enable integration with existing tools that support OpenAI API.
- Authentication optional for localhost; configurable for network access.

## MCP integration
- Support Model Context Protocol (MCP) for extensible tool calling.
- Connect to local and remote MCP servers when model supports tool use.
- Built-in MCP servers: file system, web search, calculator.
- User-configurable MCP server list in settings.
- Tools exposed to model as function calls; results injected into context.

## Module boundaries (suggested crates)
- `clowd-core`: orchestration, queues, core data types.
- `clowd-ui`: Slint UI and view models.
- `clowd-storage`: SQLite implementations, sqlite-vec integration, and storage traits.
- `clowd-analytics`: DuckDB implementations and analytics traits.
- `clowd-search`: Tantivy index, query parsing, and ranking.
- `clowd-inference`: Mullama integration, model management, vision, and embedding generation.
- `clowd-audio`: Whisper integration for speech-to-text transcription.
- `clowd-tools`: Tool framework, MCP client, web search, calculator, code interpreter.
- `clowd-api`: OpenAI-compatible HTTP API server for external integrations.

## API boundaries
- Core services expose trait-based interfaces for storage, search, and analytics.
- UI uses a narrow API to avoid leaking internal complexity.
- Integration points remain internal until a local API is stabilized.
