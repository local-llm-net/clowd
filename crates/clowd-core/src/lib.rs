//! clowd-core: Core types, errors, and configuration for the clowd application.
//!
//! Provides shared types, chunking utilities, document conversion, and ingestion support.

pub mod chunking;
pub mod config;
pub mod conversion;
pub mod error;
pub mod hardware;
pub mod ingest;
pub mod ocr;
pub mod types;

pub use chunking::{chunk_text, ChunkingConfig};
pub use config::{clowd_home, Config};
pub use conversion::{
    convert_bytes, convert_bytes_with_options, convert_file, convert_file_with_ocr,
    is_extension_supported, is_ocr_available, is_tesseract_available, ocr_extensions,
    supported_extensions, ConversionOptions, ConversionResult, DocumentFormat, DocumentMetadata,
};
pub use error::{ClowdError, Result};
pub use hardware::{
    calculate_compatibility, detect_system_info, estimate_tok_per_sec, format_bytes,
    get_live_stats, physical_cores, LiveStats,
};
pub use ingest::{
    prepare_document, prepare_documents, prepare_file, prepare_files, IngestionOptions,
    IngestionStats, PreparedDocument,
};
pub use types::*;
