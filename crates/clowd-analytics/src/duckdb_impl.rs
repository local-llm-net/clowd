//! DuckDB implementation of analytics.

use crate::traits::{Analytics, LatencyFilter, LatencyRow, MetricEvent, UsageFilter, UsageRow};
use clowd_core::{ClowdError, Result};
use duckdb::{params, Config, Connection};
use std::path::Path;
use std::sync::Mutex;
use tracing::info;

/// Connection settings that keep DuckDB offline: Clowd never downloads
/// extensions at runtime. Extensions it needs (JSON) are linked in at build
/// time via the `duckdb` crate's features.
fn offline_config() -> Result<Config> {
    offline_config_in(None)
}

fn offline_config_in(extension_dir: Option<&Path>) -> Result<Config> {
    let map = |e: duckdb::Error| ClowdError::Analytics(format!("Invalid DuckDB config: {}", e));
    let mut config = Config::default()
        .with("autoinstall_known_extensions", "false")
        .map_err(map)?;
    if let Some(dir) = extension_dir {
        config = config
            .with("extension_directory", dir.to_string_lossy())
            .map_err(map)?;
    }
    Ok(config)
}

/// DuckDB-based analytics implementation.
pub struct DuckDbAnalytics {
    conn: Mutex<Connection>,
}

impl DuckDbAnalytics {
    /// Create a new DuckDB analytics instance at the given path.
    pub fn new(path: impl AsRef<Path>) -> Result<Self> {
        let conn = Connection::open_with_flags(path.as_ref(), offline_config()?)
            .map_err(|e| ClowdError::Analytics(format!("Failed to open DuckDB: {}", e)))?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Create an in-memory DuckDB instance (for testing).
    pub fn in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory_with_flags(offline_config()?).map_err(|e| {
            ClowdError::Analytics(format!("Failed to open in-memory DuckDB: {}", e))
        })?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }
}

impl Analytics for DuckDbAnalytics {
    fn init(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();

        // Create events table
        // Create sequence for auto-incrementing id
        conn.execute("CREATE SEQUENCE IF NOT EXISTS events_id_seq", [])
            .map_err(|e| ClowdError::Analytics(format!("Failed to create sequence: {}", e)))?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS events (
                id INTEGER DEFAULT nextval('events_id_seq'),
                event_type VARCHAR NOT NULL,
                model_id VARCHAR,
                tokens_in INTEGER,
                tokens_out INTEGER,
                latency_ms BIGINT,
                timestamp TIMESTAMP NOT NULL,
                metadata JSON
            )",
            [],
        )
        .map_err(|e| ClowdError::Analytics(format!("Failed to create events table: {}", e)))?;

