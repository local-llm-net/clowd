//! Model loading and text generation using mullama.
//!
//! One chat model is loaded at a time. Generation runs on a blocking thread
//! against a single persistent llama.cpp context whose KV cache is reused
//! across requests: a follow-up turn only evaluates the tokens that differ
//! from the previous request (the new user message), which is what keeps
//! multi-turn chat responsive on a CPU.

use clowd_core::{
    calculate_compatibility, detect_system_info, ClowdError, CompatibilityTier, Result, SystemInfo,
};
use mullama::async_support::AsyncModel;
use mullama::chat_template::ChatTemplates;
use mullama::{Context, ContextParams, KvCacheType, Model, SamplerParams};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::sync::{mpsc, RwLock};
use tracing::{debug, info, warn};

#[cfg(windows)]
pub mod vision;

/// Token received during streaming generation.
#[derive(Debug, Clone)]
pub struct ChatToken {
    /// The token text (may hold several tokens when a UTF-8 character or a
    /// possible stop sequence spanned token boundaries).
    pub text: String,
    /// Whether generation is complete.
    pub is_done: bool,
    /// Set on the final (`is_done`) message.
    pub stats: Option<GenerationStats>,
}

impl ChatToken {
    fn text(text: String) -> Self {
        Self {
            text,
            is_done: false,
            stats: None,
        }
    }

    fn error(message: String) -> Self {
        Self {
            text: message,
            is_done: true,
            stats: None,
        }
    }
}

/// Why generation stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    /// End-of-generation token or a stop sequence.
    Stop,
    /// `max_tokens` or the context window was exhausted.
    Length,
    /// The receiver went away (user pressed stop / client disconnected).
    Cancelled,
}

/// Timing and token counts for one generation.
#[derive(Debug, Clone)]
pub struct GenerationStats {
    pub prompt_tokens: usize,
    /// Prompt tokens actually evaluated (the rest came from the KV cache).
    pub prompt_evaluated: usize,
    pub completion_tokens: usize,
    pub prompt_ms: f64,
    pub generation_ms: f64,
    pub stop_reason: StopReason,
}

impl GenerationStats {
    /// Decode speed in tokens per second.
    pub fn tokens_per_second(&self) -> f64 {
        if self.generation_ms <= 0.0 {
            0.0
        } else {
            self.completion_tokens as f64 * 1000.0 / self.generation_ms
        }
    }
}

/// A complete (non-streamed) generation.
#[derive(Debug, Clone)]
pub struct GenerationOutput {
    pub text: String,
    pub stats: Option<GenerationStats>,
}

/// One chat message (`role` is "system", "user" or "assistant").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatTurn {
    pub role: String,
    pub content: String,
}

impl ChatTurn {
    pub fn new(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
        }
    }
    pub fn system(content: impl Into<String>) -> Self {
        Self::new("system", content)
    }
    pub fn user(content: impl Into<String>) -> Self {
        Self::new("user", content)
    }
    pub fn assistant(content: impl Into<String>) -> Self {
        Self::new("assistant", content)
    }
}

/// Per-request sampling options.
///
/// Defaults follow current llama.cpp practice: min-p does the heavy lifting
/// (drops tokens far less likely than the best one), top-p/top-k are loose
/// safety nets, and the repetition penalty is off because it degrades code,
/// lists and structured output in modern instruct models.
#[derive(Debug, Clone)]
pub struct SamplingOptions {
    pub max_tokens: usize,
    pub temperature: f32,
    pub top_p: f32,
    pub top_k: i32,
    pub min_p: f32,
    pub repeat_penalty: f32,
    pub repeat_last_n: i32,
    pub presence_penalty: f32,
    pub frequency_penalty: f32,
    pub seed: Option<u32>,
    /// Extra stop strings (the model's end-of-turn markers are always used).
    pub stop: Vec<String>,
}

impl Default for SamplingOptions {
    fn default() -> Self {
        Self {
            max_tokens: 2048,
            temperature: 0.7,
            top_p: 0.95,
            top_k: 40,
            min_p: 0.05,
            repeat_penalty: 1.0,
            repeat_last_n: 64,
            presence_penalty: 0.0,
            frequency_penalty: 0.0,
            seed: None,
            stop: Vec::new(),
        }
    }
}

/// KV-cache precision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KvCachePrecision {
    F16,
    /// 8-bit: half the memory of F16 at no measurable quality cost.
    Q8_0,
}

/// Engine-level runtime options, applied when the context is (re)created.
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeOptions {
    /// Context window in tokens (capped at the model's training context).
    pub n_ctx: u32,
    /// Threads for token generation.
    pub n_threads: i32,
    /// Threads for prompt processing.
    pub n_threads_batch: i32,
    /// Logical batch size for prompt processing.
    pub n_batch: u32,
    /// Physical (micro) batch size.
    pub n_ubatch: u32,
    pub flash_attention: bool,
    pub kv_cache: KvCachePrecision,
    /// Memory-map model files (fast load, shared page cache).
    pub use_mmap: bool,
    /// Offload layers to a GPU when this build supports one.
    pub gpu_offload: bool,
}

