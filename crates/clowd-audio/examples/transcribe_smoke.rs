//! Smoke test: Whisper and llama.cpp in one process on one ggml.
//!
//! cargo run --release -p clowd-audio --example transcribe_smoke -- \
//!     <ggml-whisper-model.bin> <audio.wav> [chat-model.gguf]
//!
//! Loading the optional GGUF first exercises the configuration that used to
//! crash (two ggml copies interposing each other's symbols).

use clowd_audio::AudioTranscriber;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let model = args
        .next()
        .expect("usage: transcribe_smoke <whisper.bin> <audio> [model.gguf]");
    let audio = args
        .next()
        .expect("usage: transcribe_smoke <whisper.bin> <audio> [model.gguf]");

    mullama::backend_init();
    let _llm = match args.next() {
        Some(gguf) => {
            let m = mullama::Model::load(&gguf)?;
            println!("llama model loaded: {} params", m.n_params());
            Some(m)
        }
        None => None,
    };

    let mut transcriber = AudioTranscriber::new();
    transcriber.init(&model).await?;
    let started = std::time::Instant::now();
    let t = transcriber.transcribe(&audio).await?;
    println!(
        "transcribed {:.1}s of audio in {:.2}s (language: {:?})",
        t.duration_seconds,
        started.elapsed().as_secs_f32(),
        t.language
    );
    println!("{}", t.text);
    Ok(())
}
