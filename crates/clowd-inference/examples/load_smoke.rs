//! Manual smoke test / micro-benchmark: load a local GGUF chat model and
//! hold a two-turn conversation with the default runtime and sampling
//! options, printing decode speed and how much of the second prompt was
//! served from the KV cache.
//!
//!   TEST_CHAT_MODEL=/path/to/model.gguf \
//!     cargo run --release -p clowd-inference --example load_smoke
//!
//! Optional: THREADS=<n> to override the thread count.

use clowd_inference::{ChatTurn, InferenceEngine, SamplingOptions};

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
        )
        .init();

    let path = std::env::var("TEST_CHAT_MODEL").expect("set TEST_CHAT_MODEL to a GGUF path");

    // Initialize the native backend on the main thread before loading.
    clowd_inference::mullama::backend_init();

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let engine = InferenceEngine::new();
        let mut runtime = engine.runtime_options();
        if let Some(n) = std::env::var("THREADS").ok().and_then(|v| v.parse().ok()) {
            runtime.n_threads = n;
            runtime.n_threads_batch = n;
        }
        println!("runtime: {:?}", runtime);
        engine.set_runtime_options(runtime);

        let started = std::time::Instant::now();
        engine.load_model(&path).await.expect("load_model failed");
        println!(
            "Loaded {:?} in {:.2}s",
            engine.loaded_model_name().await,
            started.elapsed().as_secs_f32()
        );

        let options = SamplingOptions {
            max_tokens: 160,
            ..Default::default()
        };
        let mut turns = vec![ChatTurn::user(
            "In two sentences, why do small language models run well on laptops?",
        )];
        for round in 1..=2 {
            let out = engine
                .chat(turns.clone(), options.clone())
                .await
                .expect("generation failed");
            let stats = out.stats.expect("stats");
            println!("\n--- turn {round} ---\n{}", out.text.trim());
            println!(
                "[{} prompt tokens, {} evaluated in {:.0} ms; {} generated at {:.1} tok/s; {:?}]",
                stats.prompt_tokens,
                stats.prompt_evaluated,
                stats.prompt_ms,
                stats.completion_tokens,
                stats.tokens_per_second(),
                stats.stop_reason
            );
            turns.push(ChatTurn::assistant(out.text));
            turns.push(ChatTurn::user("Now say it in one sentence, in French."));
        }
    });
}