impl Default for RuntimeOptions {
    fn default() -> Self {
        let threads = clowd_core::physical_cores().max(1) as i32;
        Self {
            n_ctx: 8192,
            n_threads: threads,
            n_threads_batch: threads,
            n_batch: 2048,
            n_ubatch: 512,
            flash_attention: true,
            kv_cache: KvCachePrecision::Q8_0,
            use_mmap: true,
            gpu_offload: true,
        }
    }
}

/// A loaded model with its metadata.
pub struct LoadedModel {
    /// The mullama async model.
    pub inner: AsyncModel,
    /// Path to the model file.
    pub path: String,
    /// Model name (derived from filename).
    pub name: String,
    /// The model's Jinja chat templates (None if it has none / failed to parse).
    templates: Option<Arc<ChatTemplates>>,
    // Streams retain the cache belonging to their own weights across a swap.
    session: Arc<Mutex<Option<Session>>>,
}

type ModelSnapshot = (
    Arc<Model>,
    Option<Arc<ChatTemplates>>,
    Arc<Mutex<Option<Session>>>,
);

/// Persistent llama.cpp context plus the tokens currently in its KV cache.
struct Session {
    context: Context,
    tokens: Vec<i32>,
    runtime: RuntimeOptions,
    /// Recurrent / hybrid models (Qwen3.5, Granite 4-H, LFM2, Mamba) cannot
    /// roll their state back to an arbitrary position, so their state is
    /// snapshotted where the last prompt's assistant header began: the next
    /// turn usually diverges right there (chat templates re-render previous
    /// replies), and restoring the snapshot avoids re-reading the whole
    /// conversation. (n_tokens, llama_state_seq data)
    checkpoint: Option<(usize, Vec<u8>)>,
}

extern "C" {
    // Present in libllama; not (yet) declared in mullama::sys.
    fn llama_model_is_hybrid(model: *const mullama::sys::llama_model) -> bool;
}

/// True for models whose memory cannot be partially rolled back.
fn has_recurrent_state(model: &Model) -> bool {
    model.is_recurrent() || unsafe { llama_model_is_hybrid(model.as_ptr()) }
}

/// Inference engine for model management and execution.
pub struct InferenceEngine {
    /// Currently loaded model.
    model: Arc<RwLock<Option<LoadedModel>>>,
    /// Runtime options applied to new contexts.
    runtime: Arc<Mutex<RuntimeOptions>>,
    /// System information for resource management.
    system_info: SystemInfo,
}

impl InferenceEngine {
    /// Create a new inference engine with auto-detected system info.
    pub fn new() -> Self {
        Self {
            model: Arc::new(RwLock::new(None)),
            runtime: Arc::new(Mutex::new(RuntimeOptions::default())),
            system_info: detect_system_info(),
        }
    }

    /// Set context size for model loading.
    pub fn with_context_size(self, size: u32) -> Self {
        self.runtime.lock().unwrap().n_ctx = size;
        self
    }

    /// Override system information.
    pub fn with_system_info(mut self, info: SystemInfo) -> Self {
        self.system_info = info;
        self
    }

    /// Get the detected system information.
    pub fn system_info(&self) -> &SystemInfo {
        &self.system_info
    }

    /// Current runtime options.
    pub fn runtime_options(&self) -> RuntimeOptions {
        self.runtime.lock().unwrap().clone()
    }

    /// Replace the runtime options. Takes effect on the next generation (the
    /// context is rebuilt if anything changed) or, for mmap/GPU, the next
    /// model load.
    pub fn set_runtime_options(&self, options: RuntimeOptions) {
        *self.runtime.lock().unwrap() = options;
    }

