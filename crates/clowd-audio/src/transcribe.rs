//! Audio transcription using whisper.cpp via the `whisper-rs` binding.
//!
//! ## Pipeline
//! 1. Accept either a path to an audio file or raw encoded bytes (Opus/WAV/MP3).
//! 2. Decode with `symphonia` to interleaved f32 samples.
//! 3. Down-mix to mono and resample to 16 kHz with `rubato` (Whisper's required
//!    sample rate).
//! 4. Run inference via `WhisperContext` and collect segments.

use clowd_core::{ClowdError, Result};
use rubato::{Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::io::Cursor;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use tokio::sync::Mutex;
use tracing::info;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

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
    /// Loaded whisper context. `WhisperContext` is `Send + Sync` but we wrap
    /// in a `Mutex` so multiple `transcribe()` calls don't overlap on the same
    /// underlying state.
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
        let path_str = path.to_string_lossy().to_string();
        let context = tokio::task::spawn_blocking(move || {
            WhisperContext::new_with_params(&path_str, WhisperContextParameters::default())
        })
        .await
        .map_err(|e| ClowdError::Audio(format!("whisper init join error: {}", e)))?
        .map_err(|e| ClowdError::Audio(format!("whisper init: {}", e)))?;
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
            let mut state = ctx_guard
                .create_state()
                .map_err(|e| ClowdError::Audio(format!("whisper state: {}", e)))?;

            let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
            params.set_print_progress(false);
            params.set_print_realtime(false);
            params.set_print_special(false);
            params.set_print_timestamps(false);
            if let Some(lang) = language.as_deref() {
                params.set_language(Some(lang));
            }
            params.set_translate(false);
            params.set_n_threads(num_cpus_or_default());

            state
                .full(params, &samples)
                .map_err(|e| ClowdError::Audio(format!("whisper full: {}", e)))?;

            let n_segments = state
                .full_n_segments()
                .map_err(|e| ClowdError::Audio(format!("whisper n_segments: {}", e)))?;
            let mut segments = Vec::with_capacity(n_segments as usize);
            let mut transcript = String::new();
            for i in 0..n_segments {
                let segment_text = state
                    .full_get_segment_text(i)
                    .map_err(|e| ClowdError::Audio(format!("whisper segment text: {}", e)))?;
                let t0 = state
                    .full_get_segment_t0(i)
                    .map_err(|e| ClowdError::Audio(format!("whisper t0: {}", e)))?
                    as f32
                    / 100.0;
                let t1 = state
                    .full_get_segment_t1(i)
                    .map_err(|e| ClowdError::Audio(format!("whisper t1: {}", e)))?
                    as f32
                    / 100.0;
                transcript.push_str(segment_text.trim_start());
                if i + 1 < n_segments {
                    transcript.push(' ');
                }
                segments.push(TranscriptionSegment {
                    text: segment_text,
                    start: t0,
                    end: t1,
                });
            }

            Ok(Transcription {
                text: transcript.trim().to_string(),
                language,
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

fn num_cpus_or_default() -> std::os::raw::c_int {
    std::thread::available_parallelism()
        .map(|n| n.get().min(8) as std::os::raw::c_int)
        .unwrap_or(4)
}

/// Decode any symphonia-supported container into a mono 16 kHz f32 sample
/// stream — Whisper's required input format.
fn decode_to_mono_16k(bytes: &[u8]) -> Result<Vec<f32>> {
    let cursor = Cursor::new(bytes.to_vec());
    let mss = MediaSourceStream::new(Box::new(cursor), Default::default());
    let hint = Hint::new();
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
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
        f_cutoff: 0.95,
        oversampling_factor: 128,
        interpolation: SincInterpolationType::Linear,
        window: WindowFunction::Blackman2,
    };
    let mut resampler = SincFixedIn::<f32>::new(
        WHISPER_SAMPLE_RATE as f64 / sample_rate as f64,
        2.0,
        params,
        mono.len(),
        1,
    )
    .map_err(|e| ClowdError::Audio(format!("resampler: {}", e)))?;
    let out = resampler
        .process(&[mono], None)
        .map_err(|e| ClowdError::Audio(format!("resample: {}", e)))?;
    Ok(out.into_iter().next().unwrap_or_default())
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
