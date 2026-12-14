//! Model Context Protocol (MCP) client.
//!
//! Implements the stdio transport from the MCP 2024-11-05 spec: a child
//! process speaks line-delimited JSON-RPC 2.0 over its stdin/stdout. We
//! handle `initialize`, `tools/list`, and `tools/call`.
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

        match tokio::time::timeout(std::time::Duration::from_secs(30), rx).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err("rpc dropped".to_string()),
            Err(_) => {
                self.pending.lock().await.remove(&id);
                Err(format!("rpc {} timed out after 30s", method))
            }
        }
    }

    async fn initialize(&mut self) -> std::result::Result<(), String> {
        let params = serde_json::json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "clientInfo": { "name": "clowd", "version": env!("CARGO_PKG_VERSION") }
        });
        self.rpc("initialize", Some(params)).await?;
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
        // MCP returns `{ content: [{type, text, ...}], isError? }`
        let is_error = resp
            .get("isError")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let mut body = String::new();
        if let Some(arr) = resp.get("content").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(t) = item.get("text").and_then(|v| v.as_str()) {
                    if !body.is_empty() {
                        body.push('\n');
                    }
                    body.push_str(t);
                }
            }
        } else if let Some(s) = resp.as_str() {
            body.push_str(s);
        } else {
            body = resp.to_string();
        }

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
        });
        assert_eq!(client.servers.len(), 1);
    }
}