    /// Load a model from the given path.
    pub async fn load_model(&self, path: impl AsRef<Path>) -> Result<()> {
        let path_ref = path.as_ref();
        let path_str = path_ref.to_string_lossy().to_string();

        if !path_ref.exists() {
            return Err(ClowdError::inference(format!(
                "Model file not found: {}",
                path_str
            )));
        }

        // Rough RAM requirement: weights + ~25% for KV cache and buffers.
        let model_size = std::fs::metadata(path_ref).map(|m| m.len()).unwrap_or(0);
        let ram_required = model_size + (model_size / 4);
        #[cfg(windows)]
        let system = {
            let mut info = self.system_info.clone();
            let (total, available) = clowd_core::hardware::windows_memory();
            if total > 0 {
                info.ram_available_bytes = available;
            }
            info
        };
        #[cfg(not(windows))]
        let system = &self.system_info;
        #[cfg(windows)]
        let system = &system;
        match calculate_compatibility(ram_required, None, system) {
            CompatibilityTier::WontFit => {
                return Err(ClowdError::InsufficientResources(
                    "Model is too large for available memory".to_string(),
                ));
            }
            CompatibilityTier::MayBeSlow => warn!("Model may run slowly on this hardware"),
            CompatibilityTier::RunsWell => info!("Model should run well on this hardware"),
        }

        let runtime = self.runtime_options();
        // Offload to the GPU only when this mullama build supports it (e.g.
        // Metal on Apple Silicon); CPU-only builds stay on the CPU.
        let n_gpu_layers = if runtime.gpu_offload && mullama::supports_gpu_offload() {
            // mullama defaults to zero layers outside macOS, even in a
            // Windows build with a working Vulkan or CUDA backend.
            #[cfg(windows)]
            {
                -1
            }
            #[cfg(not(windows))]
            {
                mullama::default_gpu_layers()
            }
        } else {
            0
        };
        if n_gpu_layers != 0 {
            info!("GPU offload enabled (n_gpu_layers={})", n_gpu_layers);
        }
        let params = mullama::ModelParams {
            n_gpu_layers,
            use_mmap: runtime.use_mmap,
            ..Default::default()
        };

        info!("Loading model: {}", path_str);
        let started = Instant::now();

        // Release an idle cache to reduce peak RAM. An active stream keeps
        // its own context, and failed loads leave the previous weights usable.
        if let Some(old) = self.model.read().await.as_ref() {
            if let Ok(mut idle) = old.session.try_lock() {
                idle.take();
            }
        }

        let result = AsyncModel::load_with_params(path_str.clone(), params).await;
        #[cfg(windows)]
        let result = match result {
            Err(error) if n_gpu_layers != 0 => {
                warn!("GPU load failed ({error}); retrying on CPU");
                AsyncModel::load_with_params(
                    path_str.clone(),
                    mullama::ModelParams {
                        n_gpu_layers: 0,
                        use_mmap: runtime.use_mmap,
                        ..Default::default()
                    },
                )
                .await
            }
            other => other,
        };
        let async_model =
            result.map_err(|e| ClowdError::inference(format!("Failed to load model: {}", e)))?;

        let templates = match ChatTemplates::new(async_model.model()) {
            Ok(t) => Some(Arc::new(t)),
            Err(e) => {
                warn!(
                    "No usable Jinja chat template ({}); using llama.cpp's built-in",
                    e
                );
                None
            }
        };

        let name = path_ref
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();

        *self.model.write().await = Some(LoadedModel {
            inner: async_model,
            path: path_str.clone(),
            name,
            templates,
            session: Arc::new(Mutex::new(None)),
        });

        info!(
            "Model loaded in {:.1}s: {}",
            started.elapsed().as_secs_f32(),
            path_str
        );
        Ok(())
    }

    /// Check if a model is currently loaded.
    pub async fn is_loaded(&self) -> bool {
        self.model.read().await.is_some()
    }

    /// Get the path of the currently loaded model.
    pub async fn loaded_model_path(&self) -> Option<String> {
        self.model.read().await.as_ref().map(|m| m.path.clone())
    }

    /// Get the name of the currently loaded model.
    pub async fn loaded_model_name(&self) -> Option<String> {
        self.model.read().await.as_ref().map(|m| m.name.clone())
    }

    /// Render chat messages with the model's chat template.
    pub async fn render_chat_prompt(&self, turns: &[ChatTurn]) -> Result<String> {
        let guard = self.model.read().await;
        let loaded = guard
            .as_ref()
            .ok_or_else(|| ClowdError::inference("No model loaded"))?;
        Ok(render_chat(loaded.inner.model(), loaded.templates.as_deref(), turns).prompt)
    }

    /// Stream a chat completion for a full conversation.
    ///
    /// The conversation is rendered with the model's own chat template. If it
    /// does not fit the context window, the oldest non-system messages are
    /// dropped first.
    pub async fn chat_stream(
        &self,
        turns: Vec<ChatTurn>,
        options: SamplingOptions,
    ) -> Result<mpsc::Receiver<ChatToken>> {
        let (model, templates, session) = self.current_model().await?;
        let runtime = self.runtime_options();
        let (tx, rx) = mpsc::channel::<ChatToken>(64);

        tokio::task::spawn_blocking(move || {
            let n_ctx = effective_n_ctx(&model, &runtime);
            let reserve = options.max_tokens.min(n_ctx as usize / 2).max(256);
            let prepared = fit_conversation(
                &model,
                templates.as_deref(),
                &turns,
                n_ctx as usize,
                reserve,
            );
            let prepared = match prepared {
                Ok(p) => p,
                Err(e) => {
                    let _ = tx.blocking_send(ChatToken::error(format!("Error: {}", e)));
                    return;
                }
            };
            run_generation(
                &session,
                &model,
                &runtime,
                prepared.tokens,
                prepared.checkpoint_at,
                prepared.stops,
                options,
                &tx,
            );
        });

        Ok(rx)
    }

