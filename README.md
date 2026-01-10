# clowd

clowd is a CPU-first local AI assistant focused on small language models (SLMs), stability, and great UX. It runs fully offline, ships as a desktop app, and exposes a clean local API for integrations.

## Why clowd
- Local by default: privacy and control without cloud dependency.
- CPU-first: fast, stable, and accessible on everyday hardware.
- Opinionated and narrow: fewer features, done well.
- Extensible: clear interfaces for storage, analytics, and search.

## Planned capabilities
- Local chat with SLMs using a native Rust runtime.
- Model catalog with hardware-aware recommendations.
- Document ingestion, chunking, and retrieval.
- Full-text search (tantivy) and hybrid retrieval.
- Analytics on usage and corpus via DuckDB.
- Desktop UI built with Slint.

## Technology stack
- Rust core runtime and services.
- Slint for the desktop UI.
- SQLite for operational storage (trait-based). 
- DuckDB for analytics and statistics (trait-based).
- Tantivy for full-text search.
- Mullama for local inference.

## Repository structure
- `README.md`: overview and entry point.
- `docs/README.md`: documentation map.
- `docs/vision.md`: product scope and principles.
- `docs/architecture.md`: system design and component boundaries.
- `docs/data-layer.md`: storage and analytics design.
- `docs/search.md`: retrieval and indexing design.
- `docs/inference.md`: model runtime and management.
- `docs/roadmap.md`: phased build plan.

## Roadmap
See `docs/roadmap.md` for phased milestones and deliverables.

## Contributing
Early stage. If you want to contribute, open an issue with the area you want to help with (UI, runtime, retrieval, or data).

## License
MIT.
