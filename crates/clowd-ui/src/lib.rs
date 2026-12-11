//! Clowd UI - Tauri desktop application
//!
//! This crate provides the desktop UI for the Clowd local LLM application,
//! built with Tauri, Vue.js, and TailwindCSS.

pub mod api;
pub mod commands;
pub mod error;
pub mod events;
pub mod models;
pub mod remote;
pub mod state;
pub mod utils;

pub use api::*;
pub use commands::*;
pub use error::*;
pub use events::*;
pub use state::*;
