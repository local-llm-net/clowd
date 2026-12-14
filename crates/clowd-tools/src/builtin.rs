//! Built-in tools: calculator, web search, file I/O, URL fetch.

use crate::mcp::{Tool, ToolDefinition, ToolResult};
use async_trait::async_trait;
use clowd_core::Result;
use serde_json::json;
use std::path::{Path, PathBuf};
use tracing::info;

// ============================================================================
// Calculator
// ============================================================================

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
            description: "Evaluate mathematical expressions (supports + - * / parentheses)"
                .to_string(),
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

        match evaluate_simple(expression) {
            Ok(value) => Ok(ToolResult {
                success: true,
                content: format_number(value),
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

fn format_number(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{}", n)
    }
}

/// Simple recursive-descent expression evaluator with operator precedence.
fn evaluate_simple(expr: &str) -> std::result::Result<f64, String> {
    let tokens = tokenize(expr)?;
    let mut p = Parser { tokens, pos: 0 };
    let v = p.parse_expr()?;
    if p.pos != p.tokens.len() {
        return Err(format!("Unexpected token at position {}", p.pos));
    }
    Ok(v)
}

#[derive(Debug, Clone)]
enum Tok {
    Num(f64),
    Op(char),
    LParen,
    RParen,
}

fn tokenize(s: &str) -> std::result::Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            let num: f64 = s[start..i]
                .parse()
                .map_err(|e: std::num::ParseFloatError| e.to_string())?;
            out.push(Tok::Num(num));
            continue;
        }
        match c {
            '+' | '-' | '*' | '/' => out.push(Tok::Op(c)),
            '(' => out.push(Tok::LParen),
            ')' => out.push(Tok::RParen),
            _ => return Err(format!("Unexpected character: {:?}", c)),
        }
        i += 1;
    }
    Ok(out)
}

struct Parser {
    tokens: Vec<Tok>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }
    fn bump(&mut self) -> Option<Tok> {
        let t = self.tokens.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }
    fn parse_expr(&mut self) -> std::result::Result<f64, String> {
        let mut left = self.parse_term()?;
        while let Some(Tok::Op(op @ ('+' | '-'))) = self.peek().cloned() {
            self.bump();
            let right = self.parse_term()?;
            left = if op == '+' {
                left + right
            } else {
                left - right
            };
        }
        Ok(left)
    }
    fn parse_term(&mut self) -> std::result::Result<f64, String> {
        let mut left = self.parse_factor()?;
        while let Some(Tok::Op(op @ ('*' | '/'))) = self.peek().cloned() {
            self.bump();
            let right = self.parse_factor()?;
            left = match op {
                '*' => left * right,
                '/' => {
                    if right == 0.0 {
                        return Err("Division by zero".to_string());
                    }
                    left / right
                }
                _ => unreachable!(),
            };
        }
        Ok(left)
    }
    fn parse_factor(&mut self) -> std::result::Result<f64, String> {
        match self.bump() {
            Some(Tok::Num(n)) => Ok(n),
            Some(Tok::Op('-')) => Ok(-self.parse_factor()?),
            Some(Tok::Op('+')) => self.parse_factor(),
            Some(Tok::LParen) => {
                let v = self.parse_expr()?;
                match self.bump() {
                    Some(Tok::RParen) => Ok(v),
                    _ => Err("Missing closing parenthesis".to_string()),
                }
            }
            other => Err(format!("Expected number, got {:?}", other)),
        }
    }
}

// ============================================================================
// Web search (DuckDuckGo HTML / Brave fallback)
// ============================================================================

const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 \
     (KHTML, like Gecko) Chrome/120.0 Safari/537.36 Clowd/0.2";

/// Web search tool backed by DuckDuckGo HTML, with optional Brave API fallback.
pub struct WebSearchTool {
    brave_api_key: Option<String>,
    client: reqwest::Client,
}