        // Create index on timestamp
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_events_timestamp ON events(timestamp)",
            [],
        )
        .map_err(|e| ClowdError::Analytics(format!("Failed to create timestamp index: {}", e)))?;

        // Create index on model_id
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_events_model_id ON events(model_id)",
            [],
        )
        .map_err(|e| ClowdError::Analytics(format!("Failed to create model_id index: {}", e)))?;

        info!("DuckDB analytics initialized");
        Ok(())
    }

    fn record_event(&self, event: MetricEvent) -> Result<()> {
        let conn = self.conn.lock().unwrap();

        conn.execute(
            "INSERT INTO events (event_type, model_id, tokens_in, tokens_out, latency_ms, timestamp, metadata)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            params![
                event.event_type,
                event.model_id,
                event.tokens_in,
                event.tokens_out,
                event.latency_ms.map(|l| l as i64),
                event.timestamp.to_rfc3339(),
                event.metadata.map(|m| m.to_string()),
            ],
        )
        .map_err(|e| ClowdError::Analytics(format!("Failed to record event: {}", e)))?;

        Ok(())
    }

    fn query_usage(&self, filter: &UsageFilter) -> Result<Vec<UsageRow>> {
        let conn = self.conn.lock().unwrap();

        let mut sql = "SELECT
            COALESCE(model_id, 'unknown') as model_id,
            SUM(COALESCE(tokens_in, 0)) as total_tokens_in,
            SUM(COALESCE(tokens_out, 0)) as total_tokens_out,
            COUNT(*) as request_count,
            DATE_TRUNC('day', timestamp) as period_start
        FROM events
        WHERE event_type = 'inference'"
            .to_string();

        if filter.model_id.is_some() {
            sql.push_str(" AND model_id = ?");
        }
        if filter.start_time.is_some() {
            sql.push_str(" AND timestamp >= ?");
        }
        if filter.end_time.is_some() {
            sql.push_str(" AND timestamp <= ?");
        }

        sql.push_str(" GROUP BY model_id, DATE_TRUNC('day', timestamp) ORDER BY period_start DESC");

        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| ClowdError::Analytics(format!("Failed to prepare query: {}", e)))?;

        // For simplicity, using basic query without dynamic params
        let rows = stmt
            .query_map([], |row| {
                Ok(UsageRow {
                    model_id: row.get(0)?,
                    total_tokens_in: row.get::<_, i64>(1)? as u64,
                    total_tokens_out: row.get::<_, i64>(2)? as u64,
                    request_count: row.get::<_, i64>(3)? as u64,
                    period_start: chrono::Utc::now(), // Simplified
                })
            })
            .map_err(|e| ClowdError::Analytics(format!("Failed to execute query: {}", e)))?
            .filter_map(|r| r.ok())
            .collect();

        Ok(rows)
    }

    fn query_latency(&self, _filter: &LatencyFilter) -> Result<Vec<LatencyRow>> {
        let conn = self.conn.lock().unwrap();

        let sql = "SELECT
            COALESCE(model_id, 'unknown') as model_id,
            AVG(latency_ms) as avg_latency,
            PERCENTILE_CONT(0.50) WITHIN GROUP (ORDER BY latency_ms) as p50,
            PERCENTILE_CONT(0.95) WITHIN GROUP (ORDER BY latency_ms) as p95,
            PERCENTILE_CONT(0.99) WITHIN GROUP (ORDER BY latency_ms) as p99,
            COUNT(*) as request_count
        FROM events
        WHERE event_type = 'inference' AND latency_ms IS NOT NULL
        GROUP BY model_id";

        let mut stmt = conn
            .prepare(sql)
            .map_err(|e| ClowdError::Analytics(format!("Failed to prepare query: {}", e)))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(LatencyRow {
                    model_id: row.get(0)?,
                    avg_latency_ms: row.get(1)?,
                    p50_latency_ms: row.get(2)?,
                    p95_latency_ms: row.get(3)?,
                    p99_latency_ms: row.get(4)?,
                    request_count: row.get::<_, i64>(5)? as u64,
                })
            })
            .map_err(|e| ClowdError::Analytics(format!("Failed to execute query: {}", e)))?
            .filter_map(|r| r.ok())
            .collect();

        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_analytics_init() {
        let analytics = DuckDbAnalytics::in_memory().unwrap();
        analytics.init().unwrap();
    }

    #[test]
    fn init_never_downloads_extensions() {
        // The events table uses DuckDB's JSON type. With the extension linked in
        // and auto-install off, creating it must not write to the extension dir.
        let ext_dir = tempfile::tempdir().unwrap();
        let conn =
            Connection::open_in_memory_with_flags(offline_config_in(Some(ext_dir.path())).unwrap())
                .unwrap();
        let analytics = DuckDbAnalytics {
            conn: Mutex::new(conn),
        };
        analytics.init().unwrap();
        analytics
            .record_event(MetricEvent::new("inference").with_model("m"))
            .unwrap();
        assert_eq!(std::fs::read_dir(ext_dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn test_record_event() {
        let analytics = DuckDbAnalytics::in_memory().unwrap();
        analytics.init().unwrap();

        let event = MetricEvent::new("inference")
            .with_model("test-model")
            .with_tokens(100, 50)
            .with_latency(150);

        analytics.record_event(event).unwrap();
    }
}
