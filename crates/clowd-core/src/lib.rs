//! clowd-core: Core types, errors, and configuration for the clowd application.

pub mod config;
pub mod error;
pub mod hardware;
pub mod types;

pub use config::{clowd_home, Config};
pub use error::{ClowdError, Result};
pub use hardware::{calculate_compatibility, detect_system_info, estimate_tok_per_sec, format_bytes};
pub use types::*;
