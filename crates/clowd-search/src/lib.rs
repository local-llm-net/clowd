//! clowd-search: Full-text search using Tantivy.
//!
//! Provides both document-level and chunk-level indexing/search
//! for RAG (Retrieval Augmented Generation) applications.

pub mod index;
pub mod query;
pub mod retrieval;

pub use index::{ChunkSearchResult, SearchIndex, SearchResult};
pub use query::SearchQuery;
pub use retrieval::{ChunkMetadata, HybridConfig, HybridRetriever, RetrievalResult};
