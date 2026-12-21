//! Tauri commands for tool discovery and MCP server management.

use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use clowd_tools::{McpServerConfig, ToolDefinition};

use crate::error::{CommandError, CommandResult};
use crate::state::AppState;

/// Subset of `ToolDefinition` shaped for the frontend.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub name: String,
    pub description: String,
    /// JSON schema for the tool's arguments.
    pub parameters: serde_json::Value,
}

impl From<ToolDefinition> for ToolInfo {
    fn from(t: ToolDefinition) -> Self {
        Self {
            name: t.name,
            description: t.description,
            parameters: t.parameters,
        }
    }
}

/// List every tool currently registered (built-ins + connected MCP).
#[tauri::command]
pub async fn list_tools(state: State<'_, Arc<AppState>>) -> CommandResult<Vec<ToolInfo>> {
    let tools = state.tools.read().await;
    Ok(tools.list_tools().into_iter().map(ToolInfo::from).collect())
}

/// Spawn a single MCP server in isolation, run `tools/list`, and report what
/// it advertises. Used by the Settings UI to validate a server config before
/// the user saves it.
#[tauri::command]
pub async fn test_mcp_server(
    name: String,
    command: String,
    args: Vec<String>,
    env: std::collections::HashMap<String, String>,
) -> CommandResult<Vec<ToolInfo>> {
    use clowd_tools::McpClient;

    let mut client = McpClient::new();
    client.add_server(McpServerConfig {
        name,
        command,
        args,
        env,
        timeout_secs: None,
    });
    client
        .connect_all()
        .await
        .map_err(|e| CommandError::internal(e.to_string()))?;

    Ok(client
        .available_tools()
        .into_iter()
        .map(ToolInfo::from)
        .collect())
}

/// Re-read settings, rebuild built-ins, and restart MCP children.
///
/// Call this from the frontend after the user saves new tool settings.
#[tauri::command]
pub async fn reload_tools(state: State<'_, Arc<AppState>>) -> CommandResult<()> {
    use clowd_tools::{Calculator, FetchUrlTool, FileTools, ToolRegistry, WebSearchTool};
    use std::sync::Arc as StdArc;

    let settings = state.settings.read().await.tools.clone();
    let data_dir = state.data_dir.clone();

    let mut fresh = ToolRegistry::new();
    if settings.enable_calculator {
        fresh.register_builtin(StdArc::new(Calculator::new()));
    }
    if settings.enable_web_search {
        fresh.register_builtin(StdArc::new(
            WebSearchTool::new().with_brave_key(settings.brave_api_key.clone()),
        ));
        fresh.register_builtin(StdArc::new(FetchUrlTool::new()));
    }
    if settings.enable_file_tools {
        let workspace = data_dir.join("workspace");
        let (reader, writer) = FileTools::pair(workspace);
        fresh.register_builtin(StdArc::new(reader));
        fresh.register_builtin(StdArc::new(writer));
    }
    for server in &settings.mcp_servers {
        if !server.enabled {
            continue;
        }
        fresh.add_mcp_server(McpServerConfig {
            name: server.name.clone(),
            command: server.command.clone(),
            args: server.args.clone(),
            env: server.env.clone(),
            timeout_secs: server.timeout_secs,
        });
    }
    let _ = fresh.connect_mcp().await;
    *state.tools.write().await = fresh;
    Ok(())
}
