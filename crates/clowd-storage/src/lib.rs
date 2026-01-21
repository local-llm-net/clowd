//! clowd-storage: Storage layer with SQLite and sqlite-vec for vector search.

pub mod migrations;
pub mod sqlite;
pub mod traits;
pub mod vector;

pub use sqlite::SqliteStorage;
pub use traits::{Storage, VectorStorage};
pub use vector::SqliteVecStorage;
