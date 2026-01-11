//! Built-in tools: calculator, web search, etc.

use crate::mcp::{Tool, ToolDefinition, ToolResult};
use async_trait::async_trait;
use clowd_core::Result;
use serde_json::json;
use tracing::info;

/// Calculator tool for mathematical expressions.
pub struct Calculator;

impl Calculator {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for Calculator {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "calculator".to_string(),
            description: "Evaluate mathematical expressions".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "expression": {
                        "type": "string",
                        "description": "The mathematical expression to evaluate"
                    }
                },
                "required": ["expression"]
            }),
        }
    }

    async fn call(&self, arguments: serde_json::Value) -> Result<ToolResult> {
        let expression = arguments
            .get("expression")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        info!("Calculator evaluating: {}", expression);

        // Simple evaluation for basic operations
        // In production, use a proper expression parser
        let result = evaluate_simple(expression);

        match result {
            Ok(value) => Ok(ToolResult {
                success: true,
                content: value.to_string(),
                error: None,
            }),
            Err(e) => Ok(ToolResult {
                success: false,
                content: String::new(),
                error: Some(e),
            }),
        }
    }
}

impl Default for Calculator {
    fn default() -> Self {
        Self::new()
    }
}

/// Very simple expression evaluator (for demo purposes).
fn evaluate_simple(expr: &str) -> std::result::Result<f64, String> {
    // Parse simple expressions like "2 + 2" or "10 * 5"
    let expr = expr.trim();

    // Try to parse as a single number first
    if let Ok(n) = expr.parse::<f64>() {
        return Ok(n);
    }

    // Try basic operations
    for op in ['+', '-', '*', '/'] {
        if let Some(pos) = expr.rfind(op) {
            let left = expr[..pos].trim();
            let right = expr[pos + 1..].trim();

            let left_val = evaluate_simple(left)?;
            let right_val = evaluate_simple(right)?;

            return match op {
                '+' => Ok(left_val + right_val),
                '-' => Ok(left_val - right_val),
                '*' => Ok(left_val * right_val),
                '/' => {
                    if right_val == 0.0 {
                        Err("Division by zero".to_string())
                    } else {
                        Ok(left_val / right_val)
                    }
                }
                _ => unreachable!(),
            };
        }
    }

    Err(format!("Cannot evaluate: {}", expr))
}

/// Web search tool.
pub struct WebSearchTool {
    /// API key for the search provider (if needed).
    api_key: Option<String>,
}

impl WebSearchTool {
    pub fn new() -> Self {
        Self { api_key: None }
    }

    pub fn with_api_key(mut self, key: impl Into<String>) -> Self {
        self.api_key = Some(key.into());
        self
    }
}

#[async_trait]
impl Tool for WebSearchTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "web_search".to_string(),
            description: "Search the web for information".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "The search query"
                    },
                    "num_results": {
                        "type": "integer",
                        "description": "Number of results to return (default: 5)",
                        "default": 5
                    }
                },
                "required": ["query"]
            }),
        }
    }

    async fn call(&self, arguments: serde_json::Value) -> Result<ToolResult> {
        let query = arguments
            .get("query")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let num_results = arguments
            .get("num_results")
            .and_then(|v| v.as_u64())
            .unwrap_or(5) as usize;

        info!("Web search: {} (limit: {})", query, num_results);

        // TODO: Implement actual web search
        // This would integrate with a search API like Brave, DuckDuckGo, or SearXNG

        Ok(ToolResult {
            success: true,
            content: format!(
                "Search results for '{}' would appear here. \
                 This is a placeholder - integrate with a search API.",
                query
            ),
            error: None,
        })
    }
}

impl Default for WebSearchTool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_evaluate_simple() {
        assert_eq!(evaluate_simple("2 + 2").unwrap(), 4.0);
        assert_eq!(evaluate_simple("10 * 5").unwrap(), 50.0);
        assert_eq!(evaluate_simple("100 / 4").unwrap(), 25.0);
        assert_eq!(evaluate_simple("10 - 3").unwrap(), 7.0);
    }

    #[tokio::test]
    async fn test_calculator_tool() {
        let calc = Calculator::new();
        let result = calc
            .call(json!({ "expression": "2 + 2" }))
            .await
            .unwrap();

        assert!(result.success);
        assert_eq!(result.content, "4");
    }
}