impl WebSearchTool {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .expect("reqwest client");
        Self {
            brave_api_key: None,
            client,
        }
    }

    pub fn with_brave_key(mut self, key: impl Into<String>) -> Self {
        let k = key.into();
        if !k.is_empty() {
            self.brave_api_key = Some(k);
        }
        self
    }

    async fn search_brave(&self, query: &str, n: usize) -> anyhow::Result<Vec<SearchHit>> {
        let key = self
            .brave_api_key
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("no brave key"))?;
        let url = format!(
            "https://api.search.brave.com/res/v1/web/search?q={}&count={}",
            urlencoding::encode(query),
            n
        );
        let resp = self
            .client
            .get(url)
            .header("X-Subscription-Token", key)
            .header("Accept", "application/json")
            .send()
            .await?
            .error_for_status()?;
        let body: serde_json::Value = resp.json().await?;
        let mut hits = Vec::new();
        if let Some(results) = body.pointer("/web/results").and_then(|v| v.as_array()) {
            for r in results.iter().take(n) {
                hits.push(SearchHit {
                    title: r
                        .get("title")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    url: r
                        .get("url")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    snippet: r
                        .get("description")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                });
            }
        }
        Ok(hits)
    }

    async fn search_duckduckgo(&self, query: &str, n: usize) -> anyhow::Result<Vec<SearchHit>> {
        let url = format!(
            "https://html.duckduckgo.com/html/?q={}",
            urlencoding::encode(query)
        );
        let body = self
            .client
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        let doc = scraper::Html::parse_document(&body);
        let result_sel = scraper::Selector::parse("div.result, div.web-result").unwrap();
        let title_sel = scraper::Selector::parse("a.result__a, h2 a").unwrap();
        let snippet_sel = scraper::Selector::parse(".result__snippet, .result-snippet").unwrap();

        let mut hits = Vec::new();
        for node in doc.select(&result_sel).take(n) {
            let a = node.select(&title_sel).next();
            let title = a
                .map(|n| n.text().collect::<String>().trim().to_string())
                .unwrap_or_default();
            let href = a
                .and_then(|n| n.value().attr("href"))
                .unwrap_or("")
                .to_string();
            let snippet = node
                .select(&snippet_sel)
                .next()
                .map(|n| n.text().collect::<String>().trim().to_string())
                .unwrap_or_default();

            // DDG wraps URLs in /l/?uddg=...; unwrap when present.
            let url = if let Some(idx) = href.find("uddg=") {
                let raw = &href[idx + 5..];
                let end = raw.find('&').unwrap_or(raw.len());
                urlencoding::decode(&raw[..end])
                    .map(|c| c.to_string())
                    .unwrap_or(href.clone())
            } else {
                href
            };
            if title.is_empty() && url.is_empty() {
                continue;
            }
            hits.push(SearchHit {
                title,
                url,
                snippet,
            });
        }
        Ok(hits)
    }
}

#[derive(Debug)]
struct SearchHit {
    title: String,
    url: String,
    snippet: String,
}

#[async_trait]
impl Tool for WebSearchTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "web_search".to_string(),
            description: "Search the web for current information. Returns a list of titles, URLs, and snippets.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "The search query"
                    },
                    "num_results": {
                        "type": "integer",
                        "description": "Number of results (default: 5, max: 10)",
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
            .unwrap_or("")
            .trim();
        if query.is_empty() {
            return Ok(ToolResult {
                success: false,
                content: String::new(),
                error: Some("Empty query".to_string()),
            });
        }
        let n = arguments
            .get("num_results")
            .and_then(|v| v.as_u64())
            .unwrap_or(5)
            .clamp(1, 10) as usize;

        info!("Web search: {} (limit: {})", query, n);

        let hits = if self.brave_api_key.is_some() {
            match self.search_brave(query, n).await {
                Ok(h) if !h.is_empty() => h,
                Ok(_) | Err(_) => self.search_duckduckgo(query, n).await.unwrap_or_default(),
            }
        } else {
            self.search_duckduckgo(query, n).await.unwrap_or_default()
        };

        if hits.is_empty() {
            return Ok(ToolResult {
                success: false,
                content: String::new(),
                error: Some(format!("No results for '{}'", query)),
            });
        }

        let mut body = String::new();
        for (i, h) in hits.iter().enumerate() {
            body.push_str(&format!(
                "{}. {}\n   {}\n   {}\n\n",
                i + 1,
                h.title,
                h.url,
                h.snippet
            ));
        }
        Ok(ToolResult {
            success: true,
            content: body.trim_end().to_string(),
            error: None,
        })
    }
}

