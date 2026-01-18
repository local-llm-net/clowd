//! Vector storage using sqlite-vec for similarity search.
//!
//! Provides efficient KNN search when sqlite-vec extension is available,
//! with automatic fallback to brute-force search when not.

use crate::traits::VectorStorage;
use clowd_core::{ChunkId, ClowdError, Result, SimilarityResult};
use rusqlite::Connection;
use std::sync::Mutex;
use tracing::{debug, info, warn};

/// SQLite-vec based vector storage implementation.
pub struct SqliteVecStorage {
    conn: Mutex<Connection>,
    dimension: usize,
    /// Whether sqlite-vec extension is loaded.
    has_vec_extension: bool,
}

impl SqliteVecStorage {
    /// Create a new vector storage with the given connection and embedding dimension.
    pub fn new(conn: Connection, dimension: usize) -> Self {
        Self {
            conn: Mutex::new(conn),
            dimension,
            has_vec_extension: false,
        }
    }

    /// Create an in-memory vector storage (for testing).
    pub fn in_memory(dimension: usize) -> Result<Self> {
        let conn = Connection::open_in_memory()
            .map_err(|e| ClowdError::storage(format!("Failed to open in-memory database: {}", e)))?;
        Ok(Self::new(conn, dimension))
    }

    /// Try to load the sqlite-vec extension from common paths.
    ///
    /// Returns true if successfully loaded, false otherwise.
    fn try_load_extension(conn: &Connection) -> Result<bool> {
        // Enable extension loading (unsafe but required for dynamic loading)
        unsafe {
            if let Err(e) = conn.load_extension_enable() {
                warn!("Failed to enable extension loading: {}", e);
                return Ok(false);
            }
        }

        // Common paths where sqlite-vec might be installed
        let extension_paths = [
            "vec0",                           // In system path
            "./vec0",                         // Current directory
            "/usr/local/lib/vec0",            // macOS/Linux local
            "/usr/lib/sqlite3/vec0",          // Debian/Ubuntu
            "/usr/lib/x86_64-linux-gnu/vec0", // Some Linux distros
            "/opt/homebrew/lib/vec0",         // Homebrew on Apple Silicon
            "/usr/local/opt/sqlite-vec/vec0", // Homebrew on Intel Mac
        ];

        for path in extension_paths {
            debug!("Trying to load sqlite-vec from: {}", path);
            // Safety: We're loading a known extension path; the extension must be trusted
            let result = unsafe { conn.load_extension(path, None) };
            match result {
                Ok(()) => {
                    info!("Loaded sqlite-vec extension from: {}", path);
                    // Disable extension loading after successful load
                    let _ = conn.load_extension_disable();
                    return Ok(true);
                }
                Err(e) => {
                    debug!("Failed to load from {}: {}", path, e);
                }
            }
        }

        // Disable extension loading on failure
        let _ = conn.load_extension_disable();
        warn!("sqlite-vec extension not found, using fallback storage");
        Ok(false)
    }

    /// Convert a float vector to bytes for storage.
    fn vector_to_bytes(vector: &[f32]) -> Vec<u8> {
        vector.iter().flat_map(|f| f.to_le_bytes()).collect()
    }

    /// Convert bytes back to a float vector.
    fn bytes_to_vector(bytes: &[u8]) -> Vec<f32> {
        bytes
            .chunks_exact(4)
            .map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap()))
            .collect()
    }

    /// Check if sqlite-vec is available.
    pub fn has_vec_extension(&self) -> bool {
        self.has_vec_extension
    }

    /// Get the embedding dimension.
    pub fn dimension(&self) -> usize {
        self.dimension
    }
}

