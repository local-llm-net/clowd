//! clowd-ui: Iced-based UI for the clowd application.
//!
//! This crate provides the main UI components and the application entry point
//! using the Iced GUI framework with an Elm-like architecture.

// Re-export dependencies that the binary might need
pub use clowd_core;
pub use clowd_storage;
pub use clowd_analytics;
pub use clowd_inference;
pub use clowd_search;
pub use clowd_audio;
pub use clowd_tools;
pub use clowd_api;
