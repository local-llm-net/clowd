//! Tauri command modules

pub mod api_server;
pub mod chat;
pub mod documents;
pub mod models;
pub mod search;
pub mod settings;
pub mod system;
pub mod tools;
pub mod transcribe;

// Re-export all commands for convenience
pub use api_server::*;
pub use chat::*;
pub use documents::*;
pub use models::*;
pub use search::*;
pub use settings::*;
pub use system::*;
pub use tools::*;
pub use transcribe::*;