impl VectorStorage for SqliteVecStorage {
    fn init(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();

        // Try to load sqlite-vec extension
        let has_vec = Self::try_load_extension(&conn)?;

        // Store the result (need to use interior mutability pattern)
        // For now we'll re-check each time or initialize properly

        if has_vec {
            // Create virtual table using sqlite-vec
            // The format is: embedding float[N] where N is the dimension
            let create_sql = format!(
                "CREATE VIRTUAL TABLE IF NOT EXISTS vec_embeddings USING vec0(
                    chunk_id TEXT PRIMARY KEY,
                    embedding float[{}]
                )",
                self.dimension
            );

            conn.execute(&create_sql, [])
                .map_err(|e| ClowdError::storage(format!("Failed to create vec_embeddings table: {}", e)))?;

            info!(
                "Using sqlite-vec for vector storage (dimension: {})",
                self.dimension
            );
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

        // Store whether we have vec extension
        // Note: In a real implementation, we'd use a RefCell or similar
        // For now, we'll detect it again in methods that need it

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
        let bytes = Self::vector_to_bytes(vector);

        // Try sqlite-vec table first, fall back to blob table
        let result = conn.execute(
            "INSERT INTO vec_embeddings (chunk_id, embedding) VALUES (?1, ?2)
             ON CONFLICT(chunk_id) DO UPDATE SET embedding = excluded.embedding",
            rusqlite::params![chunk_id.to_string(), bytes],
        );

        match result {
            Ok(_) => {
                debug!(
                    "Inserted embedding for chunk {} using sqlite-vec",
                    chunk_id
                );
                Ok(())
            }
            Err(_) => {
                // Fall back to blob storage
                conn.execute(
                    "INSERT INTO embeddings (chunk_id, vector) VALUES (?1, ?2)
                     ON CONFLICT(chunk_id) DO UPDATE SET vector = excluded.vector",
                    rusqlite::params![chunk_id.to_string(), bytes],
                )
                .map_err(|e| ClowdError::storage(format!("Failed to insert embedding: {}", e)))?;

                debug!(
                    "Inserted embedding for chunk {} using blob storage",
                    chunk_id
                );
                Ok(())
            }
        }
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
        let query_bytes = Self::vector_to_bytes(query_vector);

        // Try sqlite-vec KNN search first
        let vec_result: std::result::Result<Vec<SimilarityResult>, rusqlite::Error> = (|| {
            // sqlite-vec uses MATCH for KNN search with L2 distance
            // Distance is returned in the special "distance" column
            let mut stmt = conn.prepare(
                "SELECT chunk_id, distance
                 FROM vec_embeddings
                 WHERE embedding MATCH ?1
                 ORDER BY distance
                 LIMIT ?2",
            )?;

            let results: Vec<SimilarityResult> = stmt
                .query_map(rusqlite::params![query_bytes, limit as i64], |row| {
                    let chunk_id: String = row.get(0)?;
                    let distance: f64 = row.get(1)?;
                    Ok((chunk_id, distance))
                })?
                .filter_map(|r| r.ok())
                .map(|(chunk_id, distance)| {
                    // Convert L2 distance to similarity score (0-1 range)
                    // Using exponential decay: score = exp(-distance)
                    // This maps distance=0 to score=1, and larger distances to smaller scores
                    let score = (-distance).exp() as f32;
                    SimilarityResult {
                        chunk_id: chunk_id.parse().unwrap_or_default(),
                        score,
                    }
                })
                .collect();

            Ok(results)
        })();

        match vec_result {
            Ok(results) => {
                debug!(
                    "sqlite-vec search returned {} results",
                    results.len()
                );
                Ok(results)
            }
            Err(e) => {
                debug!("sqlite-vec search failed ({}), trying fallback", e);
                // Fallback: brute-force cosine similarity search
                self.fallback_search(&conn, query_vector, limit)
            }
        }
    }

    fn delete_embedding(&self, chunk_id: ChunkId) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let chunk_id_str = chunk_id.to_string();

        // Try both tables
        let _ = conn.execute(
            "DELETE FROM vec_embeddings WHERE chunk_id = ?1",
            rusqlite::params![chunk_id_str],
        );

        let _ = conn.execute(
            "DELETE FROM embeddings WHERE chunk_id = ?1",
            rusqlite::params![chunk_id_str],
        );

        Ok(())
    }

    fn delete_embeddings_for_document(&self, chunk_ids: &[ChunkId]) -> Result<()> {
        let conn = self.conn.lock().unwrap();

        for chunk_id in chunk_ids {
            let chunk_id_str = chunk_id.to_string();

            let _ = conn.execute(
                "DELETE FROM vec_embeddings WHERE chunk_id = ?1",
                rusqlite::params![chunk_id_str],
            );

            let _ = conn.execute(
                "DELETE FROM embeddings WHERE chunk_id = ?1",
                rusqlite::params![chunk_id_str],
            );
        }

        Ok(())
    }
}

