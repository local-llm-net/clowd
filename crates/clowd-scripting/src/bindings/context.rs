//! Context function bindings for Rhai scripts.
//!
//! Provides access to chat context and session information.

use crate::engine::ScriptContext;
use rhai::{Dynamic, Engine, Map};
use std::sync::Arc;
use tokio::runtime::Handle;
use tokio::sync::RwLock;
use tracing::debug;

/// Register context functions with the Rhai engine.
///
/// Registered functions:
/// - `get_messages()` - Get all chat messages
/// - `get_last_user_message()` - Get the last user message
/// - `get_session_title()` - Get the current session title
pub fn register_context_functions(engine: &mut Engine, context: Arc<RwLock<ScriptContext>>) {
    // get_messages() -> Array of #{ role, content }
    let ctx = context.clone();
    engine.register_fn("get_messages", move || -> Dynamic {
        let ctx = ctx.clone();
        Handle::current().block_on(async move {
            let context = ctx.read().await;
            let arr: Vec<Dynamic> = context
                .messages
                .iter()
                .map(|(role, content)| {
                    let mut map = Map::new();
                    map.insert("role".into(), Dynamic::from(role.clone()));
                    map.insert("content".into(), Dynamic::from(content.clone()));
                    Dynamic::from_map(map)
                })
                .collect();
            Dynamic::from_array(arr)
        })
    });

    // get_last_user_message() -> String
    let ctx = context.clone();
    engine.register_fn("get_last_user_message", move || -> Dynamic {
        let ctx = ctx.clone();
        Handle::current().block_on(async move {
            let context = ctx.read().await;
            let last_user_msg = context
                .messages
                .iter()
                .rev()
                .find(|(role, _)| role == "user")
                .map(|(_, content)| content.clone())
                .unwrap_or_default();
            debug!("Last user message: {} chars", last_user_msg.len());
            Dynamic::from(last_user_msg)
        })
    });

    // get_session_title() -> String
    let ctx = context.clone();
    engine.register_fn("get_session_title", move || -> Dynamic {
        let ctx = ctx.clone();
        Handle::current().block_on(async move {
            let context = ctx.read().await;
            Dynamic::from(context.session_title.clone())
        })
    });

    // get_last_assistant_message() -> String
    let ctx = context.clone();
    engine.register_fn("get_last_assistant_message", move || -> Dynamic {
        let ctx = ctx.clone();
        Handle::current().block_on(async move {
            let context = ctx.read().await;
            let last_asst_msg = context
                .messages
                .iter()
                .rev()
                .find(|(role, _)| role == "assistant")
                .map(|(_, content)| content.clone())
                .unwrap_or_default();
            Dynamic::from(last_asst_msg)
        })
    });

    // get_message_count() -> i64
    let ctx = context.clone();
    engine.register_fn("get_message_count", move || -> i64 {
        let ctx = ctx.clone();
        Handle::current().block_on(async move {
            let context = ctx.read().await;
            context.messages.len() as i64
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::runtime::Runtime;

    fn create_test_context() -> Arc<RwLock<ScriptContext>> {
        Arc::new(RwLock::new(ScriptContext {
            messages: vec![
                ("user".to_string(), "Hello".to_string()),
                ("assistant".to_string(), "Hi there!".to_string()),
                ("user".to_string(), "How are you?".to_string()),
            ],
            session_title: "Test Session".to_string(),
        }))
    }

    #[test]
    fn test_context_functions() {
        let rt = Runtime::new().unwrap();
        let ctx = create_test_context();

        rt.block_on(async {
            let context = ctx.read().await;
            assert_eq!(context.messages.len(), 3);
            assert_eq!(context.session_title, "Test Session");
        });
    }
}
