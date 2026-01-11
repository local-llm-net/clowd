//! Tantivy search index management.

use clowd_core::{ClowdError, DocumentId, Result};
use std::path::Path;
use tantivy::collector::TopDocs;
use tantivy::query::QueryParser;
use tantivy::schema::{Schema, STORED, TEXT, Field, Value};
use tantivy::{doc, Index, IndexWriter, ReloadPolicy};
use tracing::info;

/// A search result from the index.
#[derive(Debug, Clone)]
pub struct SearchResult {
    pub document_id: DocumentId,
    pub title: String,
    pub snippet: String,
    pub score: f32,
}

/// Full-text search index using Tantivy.
pub struct SearchIndex {
    index: Index,
    schema: Schema,
    title_field: Field,
    body_field: Field,
    source_field: Field,
    document_id_field: Field,
}

impl SearchIndex {
    /// Create a new search index at the given directory.
    pub fn new(path: impl AsRef<Path>) -> Result<Self> {
        let mut schema_builder = Schema::builder();

        let title_field = schema_builder.add_text_field("title", TEXT | STORED);
        let body_field = schema_builder.add_text_field("body", TEXT | STORED);
        let source_field = schema_builder.add_text_field("source", TEXT | STORED);
        let document_id_field = schema_builder.add_text_field("document_id", STORED);

        let schema = schema_builder.build();

        // Create index directory if it doesn't exist
        std::fs::create_dir_all(path.as_ref())
            .map_err(|e| ClowdError::search(format!("Failed to create index directory: {}", e)))?;

        let index = Index::create_in_dir(path.as_ref(), schema.clone())
            .or_else(|_| Index::open_in_dir(path.as_ref()))
            .map_err(|e| ClowdError::search(format!("Failed to create/open index: {}", e)))?;

        info!("Search index initialized");

        Ok(Self {
            index,
            schema,
            title_field,
            body_field,
            source_field,
            document_id_field,
        })
    }

    /// Create an in-memory search index (for testing).
    pub fn in_memory() -> Result<Self> {
        let mut schema_builder = Schema::builder();

        let title_field = schema_builder.add_text_field("title", TEXT | STORED);
        let body_field = schema_builder.add_text_field("body", TEXT | STORED);
        let source_field = schema_builder.add_text_field("source", TEXT | STORED);
        let document_id_field = schema_builder.add_text_field("document_id", STORED);

        let schema = schema_builder.build();
        let index = Index::create_in_ram(schema.clone());

        Ok(Self {
            index,
            schema,
            title_field,
            body_field,
            source_field,
            document_id_field,
        })
    }

    /// Get an index writer.
    pub fn writer(&self, heap_size: usize) -> Result<IndexWriter> {
        self.index
            .writer(heap_size)
            .map_err(|e| ClowdError::search(format!("Failed to create index writer: {}", e)))
    }

    /// Index a document.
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

        Ok(())
    }

    /// Delete a document from the index.
    pub fn delete_document(&self, writer: &mut IndexWriter, document_id: DocumentId) -> Result<()> {
        let term = tantivy::Term::from_field_text(self.document_id_field, &document_id.to_string());
        writer.delete_term(term);
        Ok(())
    }

    /// Commit changes to the index.
    pub fn commit(&self, writer: &mut IndexWriter) -> Result<()> {
        writer
            .commit()
            .map_err(|e| ClowdError::search(format!("Failed to commit index: {}", e)))?;
        Ok(())
    }

    /// Search the index.
    pub fn search(&self, query_str: &str, limit: usize) -> Result<Vec<SearchResult>> {
        let reader = self
            .index
            .reader_builder()
            .reload_policy(ReloadPolicy::OnCommitWithDelay)
            .try_into()
            .map_err(|e| ClowdError::search(format!("Failed to create reader: {}", e)))?;

        let searcher = reader.searcher();

        let query_parser = QueryParser::for_index(&self.index, vec![self.title_field, self.body_field]);

        let query = query_parser
            .parse_query(query_str)
            .map_err(|e| ClowdError::search(format!("Failed to parse query: {}", e)))?;

        let top_docs = searcher
            .search(&query, &TopDocs::with_limit(limit))
            .map_err(|e| ClowdError::search(format!("Search failed: {}", e)))?;

        let mut results = Vec::new();

        for (score, doc_address) in top_docs {
            let retrieved_doc: tantivy::TantivyDocument = searcher
                .doc(doc_address)
                .map_err(|e| ClowdError::search(format!("Failed to retrieve document: {}", e)))?;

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

        Ok(results)
    }

    /// Get the schema.
    pub fn schema(&self) -> &Schema {
        &self.schema
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_index_and_search() {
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
    }
}
