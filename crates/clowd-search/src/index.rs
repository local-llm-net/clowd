//! Tantivy search index management.
//!
//! Provides full-text search for both documents and chunks.

use clowd_core::{ChunkId, ClowdError, DocumentId, Result};
use std::path::Path;
use tantivy::collector::TopDocs;
use tantivy::query::QueryParser;
use tantivy::schema::{Field, Schema, Value, FAST, STORED, STRING, TEXT};
use tantivy::{doc, Index, IndexWriter, ReloadPolicy};
use tracing::{debug, info};

/// A document-level search result from the index.
#[derive(Debug, Clone)]
pub struct SearchResult {
    pub document_id: DocumentId,
    pub title: String,
    pub snippet: String,
    pub score: f32,
}

/// A chunk-level search result from the index.
#[derive(Debug, Clone)]
pub struct ChunkSearchResult {
    pub chunk_id: ChunkId,
    pub document_id: DocumentId,
    pub title: String,
    pub chunk_text: String,
    pub chunk_position: u32,
    pub score: f32,
}

/// Full-text search index using Tantivy.
///
/// Supports both document-level and chunk-level indexing/search.
pub struct SearchIndex {
    index: Index,
    schema: Schema,
    // Document-level fields
    title_field: Field,
    body_field: Field,
    source_field: Field,
    document_id_field: Field,
    // Chunk-level fields
    chunk_id_field: Field,
    chunk_text_field: Field,
    chunk_position_field: Field,
    chunk_doc_id_field: Field,
    chunk_doc_title_field: Field,
}

impl SearchIndex {
    /// Create a new search index at the given directory.
    pub fn new(path: impl AsRef<Path>) -> Result<Self> {
        let (schema, fields) = Self::build_schema();

        // Create index directory if it doesn't exist
        std::fs::create_dir_all(path.as_ref())
            .map_err(|e| ClowdError::search(format!("Failed to create index directory: {}", e)))?;

        let index = Index::create_in_dir(path.as_ref(), schema.clone())
            .or_else(|_| Index::open_in_dir(path.as_ref()))
            .map_err(|e| ClowdError::search(format!("Failed to create/open index: {}", e)))?;

        info!("Search index initialized at {:?}", path.as_ref());

        Ok(Self::from_index_and_fields(index, schema, fields))
    }

    /// Create an in-memory search index (for testing).
    pub fn in_memory() -> Result<Self> {
        let (schema, fields) = Self::build_schema();
        let index = Index::create_in_ram(schema.clone());

        Ok(Self::from_index_and_fields(index, schema, fields))
    }

    /// Build the combined schema for documents and chunks.
    fn build_schema() -> (Schema, IndexFields) {
        let mut schema_builder = Schema::builder();

        // Document-level fields
        let title_field = schema_builder.add_text_field("title", TEXT | STORED);
        let body_field = schema_builder.add_text_field("body", TEXT | STORED);
        let source_field = schema_builder.add_text_field("source", TEXT | STORED);
        let document_id_field = schema_builder.add_text_field("document_id", STRING | STORED);

        // Chunk-level fields
        let chunk_id_field = schema_builder.add_text_field("chunk_id", STRING | STORED);
        let chunk_text_field = schema_builder.add_text_field("chunk_text", TEXT | STORED);
        let chunk_position_field = schema_builder.add_u64_field("chunk_position", FAST | STORED);
        let chunk_doc_id_field = schema_builder.add_text_field("chunk_doc_id", STRING | STORED);
        let chunk_doc_title_field = schema_builder.add_text_field("chunk_doc_title", TEXT | STORED);

        let schema = schema_builder.build();

        let fields = IndexFields {
            title_field,
            body_field,
            source_field,
            document_id_field,
            chunk_id_field,
            chunk_text_field,
            chunk_position_field,
            chunk_doc_id_field,
            chunk_doc_title_field,
        };

        (schema, fields)
    }

    fn from_index_and_fields(index: Index, schema: Schema, fields: IndexFields) -> Self {
        Self {
            index,
            schema,
            title_field: fields.title_field,
            body_field: fields.body_field,
            source_field: fields.source_field,
            document_id_field: fields.document_id_field,
            chunk_id_field: fields.chunk_id_field,
            chunk_text_field: fields.chunk_text_field,
            chunk_position_field: fields.chunk_position_field,
            chunk_doc_id_field: fields.chunk_doc_id_field,
            chunk_doc_title_field: fields.chunk_doc_title_field,
        }
    }

