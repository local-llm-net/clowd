//! Text chunking utilities for document processing.
//!
//! Implements recursive character text splitting for RAG applications.

use crate::types::{Chunk, DocumentId};

/// Configuration for text chunking.
#[derive(Debug, Clone)]
pub struct ChunkingConfig {
    /// Target size for each chunk in characters.
    pub chunk_size: usize,
    /// Number of characters to overlap between chunks.
    pub chunk_overlap: usize,
    /// Separators to split on, in order of priority.
    pub separators: Vec<String>,
    /// Minimum chunk size (smaller chunks will be merged).
    pub min_chunk_size: usize,
}

impl Default for ChunkingConfig {
    fn default() -> Self {
        Self {
            // ~250 tokens: big enough to carry context, small enough that
            // five retrieved chunks fit an 8K window next to the chat.
            chunk_size: 1000,
            chunk_overlap: 150,
            separators: vec![
                "\n\n".to_string(), // Paragraph breaks
                "\n".to_string(),   // Line breaks
                ". ".to_string(),   // Sentences
                "! ".to_string(),   // Exclamations
                "? ".to_string(),   // Questions
                "; ".to_string(),   // Semicolons
                ", ".to_string(),   // Commas
                " ".to_string(),    // Words
            ],
            min_chunk_size: 50,
        }
    }
}

impl ChunkingConfig {
    /// Create a configuration optimized for code.
    pub fn for_code() -> Self {
        Self {
            chunk_size: 1000,
            chunk_overlap: 100,
            separators: vec![
                "\n\n".to_string(),   // Function/class breaks
                "\n".to_string(),     // Line breaks
                "}\n".to_string(),    // Block ends
                ";\n".to_string(),    // Statement ends
                " ".to_string(),      // Words
            ],
            min_chunk_size: 100,
        }
    }

    /// Create a configuration for markdown documents.
    pub fn for_markdown() -> Self {
        Self {
            chunk_size: 800,
            chunk_overlap: 80,
            separators: vec![
                "\n## ".to_string(),  // H2 headers
                "\n### ".to_string(), // H3 headers
                "\n\n".to_string(),   // Paragraph breaks
                "\n- ".to_string(),   // List items
                "\n".to_string(),     // Line breaks
                ". ".to_string(),     // Sentences
                " ".to_string(),      // Words
            ],
            min_chunk_size: 50,
        }
    }

    /// Create a configuration with custom chunk size.
    pub fn with_size(chunk_size: usize) -> Self {
        Self {
            chunk_size,
            chunk_overlap: chunk_size / 10, // 10% overlap
            ..Default::default()
        }
    }
}

/// Split text into chunks for a document.
///
/// Uses recursive character text splitting to create overlapping chunks
/// that respect natural text boundaries.
pub fn chunk_text(
    document_id: DocumentId,
    text: &str,
    config: &ChunkingConfig,
) -> Vec<Chunk> {
    let text = text.trim();
    if text.is_empty() {
        return vec![];
    }

    // If text is already small enough, return as single chunk
    if text.len() <= config.chunk_size {
        return vec![Chunk::new(document_id, text, 0)];
    }

    // Split recursively
    let split_texts = recursive_split(text, &config.separators, config.chunk_size);

    // Create chunks with overlap
    create_chunks_with_overlap(document_id, &split_texts, config)
}

/// Recursively split text using the given separators.
fn recursive_split(text: &str, separators: &[String], chunk_size: usize) -> Vec<String> {
    if text.len() <= chunk_size || separators.is_empty() {
        return vec![text.to_string()];
    }

    let separator = &separators[0];
    let remaining_separators = &separators[1..];

    // Split by current separator
    let parts: Vec<&str> = text.split(separator).collect();

    let mut result = Vec::new();
    let mut current = String::new();

    for (i, part) in parts.iter().enumerate() {
        let part_with_sep = if i < parts.len() - 1 {
            format!("{}{}", part, separator)
        } else {
            part.to_string()
        };

        // Check if adding this part would exceed chunk size
        if current.len() + part_with_sep.len() > chunk_size && !current.is_empty() {
            // Current chunk is full, recursively split if needed
            if current.len() > chunk_size && !remaining_separators.is_empty() {
                result.extend(recursive_split(&current, remaining_separators, chunk_size));
            } else {
                result.push(current.trim().to_string());
            }
            current = part_with_sep;
        } else {
            current.push_str(&part_with_sep);
        }
    }

    // Don't forget the last chunk
    if !current.is_empty() {
        let current = current.trim().to_string();
        if current.len() > chunk_size && !remaining_separators.is_empty() {
            result.extend(recursive_split(&current, remaining_separators, chunk_size));
        } else if !current.is_empty() {
            result.push(current);
        }
    }

    result
}

