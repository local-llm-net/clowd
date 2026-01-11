//! Vector storage using sqlite-vec for similarity search.
//!
//! Note: sqlite-vec integration requires the sqlite-vec extension to be loaded.
//! This module provides the interface; actual vector operations will be implemented
//! once the extension is properly integrated.

use crate::traits::VectorStorage;
use clowd_core::{ChunkId, ClowdError, Result, SimilarityResult};
use rusqlite::Connection;
use std::sync::Mutex;
use tracing::{info, warn};

/// SQLite-vec based vector storage implementation.
pub struct SqliteVecStorage {
    conn: Mutex<Connection>,
    dimension: usize,
}

impl SqliteVecStorage {
    /// Create a new vector storage with the given connection and embedding dimension.
    pub fn new(conn: Connection, dimension: usize) -> Self {
        Self {
            conn: Mutex::new(conn),
            dimension,
        }
    }

    /// Create an in-memory vector storage (for testing).
    pub fn in_memory(dimension: usize) -> Result<Self> {
        let conn = Connection::open_in_memory()
            .map_err(|e| ClowdError::storage(format!("Failed to open in-memory database: {}", e)))?;
        Ok(Self::new(conn, dimension))
    }

    /// Try to load the sqlite-vec extension.
    fn try_load_extension(conn: &Connection) -> Result<bool> {
        // sqlite-vec extension loading would go here
        // For now, we'll use a fallback table-based approach
        warn!("sqlite-vec extension not loaded, using fallback storage");
        Ok(false)
    }
}

impl VectorStorage for SqliteVecStorage {
    fn init(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();

        // Try to load sqlite-vec extension
        let has_vec = Self::try_load_extension(&conn)?;

        if has_vec {
            // Create virtual table using sqlite-vec
            // This would be: CREATE VIRTUAL TABLE vec_embeddings USING vec0(...)
            info!("Using sqlite-vec for vector storage");
        } else {
            // Fallback: store vectors as blobs and do brute-force search
            conn.execute(
                "CREATE TABLE IF NOT EXISTS embeddings (
                    chunk_id TEXT PRIMARY KEY,
                    vector BLOB NOT NULL
                )",
                [],
            )
            .map_err(|e| ClowdError::storage(format!("Failed to create embeddings table: {}", e)))?;

            info!("Using fallback blob storage for vectors");
        }

        Ok(())
    }

    fn insert_embedding(&self, chunk_id: ChunkId, vector: &[f32]) -> Result<()> {
        if vector.len() != self.dimension {
            return Err(ClowdError::storage(format!(
                "Vector dimension mismatch: expected {}, got {}",
                self.dimension,
                vector.len()
            )));
        }

        let conn = self.conn.lock().unwrap();

        // Convert vector to bytes
        let bytes: Vec<u8> = vector
            .iter()
            .flat_map(|f| f.to_le_bytes())
            .collect();

        conn.execute(
            "INSERT INTO embeddings (chunk_id, vector) VALUES (?1, ?2)
             ON CONFLICT(chunk_id) DO UPDATE SET vector = excluded.vector",
            rusqlite::params![chunk_id.to_string(), bytes],
        )
        .map_err(|e| ClowdError::storage(format!("Failed to insert embedding: {}", e)))?;

        Ok(())
    }

    fn search_similar(&self, query_vector: &[f32], limit: usize) -> Result<Vec<SimilarityResult>> {
        if query_vector.len() != self.dimension {
            return Err(ClowdError::storage(format!(
                "Query vector dimension mismatch: expected {}, got {}",
                self.dimension,
                query_vector.len()
            )));
        }

        let conn = self.conn.lock().unwrap();

        // Fallback: brute-force cosine similarity search
        let mut stmt = conn
            .prepare("SELECT chunk_id, vector FROM embeddings")
            .map_err(|e| ClowdError::storage(format!("Failed to prepare query: {}", e)))?;

        let mut results: Vec<SimilarityResult> = stmt
            .query_map([], |row| {
                let chunk_id: String = row.get(0)?;
                let bytes: Vec<u8> = row.get(1)?;
                Ok((chunk_id, bytes))
            })
            .map_err(|e| ClowdError::storage(format!("Failed to execute query: {}", e)))?
            .filter_map(|r| r.ok())
            .map(|(chunk_id, bytes)| {
                let stored_vector: Vec<f32> = bytes
                    .chunks_exact(4)
                    .map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap()))
                    .collect();

                let score = cosine_similarity(query_vector, &stored_vector);
                SimilarityResult {
                    chunk_id: chunk_id.parse().unwrap(),
                    score,
                }
            })
            .collect();

        // Sort by score descending and take top results
        results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        results.truncate(limit);

        Ok(results)
    }

    fn delete_embedding(&self, chunk_id: ChunkId) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM embeddings WHERE chunk_id = ?1",
            rusqlite::params![chunk_id.to_string()],
        )
        .map_err(|e| ClowdError::storage(format!("Failed to delete embedding: {}", e)))?;
        Ok(())
    }

    fn delete_embeddings_for_document(&self, chunk_ids: &[ChunkId]) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        for chunk_id in chunk_ids {
            conn.execute(
                "DELETE FROM embeddings WHERE chunk_id = ?1",
                rusqlite::params![chunk_id.to_string()],
            )
            .map_err(|e| ClowdError::storage(format!("Failed to delete embedding: {}", e)))?;
        }
        Ok(())
    }
}

/// Compute cosine similarity between two vectors.
fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return 0.0;
    }

    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();

    if norm_a == 0.0 || norm_b == 0.0 {
        return 0.0;
    }

    dot / (norm_a * norm_b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cosine_similarity() {
        let a = vec![1.0, 0.0, 0.0];
        let b = vec![1.0, 0.0, 0.0];
        assert!((cosine_similarity(&a, &b) - 1.0).abs() < 0.0001);

        let c = vec![0.0, 1.0, 0.0];
        assert!((cosine_similarity(&a, &c) - 0.0).abs() < 0.0001);
    }

    #[test]
    fn test_vector_storage() {
        let storage = SqliteVecStorage::in_memory(3).unwrap();
        storage.init().unwrap();

        let chunk_id = uuid::Uuid::new_v4();
        let vector = vec![1.0, 0.0, 0.0];

        storage.insert_embedding(chunk_id, &vector).unwrap();

        let results = storage.search_similar(&vector, 10).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].chunk_id, chunk_id);
        assert!((results[0].score - 1.0).abs() < 0.0001);

        storage.delete_embedding(chunk_id).unwrap();
        let results = storage.search_similar(&vector, 10).unwrap();
        assert!(results.is_empty());
    }
}