impl SqliteVecStorage {
    /// Fallback brute-force search when sqlite-vec is not available.
    fn fallback_search(
        &self,
        conn: &Connection,
        query_vector: &[f32],
        limit: usize,
    ) -> Result<Vec<SimilarityResult>> {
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
                let stored_vector = Self::bytes_to_vector(&bytes);
                let score = cosine_similarity(query_vector, &stored_vector);
                SimilarityResult {
                    chunk_id: chunk_id.parse().unwrap_or_default(),
                    score,
                }
            })
            .collect();

        // Sort by score descending and take top results
        results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        results.truncate(limit);

        debug!(
            "Fallback search returned {} results",
            results.len()
        );

        Ok(results)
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

        // Test normalized vectors (common in embeddings)
        let d = vec![0.6, 0.8, 0.0];
        let e = vec![0.6, 0.8, 0.0];
        assert!((cosine_similarity(&d, &e) - 1.0).abs() < 0.0001);
    }

    #[test]
    fn test_vector_bytes_conversion() {
        let original = vec![1.0_f32, 2.5, -3.7, 0.0];
        let bytes = SqliteVecStorage::vector_to_bytes(&original);
        let restored = SqliteVecStorage::bytes_to_vector(&bytes);

        for (a, b) in original.iter().zip(restored.iter()) {
            assert!((a - b).abs() < 0.0001);
        }
    }

    #[test]
    fn test_vector_storage_fallback() {
        let storage = SqliteVecStorage::in_memory(3).unwrap();
        storage.init().unwrap();

        let chunk_id = uuid::Uuid::new_v4();
        let vector = vec![1.0, 0.0, 0.0];

        storage.insert_embedding(chunk_id, &vector).unwrap();

        let results = storage.search_similar(&vector, 10).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].chunk_id, chunk_id);
        // Score should be high (close to 1.0) for identical vector
        assert!(results[0].score > 0.9);

        storage.delete_embedding(chunk_id).unwrap();
        let results = storage.search_similar(&vector, 10).unwrap();
        assert!(results.is_empty());
    }

    #[test]
    fn test_dimension_validation() {
        let storage = SqliteVecStorage::in_memory(3).unwrap();
        storage.init().unwrap();

        let chunk_id = uuid::Uuid::new_v4();
        let wrong_dim_vector = vec![1.0, 0.0]; // Only 2 dimensions

        let result = storage.insert_embedding(chunk_id, &wrong_dim_vector);
        assert!(result.is_err());

        let query_result = storage.search_similar(&wrong_dim_vector, 10);
        assert!(query_result.is_err());
    }

    #[test]
    fn test_multiple_vectors_search() {
        let storage = SqliteVecStorage::in_memory(3).unwrap();
        storage.init().unwrap();

        // Insert three vectors
        let id1 = uuid::Uuid::new_v4();
        let id2 = uuid::Uuid::new_v4();
        let id3 = uuid::Uuid::new_v4();

        storage.insert_embedding(id1, &[1.0, 0.0, 0.0]).unwrap();
        storage.insert_embedding(id2, &[0.9, 0.1, 0.0]).unwrap(); // Similar to id1
        storage.insert_embedding(id3, &[0.0, 1.0, 0.0]).unwrap(); // Orthogonal

        // Search for vector similar to id1
        let results = storage.search_similar(&[1.0, 0.0, 0.0], 10).unwrap();
        assert_eq!(results.len(), 3);

        // First result should be id1 (exact match)
        assert_eq!(results[0].chunk_id, id1);
        assert!(results[0].score > 0.99);

        // Second should be id2 (similar)
        assert_eq!(results[1].chunk_id, id2);
        assert!(results[1].score > 0.9);

        // Third should be id3 (orthogonal, score near 0)
        assert_eq!(results[2].chunk_id, id3);
        assert!(results[2].score < 0.1);
    }
}