    /// Stream a completion for a raw prompt (no chat template).
    pub async fn complete_stream(
        &self,
        prompt: &str,
        options: SamplingOptions,
    ) -> Result<mpsc::Receiver<ChatToken>> {
        let (model, _, session) = self.current_model().await?;
        let runtime = self.runtime_options();
        let (tx, rx) = mpsc::channel::<ChatToken>(64);
        let prompt = prompt.to_string();

        tokio::task::spawn_blocking(move || {
            let tokens = match model.tokenize(&prompt, model.add_bos_token(), true) {
                Ok(t) => t,
                Err(e) => {
                    let _ = tx.blocking_send(ChatToken::error(format!("Error tokenizing: {}", e)));
                    return;
                }
            };
            run_generation(
                &session,
                &model,
                &runtime,
                tokens,
                None,
                Vec::new(),
                options,
                &tx,
            );
        });

        Ok(rx)
    }

    /// Non-streaming chat completion.
    pub async fn chat(
        &self,
        turns: Vec<ChatTurn>,
        options: SamplingOptions,
    ) -> Result<GenerationOutput> {
        let rx = self.chat_stream(turns, options).await?;
        collect(rx).await
    }

    /// Non-streaming raw completion.
    pub async fn complete(
        &self,
        prompt: &str,
        options: SamplingOptions,
    ) -> Result<GenerationOutput> {
        let rx = self.complete_stream(prompt, options).await?;
        collect(rx).await
    }

    /// Generate text from a raw prompt (no chat template).
    pub async fn generate(&self, prompt: &str, max_tokens: usize) -> Result<String> {
        let options = SamplingOptions {
            max_tokens,
            ..Default::default()
        };
        Ok(self.complete(prompt, options).await?.text)
    }

    /// Single-turn chat with default sampling.
    pub async fn generate_chat(&self, user_message: &str, max_tokens: usize) -> Result<String> {
        let options = SamplingOptions {
            max_tokens,
            ..Default::default()
        };
        Ok(self
            .chat(vec![ChatTurn::user(user_message)], options)
            .await?
            .text)
    }

    /// Single-turn streaming chat with default sampling.
    pub async fn generate_chat_streaming(
        &self,
        user_message: &str,
        max_tokens: usize,
    ) -> Result<mpsc::Receiver<ChatToken>> {
        let options = SamplingOptions {
            max_tokens,
            ..Default::default()
        };
        self.chat_stream(vec![ChatTurn::user(user_message)], options)
            .await
    }

    /// Unload the current model and free its context.
    pub async fn unload(&self) {
        let mut model_guard = self.model.write().await;
        if model_guard.take().is_some() {
            info!("Model unloaded");
        }
    }

    /// Context size used for new contexts.
    pub fn context_size(&self) -> u32 {
        self.runtime.lock().unwrap().n_ctx
    }

    /// Get a clone of the model Arc for shared access.
    pub fn model_handle(&self) -> Arc<RwLock<Option<LoadedModel>>> {
        self.model.clone()
    }

    async fn current_model(&self) -> Result<ModelSnapshot> {
        let guard = self.model.read().await;
        let loaded = guard
            .as_ref()
            .ok_or_else(|| ClowdError::inference("No model loaded"))?;
        Ok((
            loaded.inner.model().clone(),
            loaded.templates.clone(),
            loaded.session.clone(),
        ))
    }
}

impl Default for InferenceEngine {
    fn default() -> Self {
        Self::new()
    }
}

async fn collect(mut rx: mpsc::Receiver<ChatToken>) -> Result<GenerationOutput> {
    let mut text = String::new();
    while let Some(tok) = rx.recv().await {
        if tok.is_done {
            if tok.stats.is_none() && tok.text.starts_with("Error") {
                return Err(ClowdError::inference(tok.text));
            }
            return Ok(GenerationOutput {
                text,
                stats: tok.stats,
            });
        }
        text.push_str(&tok.text);
    }
    Ok(GenerationOutput { text, stats: None })
}

fn effective_n_ctx(model: &Model, runtime: &RuntimeOptions) -> u32 {
    let train = model.n_ctx_train();
    let wanted = runtime.n_ctx.max(512);
    if train > 0 {
        wanted.min(train as u32)
    } else {
        wanted
    }
}

