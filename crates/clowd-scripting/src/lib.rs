//! clowd-scripting: Rhai scripting engine for building and testing AI agents.
//!
//! This crate provides a scripting environment with:
//! - LLM generation functions (text, JSON mode, thinking mode)
//! - Web search via DuckDuckGo
//! - Chat context access
//! - Script loading from files or inline execution

pub mod bindings;
pub mod engine;
pub mod error;
pub mod search;

pub use engine::{ScriptContext, ScriptResult, ScriptingEngine};
pub use error::ScriptError;
pub use search::{duckduckgo_search, SearchResult};

// Re-export rhai for advanced usage
pub use rhai;
