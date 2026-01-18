//! Rhai function bindings for scripting.
//!
//! This module provides the bridges between Rhai scripts and clowd functionality.

pub mod context;
pub mod llm;
pub mod tools;

pub use context::register_context_functions;
pub use llm::register_llm_functions;
pub use tools::register_tool_functions;
