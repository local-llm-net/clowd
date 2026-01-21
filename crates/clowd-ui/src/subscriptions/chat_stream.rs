use std::sync::Arc;

use iced::futures::StreamExt;
use iced::Subscription;
use tokio::sync::RwLock;
use tokio_stream::wrappers::ReceiverStream;

use clowd_inference::InferenceEngine;

use crate::messages::ChatMessage;
use crate::state::PendingGeneration;

/// Subscription for chat token streaming
pub fn chat_streaming_subscription(
    pending: Option<PendingGeneration>,
    engine: Arc<RwLock<InferenceEngine>>,
) -> Subscription<ChatMessage> {
    match pending {
        Some(gen) => {
            // Use a unique ID based on the request_id
            let id = gen.request_id;

            Subscription::run_with_id(
                id,
                create_token_stream(gen, engine),
            )
        }
        None => Subscription::none(),
    }
}

/// Create a stream that yields chat messages from the inference engine
fn create_token_stream(
    gen: PendingGeneration,
    engine: Arc<RwLock<InferenceEngine>>,
) -> impl iced::futures::Stream<Item = ChatMessage> {
    let message_id = gen.message_id;

    // Use async_stream to create a stream from an async block
    async_stream::stream! {
        tracing::info!("Starting streaming generation for message {}", message_id);

        // Signal that streaming has started
        yield ChatMessage::MessageAdded {
            id: message_id,
            role: "assistant".to_string(),
            content: String::new(),
        };

        // Get the streaming receiver from the engine
        let receiver_result = {
            let engine_guard = engine.read().await;
            engine_guard.generate_chat_streaming(&gen.prompt, gen.max_tokens).await
        };

        match receiver_result {
            Ok(receiver) => {
                // Convert tokio mpsc receiver to a stream
                let mut stream = ReceiverStream::new(receiver);

                // Yield tokens as they arrive
                while let Some(token) = stream.next().await {
                    let is_done = token.is_done;
                    yield ChatMessage::TokenReceived {
                        token: token.text,
                        is_done,
                        msg_id: Some(message_id),
                    };

                    if is_done {
                        tracing::info!("Streaming generation completed for message {}", message_id);
                        break;
                    }
                }
            }
            Err(e) => {
                tracing::error!("Streaming generation error: {}", e);
                yield ChatMessage::GenerationError(e.to_string());
            }
        }
    }
}
