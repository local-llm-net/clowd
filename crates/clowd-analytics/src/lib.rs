//! clowd-analytics: Analytics and metrics using DuckDB.

pub mod duckdb_impl;
pub mod traits;

pub use duckdb_impl::DuckDbAnalytics;
pub use traits::Analytics;
