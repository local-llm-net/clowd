//! SQLite storage implementation.

use crate::migrations::run_migrations;
use crate::traits::Storage;
use clowd_core::{
    ChatSession, Chunk, ChunkId, ClowdError, DocFilter, Document, DocumentId, Job, JobFilter,
    JobId, Result, SessionId, StoredMessage,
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
        let conn = Connection::open_in_memory().map_err(|e| {
            ClowdError::storage(format!("Failed to open in-memory database: {}", e))
        })?;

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
        let mut sql =
            "SELECT id, title, source, created_at, updated_at, status FROM documents".to_string();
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
        conn.execute(
            "DELETE FROM documents WHERE id = ?1",
            params![id.to_string()],
        )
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
                    payload: row
                        .get::<_, Option<String>>(3)?
                        .map(|s| serde_json::from_str(&s).unwrap()),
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
        let mut sql =
            "SELECT id, job_type, state, payload, created_at, updated_at FROM jobs".to_string();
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
                    payload: row
                        .get::<_, Option<String>>(3)?
                        .map(|s| serde_json::from_str(&s).unwrap()),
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

    // ---- Chat session methods ----

    fn create_session(&self, session: &ChatSession) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO chat_sessions (id, title, model_id, created_at, updated_at, is_archived)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                session.id,
                session.title,
                session.model_id,
                session.created_at.timestamp(),
                session.updated_at.timestamp(),
                session.is_archived as i32,
            ],
        )
        .map_err(|e| ClowdError::storage(format!("Failed to create session: {}", e)))?;
        Ok(())
    }

    fn update_session(&self, session: &ChatSession) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE chat_sessions SET title = ?2, model_id = ?3, updated_at = ?4, is_archived = ?5
             WHERE id = ?1",
            params![
                session.id,
                session.title,
                session.model_id,
                session.updated_at.timestamp(),
                session.is_archived as i32,
            ],
        )
        .map_err(|e| ClowdError::storage(format!("Failed to update session: {}", e)))?;
        Ok(())
    }

    fn get_session(&self, id: &SessionId) -> Result<Option<ChatSession>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT id, title, model_id, created_at, updated_at, is_archived FROM chat_sessions WHERE id = ?1")
            .map_err(|e| ClowdError::storage(format!("Failed to prepare query: {}", e)))?;

        let result = stmt
            .query_row(params![id], |row| {
                Ok(ChatSession {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    model_id: row.get(2)?,
                    created_at: chrono::DateTime::from_timestamp(row.get(3)?, 0)
                        .unwrap()
                        .with_timezone(&chrono::Utc),
                    updated_at: chrono::DateTime::from_timestamp(row.get(4)?, 0)
                        .unwrap()
                        .with_timezone(&chrono::Utc),
                    is_archived: row.get::<_, i32>(5)? != 0,
                })
            })
            .optional()
            .map_err(|e| ClowdError::storage(format!("Failed to get session: {}", e)))?;

        Ok(result)
    }

    fn list_sessions(&self, limit: usize) -> Result<Vec<ChatSession>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT id, title, model_id, created_at, updated_at, is_archived
                 FROM chat_sessions
                 WHERE is_archived = 0
                 ORDER BY updated_at DESC
                 LIMIT ?1",
            )
            .map_err(|e| ClowdError::storage(format!("Failed to prepare query: {}", e)))?;

        let sessions = stmt
            .query_map(params![limit as i64], |row| {
                Ok(ChatSession {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    model_id: row.get(2)?,
                    created_at: chrono::DateTime::from_timestamp(row.get(3)?, 0)
                        .unwrap()
                        .with_timezone(&chrono::Utc),
                    updated_at: chrono::DateTime::from_timestamp(row.get(4)?, 0)
                        .unwrap()
                        .with_timezone(&chrono::Utc),
                    is_archived: row.get::<_, i32>(5)? != 0,
                })
            })
            .map_err(|e| ClowdError::storage(format!("Failed to execute query: {}", e)))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| ClowdError::storage(format!("Failed to collect sessions: {}", e)))?;

        Ok(sessions)
    }

    fn delete_session(&self, id: &SessionId) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        // Messages will be deleted via ON DELETE CASCADE
        conn.execute("DELETE FROM chat_sessions WHERE id = ?1", params![id])
            .map_err(|e| ClowdError::storage(format!("Failed to delete session: {}", e)))?;
        Ok(())
    }

    // ---- Chat message methods ----

    fn append_message(&self, msg: &StoredMessage) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO chat_messages (id, session_id, role, content, created_at, position)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                msg.id,
                msg.session_id,
                msg.role,
                msg.content,
                msg.created_at.timestamp(),
                msg.position,
            ],
        )
        .map_err(|e| ClowdError::storage(format!("Failed to append message: {}", e)))?;
        Ok(())
    }

    fn get_messages(&self, session_id: &SessionId) -> Result<Vec<StoredMessage>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT id, session_id, role, content, created_at, position
                 FROM chat_messages
                 WHERE session_id = ?1
                 ORDER BY position ASC",
            )
            .map_err(|e| ClowdError::storage(format!("Failed to prepare query: {}", e)))?;

        let messages = stmt
            .query_map(params![session_id], |row| {
                Ok(StoredMessage {
                    id: row.get(0)?,
                    session_id: row.get(1)?,
                    role: row.get(2)?,
                    content: row.get(3)?,
                    created_at: chrono::DateTime::from_timestamp(row.get(4)?, 0)
                        .unwrap()
                        .with_timezone(&chrono::Utc),
                    position: row.get(5)?,
                })
            })
            .map_err(|e| ClowdError::storage(format!("Failed to execute query: {}", e)))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| ClowdError::storage(format!("Failed to collect messages: {}", e)))?;

        Ok(messages)
    }

    fn update_message_content(&self, message_id: &str, content: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE chat_messages SET content = ?2 WHERE id = ?1",
            params![message_id, content],
        )
        .map_err(|e| ClowdError::storage(format!("Failed to update message: {}", e)))?;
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

    #[test]
    fn test_chat_session_crud() {
        let storage = SqliteStorage::in_memory().unwrap();
        storage.init().unwrap();

        // Create session
        let session = ChatSession::new("Test Chat");
        storage.create_session(&session).unwrap();

        // Get session
        let retrieved = storage.get_session(&session.id).unwrap().unwrap();
        assert_eq!(retrieved.title, "Test Chat");

        // List sessions
        let sessions = storage.list_sessions(10).unwrap();
        assert_eq!(sessions.len(), 1);

        // Add messages
        let msg1 = StoredMessage::new(session.id.clone(), "user", "Hello!", 0);
        let msg2 = StoredMessage::new(session.id.clone(), "assistant", "Hi there!", 1);
        storage.append_message(&msg1).unwrap();
        storage.append_message(&msg2).unwrap();

        // Get messages
        let messages = storage.get_messages(&session.id).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[1].role, "assistant");

        // Update message content
        storage
            .update_message_content(&msg2.id, "Updated response!")
            .unwrap();
        let messages = storage.get_messages(&session.id).unwrap();
        assert_eq!(messages[1].content, "Updated response!");

        // Delete session (should cascade to messages)
        storage.delete_session(&session.id).unwrap();
        assert!(storage.get_session(&session.id).unwrap().is_none());
        assert!(storage.get_messages(&session.id).unwrap().is_empty());
    }
}