/// Rendered chat prompt.
struct RenderedChat {
    prompt: String,
    /// Extra stop strings the template needs.
    stops: Vec<String>,
    /// Trailing part of `prompt` that opens the assistant turn, if known.
    generation_prompt: Option<String>,
}

/// Render `turns` to a prompt string.
fn render_chat(
    model: &Model,
    templates: Option<&ChatTemplates>,
    turns: &[ChatTurn],
) -> RenderedChat {
    if let Some(templates) = templates {
        let messages: Vec<serde_json::Value> = turns
            .iter()
            .map(|t| serde_json::json!({ "role": t.role, "content": t.content }))
            .collect();
        // Thinking models answer directly by default: a hidden reasoning
        // trace costs many seconds of CPU time before the first visible word.
        let request = serde_json::json!({ "messages": messages, "enable_thinking": false });
        match templates.render(&request) {
            Ok(render) => {
                let generation_prompt = (!render.generation_prompt.is_empty()
                    && render.prompt.ends_with(&render.generation_prompt))
                .then(|| render.generation_prompt.clone());
                return RenderedChat {
                    prompt: render.prompt.clone(),
                    stops: render.additional_stops.clone(),
                    generation_prompt,
                };
            }
            Err(e) => debug!("Jinja chat template failed ({}); falling back", e),
        }
    }
    let pairs: Vec<(&str, &str)> = turns
        .iter()
        .map(|t| (t.role.as_str(), t.content.as_str()))
        .collect();
    match model.apply_chat_template(None, &pairs, true) {
        Ok(prompt) => RenderedChat {
            prompt,
            stops: Vec::new(),
            generation_prompt: None,
        },
        Err(e) => {
            warn!("Chat template failed: {}. Using a plain transcript.", e);
            let mut prompt = String::new();
            for t in turns {
                let role = match t.role.as_str() {
                    "system" => "System",
                    "assistant" => "Assistant",
                    _ => "User",
                };
                prompt.push_str(&format!("{}: {}\n\n", role, t.content));
            }
            prompt.push_str("Assistant:");
            RenderedChat {
                prompt,
                stops: vec!["\nUser:".to_string()],
                generation_prompt: Some("Assistant:".to_string()),
            }
        }
    }
}

/// A tokenized prompt ready for `run_generation`.
struct PreparedPrompt {
    tokens: Vec<i32>,
    stops: Vec<String>,
    /// Token index where the assistant header starts (checkpoint position).
    checkpoint_at: Option<usize>,
}

/// Tokenize the conversation, dropping the oldest non-system turns until the
/// prompt leaves `reserve` tokens for the reply.
fn fit_conversation(
    model: &Model,
    templates: Option<&ChatTemplates>,
    turns: &[ChatTurn],
    n_ctx: usize,
    reserve: usize,
) -> std::result::Result<PreparedPrompt, String> {
    if turns.is_empty() {
        return Err("no messages".into());
    }
    let mut turns: Vec<ChatTurn> = turns.to_vec();
    loop {
        let rendered = render_chat(model, templates, &turns);
        let tokens = tokenize_prompt(model, &rendered.prompt)?;
        if tokens.len() + reserve <= n_ctx {
            let checkpoint_at = rendered.generation_prompt.as_deref().and_then(|g| {
                let n = model.tokenize(g, false, true).ok()?.len();
                (n > 0 && n < tokens.len()).then(|| tokens.len() - n)
            });
            return Ok(PreparedPrompt {
                tokens,
                stops: rendered.stops,
                checkpoint_at,
            });
        }
        // Drop the oldest non-system message, but always keep the last one.
        let droppable = turns
            .iter()
            .enumerate()
            .find(|(i, t)| t.role != "system" && *i + 1 < turns.len())
            .map(|(i, _)| i);
        match droppable {
            Some(i) => {
                debug!(
                    "Prompt too long ({} tokens), dropping message {}",
                    tokens.len(),
                    i
                );
                turns.remove(i);
            }
            None => {
                // A single huge message: keep its tail.
                let keep = n_ctx.saturating_sub(reserve).max(n_ctx / 2);
                let tokens = if tokens.len() <= keep {
                    tokens
                } else {
                    warn!(
                        "Prompt of {} tokens truncated to the last {}",
                        tokens.len(),
                        keep
                    );
                    tokens[tokens.len() - keep..].to_vec()
                };
                return Ok(PreparedPrompt {
                    tokens,
                    stops: rendered.stops,
                    checkpoint_at: None,
                });
            }
        }
    }
}

/// Tokenize a rendered chat prompt. Special tokens in the template text
/// (`<|im_start|>` ...) must be parsed as special tokens, and a BOS that the
/// template already wrote must not be doubled.
fn tokenize_prompt(model: &Model, prompt: &str) -> std::result::Result<Vec<i32>, String> {
    let mut tokens = model
        .tokenize(prompt, model.add_bos_token(), true)
        .map_err(|e| format!("tokenize: {}", e))?;
    let bos = model.token_bos();
    if tokens.len() >= 2 && tokens[0] == bos && tokens[1] == bos {
        tokens.remove(0);
    }
    Ok(tokens)
}