    /// Get an index writer.
    pub fn writer(&self, heap_size: usize) -> Result<IndexWriter> {
        self.index
            .writer(heap_size)
            .map_err(|e| ClowdError::search(format!("Failed to create index writer: {}", e)))
    }

    /// Index a document (document-level, for full-document search).
    pub fn index_document(
        &self,
        writer: &mut IndexWriter,
        document_id: DocumentId,
        title: &str,
        body: &str,
        source: Option<&str>,
    ) -> Result<()> {
        let doc = doc!(
            self.document_id_field => document_id.to_string(),
            self.title_field => title,
            self.body_field => body,
            self.source_field => source.unwrap_or("")
        );

        writer
            .add_document(doc)
            .map_err(|e| ClowdError::search(format!("Failed to index document: {}", e)))?;

        debug!("Indexed document {} with title '{}'", document_id, title);
        Ok(())
    }

    /// Index a chunk (chunk-level, for RAG retrieval).
    ///
    /// # Arguments
    /// * `writer` - The index writer
    /// * `document_id` - Parent document ID
    /// * `chunk_id` - Unique chunk ID
    /// * `chunk_text` - The text content of the chunk
    /// * `chunk_position` - Position of this chunk within the document
    /// * `doc_title` - Title of the parent document (for result display)
    pub fn index_chunk(
        &self,
        writer: &mut IndexWriter,
        document_id: DocumentId,
        chunk_id: ChunkId,
        chunk_text: &str,
        chunk_position: u32,
        doc_title: &str,
    ) -> Result<()> {
        let doc = doc!(
            self.chunk_id_field => chunk_id.to_string(),
            self.chunk_doc_id_field => document_id.to_string(),
            self.chunk_text_field => chunk_text,
            self.chunk_position_field => chunk_position as u64,
            self.chunk_doc_title_field => doc_title
        );

        writer
            .add_document(doc)
            .map_err(|e| ClowdError::search(format!("Failed to index chunk: {}", e)))?;

        debug!(
            "Indexed chunk {} (doc: {}, pos: {})",
            chunk_id, document_id, chunk_position
        );
        Ok(())
    }

    /// Delete a document and all its chunks from the index.
    pub fn delete_document(&self, writer: &mut IndexWriter, document_id: DocumentId) -> Result<()> {
        let doc_id_str = document_id.to_string();

        // Delete document-level entry
        let doc_term = tantivy::Term::from_field_text(self.document_id_field, &doc_id_str);
        writer.delete_term(doc_term);

        // Delete all chunks for this document
        let chunk_doc_term = tantivy::Term::from_field_text(self.chunk_doc_id_field, &doc_id_str);
        writer.delete_term(chunk_doc_term);

        debug!("Deleted document {} and its chunks from index", document_id);
        Ok(())
    }

    /// Delete a specific chunk from the index.
    pub fn delete_chunk(&self, writer: &mut IndexWriter, chunk_id: ChunkId) -> Result<()> {
        let term = tantivy::Term::from_field_text(self.chunk_id_field, &chunk_id.to_string());
        writer.delete_term(term);
        Ok(())
    }

    /// Commit changes to the index.
    pub fn commit(&self, writer: &mut IndexWriter) -> Result<()> {
        writer
            .commit()
            .map_err(|e| ClowdError::search(format!("Failed to commit index: {}", e)))?;
        debug!("Index committed");
        Ok(())
    }

