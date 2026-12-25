//! Single-image, CPU-only mtmd inference. Image embeddings never enter the text cache.
use super::*;
use mullama::sys;
use std::ffi::{CStr, CString};

pub struct VisionInput {
    pub image: String,
    pub projector: String,
    pub model_path: String,
}

impl InferenceEngine {
    pub async fn vision_stream(
        &self,
        turns: Vec<ChatTurn>,
        options: SamplingOptions,
        input: VisionInput,
    ) -> Result<mpsc::Receiver<ChatToken>> {
        self.vision_with_bytes(turns, options, input, None).await
    }

    pub async fn vision_with_bytes(
        &self,
        turns: Vec<ChatTurn>,
        options: SamplingOptions,
        input: VisionInput,
        image: Option<Vec<u8>>,
    ) -> Result<mpsc::Receiver<ChatToken>> {
        let (model, templates, session) = {
            let guard = self.model.read().await;
            let loaded = guard
                .as_ref()
                .filter(|m| m.path == input.model_path)
                .ok_or_else(|| {
                    ClowdError::inference("Model changed. Select its matching projector again.")
                })?;
            (
                loaded.inner.model().clone(),
                loaded.templates.clone(),
                loaded.session.clone(),
            )
        };
        let runtime = self.runtime_options();
        let (tx, rx) = mpsc::channel(64);
        tokio::task::spawn_blocking(move || {
            let mut slot = session.lock().unwrap_or_else(|e| e.into_inner());
            if tx.is_closed() {
                return;
            }
            slot.take();
            let started = Instant::now();
            match prepare(&model, templates.as_deref(), &runtime, turns, input, image) {
                Ok((context, count, stops)) => {
                    let mut isolated = Session {
                        context,
                        tokens: Vec::new(),
                        runtime,
                        checkpoint: None,
                    };
                    sample_reply(
                        &mut isolated,
                        &model,
                        stops,
                        options,
                        &tx,
                        count,
                        0,
                        started.elapsed().as_secs_f64() * 1000.,
                    );
                }
                Err(message) => {
                    let _ = tx.blocking_send(ChatToken::error(format!("Error: {message}")));
                }
            }
        });
        Ok(rx)
    }
}

struct Owned<T>(*mut T, unsafe extern "C" fn(*mut T));
impl<T> Drop for Owned<T> {
    fn drop(&mut self) {
        // SAFETY: each handle is owned once and paired with its native destructor.
        unsafe { (self.1)(self.0) }
    }
}

fn prepare(
    model: &Arc<Model>,
    templates: Option<&ChatTemplates>,
    runtime: &RuntimeOptions,
    mut turns: Vec<ChatTurn>,
    input: VisionInput,
    image: Option<Vec<u8>>,
) -> std::result::Result<(Context, usize, Vec<String>), String> {
    let path = Path::new(&input.projector);
    if !path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
        let n = n.to_ascii_lowercase();
        n.contains("mmproj") && n.ends_with(".gguf")
    }) || !path.is_file()
        || input.projector == input.model_path
    {
        return Err("Select the matching mmproj GGUF from the vision model’s publisher.".into());
    }
    let projector = CString::new(input.projector).map_err(|_| "Invalid projector path")?;
    let (width, height, pixels) = match image {
        Some(bytes) => clowd_core::ocr::vision_pixels_from_bytes(&bytes),
        None => clowd_core::ocr::vision_pixels(Path::new(&input.image)),
    }
    .map_err(|e| e.to_string())?;
    if width == 0 || height == 0 || pixels.len() != width as usize * height as usize * 3 {
        return Err("Invalid image dimensions".into());
    }
    // SAFETY: all native resources stay on this worker. Model, strings, RGB
    // buffer and bitmap outlive their use; drop chunks before bitmap and encoder.
    unsafe {
        let marker = CStr::from_ptr(sys::mtmd_default_marker())
            .to_str()
            .map_err(|_| "Invalid image marker")?;
        let last = turns
            .last_mut()
            .filter(|t| t.role == "user")
            .ok_or("Missing question")?;
        last.content = format!("{marker}\n{}", last.content);
        let rendered = render_chat(model, templates, &turns);
        if rendered.prompt.matches(marker).count() != 1 {
            return Err(
                "Use a single image and remove media markers from the conversation.".into(),
            );
        }
        let prompt = CString::new(rendered.prompt).map_err(|_| "Invalid prompt")?;
        let mut params = sys::mtmd_context_params_default();
        params.use_gpu = false;
        params.n_threads = runtime.n_threads_batch.max(1);
        params.warmup = false;
        let encoder = sys::mtmd_init_from_file(projector.as_ptr(), model.as_ptr(), params);
        if encoder.is_null() {
            return Err("Cannot load projector. Check the vision model and mmproj pair.".into());
        }
        let encoder = Owned(encoder, sys::mtmd_free);
        if !sys::mtmd_support_vision(encoder.0) {
            return Err("This projector cannot process images.".into());
        }
        let bitmap = sys::mtmd_bitmap_init(width, height, pixels.as_ptr());
        if bitmap.is_null() {
            return Err("Cannot prepare this image.".into());
        }
        let bitmap = Owned(bitmap, sys::mtmd_bitmap_free);
        let chunks = sys::mtmd_input_chunks_init();
        if chunks.is_null() {
            return Err("Cannot allocate image context.".into());
        }
        let chunks = Owned(chunks, sys::mtmd_input_chunks_free);
        let text = sys::mtmd_input_text {
            text: prompt.as_ptr(),
            text_len: prompt.as_bytes().len(),
            add_special: model.add_bos_token(),
            parse_special: true,
        };
        if sys::mtmd_tokenize(encoder.0, chunks.0, &text, &bitmap.0.cast_const(), 1) != 0 {
            return Err("The model could not tokenize this image and question.".into());
        }
        let count = sys::mtmd_helper_get_n_tokens(chunks.0);
        if count == 0 || count.saturating_add(32) > effective_n_ctx(model, runtime) as usize {
            return Err(
                "Image and conversation exceed context. Try a smaller picture or a new chat."
                    .into(),
            );
        }
        let context = make_context(model, runtime)?;
        let mut past = 0;
        if sys::mtmd_helper_eval_chunks(
            encoder.0,
            context.as_ptr(),
            chunks.0,
            0,
            0,
            context.n_batch() as i32,
            true,
            &mut past,
        ) != 0
        {
            return Err(
                "Could not evaluate image. Check that the projector matches the model.".into(),
            );
        }
        Ok((context, count, rendered.stops))
    }
}
