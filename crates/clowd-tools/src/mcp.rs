//! Model Context Protocol (MCP) client.
//!
//! Implements the MCP stdio transport: a child process speaks line-delimited
//! JSON-RPC 2.0 over its stdin/stdout. We handle `initialize` (with protocol
//! version negotiation and server `instructions`), `tools/list`, and
//! `tools/call`.
//!
//! The client supports multiple server connections; tool calls are routed
//! to whichever server registered the matching tool name (first-wins on
//! collision).

use async_trait::async_trait;
use clowd_core::{ClowdError, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{oneshot, Mutex};
use tracing::{debug, error, info, warn};

/// Protocol versions this client speaks, newest first. The first entry is
/// offered in `initialize`; the server may answer with any of them.
pub const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

/// Default timeout for a single JSON-RPC request, `tools/call` included.
pub const DEFAULT_TIMEOUT_SECS: u64 = 30;

/// Server instructions longer than this are cut so one server cannot crowd
/// the model's context.
pub const MAX_INSTRUCTIONS_CHARS: usize = 4000;

/// In-flight JSON-RPC requests, keyed by request id, awaiting their response.
type PendingMap =
    Arc<Mutex<HashMap<u64, oneshot::Sender<std::result::Result<serde_json::Value, String>>>>>;

/// A tool definition (MCP-style schema).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

/// A tool call request (model -> client).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub name: String,
    pub arguments: serde_json::Value,
}

/// Result of a tool call.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    pub success: bool,
    pub content: String,
    pub error: Option<String>,
}

/// Trait for tools that can be called locally (built-ins live behind this).
#[async_trait]
pub trait Tool: Send + Sync {
    fn definition(&self) -> ToolDefinition;
    async fn call(&self, arguments: serde_json::Value) -> Result<ToolResult>;
}

/// Configuration for an MCP server child process.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfig {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: HashMap<String, String>,
    /// Per-request timeout in seconds (`tools/call` included). `None` or 0
    /// means [`DEFAULT_TIMEOUT_SECS`].
    #[serde(default)]
    pub timeout_secs: Option<u64>,
}

impl McpServerConfig {
    fn timeout(&self) -> std::time::Duration {
        match self.timeout_secs {
            Some(s) if s > 0 => std::time::Duration::from_secs(s),
            _ => std::time::Duration::from_secs(DEFAULT_TIMEOUT_SECS),
        }
    }
}

/// Instructions a connected server returned from `initialize`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerInstructions {
    pub server: String,
    pub instructions: String,
}

/// Check the server's answer to our `initialize` offer.
fn negotiate_protocol_version(server_version: Option<&str>) -> std::result::Result<String, String> {
    match server_version {
        Some(v) if SUPPORTED_PROTOCOL_VERSIONS.contains(&v) => Ok(v.to_string()),
        Some(v) => Err(format!(
            "server answered with MCP protocol version {} but clowd supports only {}",
            v,
            SUPPORTED_PROTOCOL_VERSIONS.join(", ")
        )),
        None => Err("initialize result has no protocolVersion".to_string()),
    }
}

/// Trim and cap server instructions; `None` if empty.
fn clean_instructions(raw: Option<&str>) -> Option<String> {
    let t = raw?.trim();
    if t.is_empty() {
        return None;
    }
    if t.chars().count() <= MAX_INSTRUCTIONS_CHARS {
        return Some(t.to_string());
    }
    let cut: String = t.chars().take(MAX_INSTRUCTIONS_CHARS).collect();
    Some(format!(
        "{}\n[instructions truncated by clowd]",
        cut.trim_end()
    ))
}

/// Approximate decoded size of a base64 payload, for placeholders.
fn base64_decoded_len(data: &str) -> usize {
    let len = data.trim().len();
    let pad = data
        .trim_end()
        .chars()
        .rev()
        .take_while(|c| *c == '=')
        .count();
    (len / 4 * 3).saturating_sub(pad)
}

