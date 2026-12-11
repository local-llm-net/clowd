//! Database migrations for SQLite schema.

use clowd_core::{ClowdError, Result};
use rusqlite::Connection;
use tracing::info;

/// Current schema version.
const CURRENT_VERSION: i32 = 2;

/// Run all pending migrations.
pub fn run_migrations(conn: &Connection) -> Result<()> {
    // Create migrations table if it doesn't exist
    conn.execute(
        "CREATE TABLE IF NOT EXISTS migrations (
            version INTEGER PRIMARY KEY,
            applied_at INTEGER NOT NULL
        )",
        [],
    )
    .map_err(|e| ClowdError::storage(format!("Failed to create migrations table: {}", e)))?;

    let current_version = get_current_version(conn)?;
    info!(
        "Current schema version: {} (latest: {})",
        current_version, CURRENT_VERSION
    );

    if current_version < 1 {
        migrate_v1(conn)?;
    }
    if current_version < 2 {
        migrate_v2(conn)?;
    }

    Ok(())
}

fn get_current_version(conn: &Connection) -> Result<i32> {
    let version: Option<i32> = conn
        .query_row("SELECT MAX(version) FROM migrations", [], |row| row.get(0))
        .map_err(|e| ClowdError::storage(format!("Failed to get schema version: {}", e)))?;

    Ok(version.unwrap_or(0))
}

fn record_migration(conn: &Connection, version: i32) -> Result<()> {
    let now = chrono::Utc::now().timestamp();
    conn.execute(
        "INSERT INTO migrations (version, applied_at) VALUES (?1, ?2)",
        rusqlite::params![version, now],
    )
    .map_err(|e| ClowdError::storage(format!("Failed to record migration: {}", e)))?;
    Ok(())
}

fn migrate_v1(conn: &Connection) -> Result<()> {
    info!("Applying migration v1: initial schema");

    // Documents table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS documents (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            source TEXT,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            status TEXT NOT NULL
        )",
        [],
    )
    .map_err(|e| ClowdError::storage(format!("Failed to create documents table: {}", e)))?;

    // Chunks table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS chunks (
            id TEXT PRIMARY KEY,
            document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
            text TEXT NOT NULL,
            position INTEGER NOT NULL
        )",
        [],
    )
    .map_err(|e| ClowdError::storage(format!("Failed to create chunks table: {}", e)))?;

    // Index on chunks.document_id
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_chunks_document_id ON chunks(document_id)",
        [],
    )
    .map_err(|e| ClowdError::storage(format!("Failed to create chunks index: {}", e)))?;

    // Models table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS models (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            path TEXT NOT NULL,
            size_bytes INTEGER NOT NULL,
            quantization TEXT,
            model_type TEXT NOT NULL,
            status TEXT NOT NULL
        )",
        [],
    )
    .map_err(|e| ClowdError::storage(format!("Failed to create models table: {}", e)))?;

    // Jobs table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS jobs (
            id TEXT PRIMARY KEY,
            job_type TEXT NOT NULL,
            state TEXT NOT NULL,
            payload TEXT,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        )",
        [],
    )
    .map_err(|e| ClowdError::storage(format!("Failed to create jobs table: {}", e)))?;

    // Index on jobs.state
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_jobs_state ON jobs(state)",
        [],
    )
    .map_err(|e| ClowdError::storage(format!("Failed to create jobs index: {}", e)))?;

    // Settings table (key-value store)
    conn.execute(
        "CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value BLOB
        )",
        [],
    )
    .map_err(|e| ClowdError::storage(format!("Failed to create settings table: {}", e)))?;

    record_migration(conn, 1)?;
    info!("Migration v1 applied successfully");

    Ok(())
}

fn migrate_v2(conn: &Connection) -> Result<()> {
    info!("Applying migration v2: chat history tables");

    // Chat sessions table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS chat_sessions (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            model_id TEXT,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            is_archived INTEGER DEFAULT 0
        )",
        [],
    )
    .map_err(|e| ClowdError::storage(format!("Failed to create chat_sessions table: {}", e)))?;

    // Index on updated_at for sorting sessions by recency
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_sessions_updated ON chat_sessions(updated_at DESC)",
        [],
    )
    .map_err(|e| ClowdError::storage(format!("Failed to create sessions index: {}", e)))?;

    // Chat messages table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS chat_messages (
            id TEXT PRIMARY KEY,
            session_id TEXT NOT NULL,
            role TEXT NOT NULL,
            content TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            position INTEGER NOT NULL,
            FOREIGN KEY (session_id) REFERENCES chat_sessions(id) ON DELETE CASCADE
        )",
        [],
    )
    .map_err(|e| ClowdError::storage(format!("Failed to create chat_messages table: {}", e)))?;

    // Index on session_id and position for efficient message retrieval
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_messages_session ON chat_messages(session_id, position)",
        [],
    )
    .map_err(|e| ClowdError::storage(format!("Failed to create messages index: {}", e)))?;

    record_migration(conn, 2)?;
    info!("Migration v2 applied successfully");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_migrations() {
        let conn = Connection::open_in_memory().unwrap();
        run_migrations(&conn).unwrap();

        // Verify tables exist
        let tables: Vec<String> = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<std::result::Result<_, _>>()
            .unwrap();

        assert!(tables.contains(&"documents".to_string()));
        assert!(tables.contains(&"chunks".to_string()));
        assert!(tables.contains(&"models".to_string()));
        assert!(tables.contains(&"jobs".to_string()));
        assert!(tables.contains(&"settings".to_string()));
        assert!(tables.contains(&"migrations".to_string()));
        // v2 tables
        assert!(tables.contains(&"chat_sessions".to_string()));
        assert!(tables.contains(&"chat_messages".to_string()));
    }
}
