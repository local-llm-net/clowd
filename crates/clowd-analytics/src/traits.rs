//! Analytics traits.

use chrono::{DateTime, Utc};
use clowd_core::Result;
use serde::{Deserialize, Serialize};

/// A metric event to record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricEvent {
    pub event_type: String,
    pub model_id: Option<String>,
    pub tokens_in: Option<u32>,
    pub tokens_out: Option<u32>,
    pub latency_ms: Option<u64>,
    pub timestamp: DateTime<Utc>,
    pub metadata: Option<serde_json::Value>,
}

impl MetricEvent {
    pub fn new(event_type: impl Into<String>) -> Self {
        Self {
            event_type: event_type.into(),
            model_id: None,
            tokens_in: None,
            tokens_out: None,
            latency_ms: None,
            timestamp: Utc::now(),
            metadata: None,
        }
    }

    pub fn with_model(mut self, model_id: impl Into<String>) -> Self {
        self.model_id = Some(model_id.into());
        self
    }

    pub fn with_tokens(mut self, tokens_in: u32, tokens_out: u32) -> Self {
        self.tokens_in = Some(tokens_in);
        self.tokens_out = Some(tokens_out);
        self
    }

    pub fn with_latency(mut self, latency_ms: u64) -> Self {
        self.latency_ms = Some(latency_ms);
        self
    }
}

/// Filter for usage queries.
#[derive(Debug, Default, Clone)]
pub struct UsageFilter {
    pub model_id: Option<String>,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
}

/// A row of usage data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageRow {
    pub model_id: String,
    pub total_tokens_in: u64,
    pub total_tokens_out: u64,
    pub request_count: u64,
    pub period_start: DateTime<Utc>,
}

/// Filter for latency queries.
#[derive(Debug, Default, Clone)]
pub struct LatencyFilter {
    pub model_id: Option<String>,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
}

/// A row of latency data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatencyRow {
    pub model_id: String,
    pub avg_latency_ms: f64,
    pub p50_latency_ms: f64,
    pub p95_latency_ms: f64,
    pub p99_latency_ms: f64,
    pub request_count: u64,
}

/// Analytics trait for metrics and reporting.
pub trait Analytics: Send + Sync {
    /// Initialize the analytics backend.
    fn init(&self) -> Result<()>;

    /// Record a metric event.
    fn record_event(&self, event: MetricEvent) -> Result<()>;

    /// Query usage statistics.
    fn query_usage(&self, filter: &UsageFilter) -> Result<Vec<UsageRow>>;

    /// Query latency statistics.
    fn query_latency(&self, filter: &LatencyFilter) -> Result<Vec<LatencyRow>>;
}
