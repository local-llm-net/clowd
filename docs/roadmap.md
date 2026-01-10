# Roadmap

This roadmap is phased to deliver a usable local AI assistant early, then expand depth and reliability. Durations are indicative and can overlap.

## Phase 0: Foundation (Weeks 0-4)
- Initialize Rust workspace and crate layout.
- Implement core trait interfaces for storage and analytics.
- Add SQLite migrations and DuckDB bootstrap.
- Integrate Slint shell UI with basic navigation.
- Add model catalog data format and loader.

Deliverable: runnable desktop shell with storage and model catalog wiring.

## Phase 1: Local chat MVP (Weeks 4-8)
- Integrate Mullama for local inference.
- Basic chat UI with streaming responses.
- Minimal prompt templates and session storage.
- Model download, verification, and first-run benchmark.

Deliverable: local chat with one model and stable UX.

## Phase 2: Ingestion and search (Weeks 8-12)
- Document ingestion pipeline (files and folders).
- Chunking and embedding generation.
- Tantivy index and keyword search.
- Hybrid retrieval pipeline and result UI.

Deliverable: ask questions over local documents.

## Phase 3: Reliability and analytics (Weeks 12-16)
- Job queue, retries, and background worker scheduling.
- DuckDB analytics for usage and latency.
- Structured logging and diagnostics view.
- Performance tuning for common hardware profiles.

Deliverable: stable daily-driver experience with visibility into performance.

## Phase 4: Workflows and polish (Weeks 16-22)
- Saved queries and retrieval filters.
- Collections or workspaces.
- Onboarding flow and improved settings.
- UI polish and accessibility pass.

Deliverable: cohesive product experience for long-term use.

## Phase 5: Integrations and packaging (Weeks 22-28)
- Local API surface for extensions.
- Packaging for Windows, macOS, and Linux.
- Update channel and release automation.

Deliverable: distributable app with upgrade path.

## Risks and dependencies
- Model runtime performance on low-end CPUs.
- Embedding storage scale without GPU acceleration.
- Cross-platform packaging complexity for Slint.

## Exit criteria for v1
- Reliable model install and chat.
- Document ingestion and retrieval without failures.
- UI that feels stable under normal daily use.