impl Default for WebSearchTool {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// HTTP fetch
// ============================================================================

const FETCH_MAX_BYTES: usize = 2 * 1024 * 1024; // 2 MB cap

/// Fetch a URL and return its body (size-capped). Useful for letting the model
/// follow up on a search result.
pub struct FetchUrlTool {
    client: reqwest::Client,
}

impl FetchUrlTool {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(std::time::Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .expect("reqwest client");
        Self { client }
    }
}

impl Default for FetchUrlTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for FetchUrlTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "fetch_url".to_string(),
            description: "Fetch the contents of a URL (HTML stripped to text, capped at 2MB)."
                .to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "url": {
                        "type": "string",
                        "description": "The URL to fetch (http or https)"
                    }
                },
                "required": ["url"]
            }),
        }
    }

    async fn call(&self, arguments: serde_json::Value) -> Result<ToolResult> {
        let url = arguments.get("url").and_then(|v| v.as_str()).unwrap_or("");
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Ok(ToolResult {
                success: false,
                content: String::new(),
                error: Some("URL must start with http:// or https://".to_string()),
            });
        }
        let resp = match self.client.get(url).send().await {
            Ok(r) => r,
            Err(e) => {
                return Ok(ToolResult {
                    success: false,
                    content: String::new(),
                    error: Some(format!("Request failed: {}", e)),
                })
            }
        };
        let status = resp.status();
        let ct = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let bytes = match resp.bytes().await {
            Ok(b) => b,
            Err(e) => {
                return Ok(ToolResult {
                    success: false,
                    content: String::new(),
                    error: Some(format!("Body read failed: {}", e)),
                })
            }
        };
        let mut body = bytes.to_vec();
        if body.len() > FETCH_MAX_BYTES {
            body.truncate(FETCH_MAX_BYTES);
        }
        let text = String::from_utf8_lossy(&body).to_string();

        // If HTML, strip to text.
        let content = if ct.contains("html") {
            let doc = scraper::Html::parse_document(&text);
            let body_sel = scraper::Selector::parse("body").unwrap();
            doc.select(&body_sel)
                .next()
                .map(|n| n.text().collect::<Vec<_>>().join(" "))
                .unwrap_or(text)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            text
        };

        Ok(ToolResult {
            success: status.is_success(),
            content: if content.len() > 12000 {
                format!("{}…(truncated)", &content[..12000])
            } else {
                content
            },
            error: if status.is_success() {
                None
            } else {
                Some(format!("HTTP {}", status.as_u16()))
            },
        })
    }
}

// ============================================================================
// File tools (sandboxed)
// ============================================================================

/// Factory for the file-tool pair (read + write) confined to a sandbox dir.
pub struct FileTools;

impl FileTools {
    /// Build read and write tools sharing the same sandbox. The sandbox dir
    /// is created if missing. The model can only see files at or below this dir.
    pub fn pair(sandbox: PathBuf) -> (FileReadTool, FileWriteTool) {
        let _ = std::fs::create_dir_all(&sandbox);
        (
            FileReadTool {
                sandbox: sandbox.clone(),
            },
            FileWriteTool { sandbox },
        )
    }
}