/// Turn one MCP content item into text the model can read. Clowd's tool loop
/// is text-only, so binary content becomes a short placeholder.
fn render_content_item(item: &serde_json::Value) -> Option<String> {
    let kind = item.get("type").and_then(|v| v.as_str()).unwrap_or("");
    let mime = item
        .get("mimeType")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown type");
    match kind {
        "text" => item
            .get("text")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        "image" | "audio" => {
            let size = item
                .get("data")
                .and_then(|v| v.as_str())
                .map(base64_decoded_len)
                .unwrap_or(0);
            Some(format!(
                "[{} content: {}, {} bytes; not shown because clowd passes only text to the model]",
                kind, mime, size
            ))
        }
        "resource" => {
            let res = item.get("resource")?;
            let uri = res.get("uri").and_then(|v| v.as_str()).unwrap_or("");
            if let Some(text) = res.get("text").and_then(|v| v.as_str()) {
                Some(format!("[resource {}]\n{}", uri, text))
            } else {
                let mime = res
                    .get("mimeType")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown type");
                let size = res
                    .get("blob")
                    .and_then(|v| v.as_str())
                    .map(base64_decoded_len)
                    .unwrap_or(0);
                Some(format!(
                    "[resource {}: {}, {} bytes of binary data; not shown]",
                    uri, mime, size
                ))
            }
        }
        "resource_link" => {
            let uri = item.get("uri").and_then(|v| v.as_str()).unwrap_or("");
            let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let mut s = format!("[resource link: {}", uri);
            if !name.is_empty() {
                s.push_str(&format!(" ({})", name));
            }
            if let Some(d) = item.get("description").and_then(|v| v.as_str()) {
                s.push_str(&format!(" - {}", d));
            }
            s.push(']');
            Some(s)
        }
        _ => item
            .get("text")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .or_else(|| Some(format!("[unsupported content type: {}]", kind))),
    }
}

/// Render a `tools/call` result to text: every content item in order, and
/// `structuredContent` as JSON when there is no content to show.
fn render_tool_result(resp: &serde_json::Value) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(arr) = resp.get("content").and_then(|v| v.as_array()) {
        parts.extend(arr.iter().filter_map(render_content_item));
    } else if let Some(s) = resp.as_str() {
        return s.to_string();
    } else if resp.get("structuredContent").is_none() {
        return resp.to_string();
    }
    if parts.iter().all(|p| p.trim().is_empty()) {
        if let Some(sc) = resp.get("structuredContent") {
            return sc.to_string();
        }
    }
    parts.join("\n")
}

// ----- JSON-RPC framing -----

#[derive(Debug, Serialize)]
struct JsonRpcRequest<'a> {
    jsonrpc: &'a str,
    id: u64,
    method: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    params: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct JsonRpcResponse {
    #[allow(dead_code)]
    #[serde(default)]
    jsonrpc: Option<String>,
    #[serde(default)]
    id: Option<serde_json::Value>,
    #[serde(default)]
    result: Option<serde_json::Value>,
    #[serde(default)]
    error: Option<JsonRpcError>,
}

#[derive(Debug, Deserialize)]
struct JsonRpcError {
    #[allow(dead_code)]
    code: i64,
    message: String,
}

/// A live connection to a single MCP server.
struct McpConnection {
    name: String,
    stdin: Mutex<ChildStdin>,
    next_id: AtomicU64,
    pending: PendingMap,
    tools: Vec<ToolDefinition>,
    timeout: std::time::Duration,
    protocol_version: Option<String>,
    instructions: Option<String>,
    #[allow(dead_code)]
    child: Mutex<Child>,
}

impl McpConnection {
    async fn spawn(config: &McpServerConfig) -> std::result::Result<Self, String> {
        let mut cmd = Command::new(&config.command);
        cmd.args(&config.args);
        for (k, v) in &config.env {
            cmd.env(k, v);
        }
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("spawn {}: {}", config.command, e))?;
        let stdin = child.stdin.take().ok_or_else(|| "no stdin".to_string())?;
        let stdout = child.stdout.take().ok_or_else(|| "no stdout".to_string())?;
        let stderr = child.stderr.take();

