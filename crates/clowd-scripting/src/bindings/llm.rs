//! LLM function bindings for Rhai scripts.
//!
//! Provides functions for text generation, JSON mode, and thinking mode.

use clowd_inference::InferenceEngine;
use rhai::{Dynamic, Engine, Map};
use std::sync::Arc;
use tokio::runtime::Handle;
use tokio::sync::RwLock;
use tracing::{debug, error, info};

/// Script generation settings.
#[derive(Clone)]
pub struct LlmSettings {
    pub max_tokens: usize,
    pub temperature: f32,
}

impl Default for LlmSettings {
    fn default() -> Self {
        Self {
            max_tokens: 512,
            temperature: 0.7,
        }
    }
}

/// Register LLM functions with the Rhai engine.
///
/// Registered functions:
/// - `llm::generate(prompt)` - Generate text from a prompt
/// - `llm::generate_json(prompt)` - Generate JSON response
/// - `llm::think(prompt)` - Generate with thinking mode
/// - `llm::set_max_tokens(n)` - Set max tokens for generation
/// - `llm::set_temperature(t)` - Set temperature for generation
pub fn register_llm_functions(
    engine: &mut Engine,
    inference: Arc<RwLock<InferenceEngine>>,
    settings: Arc<RwLock<LlmSettings>>,
) {
    // Create llm module
    let mut llm_module = rhai::Module::new();

    // llm::generate(prompt) -> String
    let inf = inference.clone();
    let set = settings.clone();
    llm_module.set_native_fn("generate", move |prompt: &str| {
        let inf = inf.clone();
        let set = set.clone();
        let prompt = prompt.to_string();

        // Use block_on to bridge sync Rhai with async inference
        let result = Handle::current().block_on(async move {
            let settings = set.read().await;
            let max_tokens = settings.max_tokens;
            drop(settings);

            debug!(
                "LLM generate: {} chars, max {} tokens",
                prompt.len(),
                max_tokens
            );

            let engine = inf.read().await;
            engine.generate_chat(&prompt, max_tokens).await
        });

        match result {
            Ok(text) => Ok(text),
            Err(e) => {
                error!("LLM generation failed: {}", e);
                Err(format!("LLM error: {}", e).into())
            }
        }
    });

    // llm::generate_json(prompt) -> Dynamic (map)
    let inf = inference.clone();
    let set = settings.clone();
    llm_module.set_native_fn("generate_json", move |prompt: &str| {
        let inf = inf.clone();
        let set = set.clone();
        // Add JSON instruction to prompt
        let json_prompt = format!("{}\n\nRespond with valid JSON only. No other text.", prompt);

        let result = Handle::current().block_on(async move {
            let settings = set.read().await;
            let max_tokens = settings.max_tokens;
            drop(settings);

            debug!("LLM generate_json: {} chars", json_prompt.len());

            let engine = inf.read().await;
            let text = engine.generate_chat(&json_prompt, max_tokens).await?;

            // Try to extract JSON from response
            extract_and_parse_json(&text)
        });

        match result {
            Ok(value) => json_to_dynamic(&value),
            Err(e) => {
                error!("LLM JSON generation failed: {}", e);
                Err(format!("LLM error: {}", e).into())
            }
        }
    });

    // llm::think(prompt) -> #{ thinking: String, response: String }
    let inf = inference.clone();
    let set = settings.clone();
    llm_module.set_native_fn("think", move |prompt: &str| {
        let inf = inf.clone();
        let set = set.clone();
        // Add thinking instruction
        let think_prompt = format!(
            "Think step by step about this problem. First explain your reasoning process in <thinking> tags, then provide your final answer.\n\n{}",
            prompt
        );

        let result = Handle::current().block_on(async move {
            let settings = set.read().await;
            let max_tokens = settings.max_tokens;
            drop(settings);

            info!("LLM think: {} chars", think_prompt.len());

            let engine = inf.read().await;
            let text = engine.generate_chat(&think_prompt, max_tokens).await?;

            // Parse thinking and response
            parse_thinking_response(&text)
        });

        match result {
            Ok((thinking, response)) => {
                let mut map = Map::new();
                map.insert("thinking".into(), Dynamic::from(thinking));
                map.insert("response".into(), Dynamic::from(response));
                Ok(Dynamic::from_map(map))
            }
            Err(e) => {
                error!("LLM think failed: {}", e);
                Err(format!("LLM error: {}", e).into())
            }
        }
    });

    // llm::set_max_tokens(n)
    let set = settings.clone();
    llm_module.set_native_fn("set_max_tokens", move |n: i64| {
        let set = set.clone();
        Handle::current().block_on(async move {
            let mut settings = set.write().await;
            settings.max_tokens = n as usize;
            debug!("LLM max_tokens set to {}", n);
        });
        Ok(())
    });

    // llm::set_temperature(t)
    let set = settings.clone();
    llm_module.set_native_fn("set_temperature", move |t: f64| {
        let set = set.clone();
        Handle::current().block_on(async move {
            let mut settings = set.write().await;
            settings.temperature = t as f32;
            debug!("LLM temperature set to {}", t);
        });
        Ok(())
    });

    // Register the llm module
    engine.register_static_module("llm", llm_module.into());
}

