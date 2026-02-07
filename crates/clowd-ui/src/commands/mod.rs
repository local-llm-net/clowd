//! Tauri command modules

pub mod chat;
pub mod documents;
pub mod models;
pub mod search;
pub mod settings;
pub mod system;

// Re-export all commands for convenience
pub use chat::*;
pub use documents::*;
pub use models::*;
pub use search::*;
pub use settings::*;
pub use system::*;