        let pending: PendingMap = Arc::new(Mutex::new(HashMap::new()));
        let pending_for_reader = pending.clone();
        let name_for_reader = config.name.clone();
        tokio::spawn(async move {
            let reader = BufReader::new(stdout);
            let mut lines = reader.lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                debug!(server = %name_for_reader, "<- {}", line);
                match serde_json::from_str::<JsonRpcResponse>(line) {
                    Ok(resp) => {
                        if let Some(id) = resp.id.as_ref().and_then(|v| v.as_u64()) {
                            let mut map = pending_for_reader.lock().await;
                            if let Some(tx) = map.remove(&id) {
                                let result = if let Some(err) = resp.error {
                                    Err(err.message)
                                } else {
                                    Ok(resp.result.unwrap_or(serde_json::Value::Null))
                                };
                                let _ = tx.send(result);
                            }
                        }
                    }
                    Err(e) => {
                        warn!(server = %name_for_reader, "bad JSON-RPC frame: {} | {}", e, line)
                    }
                }
            }
            debug!(server = %name_for_reader, "stdout closed");
        });

        if let Some(stderr) = stderr {
            let name_for_stderr = config.name.clone();
            tokio::spawn(async move {
                let reader = BufReader::new(stderr);
                let mut lines = reader.lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    debug!(server = %name_for_stderr, "stderr: {}", line);
                }
            });
        }

        Ok(Self {
            name: config.name.clone(),
            stdin: Mutex::new(stdin),
            next_id: AtomicU64::new(1),
            pending,
            tools: Vec::new(),
            timeout: config.timeout(),
            protocol_version: None,
            instructions: None,
            child: Mutex::new(child),
        })
    }

    async fn rpc(
        &self,
        method: &str,
        params: Option<serde_json::Value>,
    ) -> std::result::Result<serde_json::Value, String> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let req = JsonRpcRequest {
            jsonrpc: "2.0",
            id,
            method,
            params,
        };
        let line = serde_json::to_string(&req).map_err(|e| e.to_string())? + "\n";

        let (tx, rx) = oneshot::channel();
        self.pending.lock().await.insert(id, tx);

        debug!(server = %self.name, "-> {}", line.trim());
        self.stdin
            .lock()
            .await
            .write_all(line.as_bytes())
            .await
            .map_err(|e| format!("stdin write: {}", e))?;

        match tokio::time::timeout(self.timeout, rx).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err("rpc dropped".to_string()),
            Err(_) => {
                self.pending.lock().await.remove(&id);
                Err(format!(
                    "rpc {} timed out after {}s (raise timeoutSecs for this MCP server)",
                    method,
                    self.timeout.as_secs()
                ))
            }
        }
    }

    async fn initialize(&mut self) -> std::result::Result<(), String> {
        let params = serde_json::json!({
            "protocolVersion": SUPPORTED_PROTOCOL_VERSIONS[0],
            "capabilities": {},
            "clientInfo": { "name": "clowd", "version": env!("CARGO_PKG_VERSION") }
        });
        let result = self.rpc("initialize", Some(params)).await?;
        let version =
            negotiate_protocol_version(result.get("protocolVersion").and_then(|v| v.as_str()))?;
        debug!(server = %self.name, "MCP protocol version {}", version);
        self.protocol_version = Some(version);
        self.instructions = clean_instructions(result.get("instructions").and_then(|v| v.as_str()));
        // MCP requires a `notifications/initialized` heartbeat; send it.
        let notif = serde_json::json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        });
        let line = serde_json::to_string(&notif).unwrap() + "\n";
        let _ = self.stdin.lock().await.write_all(line.as_bytes()).await;
        Ok(())
    }

    async fn fetch_tools(&mut self) -> std::result::Result<(), String> {
        let resp = self.rpc("tools/list", None).await?;
        let arr = resp
            .get("tools")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let mut tools = Vec::with_capacity(arr.len());
        for t in arr {
            let name = t
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if name.is_empty() {
                continue;
            }
            let description = t
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let parameters = t.get("inputSchema").cloned().unwrap_or(serde_json::json!({
                "type": "object", "properties": {}
            }));
            tools.push(ToolDefinition {
                name,
                description,
                parameters,
            });
        }
        self.tools = tools;
        Ok(())
    }

    async fn call_tool(
        &self,
        name: &str,
        arguments: serde_json::Value,
    ) -> std::result::Result<ToolResult, String> {
        let params = serde_json::json!({ "name": name, "arguments": arguments });
        let resp = self.rpc("tools/call", Some(params)).await?;
        // MCP returns `{ content: [...], structuredContent?, isError? }`
        let is_error = resp
            .get("isError")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let body = render_tool_result(&resp);

        Ok(ToolResult {
            success: !is_error,
            content: if is_error {
                String::new()
            } else {
                body.clone()
            },
            error: if is_error { Some(body) } else { None },
        })
    }
}

