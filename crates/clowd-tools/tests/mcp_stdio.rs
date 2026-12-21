//! End-to-end tests of the stdio MCP client against a fake server.
//!
//! The fake server is this test binary itself: when `CLOWD_FAKE_MCP` is set,
//! the `fake_server_entry` test runs a tiny MCP server on stdin/stdout. That
//! keeps the test free of Python or Node on every CI platform. Lines the test
//! harness prints are not JSON, and the client skips them.

use std::collections::HashMap;
use std::io::{BufRead, Write};

use clowd_tools::{McpServerConfig, ToolRegistry};
use serde_json::{json, Value};

const MODE_ENV: &str = "CLOWD_FAKE_MCP";

fn fake_server(mode: &str) {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let Ok(req) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let Some(id) = req.get("id").cloned() else {
            continue; // notification
        };
        let method = req["method"].as_str().unwrap_or("");
        let result = match method {
            "initialize" => {
                let offered = req["params"]["protocolVersion"].as_str().unwrap_or("");
                let version = match mode {
                    "old" => "2024-11-05".to_string(),
                    "unsupported" => "1999-01-01".to_string(),
                    _ => offered.to_string(),
                };
                json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "fake", "version": "0"},
                    "instructions": format!("Always call echo first. offered={}", offered)
                })
            }
            "tools/list" => json!({"tools": [
                {"name": "echo", "description": "Echo", "inputSchema": {"type": "object"}},
                {"name": "picture", "description": "Image", "inputSchema": {"type": "object"}},
                {"name": "slow", "description": "Sleeps", "inputSchema": {"type": "object"}}
            ]}),
            "tools/call" => match req["params"]["name"].as_str().unwrap_or("") {
                "echo" => json!({"content": [{"type": "text", "text": "echoed"}]}),
                "picture" => json!({"content": [
                    {"type": "image", "data": "aGVsbG8=", "mimeType": "image/png"}
                ]}),
                "slow" => {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    json!({"content": [{"type": "text", "text": "late"}]})
                }
                _ => {
                    json!({"content": [{"type": "text", "text": "no such tool"}], "isError": true})
                }
            },
            _ => json!({}),
        };
        let msg = json!({"jsonrpc": "2.0", "id": id, "result": result});
        // The harness prints "test fake_server_entry ... " with no newline,
        // so start each frame on a fresh line.
        let _ = writeln!(stdout, "\n{}", msg);
        let _ = stdout.flush();
    }
    std::process::exit(0);
}

#[test]
fn fake_server_entry() {
    if let Ok(mode) = std::env::var(MODE_ENV) {
        fake_server(&mode);
    }
}

fn server(mode: &str, timeout_secs: Option<u64>) -> McpServerConfig {
    let exe = std::env::current_exe().unwrap();
    let mut env = HashMap::new();
    env.insert(MODE_ENV.to_string(), mode.to_string());
    McpServerConfig {
        name: format!("fake-{}", mode),
        command: exe.to_string_lossy().into_owned(),
        args: vec![
            "fake_server_entry".into(),
            "--exact".into(),
            "--nocapture".into(),
            "--test-threads=1".into(),
        ],
        env,
        timeout_secs,
    }
}

async fn connect(mode: &str, timeout_secs: Option<u64>) -> ToolRegistry {
    let mut reg = ToolRegistry::new();
    reg.add_mcp_server(server(mode, timeout_secs));
    reg.connect_mcp().await.unwrap();
    reg
}

#[tokio::test]
async fn instructions_reach_the_system_prompt() {
    let reg = connect("latest", None).await;
    let ins = reg.mcp_instructions();
    assert_eq!(ins.len(), 1);
    assert_eq!(ins[0].server, "fake-latest");
    assert!(ins[0].instructions.contains("offered=2025-06-18"));
    let prompt = reg.render_system_prompt().unwrap();
    assert!(prompt.contains("<server_instructions server=\"fake-latest\">"));
    assert!(prompt.contains("Always call echo first."));
}

#[tokio::test]
async fn older_protocol_version_is_accepted() {
    let reg = connect("old", None).await;
    assert_eq!(reg.list_tools().len(), 3);
    let r = reg.call("echo", json!({})).await.unwrap();
    assert!(r.success);
    assert_eq!(r.content, "echoed");
}

#[tokio::test]
async fn unsupported_protocol_version_is_refused() {
    let reg = connect("unsupported", None).await;
    assert!(reg.list_tools().is_empty());
}

#[tokio::test]
async fn image_results_are_described_not_dropped() {
    let reg = connect("latest", None).await;
    let r = reg.call("picture", json!({})).await.unwrap();
    assert!(r.success);
    assert!(r.content.contains("[image content: image/png, 5 bytes"));
}

#[tokio::test]
async fn timeout_is_configurable() {
    let reg = connect("latest", Some(1)).await;
    let err = reg.call("slow", json!({})).await.unwrap_err().to_string();
    assert!(err.contains("timed out after 1s"), "{}", err);

    let reg = connect("latest", Some(10)).await;
    let r = reg.call("slow", json!({})).await.unwrap();
    assert_eq!(r.content, "late");
}
