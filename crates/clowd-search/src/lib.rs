//! clowd-search: Full-text search using Tantivy.

pub mod index;
pub mod query;

pub use index::SearchIndex;
pub use query::SearchQuery;