/// MCP client: connects to N stdio servers and aggregates their tools.
pub struct McpClient {
    servers: Vec<McpServerConfig>,
    connections: Vec<McpConnection>,
    /// Tool name -> connection index
    routing: HashMap<String, usize>,
}

impl McpClient {
    pub fn new() -> Self {
        Self {
            servers: Vec::new(),
            connections: Vec::new(),
            routing: HashMap::new(),
        }
    }

    pub fn add_server(&mut self, config: McpServerConfig) {
        info!("Registering MCP server: {}", config.name);
        self.servers.push(config);
    }

    /// Spawn every configured server and discover its tools.
    pub async fn connect_all(&mut self) -> Result<()> {
        for cfg in self.servers.clone() {
            match McpConnection::spawn(&cfg).await {
                Ok(mut conn) => {
                    if let Err(e) = conn.initialize().await {
                        error!("MCP {} initialize failed: {}", cfg.name, e);
                        continue;
                    }
                    if let Err(e) = conn.fetch_tools().await {
                        error!("MCP {} tools/list failed: {}", cfg.name, e);
                        continue;
                    }
                    info!(
                        "MCP {} connected; {} tools available",
                        cfg.name,
                        conn.tools.len()
                    );
                    let idx = self.connections.len();
                    for tool in &conn.tools {
                        // First registration wins on collision.
                        self.routing.entry(tool.name.clone()).or_insert(idx);
                    }
                    self.connections.push(conn);
                }
                Err(e) => error!("MCP {} spawn failed: {}", cfg.name, e),
            }
        }
        Ok(())
    }

    /// All tools currently available across all connected servers.
    pub fn available_tools(&self) -> Vec<ToolDefinition> {
        let mut out: Vec<ToolDefinition> = Vec::new();
        for conn in &self.connections {
            for t in &conn.tools {
                out.push(t.clone());
            }
        }
        out
    }

    /// `instructions` from each connected server's `initialize` result, in
    /// connection order. Servers that sent none are skipped.
    pub fn server_instructions(&self) -> Vec<ServerInstructions> {
        self.connections
            .iter()
            .filter_map(|c| {
                c.instructions.as_ref().map(|i| ServerInstructions {
                    server: c.name.clone(),
                    instructions: i.clone(),
                })
            })
            .collect()
    }

    /// Negotiated protocol version per connected server, in connection order.
    pub fn protocol_versions(&self) -> Vec<(String, String)> {
        self.connections
            .iter()
            .filter_map(|c| {
                c.protocol_version
                    .as_ref()
                    .map(|v| (c.name.clone(), v.clone()))
            })
            .collect()
    }

    /// Route a tool call to the server that registered it.
    pub async fn call_tool(&self, name: &str, arguments: serde_json::Value) -> Result<ToolResult> {
        let Some(&idx) = self.routing.get(name) else {
            return Err(ClowdError::Tool(format!("Tool not found: {}", name)));
        };
        let conn = &self.connections[idx];
        conn.call_tool(name, arguments)
            .await
            .map_err(ClowdError::Tool)
    }
}