fn make_context(
    model: &Arc<Model>,
    runtime: &RuntimeOptions,
) -> std::result::Result<Context, String> {
    let n_ctx = effective_n_ctx(model, runtime);
    let build = |quantized_kv: bool| {
        let mut p = ContextParams::default();
        p.n_ctx = n_ctx;
        p.n_batch = runtime.n_batch.clamp(32, n_ctx);
        p.n_ubatch = runtime.n_ubatch.clamp(32, p.n_batch);
        p.n_threads = runtime.n_threads.max(1);
        p.n_threads_batch = runtime.n_threads_batch.max(1);
        p.no_perf = true;
        p.flash_attn_type = if !runtime.flash_attention {
            mullama::sys::llama_flash_attn_type::LLAMA_FLASH_ATTN_TYPE_DISABLED
        } else if quantized_kv {
            // A quantized V cache requires flash attention.
            mullama::sys::llama_flash_attn_type::LLAMA_FLASH_ATTN_TYPE_ENABLED
        } else {
            mullama::sys::llama_flash_attn_type::LLAMA_FLASH_ATTN_TYPE_AUTO
        };
        if quantized_kv {
            p.type_k = KvCacheType::Q8_0;
            p.type_v = KvCacheType::Q8_0;
        }
        Context::new(model.clone(), p)
    };
    let quantized = runtime.kv_cache == KvCachePrecision::Q8_0 && runtime.flash_attention;
    let context = match build(quantized) {
        Ok(c) => Ok(c),
        Err(e) if quantized => {
            warn!("Q8_0 KV cache unavailable ({}); falling back to F16", e);
            build(false)
        }
        Err(e) => Err(e),
    }
    .map_err(|e| format!("creating context: {}", e))?;
    info!(
        "Context ready: n_ctx={} threads={}/{} batch={}/{} flash_attn={} kv={:?}",
        n_ctx,
        runtime.n_threads,
        runtime.n_threads_batch,
        runtime.n_batch,
        runtime.n_ubatch,
        runtime.flash_attention,
        runtime.kv_cache
    );
    Ok(context)
}

/// Bytes of one token's text (special tokens are not rendered).
fn token_bytes(model: &Model, token: i32) -> Vec<u8> {
    let vocab = unsafe { mullama::sys::llama_model_get_vocab(model.as_ptr()) };
    let mut buf = vec![0u8; 64];
    loop {
        let n = unsafe {
            mullama::sys::llama_token_to_piece(
                vocab,
                token,
                buf.as_mut_ptr() as *mut std::os::raw::c_char,
                buf.len() as i32,
                0,
                false,
            )
        };
        if n < 0 {
            buf.resize((-n) as usize, 0);
            continue;
        }
        buf.truncate(n as usize);
        return buf;
    }
}

/// Length of the longest valid UTF-8 prefix that does not end in the middle
/// of a character which later bytes could still complete.
fn utf8_complete_len(bytes: &[u8]) -> usize {
    match std::str::from_utf8(bytes) {
        Ok(_) => bytes.len(),
        Err(e) if e.error_len().is_none() => e.valid_up_to(),
        // Invalid bytes (not just incomplete): emit them lossily.
        Err(_) => bytes.len(),
    }
}

