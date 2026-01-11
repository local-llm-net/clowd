# Roadmap

This roadmap is phased to deliver a usable local AI assistant early, then expand depth and reliability. Durations are indicative and can overlap.

**v1 = End of Phase 3.** Phases 4-5 are v1.x releases focused on polish and distribution.

## Phase 0: Foundation (Weeks 0-4)
- Initialize Rust workspace and crate layout.
- Implement core trait interfaces for storage and analytics.
- Add SQLite migrations and DuckDB bootstrap.
- Integrate Slint shell UI with basic navigation.
- Add model catalog data format and loader.

Deliverable: runnable desktop shell with storage and model catalog wiring.

## Phase 1: Local chat MVP (Weeks 4-8)
- Integrate Mullama for local inference (CPU and GPU backends).
- Hardware detection: RAM, CPU, GPU (NVIDIA/AMD/Apple Silicon), storage.
- Basic chat UI with streaming responses.
- Minimal prompt templates and session storage.
- Model Hub UI: browse, download, activate, benchmark, remove models.
- Model compatibility indicators based on detected hardware.
- Model download with progress, verification, and first-run benchmark.

Deliverable: local chat with one model, Model Hub, GPU support, and stable UX.

## Phase 2: Ingestion and search (Weeks 8-12)
- Document ingestion pipeline (files and folders).
- Chunking and embedding generation via Mullama.
- Tantivy index for keyword search.
- sqlite-vec integration for vector search.
- Hybrid retrieval pipeline and result UI.
- Image input support with vision-capable models.

Deliverable: ask questions over local documents and images.

## Phase 3: Reliability and analytics (Weeks 12-16)
- Job queue, retries, and background worker scheduling.
- DuckDB analytics for usage and latency.
- Structured logging and diagnostics view.
- Performance tuning for common hardware profiles.
- MCP (Model Context Protocol) framework for tool calling.
- Built-in MCP servers: web search, calculator, file system, shell.
- Audio input with local Whisper transcription.

**Deliverable: v1.0** - stable daily-driver with MCP tools, voice input, and performance visibility.

## Phase 4: Workflows and polish (Weeks 16-22) [v1.1]
- Saved queries and retrieval filters.
- Collections or workspaces.
- Import and export of settings and data.
- Onboarding flow and improved settings.
- UI polish and accessibility pass.

**Deliverable: v1.1** - cohesive product experience for long-term use.

## Phase 5: Integrations and packaging (Weeks 22-28) [v1.2]
- OpenAI-compatible local API (`/v1/chat/completions`, `/v1/embeddings`, `/v1/models`).
- API authentication for network access beyond localhost.
- Custom MCP server configuration UI.
- Packaging for Windows, macOS, and Linux.
- Update channel and release automation.

**Deliverable: v1.2** - distributable app with OpenAI-compatible API and upgrade path.

## Risks and dependencies
- Model runtime performance on low-end hardware.
- GPU driver compatibility across NVIDIA, AMD, Apple Silicon, and Intel Arc.
- Embedding storage scale for large document collections.
- MCP server security (arbitrary tool execution requires user confirmation).
- API security when exposed beyond localhost.
- Cross-platform packaging complexity for Slint.

## Exit criteria for v1
- One-click model install with hardware-appropriate recommendations.
- Local chat with streamable responses on CPU or GPU.
- Document ingestion with hybrid retrieval (keyword + semantic).
- Image input support with vision-capable models.
- Voice input with local Whisper transcription.
- MCP tools: web search, file system, calculator.
- Simple desktop UI covering the core workflow.
- Stable daily-driver experience with performance visibility.