impl Default for McpClient {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mcp_client_creation() {
        let client = McpClient::new();
        assert!(client.available_tools().is_empty());
    }

    #[test]
    fn test_add_server() {
        let mut client = McpClient::new();
        client.add_server(McpServerConfig {
            name: "test-server".to_string(),
            command: "echo".to_string(),
            args: vec!["hello".to_string()],
            env: HashMap::new(),
            timeout_secs: None,
        });
        assert_eq!(client.servers.len(), 1);
    }

    #[test]
    fn negotiates_supported_versions_only() {
        for v in SUPPORTED_PROTOCOL_VERSIONS {
            assert_eq!(negotiate_protocol_version(Some(v)).unwrap(), *v);
        }
        let err = negotiate_protocol_version(Some("1999-01-01")).unwrap_err();
        assert!(err.contains("1999-01-01") && err.contains("2025-06-18"));
        assert!(negotiate_protocol_version(None).is_err());
    }

    #[test]
    fn timeout_defaults_and_overrides() {
        let mut cfg = McpServerConfig {
            name: "s".into(),
            command: "x".into(),
            args: vec![],
            env: HashMap::new(),
            timeout_secs: None,
        };
        assert_eq!(cfg.timeout().as_secs(), DEFAULT_TIMEOUT_SECS);
        cfg.timeout_secs = Some(0);
        assert_eq!(cfg.timeout().as_secs(), DEFAULT_TIMEOUT_SECS);
        cfg.timeout_secs = Some(600);
        assert_eq!(cfg.timeout().as_secs(), 600);
        let parsed: McpServerConfig =
            serde_json::from_str(r#"{"name":"a","command":"b"}"#).unwrap();
        assert_eq!(parsed.timeout_secs, None);
    }

    #[test]
    fn instructions_are_trimmed_and_capped() {
        assert_eq!(clean_instructions(None), None);
        assert_eq!(clean_instructions(Some("  \n ")), None);
        assert_eq!(
            clean_instructions(Some(" use x first ")).unwrap(),
            "use x first"
        );
        let long = "a".repeat(MAX_INSTRUCTIONS_CHARS + 50);
        let out = clean_instructions(Some(&long)).unwrap();
        assert!(out.ends_with("[instructions truncated by clowd]"));
        assert!(out.chars().count() < MAX_INSTRUCTIONS_CHARS + 50);
    }

    #[test]
    fn renders_text_and_non_text_content() {
        let resp = serde_json::json!({
            "content": [
                {"type": "text", "text": "hello"},
                {"type": "image", "data": "aGVsbG8=", "mimeType": "image/png"},
                {"type": "audio", "data": "AAAA", "mimeType": "audio/wav"},
                {"type": "resource", "resource": {"uri": "file:///a.txt", "text": "body"}},
                {"type": "resource", "resource": {"uri": "file:///b.bin", "mimeType": "application/pdf", "blob": "AAAA"}},
                {"type": "resource_link", "uri": "file:///c.md", "name": "c.md"}
            ]
        });
        let out = render_tool_result(&resp);
        assert!(out.starts_with("hello\n"));
        assert!(out.contains("[image content: image/png, 5 bytes"));
        assert!(out.contains("[audio content: audio/wav, 3 bytes"));
        assert!(out.contains("[resource file:///a.txt]\nbody"));
        assert!(out.contains("[resource file:///b.bin: application/pdf, 3 bytes"));
        assert!(out.contains("[resource link: file:///c.md (c.md)]"));
    }

    #[test]
    fn structured_content_used_when_no_content() {
        let only = serde_json::json!({"content": [], "structuredContent": {"temp": 22}});
        assert_eq!(render_tool_result(&only), r#"{"temp":22}"#);
        let both = serde_json::json!({
            "content": [{"type": "text", "text": "22 C"}],
            "structuredContent": {"temp": 22}
        });
        assert_eq!(render_tool_result(&both), "22 C");
        let no_content_key = serde_json::json!({"structuredContent": {"ok": true}});
        assert_eq!(render_tool_result(&no_content_key), r#"{"ok":true}"#);
    }
}
