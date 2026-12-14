// Thin C ABI over whisper.cpp for clowd-audio.
//
// whisper_context_params and whisper_full_params are large structs passed by
// value; building them here keeps the Rust side free of hand-mirrored struct
// layouts. Everything else (state, segments) is pointers and ints and is
// declared directly in src/ffi.rs.

#include "whisper.h"

#include <cstring>

extern "C" {

struct whisper_context * clowd_whisper_init(const char * model_path, bool use_gpu) {
    struct whisper_context_params cparams = whisper_context_default_params();
    cparams.use_gpu = use_gpu;
    return whisper_init_from_file_with_params(model_path, cparams);
}

// Runs the full pipeline (mel, encoder, greedy decoder) on 16 kHz mono f32 PCM.
// `language` is a two-letter code or NULL/"auto" for detection. Returns 0 on success.
int clowd_whisper_full(
        struct whisper_context * ctx,
        struct whisper_state   * state,
        const float            * samples,
        int                      n_samples,
        const char             * language,
        int                      n_threads,
        bool                     translate) {
    struct whisper_full_params params = whisper_full_default_params(WHISPER_SAMPLING_GREEDY);
    params.n_threads        = n_threads;
    params.translate        = translate;
    params.print_special    = false;
    params.print_progress   = false;
    params.print_realtime   = false;
    params.print_timestamps = false;
    // Short dictation clips: no carry-over context between calls.
    params.no_context       = true;
    // English-only models (*.en) cannot detect languages; whisper falls back to "en".
    params.language = (language != nullptr && std::strlen(language) > 0) ? language : "auto";
    if (!whisper_is_multilingual(ctx)) {
        params.language = "en";
    }
    return whisper_full_with_state(ctx, state, params, samples, n_samples);
}

} // extern "C"
