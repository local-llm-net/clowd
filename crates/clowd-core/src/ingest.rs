//! Document ingestion pipeline.
//!
//! Orchestrates the full document processing workflow:
//! 1. Create document record
//! 2. Convert document (if needed)
//! 3. Chunk content
//! 4. Generate embeddings
//! 5. Store in vector database
//! 6. Index in full-text search
//! 7. Update document status

use crate::chunking::{chunk_text, ChunkingConfig};
use crate::conversion::{convert_file, DocumentFormat};
use crate::types::{Chunk, Document, DocumentId, DocumentStatus};
use crate::Result;
use std::path::Path;

/// Statistics from an ingestion operation.
#[derive(Debug, Clone, Default)]
pub struct IngestionStats {
    /// Number of chunks created.
    pub chunks_created: usize,
    /// Number of embeddings generated.
    pub embeddings_generated: usize,
    /// Number of chunks indexed in full-text search.
    pub chunks_indexed: usize,
    /// Total characters processed.
    pub total_chars: usize,
    /// Processing time in milliseconds.
    pub processing_time_ms: u64,
}

/// Options for document ingestion.
#[derive(Debug, Clone)]
pub struct IngestionOptions {
    /// Configuration for text chunking.
    pub chunking_config: ChunkingConfig,
    /// Whether to generate embeddings.
    pub generate_embeddings: bool,
    /// Whether to index in full-text search.
    pub index_fulltext: bool,
    /// Source identifier (e.g., "file", "web", "manual").
    pub source: Option<String>,
}

impl Default for IngestionOptions {
    fn default() -> Self {
        Self {
            chunking_config: ChunkingConfig::default(),
            generate_embeddings: true,
            index_fulltext: true,
            source: None,
        }
    }
}

impl IngestionOptions {
    /// Create options with a specific source.
    pub fn with_source(source: impl Into<String>) -> Self {
        Self {
            source: Some(source.into()),
            ..Default::default()
        }
    }

    /// Disable embedding generation.
    pub fn without_embeddings(mut self) -> Self {
        self.generate_embeddings = false;
        self
    }

    /// Disable full-text indexing.
    pub fn without_fulltext(mut self) -> Self {
        self.index_fulltext = false;
        self
    }

    /// Set custom chunking configuration.
    pub fn with_chunking(mut self, config: ChunkingConfig) -> Self {
        self.chunking_config = config;
        self
    }
}

/// Result of preparing a document for ingestion.
///
/// This contains all the data needed for the various storage backends
/// to persist the document. The actual persistence is handled by the
/// storage layer.
#[derive(Debug)]
pub struct PreparedDocument {
    /// The document metadata.
    pub document: Document,
    /// The chunked content.
    pub chunks: Vec<Chunk>,
    /// The original full text.
    pub full_text: String,
    /// Ingestion options used.
    pub options: IngestionOptions,
}

impl PreparedDocument {
    /// Get the document ID.
    pub fn id(&self) -> DocumentId {
        self.document.id
    }

    /// Get the number of chunks.
    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    /// Get chunk texts for embedding.
    pub fn chunk_texts(&self) -> Vec<&str> {
        self.chunks.iter().map(|c| c.text.as_str()).collect()
    }
}

/// Prepare a document for ingestion.
///
/// This handles the CPU-bound work of creating the document record and
/// chunking the content. The actual storage operations should be handled
/// separately by the appropriate storage backends.
///
/// # Example
/// ```
/// use clowd_core::ingest::{prepare_document, IngestionOptions};
///
/// let prepared = prepare_document(
///     "My Document",
///     "This is the content of my document...",
///     IngestionOptions::default(),
/// ).unwrap();
///
/// println!("Created {} chunks", prepared.chunk_count());
/// ```
pub fn prepare_document(
    title: impl Into<String>,
    content: impl Into<String>,
    options: IngestionOptions,
) -> Result<PreparedDocument> {
    let title = title.into();
    let content = content.into();

    // Create the document record
    let mut document = Document::new(&title);
    document.source = options.source.clone();
    document.status = DocumentStatus::Processing;

    // Chunk the content
    let chunks = chunk_text(document.id, &content, &options.chunking_config);

    Ok(PreparedDocument {
        document,
        chunks,
        full_text: content,
        options,
    })
}

