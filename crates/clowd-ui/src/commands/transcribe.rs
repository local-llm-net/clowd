//! Tauri commands for audio transcription.
//!
//! The transcriber is initialized lazily on first call — we don't want to load
//! the Whisper model at app startup (~1 GB RAM) unless the user actually uses
//! voice input.

use std::sync::Arc;

use serde::Serialize;
use tauri::State;
use tokio::sync::Mutex;

use clowd_audio::AudioTranscriber;

use crate::error::{CommandError, CommandResult};
use crate::state::AppState;

/// Result shape exposed to the frontend.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionResult {
    pub text: String,
    pub language: Option<String>,
    pub duration_seconds: f32,
}

/// Shared lazily-initialized transcriber (one per process).
fn shared_transcriber() -> &'static Arc<Mutex<AudioTranscriber>> {
    use std::sync::OnceLock;
    static CELL: OnceLock<Arc<Mutex<AudioTranscriber>>> = OnceLock::new();
    CELL.get_or_init(|| Arc::new(Mutex::new(AudioTranscriber::new())))
}

async fn ensure_initialized(state: &AppState) -> Result<(), CommandError> {
    let transcriber = shared_transcriber().clone();
    let mut guard = transcriber.lock().await;
    if guard.is_initialized() {
        return Ok(());
    }
    // Find a Whisper model in the models dir. We accept ggml-*.bin (the
    // upstream Whisper.cpp naming) since that's what's already pulled by the
    // existing model-download flow.
    let entries = std::fs::read_dir(&state.models_dir)
        .map_err(|e| CommandError::not_found(format!("models dir: {}", e)))?;
    let mut whisper_path: Option<std::path::PathBuf> = None;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("ggml-") && name.ends_with(".bin") {
            whisper_path = Some(entry.path());
            break;
        }
    }
    let path = whisper_path.ok_or_else(|| {
        CommandError::not_found(
            "No Whisper model found. Pull `whisper-small` in the Models tab first.",
        )
    })?;
    guard
        .init(&path)
        .await
        .map_err(|e| CommandError::internal(e.to_string()))?;
    Ok(())
}

/// Transcribe raw encoded audio bytes (webm/opus/wav/mp3 — anything symphonia
/// recognizes). Used by the chat mic button — the frontend records into a Blob
/// and ships the bytes here.
#[tauri::command]
pub async fn transcribe_audio_blob(
    state: State<'_, Arc<AppState>>,
    bytes: Vec<u8>,
    language: Option<String>,
) -> CommandResult<TranscriptionResult> {
    ensure_initialized(state.inner()).await?;
    {
        let transcriber = shared_transcriber().clone();
        let mut guard = transcriber.lock().await;
        guard.set_language(language);
    }
    let transcriber = shared_transcriber().clone();
    let guard = transcriber.lock().await;
    let t = guard
        .transcribe_bytes(&bytes)
        .await
        .map_err(|e| CommandError::internal(e.to_string()))?;
    Ok(TranscriptionResult {
        text: t.text,
        language: t.language,
        duration_seconds: t.duration_seconds,
    })
}

/// Transcribe a file on disk. Useful for batch transcription.
#[tauri::command]
pub async fn transcribe_audio_file(
    state: State<'_, Arc<AppState>>,
    file_path: String,
    language: Option<String>,
) -> CommandResult<TranscriptionResult> {
    ensure_initialized(state.inner()).await?;
    {
        let transcriber = shared_transcriber().clone();
        let mut guard = transcriber.lock().await;
        guard.set_language(language);
    }
    let transcriber = shared_transcriber().clone();
    let guard = transcriber.lock().await;
    let t = guard
        .transcribe(&file_path)
        .await
        .map_err(|e| CommandError::internal(e.to_string()))?;
    Ok(TranscriptionResult {
        text: t.text,
        language: t.language,
        duration_seconds: t.duration_seconds,
    })
}

/// Returns true if a Whisper model is available locally (regardless of whether
/// the transcriber is initialized yet).
#[tauri::command]
pub async fn has_whisper_model(state: State<'_, Arc<AppState>>) -> CommandResult<bool> {
    let entries = match std::fs::read_dir(&state.models_dir) {
        Ok(e) => e,
        Err(_) => return Ok(false),
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("ggml-") && name.ends_with(".bin") {
            return Ok(true);
        }
    }
    Ok(false)
}