/// Core decode loop. Reuses the KV cache for the longest common token prefix
/// with the previous request.
#[allow(clippy::too_many_arguments)]
fn run_generation(
    session_slot: &Mutex<Option<Session>>,
    model: &Arc<Model>,
    runtime: &RuntimeOptions,
    prompt: Vec<i32>,
    checkpoint_at: Option<usize>,
    extra_stops: Vec<String>,
    options: SamplingOptions,
    tx: &mpsc::Sender<ChatToken>,
) {
    let mut slot = match session_slot.lock() {
        Ok(s) => s,
        Err(poisoned) => poisoned.into_inner(),
    };

    // Adjust worker counts between generations without losing prefix state.
    #[cfg(windows)]
    if let Some(session) = slot.as_mut() {
        if session.runtime.n_threads != runtime.n_threads
            || session.runtime.n_threads_batch != runtime.n_threads_batch
        {
            session
                .context
                .set_n_threads(runtime.n_threads.max(1), runtime.n_threads_batch.max(1));
            session.runtime.n_threads = runtime.n_threads;
            session.runtime.n_threads_batch = runtime.n_threads_batch;
        }
    }
    // (Re)create the context when there is none or the options changed.
    if slot.as_ref().map(|s| &s.runtime != runtime).unwrap_or(true) {
        slot.take();
        match make_context(model, runtime) {
            Ok(context) => {
                *slot = Some(Session {
                    context,
                    tokens: Vec::new(),
                    runtime: runtime.clone(),
                    checkpoint: None,
                })
            }
            Err(e) => {
                let _ = tx.blocking_send(ChatToken::error(format!("Error {}", e)));
                return;
            }
        }
    }
    let session = slot.as_mut().expect("session exists");
    let n_ctx = session.context.n_ctx() as usize;

    if prompt.is_empty() {
        let _ = tx.blocking_send(ChatToken::error("Error: empty prompt".into()));
        return;
    }
    if prompt.len() >= n_ctx {
        let _ = tx.blocking_send(ChatToken::error(format!(
            "Error: prompt ({} tokens) does not fit the {}-token context",
            prompt.len(),
            n_ctx
        )));
        return;
    }

    // Reuse the cached prefix; always re-evaluate at least the last prompt
    // token so there are fresh logits to sample from.
    let mut reuse = session
        .tokens
        .iter()
        .zip(prompt.iter())
        .take_while(|(a, b)| a == b)
        .count()
        .min(prompt.len() - 1);
    if reuse < session.tokens.len() && !session.context.memory_seq_rm(0, reuse as i32, -1) {
        // Recurrent / hybrid models cannot roll back part of their state:
        // restore the last checkpoint if it lies within the shared prefix.
        let restored = match &session.checkpoint {
            Some((n, data)) if *n > 0 && *n <= reuse => {
                session.context.kv_cache_clear();
                session.context.load_state_seq(0, data).ok().map(|_| *n)
            }
            _ => None,
        };
        reuse = restored.unwrap_or(0);
    }
    if reuse == 0 {
        session.context.kv_cache_clear();
    }
    if session
        .checkpoint
        .as_ref()
        .map(|(n, _)| *n > reuse)
        .unwrap_or(false)
    {
        session.checkpoint = None;
    }
    session.tokens.truncate(reuse);

    let prompt_started = Instant::now();
    let split =
        checkpoint_at.filter(|&c| c > reuse && c < prompt.len() && has_recurrent_state(model));
    let decoded = match split {
        Some(c) => session.context.decode(&prompt[reuse..c]).and_then(|_| {
            session.checkpoint = Some((c, session.context.save_state_seq(0)));
            session.context.decode(&prompt[c..])
        }),
        None => session.context.decode(&prompt[reuse..]),
    };
    if let Err(e) = decoded {
        session.context.kv_cache_clear();
        session.tokens.clear();
        session.checkpoint = None;
        let _ = tx.blocking_send(ChatToken::error(format!("Error decoding prompt: {}", e)));
        return;
    }
    session.tokens.extend_from_slice(&prompt[reuse..]);
    let prompt_ms = prompt_started.elapsed().as_secs_f64() * 1000.0;

    sample_reply(
        session,
        model,
        extra_stops,
        options,
        tx,
        prompt.len(),
        reuse,
        prompt_ms,
    );
}

