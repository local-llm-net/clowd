//! Minimal safe wrapper over the vendored whisper.cpp (built by build.rs).
//!
//! Only pointer/int functions of `whisper.h` are declared here; the by-value
//! parameter structs are filled in by `shim/clowd_whisper.cpp`.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::path::Path;
use std::ptr::NonNull;

#[repr(C)]
struct RawContext {
    _private: [u8; 0],
}

#[repr(C)]
struct RawState {
    _private: [u8; 0],
}

extern "C" {
    fn clowd_whisper_init(model_path: *const c_char, use_gpu: bool) -> *mut RawContext;
    fn clowd_whisper_full(
        ctx: *mut RawContext,
        state: *mut RawState,
        samples: *const f32,
        n_samples: c_int,
        language: *const c_char,
        n_threads: c_int,
        translate: bool,
    ) -> c_int;
    fn whisper_init_state(ctx: *mut RawContext) -> *mut RawState;
    fn whisper_free_state(state: *mut RawState);
    fn whisper_free(ctx: *mut RawContext);
    fn whisper_full_n_segments_from_state(state: *mut RawState) -> c_int;
    fn whisper_full_get_segment_text_from_state(state: *mut RawState, i: c_int) -> *const c_char;
    fn whisper_full_get_segment_t0_from_state(state: *mut RawState, i: c_int) -> i64;
    fn whisper_full_get_segment_t1_from_state(state: *mut RawState, i: c_int) -> i64;
    fn whisper_full_lang_id_from_state(state: *mut RawState) -> c_int;
    fn whisper_lang_str(id: c_int) -> *const c_char;
}

/// Result of one `whisper_full` run.
pub struct WhisperOutput {
    /// (text, t0, t1) with timestamps in 10 ms units.
    pub segments: Vec<(String, i64, i64)>,
    /// Detected (or forced) language code.
    pub language: Option<String>,
}

/// A loaded Whisper model.
pub struct WhisperContext {
    ptr: NonNull<RawContext>,
}

// whisper_context is immutable after loading; all mutable inference data
// lives in a per-call whisper_state, so the context can be shared.
unsafe impl Send for WhisperContext {}
unsafe impl Sync for WhisperContext {}

impl WhisperContext {
    /// Load a ggml Whisper model (e.g. `ggml-base.en.bin`).
    pub fn load(path: &Path) -> Result<Self, clowd_core::ClowdError> {
        let c_path = CString::new(path.to_string_lossy().as_bytes())
            .map_err(|_| clowd_core::ClowdError::Audio("model path contains NUL".into()))?;
        let ptr = unsafe { clowd_whisper_init(c_path.as_ptr(), true) };
        NonNull::new(ptr)
            .map(|ptr| Self { ptr })
            .ok_or_else(|| {
                clowd_core::ClowdError::Audio(format!(
                    "whisper.cpp could not load {}",
                    path.display()
                ))
            })
    }

    /// Transcribe 16 kHz mono f32 samples.
    pub fn transcribe(
        &self,
        samples: &[f32],
        language: Option<&str>,
        n_threads: i32,
        translate: bool,
    ) -> Result<WhisperOutput, String> {
        let c_lang = match language {
            Some(l) => Some(CString::new(l).map_err(|_| "language contains NUL".to_string())?),
            None => None,
        };
        let n_samples = c_int::try_from(samples.len()).map_err(|_| "audio too long".to_string())?;

        let state = unsafe { whisper_init_state(self.ptr.as_ptr()) };
        let state = NonNull::new(state).ok_or_else(|| "whisper_init_state failed".to_string())?;
        let guard = StateGuard(state);

        let rc = unsafe {
            clowd_whisper_full(
                self.ptr.as_ptr(),
                guard.0.as_ptr(),
                samples.as_ptr(),
                n_samples,
                c_lang.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
                n_threads,
                translate,
            )
        };
        if rc != 0 {
            return Err(format!("whisper_full failed ({})", rc));
        }

        let st = guard.0.as_ptr();
        let n = unsafe { whisper_full_n_segments_from_state(st) };
        let mut segments = Vec::with_capacity(n.max(0) as usize);
        for i in 0..n {
            let text_ptr = unsafe { whisper_full_get_segment_text_from_state(st, i) };
            let text = if text_ptr.is_null() {
                String::new()
            } else {
                unsafe { CStr::from_ptr(text_ptr) }.to_string_lossy().into_owned()
            };
            let t0 = unsafe { whisper_full_get_segment_t0_from_state(st, i) };
            let t1 = unsafe { whisper_full_get_segment_t1_from_state(st, i) };
            segments.push((text, t0, t1));
        }
        let lang_id = unsafe { whisper_full_lang_id_from_state(st) };
        let language = if lang_id >= 0 {
            let p = unsafe { whisper_lang_str(lang_id) };
            (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
        } else {
            None
        };
        Ok(WhisperOutput { segments, language })
    }
}

impl Drop for WhisperContext {
    fn drop(&mut self) {
        unsafe { whisper_free(self.ptr.as_ptr()) };
    }
}

struct StateGuard(NonNull<RawState>);

impl Drop for StateGuard {
    fn drop(&mut self) {
        unsafe { whisper_free_state(self.0.as_ptr()) };
    }
}
