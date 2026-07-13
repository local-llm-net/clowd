//! End-to-end smoke test with a small local GGUF chat model.
//!
//! Ignored by default (needs a model file). Run with:
//!   TEST_CHAT_MODEL=/path/to/model.gguf \
//!     cargo test -p clowd-inference --test small_model -- --ignored --nocapture

use clowd_inference::{EmbeddingEngine, InferenceEngine, DEFAULT_POTION_MODEL};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore]
async fn small_chat_model_and_embedder() {
    let model_path = std::env::var("TEST_CHAT_MODEL")
        .expect("set TEST_CHAT_MODEL to a local GGUF path");
    assert!(
        std::path::Path::new(&model_path).exists(),
        "model file not found: {model_path}"
    );

    // 1) Load the small chat model and generate a short reply.
    let engine = InferenceEngine::new();
    engine
        .load_model(&model_path)
        .await
        .expect("failed to load chat model");
    assert!(engine.is_loaded().await);
    println!("loaded chat model: {:?}", engine.loaded_model_name().await);

    let reply = engine
        .generate_chat("Reply with exactly one short friendly sentence.", 64)
        .await
        .expect("chat generation failed");
    println!("\n--- chat reply ---\n{reply}\n------------------");
    assert!(!reply.trim().is_empty(), "model produced empty output");

    // 2) Load the potion embedder and embed the reply + a query.
    let mut embedder = EmbeddingEngine::new(256);
    embedder
        .init(DEFAULT_POTION_MODEL)
        .await
        .expect("failed to load potion embedder");
    assert_eq!(embedder.dimension(), 256);

    let a = embedder.embed(&reply).await.expect("embed reply");
    let b = embedder
        .embed("a warm greeting")
        .await
        .expect("embed query");
    assert_eq!(a.len(), 256);
    assert_eq!(b.len(), 256);

    // Cosine similarity between the two (embeddings are normalized).
    let cos: f32 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
    println!("cosine(reply, \"a warm greeting\") = {cos:.3}");
    assert!((-1.0..=1.0).contains(&cos));
}
