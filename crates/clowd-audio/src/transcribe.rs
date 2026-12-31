//! Audio transcription using the vendored whisper.cpp (see `crate::ffi`).
//!
//! ## Pipeline
//! 1. Accept either a path to an audio file or raw encoded bytes (WAV/MP3/OGG
//!    Vorbis/AAC; the chat UI converts mic recordings to 16 kHz WAV).
//! 2. Decode with `symphonia` to interleaved f32 samples.
//! 3. Down-mix to mono and resample to 16 kHz with `rubato` (Whisper's required
//!    sample rate).
//! 4. Run whisper.cpp on the shared ggml backend and collect segments.

use clowd_core::{ClowdError, Result};
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{
    Async, FixedAsync, Resampler, SincInterpolationParameters, SincInterpolationType,
    WindowFunction,
};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use tokio::sync::Mutex;
use tracing::info;

use crate::ffi::WhisperContext;

const WHISPER_SAMPLE_RATE: u32 = 16_000;

/// Transcription result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transcription {
    pub text: String,
    pub language: Option<String>,
    pub duration_seconds: f32,
    pub segments: Vec<TranscriptionSegment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptionSegment {
    pub text: String,
    pub start: f32,
    pub end: f32,
}

/// Audio transcription engine.
pub struct AudioTranscriber {
    /// Path to the Whisper ggml model file.
    model_path: Option<PathBuf>,
    /// Loaded whisper context. Each call creates its own whisper state; the
    /// `Mutex` keeps transcriptions sequential so they don't fight over cores.
    context: Option<Arc<Mutex<WhisperContext>>>,
    /// Two-letter ISO language hint (e.g. "en"). `None` enables auto-detect.
    language: Option<String>,
}

impl AudioTranscriber {
    pub fn new() -> Self {
        Self {
            model_path: None,
            context: None,
            language: None,
        }
    }

    /// Set the language hint. Pass `None` to auto-detect.
    pub fn set_language(&mut self, lang: Option<String>) {
        self.language = lang;
    }

    /// Load a Whisper GGML model from disk. Must be called before `transcribe*`.
    pub async fn init(&mut self, model_path: impl AsRef<Path>) -> Result<()> {
        let path = model_path.as_ref().to_path_buf();
        if !path.exists() {
            return Err(ClowdError::Audio(format!(
                "Whisper model not found at {}",
                path.display()
            )));
        }
        let load_path = path.clone();
        let context = tokio::task::spawn_blocking(move || {
            // whisper.cpp picks its devices from the ggml backend registry,
            // which is populated by mullama's backend init (idempotent).
            mullama::backend_init();
            WhisperContext::load(&load_path)
        })
        .await
        .map_err(|e| ClowdError::Audio(format!("whisper init join error: {}", e)))??;
        info!("Whisper model loaded: {}", path.display());
        self.model_path = Some(path);
        self.context = Some(Arc::new(Mutex::new(context)));
        Ok(())
    }

    pub fn is_initialized(&self) -> bool {
        self.context.is_some()
    }

    pub fn model_path(&self) -> Option<&Path> {
        self.model_path.as_deref()
    }

    /// Transcribe an audio file at `audio_path`.
    pub async fn transcribe(&self, audio_path: impl AsRef<Path>) -> Result<Transcription> {
        let path = audio_path.as_ref();
        if !path.exists() {
            return Err(ClowdError::Audio(format!(
                "Audio file not found: {}",
                path.display()
            )));
        }
        let bytes = tokio::fs::read(path)
            .await
            .map_err(|e| ClowdError::Audio(format!("read audio: {}", e)))?;
        self.transcribe_bytes(&bytes).await
    }