/// Extract JSON from LLM response (handles markdown code blocks).
fn extract_and_parse_json(text: &str) -> clowd_core::Result<serde_json::Value> {
    let text = text.trim();

    // Try to find JSON in code blocks first
    if let Some(start) = text.find("```json") {
        let content_start = start + 7;
        if let Some(end) = text[content_start..].find("```") {
            let json_str = &text[content_start..content_start + end].trim();
            return serde_json::from_str(json_str).map_err(|e| {
                clowd_core::ClowdError::inference(format!("JSON parse error: {}", e))
            });
        }
    }

    // Try to find JSON in generic code blocks
    if let Some(start) = text.find("```") {
        let content_start = text[start + 3..].find('\n').map(|i| start + 3 + i + 1);
        if let Some(content_start) = content_start {
            if let Some(end) = text[content_start..].find("```") {
                let json_str = &text[content_start..content_start + end].trim();
                if let Ok(value) = serde_json::from_str(json_str) {
                    return Ok(value);
                }
            }
        }
    }

    // Try to find JSON object or array directly
    if let Some(start) = text.find('{') {
        if let Some(end) = text.rfind('}') {
            if end > start {
                let json_str = &text[start..=end];
                if let Ok(value) = serde_json::from_str(json_str) {
                    return Ok(value);
                }
            }
        }
    }

    if let Some(start) = text.find('[') {
        if let Some(end) = text.rfind(']') {
            if end > start {
                let json_str = &text[start..=end];
                if let Ok(value) = serde_json::from_str(json_str) {
                    return Ok(value);
                }
            }
        }
    }

    // Last resort: try to parse the whole thing
    serde_json::from_str(text)
        .map_err(|e| clowd_core::ClowdError::inference(format!("JSON parse error: {}", e)))
}

/// Parse thinking response to extract thinking and final answer.
fn parse_thinking_response(text: &str) -> clowd_core::Result<(String, String)> {
    let text = text.trim();

    // Try to extract <thinking>...</thinking>
    if let Some(start) = text.find("<thinking>") {
        let content_start = start + 10;
        if let Some(end) = text[content_start..].find("</thinking>") {
            let thinking = text[content_start..content_start + end].trim().to_string();
            let response = text[content_start + end + 11..].trim().to_string();
            return Ok((thinking, response));
        }
    }

    // Try markdown-style thinking blocks
    if text.contains("**Thinking**") || text.contains("## Thinking") {
        let parts: Vec<&str> = text.splitn(2, "**Answer**").collect();
        if parts.len() == 2 {
            let thinking = parts[0]
                .replace("**Thinking**", "")
                .replace("## Thinking", "")
                .trim()
                .to_string();
            let response = parts[1].trim().to_string();
            return Ok((thinking, response));
        }

        let parts: Vec<&str> = text.splitn(2, "## Answer").collect();
        if parts.len() == 2 {
            let thinking = parts[0]
                .replace("**Thinking**", "")
                .replace("## Thinking", "")
                .trim()
                .to_string();
            let response = parts[1].trim().to_string();
            return Ok((thinking, response));
        }
    }

    // No clear separation, return all as response with empty thinking
    Ok((String::new(), text.to_string()))
}

/// Convert serde_json::Value to Rhai Dynamic.
fn json_to_dynamic(value: &serde_json::Value) -> Result<Dynamic, Box<rhai::EvalAltResult>> {
    match value {
        serde_json::Value::Null => Ok(Dynamic::UNIT),
        serde_json::Value::Bool(b) => Ok(Dynamic::from(*b)),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(Dynamic::from(i))
            } else if let Some(f) = n.as_f64() {
                Ok(Dynamic::from(f))
            } else {
                Ok(Dynamic::UNIT)
            }
        }
        serde_json::Value::String(s) => Ok(Dynamic::from(s.clone())),
        serde_json::Value::Array(arr) => {
            let rhai_arr: Vec<Dynamic> =
                arr.iter().filter_map(|v| json_to_dynamic(v).ok()).collect();
            Ok(Dynamic::from_array(rhai_arr))
        }
        serde_json::Value::Object(obj) => {
            let mut map = Map::new();
            for (k, v) in obj {
                if let Ok(dyn_val) = json_to_dynamic(v) {
                    map.insert(k.clone().into(), dyn_val);
                }
            }
            Ok(Dynamic::from_map(map))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_json_code_block() {
        let text = "Here is the result:\n```json\n{\"key\": \"value\"}\n```\nDone.";
        let result = extract_and_parse_json(text).unwrap();
        assert_eq!(result["key"], "value");
    }

    #[test]
    fn test_extract_json_raw() {
        let text = "The answer is {\"name\": \"test\", \"count\": 42}";
        let result = extract_and_parse_json(text).unwrap();
        assert_eq!(result["name"], "test");
        assert_eq!(result["count"], 42);
    }

    #[test]
    fn test_parse_thinking_with_tags() {
        let text =
            "<thinking>\nStep 1: Think\nStep 2: More thinking\n</thinking>\nThe answer is 42.";
        let (thinking, response) = parse_thinking_response(text).unwrap();
        assert!(thinking.contains("Step 1"));
        assert_eq!(response, "The answer is 42.");
    }
}
