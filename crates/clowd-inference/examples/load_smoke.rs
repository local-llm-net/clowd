//! Manual smoke test: load a local GGUF chat model and generate a reply.
//!
//!   TEST_CHAT_MODEL=/path/to/model.gguf cargo run -p clowd-inference --example load_smoke

use clowd_inference::InferenceEngine;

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
        engine.load_model(&path).await.expect("load_model failed");
        println!("Loaded: {:?}", engine.loaded_model_name().await);

        let reply = engine
            .generate_chat("Say one short friendly sentence.", 48)
            .await
            .expect("generation failed");
        println!("\n{reply}");
    });
}