/// Create chunks with overlap from split texts.
fn create_chunks_with_overlap(
    document_id: DocumentId,
    split_texts: &[String],
    config: &ChunkingConfig,
) -> Vec<Chunk> {
    if split_texts.is_empty() {
        return vec![];
    }

    // First pass: merge small chunks
    let mut merged = Vec::new();
    let mut current = String::new();

    for text in split_texts {
        if current.is_empty() {
            current = text.clone();
        } else if current.len() + text.len() + 1 <= config.chunk_size {
            // Merge small chunks
            current.push(' ');
            current.push_str(text);
        } else {
            merged.push(current);
            current = text.clone();
        }
    }
    if !current.is_empty() {
        merged.push(current);
    }

    // Second pass: create overlapping chunks
    let mut chunks = Vec::new();

    for (i, text) in merged.iter().enumerate() {
        // For all chunks except the first, prepend overlap from previous
        let chunk_text = if i > 0 && config.chunk_overlap > 0 {
            let prev = &merged[i - 1];
            let overlap_start = prev.len().saturating_sub(config.chunk_overlap);
            // Find the nearest valid UTF-8 character boundary
            let overlap_start = prev
                .char_indices()
                .map(|(idx, _)| idx)
                .find(|&idx| idx >= overlap_start)
                .unwrap_or(prev.len());
            let overlap = &prev[overlap_start..];
            format!("{}... {}", overlap.trim(), text)
        } else {
            text.clone()
        };

        // Skip chunks that are too small
        if chunk_text.len() >= config.min_chunk_size {
            chunks.push(Chunk::new(document_id, chunk_text, i as u32));
        }
    }

    // Handle edge case: if no valid chunks, return single chunk
    if chunks.is_empty() && !split_texts.is_empty() {
        let combined: String = split_texts.join(" ");
        chunks.push(Chunk::new(document_id, combined, 0));
    }

    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_small_text_single_chunk() {
        let doc_id = uuid::Uuid::new_v4();
        let config = ChunkingConfig::default();
        let text = "This is a short text.";

        let chunks = chunk_text(doc_id, text, &config);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].text, text);
        assert_eq!(chunks[0].position, 0);
    }

    #[test]
    fn test_empty_text() {
        let doc_id = uuid::Uuid::new_v4();
        let config = ChunkingConfig::default();

        let chunks = chunk_text(doc_id, "", &config);
        assert!(chunks.is_empty());

        let chunks = chunk_text(doc_id, "   ", &config);
        assert!(chunks.is_empty());
    }

    #[test]
    fn test_paragraph_splitting() {
        let doc_id = uuid::Uuid::new_v4();
        let config = ChunkingConfig {
            chunk_size: 80,
            chunk_overlap: 10,
            min_chunk_size: 20,
            ..Default::default()
        };

        let text = "First paragraph here with some content that is long enough to matter.\n\n\
                    Second paragraph with more content that needs to be split.\n\n\
                    Third paragraph also with content that extends the text.";

        let chunks = chunk_text(doc_id, text, &config);
        assert!(
            chunks.len() >= 2,
            "Expected at least 2 chunks, got {}",
            chunks.len()
        );

        // Each chunk should have sequential positions
        for (i, chunk) in chunks.iter().enumerate() {
            assert_eq!(chunk.position, i as u32);
            assert_eq!(chunk.document_id, doc_id);
        }
    }

    #[test]
    fn test_overlap() {
        let doc_id = uuid::Uuid::new_v4();
        let config = ChunkingConfig {
            chunk_size: 50,
            chunk_overlap: 10,
            min_chunk_size: 10,
            ..Default::default()
        };

        let text = "First sentence here. Second sentence here. Third sentence here. Fourth sentence.";

        let chunks = chunk_text(doc_id, text, &config);

        // Should have multiple chunks
        assert!(chunks.len() >= 2);

        // Later chunks should have overlap marker
        if chunks.len() > 1 {
            assert!(chunks[1].text.contains("..."));
        }
    }

    #[test]
    fn test_chunk_positions_sequential() {
        let doc_id = uuid::Uuid::new_v4();
        let config = ChunkingConfig::with_size(100);

        let long_text = "Word ".repeat(200); // 1000 characters

        let chunks = chunk_text(doc_id, &long_text, &config);

        // Verify positions are sequential
        for (i, chunk) in chunks.iter().enumerate() {
            assert_eq!(chunk.position, i as u32);
        }
    }

    #[test]
    fn test_min_chunk_size() {
        let doc_id = uuid::Uuid::new_v4();
        let config = ChunkingConfig {
            chunk_size: 100,
            chunk_overlap: 0,
            min_chunk_size: 50,
            ..Default::default()
        };

        let text = "A. B. C. D. E."; // Very short segments

        let chunks = chunk_text(doc_id, text, &config);

        // Should merge small segments into at least one valid chunk
        assert!(!chunks.is_empty());
    }

    #[test]
    fn test_code_config() {
        let config = ChunkingConfig::for_code();
        assert_eq!(config.chunk_size, 1000);
        assert_eq!(config.chunk_overlap, 100);
    }

    #[test]
    fn test_markdown_config() {
        let config = ChunkingConfig::for_markdown();
        assert!(config.separators.contains(&"\n## ".to_string()));
    }

    #[test]
    fn test_unicode_text() {
        let doc_id = uuid::Uuid::new_v4();
        let config = ChunkingConfig {
            chunk_size: 50,
            chunk_overlap: 10,
            min_chunk_size: 10,
            ..Default::default()
        };

        // Text with multi-byte Unicode characters (e.g., ˝, ‹, ›, Greek letters)
        let text = "The formula uses ˝five metrics‹ as shown: Γ, Δ, Θ, Λ, Π. Each symbol represents a different quality factor. The composite score combines these.";

        let chunks = chunk_text(doc_id, text, &config);

        // Should not panic and should produce valid chunks
        assert!(!chunks.is_empty());
        for chunk in &chunks {
            // Each chunk's text should be valid UTF-8 (it is, since it's a String)
            assert!(!chunk.text.is_empty());
        }
    }
}