fn resolve_in_sandbox(sandbox: &Path, rel: &str) -> std::result::Result<PathBuf, String> {
    let candidate = sandbox.join(rel);
    let canon = std::fs::canonicalize(&candidate).or_else(|_| {
        // For writes, the file may not exist yet — canonicalize the parent.
        let parent = candidate
            .parent()
            .ok_or_else(|| "Invalid path".to_string())?;
        let parent_canon =
            std::fs::canonicalize(parent).map_err(|e| format!("Parent invalid: {}", e))?;
        Ok::<PathBuf, String>(
            parent_canon.join(
                candidate
                    .file_name()
                    .ok_or_else(|| "Invalid path".to_string())?,
            ),
        )
    })?;
    let sandbox_canon = std::fs::canonicalize(sandbox).map_err(|e| e.to_string())?;
    if !canon.starts_with(&sandbox_canon) {
        return Err("Path escapes sandbox".to_string());
    }
    Ok(canon)
}

pub struct FileReadTool {
    sandbox: PathBuf,
}

#[async_trait]
impl Tool for FileReadTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "file_read".to_string(),
            description: format!(
                "Read a UTF-8 text file from the workspace ({}).",
                self.sandbox.display()
            ),
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Relative path inside the workspace"
                    }
                },
                "required": ["path"]
            }),
        }
    }

    async fn call(&self, arguments: serde_json::Value) -> Result<ToolResult> {
        let path = arguments.get("path").and_then(|v| v.as_str()).unwrap_or("");
        match resolve_in_sandbox(&self.sandbox, path) {
            Err(e) => Ok(ToolResult {
                success: false,
                content: String::new(),
                error: Some(e),
            }),
            Ok(p) => match tokio::fs::read_to_string(&p).await {
                Ok(text) => Ok(ToolResult {
                    success: true,
                    content: text,
                    error: None,
                }),
                Err(e) => Ok(ToolResult {
                    success: false,
                    content: String::new(),
                    error: Some(format!("Read failed: {}", e)),
                }),
            },
        }
    }
}

pub struct FileWriteTool {
    sandbox: PathBuf,
}

#[async_trait]
impl Tool for FileWriteTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "file_write".to_string(),
            description: format!(
                "Write a UTF-8 text file to the workspace ({}).",
                self.sandbox.display()
            ),
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Relative path inside the workspace"
                    },
                    "content": {
                        "type": "string",
                        "description": "File contents"
                    }
                },
                "required": ["path", "content"]
            }),
        }
    }

    async fn call(&self, arguments: serde_json::Value) -> Result<ToolResult> {
        let path = arguments.get("path").and_then(|v| v.as_str()).unwrap_or("");
        let content = arguments
            .get("content")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        match resolve_in_sandbox(&self.sandbox, path) {
            Err(e) => Ok(ToolResult {
                success: false,
                content: String::new(),
                error: Some(e),
            }),
            Ok(p) => {
                if let Some(parent) = p.parent() {
                    let _ = tokio::fs::create_dir_all(parent).await;
                }
                match tokio::fs::write(&p, content).await {
                    Ok(()) => Ok(ToolResult {
                        success: true,
                        content: format!("Wrote {} bytes to {}", content.len(), p.display()),
                        error: None,
                    }),
                    Err(e) => Ok(ToolResult {
                        success: false,
                        content: String::new(),
                        error: Some(format!("Write failed: {}", e)),
                    }),
                }
            }
        }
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
        assert_eq!(evaluate_simple("2 + 3 * 4").unwrap(), 14.0);
        assert_eq!(evaluate_simple("(2 + 3) * 4").unwrap(), 20.0);
        assert_eq!(evaluate_simple("-5 + 3").unwrap(), -2.0);
    }

    #[tokio::test]
    async fn test_calculator_tool() {
        let calc = Calculator::new();
        let result = calc
            .call(json!({ "expression": "(2 + 3) * 4" }))
            .await
            .unwrap();
        assert!(result.success);
        assert_eq!(result.content, "20");
    }
}
