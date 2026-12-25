//! Tauri command modules

pub mod api_server;
pub mod chat;
pub mod documents;
#[cfg(windows)]
pub mod folders;
pub mod models;
pub mod remote;
pub mod search;
pub mod settings;
pub mod system;
pub mod tools;
pub mod transcribe;
#[cfg(windows)]
pub mod windows;

// Re-export all commands for convenience