    /// Search for documents (document-level search).
    pub fn search(&self, query_str: &str, limit: usize) -> Result<Vec<SearchResult>> {
        if query_str.trim().is_empty() {
            return Ok(Vec::new());
        }

        let reader = self
            .index
            .reader_builder()
            .reload_policy(ReloadPolicy::OnCommitWithDelay)
            .try_into()
            .map_err(|e| ClowdError::search(format!("Failed to create reader: {}", e)))?;

        let searcher = reader.searcher();

        let query_parser =
            QueryParser::for_index(&self.index, vec![self.title_field, self.body_field]);

        let query = query_parser
            .parse_query(query_str)
            .map_err(|e| ClowdError::search(format!("Failed to parse query: {}", e)))?;

        let top_docs = searcher
            .search(&query, &TopDocs::with_limit(limit).order_by_score())
            .map_err(|e| ClowdError::search(format!("Search failed: {}", e)))?;

        let mut results = Vec::new();

        for (score, doc_address) in top_docs {
            let retrieved_doc: tantivy::TantivyDocument = searcher
                .doc(doc_address)
                .map_err(|e| ClowdError::search(format!("Failed to retrieve document: {}", e)))?;

            // Skip chunk documents (they have chunk_id_field set)
            if retrieved_doc.get_first(self.chunk_id_field).is_some() {
                continue;
            }

            let document_id = retrieved_doc
                .get_first(self.document_id_field)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .parse()
                .unwrap_or_default();

            let title = retrieved_doc
                .get_first(self.title_field)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            let snippet = retrieved_doc
                .get_first(self.body_field)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .chars()
                .take(200)
                .collect::<String>();

            results.push(SearchResult {
                document_id,
                title,
                snippet,
                score,
            });
        }

        debug!(
            "Document search for '{}' returned {} results",
            query_str,
            results.len()
        );

        Ok(results)
    }

    /// Search for chunks (chunk-level search for RAG retrieval).
    ///
    /// This searches over the chunk_text field and returns matching chunks
    /// with their metadata.
    pub fn search_chunks(&self, query_str: &str, limit: usize) -> Result<Vec<ChunkSearchResult>> {
        if query_str.trim().is_empty() {
            return Ok(Vec::new());
        }

        let reader = self
            .index
            .reader_builder()
            .reload_policy(ReloadPolicy::OnCommitWithDelay)
            .try_into()
            .map_err(|e| ClowdError::search(format!("Failed to create reader: {}", e)))?;

        let searcher = reader.searcher();

        // Search over chunk text and document title
        let query_parser = QueryParser::for_index(
            &self.index,
            vec![self.chunk_text_field, self.chunk_doc_title_field],
        );

        let query = query_parser
            .parse_query(query_str)
            .map_err(|e| ClowdError::search(format!("Failed to parse query: {}", e)))?;

        let top_docs = searcher
            .search(&query, &TopDocs::with_limit(limit).order_by_score())
            .map_err(|e| ClowdError::search(format!("Chunk search failed: {}", e)))?;

        let mut results = Vec::new();

        for (score, doc_address) in top_docs {
            let retrieved_doc: tantivy::TantivyDocument = searcher
                .doc(doc_address)
                .map_err(|e| ClowdError::search(format!("Failed to retrieve document: {}", e)))?;

            // Only process chunk documents (they have chunk_id_field set)
            let chunk_id = match retrieved_doc.get_first(self.chunk_id_field) {
                Some(v) => v.as_str().unwrap_or("").parse().unwrap_or_default(),
                None => continue, // Skip document-level entries
            };

            let document_id = retrieved_doc
                .get_first(self.chunk_doc_id_field)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .parse()
                .unwrap_or_default();

            let title = retrieved_doc
                .get_first(self.chunk_doc_title_field)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            let chunk_text = retrieved_doc
                .get_first(self.chunk_text_field)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            let chunk_position = retrieved_doc
                .get_first(self.chunk_position_field)
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;

            results.push(ChunkSearchResult {
                chunk_id,
                document_id,
                title,
                chunk_text,
                chunk_position,
                score,
            });
        }

        debug!(
            "Chunk search for '{}' returned {} results",
            query_str,
            results.len()
        );

        Ok(results)
    }

    /// Get the schema.
    pub fn schema(&self) -> &Schema {
        &self.schema
    }

    /// Get the underlying index for advanced operations.
    pub fn index(&self) -> &Index {
        &self.index
    }
}

