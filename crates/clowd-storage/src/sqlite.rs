//! SQLite storage implementation.

use crate::migrations::run_migrations;
use crate::traits::Storage;
use clowd_core::{
    Chunk, ChunkId, ClowdError, DocFilter, Document, DocumentId, DocumentStatus,
    Job, JobFilter, JobId, JobState, JobType, Result,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::Mutex;
use tracing::info;

/// SQLite-based storage implementation.
pub struct SqliteStorage {
    conn: Mutex<Connection>,
}

impl SqliteStorage {
    /// Create a new SQLite storage at the given path.
    pub fn new(path: impl AsRef<Path>) -> Result<Self> {
        let conn = Connection::open(path.as_ref())
            .map_err(|e| ClowdError::storage(format!("Failed to open database: {}", e)))?;

        // Enable foreign keys
        conn.execute("PRAGMA foreign_keys = ON", [])
            .map_err(|e| ClowdError::storage(format!("Failed to enable foreign keys: {}", e)))?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Create an in-memory SQLite storage (for testing).
    pub fn in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()
            .map_err(|e| ClowdError::storage(format!("Failed to open in-memory database: {}", e)))?;

        conn.execute("PRAGMA foreign_keys = ON", [])
            .map_err(|e| ClowdError::storage(format!("Failed to enable foreign keys: {}", e)))?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }
}

impl Storage for SqliteStorage {
    fn init(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        run_migrations(&conn)?;
        info!("SQLite storage initialized");
        Ok(())
    }

    fn upsert_document(&self, doc: &Document) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO documents (id, title, source, created_at, updated_at, status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
                title = excluded.title,
                source = excluded.source,
                updated_at = excluded.updated_at,
                status = excluded.status",
            params![
                doc.id.to_string(),
                doc.title,
                doc.source,
                doc.created_at.timestamp(),
                doc.updated_at.timestamp(),
                serde_json::to_string(&doc.status).unwrap(),
            ],
        )
        .map_err(|e| ClowdError::storage(format!("Failed to upsert document: {}", e)))?;
        Ok(())
    }

    fn get_document(&self, id: DocumentId) -> Result<Option<Document>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT id, title, source, created_at, updated_at, status FROM documents WHERE id = ?1")
            .map_err(|e| ClowdError::storage(format!("Failed to prepare query: {}", e)))?;

        let result = stmt
            .query_row(params![id.to_string()], |row| {
                Ok(Document {
                    id: row.get::<_, String>(0)?.parse().unwrap(),
                    title: row.get(1)?,
                    source: row.get(2)?,
                    created_at: chrono::DateTime::from_timestamp(row.get(3)?, 0)
                        .unwrap()
                        .with_timezone(&chrono::Utc),
                    updated_at: chrono::DateTime::from_timestamp(row.get(4)?, 0)
                        .unwrap()
                        .with_timezone(&chrono::Utc),
                    status: serde_json::from_str(&row.get::<_, String>(5)?).unwrap(),
                })
            })
            .optional()
            .map_err(|e| ClowdError::storage(format!("Failed to get document: {}", e)))?;

        Ok(result)
    }

    fn list_documents(&self, filter: &DocFilter) -> Result<Vec<Document>> {
        let conn = self.conn.lock().unwrap();
        let mut sql = "SELECT id, title, source, created_at, updated_at, status FROM documents".to_string();
        let mut conditions = Vec::new();

        if filter.status.is_some() {
            conditions.push("status = ?1");
        }

        if !conditions.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&conditions.join(" AND "));
        }

        sql.push_str(" ORDER BY created_at DESC");

        if let Some(limit) = filter.limit {
            sql.push_str(&format!(" LIMIT {}", limit));
        }
        if let Some(offset) = filter.offset {
            sql.push_str(&format!(" OFFSET {}", offset));
        }

        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| ClowdError::storage(format!("Failed to prepare query: {}", e)))?;

        let rows = if let Some(status) = &filter.status {
            stmt.query(params![serde_json::to_string(status).unwrap()])
        } else {
            stmt.query([])
        }
        .map_err(|e| ClowdError::storage(format!("Failed to execute query: {}", e)))?;

        let documents = rows
            .mapped(|row| {
                Ok(Document {
                    id: row.get::<_, String>(0)?.parse().unwrap(),
                    title: row.get(1)?,
                    source: row.get(2)?,
                    created_at: chrono::DateTime::from_timestamp(row.get(3)?, 0)
                        .unwrap()
                        .with_timezone(&chrono::Utc),
                    updated_at: chrono::DateTime::from_timestamp(row.get(4)?, 0)
                        .unwrap()
                        .with_timezone(&chrono::Utc),
                    status: serde_json::from_str(&row.get::<_, String>(5)?).unwrap(),
                })
            })
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| ClowdError::storage(format!("Failed to collect documents: {}", e)))?;

        Ok(documents)
    }

    fn delete_document(&self, id: DocumentId) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM documents WHERE id = ?1", params![id.to_string()])
            .map_err(|e| ClowdError::storage(format!("Failed to delete document: {}", e)))?;
        Ok(())
    }

    fn insert_chunks(&self, chunks: &[Chunk]) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        for chunk in chunks {
            conn.execute(
                "INSERT INTO chunks (id, document_id, text, position) VALUES (?1, ?2, ?3, ?4)",
                params![
                    chunk.id.to_string(),
                    chunk.document_id.to_string(),
                    chunk.text,
                    chunk.position,
                ],
            )
            .map_err(|e| ClowdError::storage(format!("Failed to insert chunk: {}", e)))?;
        }
        Ok(())
    }

    fn get_chunks(&self, document_id: DocumentId) -> Result<Vec<Chunk>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT id, document_id, text, position FROM chunks WHERE document_id = ?1 ORDER BY position")
            .map_err(|e| ClowdError::storage(format!("Failed to prepare query: {}", e)))?;

        let chunks = stmt
            .query_map(params![document_id.to_string()], |row| {
                Ok(Chunk {
                    id: row.get::<_, String>(0)?.parse().unwrap(),
                    document_id: row.get::<_, String>(1)?.parse().unwrap(),
                    text: row.get(2)?,
                    position: row.get(3)?,
                })
            })
            .map_err(|e| ClowdError::storage(format!("Failed to execute query: {}", e)))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| ClowdError::storage(format!("Failed to collect chunks: {}", e)))?;

        Ok(chunks)
    }

    fn upsert_job(&self, job: &Job) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO jobs (id, job_type, state, payload, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
                state = excluded.state,
                payload = excluded.payload,
                updated_at = excluded.updated_at",
            params![
                job.id.to_string(),
                serde_json::to_string(&job.job_type).unwrap(),
                serde_json::to_string(&job.state).unwrap(),
                job.payload.as_ref().map(|p| p.to_string()),
                job.created_at.timestamp(),
                job.updated_at.timestamp(),
            ],
        )
        .map_err(|e| ClowdError::storage(format!("Failed to upsert job: {}", e)))?;
        Ok(())
    }

    fn get_job(&self, id: JobId) -> Result<Option<Job>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT id, job_type, state, payload, created_at, updated_at FROM jobs WHERE id = ?1")
            .map_err(|e| ClowdError::storage(format!("Failed to prepare query: {}", e)))?;

        let result = stmt
            .query_row(params![id.to_string()], |row| {
                Ok(Job {
                    id: row.get::<_, String>(0)?.parse().unwrap(),
                    job_type: serde_json::from_str(&row.get::<_, String>(1)?).unwrap(),
                    state: serde_json::from_str(&row.get::<_, String>(2)?).unwrap(),
                    payload: row.get::<_, Option<String>>(3)?.map(|s| serde_json::from_str(&s).unwrap()),
                    created_at: chrono::DateTime::from_timestamp(row.get(4)?, 0)
                        .unwrap()
                        .with_timezone(&chrono::Utc),
                    updated_at: chrono::DateTime::from_timestamp(row.get(5)?, 0)
                        .unwrap()
                        .with_timezone(&chrono::Utc),
                })
            })
            .optional()
            .map_err(|e| ClowdError::storage(format!("Failed to get job: {}", e)))?;

        Ok(result)
    }

    fn list_jobs(&self, filter: &JobFilter) -> Result<Vec<Job>> {
        let conn = self.conn.lock().unwrap();
        let mut sql = "SELECT id, job_type, state, payload, created_at, updated_at FROM jobs".to_string();
        let mut conditions = Vec::new();
        let mut params_vec: Vec<String> = Vec::new();

        if let Some(state) = &filter.state {
            conditions.push(format!("state = ?{}", params_vec.len() + 1));
            params_vec.push(serde_json::to_string(state).unwrap());
        }

        if let Some(job_type) = &filter.job_type {
            conditions.push(format!("job_type = ?{}", params_vec.len() + 1));
            params_vec.push(serde_json::to_string(job_type).unwrap());
        }

        if !conditions.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&conditions.join(" AND "));
        }

        sql.push_str(" ORDER BY created_at DESC");

        if let Some(limit) = filter.limit {
            sql.push_str(&format!(" LIMIT {}", limit));
        }
        if let Some(offset) = filter.offset {
            sql.push_str(&format!(" OFFSET {}", offset));
        }

        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| ClowdError::storage(format!("Failed to prepare query: {}", e)))?;

        let params_refs: Vec<&dyn rusqlite::ToSql> = params_vec
            .iter()
            .map(|s| s as &dyn rusqlite::ToSql)
            .collect();

        let jobs = stmt
            .query_map(params_refs.as_slice(), |row| {
                Ok(Job {
                    id: row.get::<_, String>(0)?.parse().unwrap(),
                    job_type: serde_json::from_str(&row.get::<_, String>(1)?).unwrap(),
                    state: serde_json::from_str(&row.get::<_, String>(2)?).unwrap(),
                    payload: row.get::<_, Option<String>>(3)?.map(|s| serde_json::from_str(&s).unwrap()),
                    created_at: chrono::DateTime::from_timestamp(row.get(4)?, 0)
                        .unwrap()
                        .with_timezone(&chrono::Utc),
                    updated_at: chrono::DateTime::from_timestamp(row.get(5)?, 0)
                        .unwrap()
                        .with_timezone(&chrono::Utc),
                })
            })
            .map_err(|e| ClowdError::storage(format!("Failed to execute query: {}", e)))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| ClowdError::storage(format!("Failed to collect jobs: {}", e)))?;

        Ok(jobs)
    }

    fn put_kv(&self, key: &str, value: &[u8]) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )
        .map_err(|e| ClowdError::storage(format!("Failed to put setting: {}", e)))?;
        Ok(())
    }

    fn get_kv(&self, key: &str) -> Result<Option<Vec<u8>>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT value FROM settings WHERE key = ?1")
            .map_err(|e| ClowdError::storage(format!("Failed to prepare query: {}", e)))?;

        let result = stmt
            .query_row(params![key], |row| row.get(0))
            .optional()
            .map_err(|e| ClowdError::storage(format!("Failed to get setting: {}", e)))?;

        Ok(result)
    }

    fn delete_kv(&self, key: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM settings WHERE key = ?1", params![key])
            .map_err(|e| ClowdError::storage(format!("Failed to delete setting: {}", e)))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_document_crud() {
        let storage = SqliteStorage::in_memory().unwrap();
        storage.init().unwrap();

        let doc = Document::new("Test Document");
        storage.upsert_document(&doc).unwrap();

        let retrieved = storage.get_document(doc.id).unwrap().unwrap();
        assert_eq!(retrieved.title, "Test Document");

        storage.delete_document(doc.id).unwrap();
        assert!(storage.get_document(doc.id).unwrap().is_none());
    }

    #[test]
    fn test_kv_store() {
        let storage = SqliteStorage::in_memory().unwrap();
        storage.init().unwrap();

        storage.put_kv("test_key", b"test_value").unwrap();
        let value = storage.get_kv("test_key").unwrap().unwrap();
        assert_eq!(value, b"test_value");

        storage.delete_kv("test_key").unwrap();
        assert!(storage.get_kv("test_key").unwrap().is_none());
    }
}
