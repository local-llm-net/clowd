#![cfg(windows)]

use clowd_inference::{model::vision::VisionInput, ChatTurn, InferenceEngine, SamplingOptions};

#[test]
fn reject_invalid_and_oversized_attachments_before_inference() {
    let file = tempfile::NamedTempFile::new().unwrap();
    assert!(clowd_core::ocr::vision_pixels(file.path()).is_err());
    file.as_file().set_len(12 * 1024 * 1024 + 1).unwrap();
    assert!(clowd_core::ocr::vision_pixels(file.path())
        .unwrap_err()
        .to_string()
        .contains("12 MiB"));
}

/// Supply a chat GGUF, SmolVLM GGUF and matching mmproj. Never downloads weights.
#[tokio::test]
#[ignore = "requires local GGUF fixtures"]
async fn swap_during_stream_and_answer_image_question() {
    let chat = std::env::var("CLOWD_TEST_CHAT").unwrap();
    let vision = std::env::var("CLOWD_TEST_VISION").unwrap();
    let projector = std::env::var("CLOWD_TEST_MMPROJ").unwrap();
    let image = std::env::var("CLOWD_TEST_IMAGE").unwrap();
    let engine = InferenceEngine::new();
    engine.load_model(&chat).await.unwrap();
    let options = SamplingOptions {
        max_tokens: 32,
        temperature: 0.0,
        ..Default::default()
    };
    let mut first = engine
        .chat_stream(vec![ChatTurn::user("Say hello.")], options.clone())
        .await
        .unwrap();
    engine.load_model(&vision).await.unwrap();
    assert!(first.recv().await.is_some_and(|t| !t.is_done));
    drop(first);
    assert!(engine.load_model("missing-test-file.gguf").await.is_err());
    assert_eq!(engine.loaded_model_path().await.as_ref(), Some(&vision));
    let stale = VisionInput {
        image: image.clone(),
        projector: projector.clone(),
        model_path: chat.clone(),
    };
    assert!(engine
        .vision_stream(vec![], options.clone(), stale)
        .await
        .is_err());
    let bytes = std::fs::read(&image).unwrap();
    let input = VisionInput {
        image,
        projector,
        model_path: vision,
    };
    let mut stream = engine
        .vision_with_bytes(
            vec![ChatTurn::user(
                "What color is this image? Answer with a single word.",
            )],
            options,
            input,
            Some(bytes),
        )
        .await
        .unwrap();
    let mut answer = String::new();
    while let Some(token) = stream.recv().await {
        if token.is_done {
            assert!(token.stats.is_some(), "{}", token.text);
            break;
        }
        answer.push_str(&token.text);
    }
    println!("Image reply: {answer}");
    assert!(
        answer.to_lowercase().contains("red"),
        "Use a solid red test image: {answer}"
    );
    engine.load_model(&chat).await.unwrap();
    assert!(!engine
        .generate_chat("Say hello.", 16)
        .await
        .unwrap()
        .trim()
        .is_empty());
}
