//! clowd-audio: speech-to-text with whisper.cpp, sharing mullama's ggml.

mod ffi;
pub mod transcribe;

pub use transcribe::{AudioTranscriber, Transcription, TranscriptionSegment};