    /// Transcribe raw encoded audio bytes (any format symphonia recognizes).
    pub async fn transcribe_bytes(&self, audio_data: &[u8]) -> Result<Transcription> {
        let ctx = self
            .context
            .clone()
            .ok_or_else(|| ClowdError::Audio("Transcriber not initialized".into()))?;
        if audio_data.is_empty() {
            return Err(ClowdError::Audio("Empty audio data".into()));
        }
        let owned = audio_data.to_vec();
        let language = self.language.clone();

        tokio::task::spawn_blocking(move || -> Result<Transcription> {
            let samples = decode_to_mono_16k(&owned)?;
            let duration_seconds = samples.len() as f32 / WHISPER_SAMPLE_RATE as f32;

            let ctx_guard = ctx.blocking_lock();
            let output = ctx_guard
                .transcribe(&samples, language.as_deref(), num_cpus_or_default(), false)
                .map_err(ClowdError::Audio)?;

            let mut transcript = String::new();
            let mut segments = Vec::with_capacity(output.segments.len());
            for (i, (text, t0, t1)) in output.segments.into_iter().enumerate() {
                if i > 0 {
                    transcript.push(' ');
                }
                transcript.push_str(text.trim());
                segments.push(TranscriptionSegment {
                    text,
                    // whisper timestamps are in units of 10 ms
                    start: t0 as f32 / 100.0,
                    end: t1 as f32 / 100.0,
                });
            }

            Ok(Transcription {
                text: transcript.trim().to_string(),
                language: language.or(output.language),
                duration_seconds,
                segments,
            })
        })
        .await
        .map_err(|e| ClowdError::Audio(format!("transcribe join: {}", e)))?
    }
}

impl Default for AudioTranscriber {
    fn default() -> Self {
        Self::new()
    }
}

/// Whisper's encoder is compute-bound: use the physical cores (SMT siblings
/// only add contention), capped at 8 where returns flatten out.
fn num_cpus_or_default() -> i32 {
    clowd_core::physical_cores().clamp(1, 8) as i32
}

/// Decode any symphonia-supported container into a mono 16 kHz f32 sample
/// stream — Whisper's required input format.
fn decode_to_mono_16k(bytes: &[u8]) -> Result<Vec<f32>> {
    let cursor = Cursor::new(bytes.to_vec());
    let mss = MediaSourceStream::new(Box::new(cursor), Default::default());
    let hint = Hint::new();
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| ClowdError::Audio(format!("probe: {}", e)))?;
    let mut format = probed.format;

    let track = format
        .default_track()
        .ok_or_else(|| ClowdError::Audio("no audio track".into()))?;
    let sample_rate = track
        .codec_params
        .sample_rate
        .ok_or_else(|| ClowdError::Audio("unknown sample rate".into()))?;
    let channels = track
        .codec_params
        .channels
        .ok_or_else(|| ClowdError::Audio("unknown channel layout".into()))?
        .count();
    let track_id = track.id;

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| ClowdError::Audio(format!("codec: {}", e)))?;

    let mut interleaved: Vec<f32> = Vec::new();
    let mut buffer: Option<SampleBuffer<f32>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(symphonia::core::errors::Error::IoError(e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break
            }
            Err(e) => return Err(ClowdError::Audio(format!("packet: {}", e))),
        };
        if packet.track_id() != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => {
                if buffer.is_none() {
                    let spec = *decoded.spec();
                    let capacity = decoded.capacity() as u64;
                    buffer = Some(SampleBuffer::<f32>::new(capacity, spec));
                }
                if let Some(buf) = buffer.as_mut() {
                    buf.copy_interleaved_ref(decoded);
                    interleaved.extend_from_slice(buf.samples());
                }
            }
            Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
            Err(e) => return Err(ClowdError::Audio(format!("decode: {}", e))),
        }
    }

    // Down-mix to mono by averaging channels.
    let mono: Vec<f32> = if channels == 1 {
        interleaved
    } else {
        interleaved
            .chunks_exact(channels)
            .map(|frame| frame.iter().sum::<f32>() / channels as f32)
            .collect()
    };

    // Resample to 16 kHz if needed.
    if sample_rate == WHISPER_SAMPLE_RATE {
        return Ok(mono);
    }
    let params = SincInterpolationParameters {
        sinc_len: 128,
        f_cutoff: Some(0.95),
        oversampling_factor: 128,
        interpolation: SincInterpolationType::Linear,
        window: WindowFunction::Blackman2,
    };
    let mut resampler = Async::<f32>::new_sinc(
        WHISPER_SAMPLE_RATE as f64 / sample_rate as f64,
        2.0,
        &params,
        1024,
        1,
        FixedAsync::Input,
    )
    .map_err(|e| ClowdError::Audio(format!("resampler: {}", e)))?;
    let input = InterleavedSlice::new(&mono, 1, mono.len())
        .map_err(|e| ClowdError::Audio(format!("resample input: {}", e)))?;
    let out = resampler
        .process_all(&input, mono.len(), None)
        .map_err(|e| ClowdError::Audio(format!("resample: {}", e)))?;
    Ok(out.take_data())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_transcriber_creation() {
        let transcriber = AudioTranscriber::new();
        assert!(!transcriber.is_initialized());
    }
}