#[allow(clippy::too_many_arguments)]
fn sample_reply(
    session: &mut Session,
    model: &Arc<Model>,
    extra_stops: Vec<String>,
    options: SamplingOptions,
    tx: &mpsc::Sender<ChatToken>,
    prompt_tokens: usize,
    reuse: usize,
    prompt_ms: f64,
) {
    let n_ctx = session.context.n_ctx() as usize;

    let sampler_params = SamplerParams {
        temperature: options.temperature,
        top_k: options.top_k,
        top_p: options.top_p,
        min_p: options.min_p,
        penalty_repeat: options.repeat_penalty,
        penalty_last_n: options.repeat_last_n,
        penalty_present: options.presence_penalty,
        penalty_freq: options.frequency_penalty,
        penalize_nl: false,
        seed: options.seed.unwrap_or(mullama::sys::LLAMA_DEFAULT_SEED),
        ..SamplerParams::default()
    };
    let mut sampler = match sampler_params.build_chain(model.clone()) {
        Ok(s) => s,
        Err(e) => {
            let _ = tx.blocking_send(ChatToken::error(format!("Error creating sampler: {}", e)));
            return;
        }
    };

    let mut stops: Vec<String> = model.get_chat_stop_sequences();
    stops.extend(extra_stops);
    stops.extend(options.stop.iter().cloned());
    stops.retain(|s| !s.is_empty());
    stops.sort();
    stops.dedup();

    let max_new = options.max_tokens.min(n_ctx.saturating_sub(prompt_tokens));
    let gen_started = Instant::now();
    let mut completion_tokens = 0usize;
    let mut raw: Vec<u8> = Vec::new(); // undecoded UTF-8 tail
    let mut pending = String::new(); // text held back as a possible stop prefix
    let mut stop_reason = StopReason::Length;

    'gen: for _ in 0..max_new {
        // llama_sampler_sample also accepts the token into the chain.
        let token = sampler.sample(&mut session.context, -1);
        if model.vocab_is_eog(token) {
            stop_reason = StopReason::Stop;
            break;
        }
        completion_tokens += 1;

        raw.extend_from_slice(&token_bytes(model, token));
        let complete = utf8_complete_len(&raw);
        if complete > 0 {
            pending.push_str(&String::from_utf8_lossy(&raw[..complete]));
            raw.drain(..complete);
        }

        // Stop sequence fully present?
        if let Some(pos) = stops.iter().filter_map(|s| pending.find(s.as_str())).min() {
            pending.truncate(pos);
            if !pending.is_empty() {
                let _ = tx.blocking_send(ChatToken::text(std::mem::take(&mut pending)));
            }
            stop_reason = StopReason::Stop;
            // The stop token itself is not decoded into the cache.
            break 'gen;
        }
        // Emit everything except a tail that could still become a stop string.
        let hold = stops
            .iter()
            .map(|s| longest_suffix_prefix(&pending, s))
            .max()
            .unwrap_or(0);
        if pending.len() > hold {
            let emit: String = pending.drain(..pending.len() - hold).collect();
            if tx.blocking_send(ChatToken::text(emit)).is_err() {
                stop_reason = StopReason::Cancelled;
                // keep the sampled token out of the cache bookkeeping
                break 'gen;
            }
        }

        if let Err(e) = session.context.decode_single(token) {
            warn!("decode failed: {}", e);
            break;
        }
        session.tokens.push(token);
    }

    if stop_reason != StopReason::Cancelled && !pending.is_empty() {
        let _ = tx.blocking_send(ChatToken::text(pending));
    }

    let generation_ms = gen_started.elapsed().as_secs_f64() * 1000.0;
    let stats = GenerationStats {
        prompt_tokens,
        prompt_evaluated: prompt_tokens - reuse,
        completion_tokens,
        prompt_ms,
        generation_ms,
        stop_reason,
    };
    info!(
        "Generated {} tokens at {:.1} tok/s (prompt {} tokens, {} evaluated in {:.0} ms)",
        stats.completion_tokens,
        stats.tokens_per_second(),
        stats.prompt_tokens,
        stats.prompt_evaluated,
        stats.prompt_ms
    );
    let _ = tx.blocking_send(ChatToken {
        text: String::new(),
        is_done: true,
        stats: Some(stats),
    });
}

/// Length (in bytes) of the longest suffix of `text` that is a proper prefix
/// of `stop`, respecting char boundaries.
fn longest_suffix_prefix(text: &str, stop: &str) -> usize {
    let max = stop.len().saturating_sub(1).min(text.len());
    (1..=max)
        .rev()
        .find(|&n| {
            text.is_char_boundary(text.len() - n) && stop.starts_with(&text[text.len() - n..])
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_engine_creation() {
        let engine = InferenceEngine::new();
        assert!(engine.system_info().ram_bytes > 0);
    }

    #[test]
    fn test_system_info() {
        let engine = InferenceEngine::new();
        let info = engine.system_info();
        assert!(info.ram_bytes > 0);
        assert!(info.cpu_cores > 0);
    }

    #[tokio::test]
    async fn test_no_model_loaded() {
        let engine = InferenceEngine::new();
        assert!(!engine.is_loaded().await);
        assert!(engine.loaded_model_path().await.is_none());
        assert!(engine
            .chat(vec![ChatTurn::user("hi")], SamplingOptions::default())
            .await
            .is_err());
    }

    #[test]
    fn test_runtime_defaults() {
        let r = RuntimeOptions::default();
        assert_eq!(r.n_ctx, 8192);
        assert!(r.n_threads >= 1);
        assert!(r.n_ubatch <= r.n_batch);
    }

    #[test]
    fn test_suffix_prefix() {
        assert_eq!(longest_suffix_prefix("hello <|im", "<|im_end|>"), 4);
        assert_eq!(longest_suffix_prefix("hello", "<|im_end|>"), 0);
        assert_eq!(longest_suffix_prefix("abc<", "<|im_end|>"), 1);
        // multi-byte chars are never split
        assert_eq!(longest_suffix_prefix("héllo", "x"), 0);
    }

    #[test]
    fn test_utf8_complete_len() {
        let euro = "€".as_bytes(); // 3 bytes
        assert_eq!(utf8_complete_len(&euro[..2]), 0);
        assert_eq!(utf8_complete_len(euro), 3);
        let mut mixed = b"ab".to_vec();
        mixed.extend_from_slice(&euro[..1]);
        assert_eq!(utf8_complete_len(&mixed), 2);
    }
}