/// Batch prepare multiple documents.
pub fn prepare_documents(
    documents: Vec<(String, String)>, // (title, content) pairs
    options: IngestionOptions,
) -> Result<Vec<PreparedDocument>> {
    documents
        .into_iter()
        .map(|(title, content)| prepare_document(title, content, options.clone()))
        .collect()
}

/// Prepare a file for ingestion with automatic format conversion.
///
/// Automatically detects the file format and converts it to text before
/// chunking. Supports PDF, DOCX, HTML, Markdown, and plain text.
///
/// # Example
/// ```rust,no_run
/// use clowd_core::ingest::{prepare_file, IngestionOptions};
///
/// let prepared = prepare_file("/path/to/document.pdf", IngestionOptions::default()).unwrap();
/// println!("Extracted {} chunks from PDF", prepared.chunk_count());
/// ```
pub fn prepare_file(
    path: impl AsRef<Path>,
    options: IngestionOptions,
) -> Result<PreparedDocument> {
    let path = path.as_ref();

    // Convert the file to text
    let conversion_result = convert_file(path)?;

    // Use extracted title or fall back to filename
    let title = conversion_result.title.unwrap_or_else(|| {
        path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled")
            .to_string()
    });

    // Use file path as source if not specified
    let mut options = options;
    if options.source.is_none() {
        options.source = path.to_str().map(|s| s.to_string());
    }

    // Select appropriate chunking config based on format
    let options = match conversion_result.format {
        DocumentFormat::Markdown => options.with_chunking(ChunkingConfig::for_markdown()),
        _ => options,
    };

    prepare_document(title, conversion_result.text, options)
}

/// Prepare multiple files for ingestion.
pub fn prepare_files(
    paths: impl IntoIterator<Item = impl AsRef<Path>>,
    options: IngestionOptions,
) -> Result<Vec<PreparedDocument>> {
    paths
        .into_iter()
        .map(|path| prepare_file(path, options.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_prepare_document() {
        let prepared = prepare_document(
            "Test Document",
            "This is the content of the test document.",
            IngestionOptions::default(),
        )
        .unwrap();

        assert_eq!(prepared.document.title, "Test Document");
        assert_eq!(prepared.document.status, DocumentStatus::Processing);
        assert!(!prepared.chunks.is_empty());
    }

    #[test]
    fn test_prepare_document_with_source() {
        let options = IngestionOptions::with_source("test-file.txt");
        let prepared = prepare_document("Test", "Content", options).unwrap();

        assert_eq!(prepared.document.source, Some("test-file.txt".to_string()));
    }

    #[test]
    fn test_prepare_document_chunks_long_text() {
        let long_content = "Word ".repeat(500); // ~2500 characters
        let options = IngestionOptions::default()
            .with_chunking(ChunkingConfig::with_size(200));

        let prepared = prepare_document("Long Doc", &long_content, options).unwrap();

        // Should have multiple chunks
        assert!(prepared.chunk_count() > 1);

        // All chunks should reference the same document
        for chunk in &prepared.chunks {
            assert_eq!(chunk.document_id, prepared.document.id);
        }
    }

    #[test]
    fn test_chunk_texts() {
        let prepared = prepare_document(
            "Test",
            "First chunk content. Second chunk content.",
            IngestionOptions::default(),
        )
        .unwrap();

        let texts = prepared.chunk_texts();
        assert!(!texts.is_empty());
        assert!(texts[0].contains("chunk content"));
    }

    #[test]
    fn test_batch_prepare() {
        let docs = vec![
            ("Doc 1".to_string(), "Content 1".to_string()),
            ("Doc 2".to_string(), "Content 2".to_string()),
            ("Doc 3".to_string(), "Content 3".to_string()),
        ];

        let prepared = prepare_documents(docs, IngestionOptions::default()).unwrap();
        assert_eq!(prepared.len(), 3);

        // Each document should have unique IDs
        let ids: Vec<_> = prepared.iter().map(|p| p.id()).collect();
        assert_eq!(ids.len(), 3);
        assert_ne!(ids[0], ids[1]);
        assert_ne!(ids[1], ids[2]);
    }

    #[test]
    fn test_options_builder() {
        let options = IngestionOptions::with_source("web")
            .without_embeddings()
            .without_fulltext()
            .with_chunking(ChunkingConfig::for_code());

        assert_eq!(options.source, Some("web".to_string()));
        assert!(!options.generate_embeddings);
        assert!(!options.index_fulltext);
        assert_eq!(options.chunking_config.chunk_size, 1000);
    }
}