/// Helper struct for field references during construction.
struct IndexFields {
    title_field: Field,
    body_field: Field,
    source_field: Field,
    document_id_field: Field,
    chunk_id_field: Field,
    chunk_text_field: Field,
    chunk_position_field: Field,
    chunk_doc_id_field: Field,
    chunk_doc_title_field: Field,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_index_and_search_document() {
        let index = SearchIndex::in_memory().unwrap();
        let mut writer = index.writer(50_000_000).unwrap();

        let doc_id = uuid::Uuid::new_v4();
        index
            .index_document(
                &mut writer,
                doc_id,
                "Test Document",
                "This is the body of the test document with some searchable content.",
                Some("test-source"),
            )
            .unwrap();

        index.commit(&mut writer).unwrap();

        let results = index.search("searchable", 10).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].document_id, doc_id);
        assert_eq!(results[0].title, "Test Document");
    }

    #[test]
    fn test_index_and_search_chunks() {
        let index = SearchIndex::in_memory().unwrap();
        let mut writer = index.writer(50_000_000).unwrap();

        let doc_id = uuid::Uuid::new_v4();
        let chunk1_id = uuid::Uuid::new_v4();
        let chunk2_id = uuid::Uuid::new_v4();
        let chunk3_id = uuid::Uuid::new_v4();

        // Index multiple chunks
        index
            .index_chunk(
                &mut writer,
                doc_id,
                chunk1_id,
                "Machine learning is a subset of artificial intelligence.",
                0,
                "AI Basics",
            )
            .unwrap();

        index
            .index_chunk(
                &mut writer,
                doc_id,
                chunk2_id,
                "Neural networks are inspired by biological brains.",
                1,
                "AI Basics",
            )
            .unwrap();

        index
            .index_chunk(
                &mut writer,
                doc_id,
                chunk3_id,
                "Rust is a systems programming language focused on safety.",
                2,
                "AI Basics",
            )
            .unwrap();

        index.commit(&mut writer).unwrap();

        // Search for "learning" - should find chunk1
        let results = index.search_chunks("learning", 10).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].chunk_id, chunk1_id);
        assert_eq!(results[0].chunk_position, 0);

        // Search for "neural" - should find chunk2
        let results = index.search_chunks("neural", 10).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].chunk_id, chunk2_id);

        // Search for "programming" - should find chunk3
        let results = index.search_chunks("programming", 10).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].chunk_id, chunk3_id);
    }

    #[test]
    fn test_delete_document_removes_chunks() {
        let index = SearchIndex::in_memory().unwrap();
        let mut writer = index.writer(50_000_000).unwrap();

        let doc_id = uuid::Uuid::new_v4();
        let chunk_id = uuid::Uuid::new_v4();

        index
            .index_document(&mut writer, doc_id, "Test Doc", "Test body", None)
            .unwrap();

        index
            .index_chunk(
                &mut writer,
                doc_id,
                chunk_id,
                "Chunk content here",
                0,
                "Test Doc",
            )
            .unwrap();

        index.commit(&mut writer).unwrap();

        // Verify we can find the chunk
        let results = index.search_chunks("content", 10).unwrap();
        assert_eq!(results.len(), 1);

        // Delete the document
        index.delete_document(&mut writer, doc_id).unwrap();
        index.commit(&mut writer).unwrap();

        // Chunk should be gone
        let results = index.search_chunks("content", 10).unwrap();
        assert!(results.is_empty());
    }

    #[test]
    fn test_empty_query() {
        let index = SearchIndex::in_memory().unwrap();

        let results = index.search("", 10).unwrap();
        assert!(results.is_empty());

        let results = index.search_chunks("   ", 10).unwrap();
        assert!(results.is_empty());
    }

    #[test]
    fn test_chunk_search_returns_metadata() {
        let index = SearchIndex::in_memory().unwrap();
        let mut writer = index.writer(50_000_000).unwrap();

        let doc_id = uuid::Uuid::new_v4();
        let chunk_id = uuid::Uuid::new_v4();

        index
            .index_chunk(
                &mut writer,
                doc_id,
                chunk_id,
                "The quick brown fox jumps over the lazy dog.",
                42,
                "Fox Document",
            )
            .unwrap();

        index.commit(&mut writer).unwrap();

        let results = index.search_chunks("fox", 10).unwrap();
        assert_eq!(results.len(), 1);

        let result = &results[0];
        assert_eq!(result.chunk_id, chunk_id);
        assert_eq!(result.document_id, doc_id);
        assert_eq!(result.title, "Fox Document");
        assert_eq!(result.chunk_position, 42);
        assert!(result.chunk_text.contains("fox"));
        assert!(result.score > 0.0);
    }
}
