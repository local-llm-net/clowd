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
            "No Whisper model found. Download the voice model in Settings -> Models first.",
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

/// Default voice model: Whisper base.en (148 MB). On a laptop CPU it
/// transcribes ~11 s of speech in ~0.5 s with good English accuracy; put any
/// other ggml-*.bin (e.g. ggml-small.bin for other languages) in the models
/// folder to use it instead.
const WHISPER_DEFAULT_FILE: &str = "ggml-base.en.bin";
const WHISPER_DEFAULT_URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin";

/// Download the default Whisper model into the models folder. Emits
/// `model:download` progress events with modelId "whisper".
#[tauri::command]
pub async fn download_whisper_model(
    window: tauri::Window,
    state: State<'_, Arc<AppState>>,
) -> CommandResult<String> {
    use std::io::{Read, Write};
    use tauri::Emitter;

    if state.settings.read().await.privacy.offline_mode {
        return Err(CommandError::invalid_input(
            "Offline mode is on (Settings -> Privacy); downloads are blocked",
        ));
    }
    let dest = state.models_dir.join(WHISPER_DEFAULT_FILE);
    if dest.exists() {
        return Ok(dest.to_string_lossy().into_owned());
    }
    let tmp = dest.with_extension("bin.part");
    let dest_clone = dest.clone();
    tokio::task::spawn_blocking(move || -> Result<(), String> {
        let resp = ureq::get(WHISPER_DEFAULT_URL)
            .call()
            .map_err(|e| format!("download failed: {}", e))?;
        let total: u64 = resp
            .header("Content-Length")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let mut reader = resp.into_reader();
        let mut file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 1 << 16];
        let mut done: u64 = 0;
        let mut last_pct = -1i32;
        loop {
            let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            done += n as u64;
            let pct = if total > 0 {
                (done * 100 / total) as i32
            } else {
                0
            };
            if pct != last_pct {
                last_pct = pct;
                let _ = window.emit(
                    "model:download",
                    crate::events::DownloadProgressEvent {
                        model_id: "whisper".into(),
                        downloaded_bytes: done,
                        total_bytes: total,
                        percentage: pct as f32,
                    },
                );
            }
        }
        file.flush().map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &dest_clone).map_err(|e| e.to_string())?;
        Ok(())
    })
    .await
    .map_err(|e| CommandError::internal(e.to_string()))?
    .map_err(CommandError::internal)?;
    tracing::info!("Whisper model downloaded to {}", dest.display());
    Ok(dest.to_string_lossy().into_owned())
}
