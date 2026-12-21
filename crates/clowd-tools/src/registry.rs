//! Aggregate registry of every tool the model can call.
//!
//! Held by the host app as a single source of truth. Local built-ins (calculator,
//! web search, file tools, etc.) are registered up-front; MCP servers contribute
//! their tools after `connect_all` is called.

use std::collections::HashMap;
use std::sync::Arc;

use crate::mcp::{
    McpClient, McpServerConfig, ServerInstructions, Tool, ToolDefinition, ToolResult,
};
use clowd_core::{ClowdError, Result};

/// Tool registry combining built-in tools and an MCP client.
pub struct ToolRegistry {
    builtins: HashMap<String, Arc<dyn Tool>>,
    mcp: McpClient,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self {
            builtins: HashMap::new(),
            mcp: McpClient::new(),
        }
    }

    /// Register a built-in tool. Later registrations overwrite earlier ones.
    pub fn register_builtin(&mut self, tool: Arc<dyn Tool>) {
        let name = tool.definition().name.clone();
        self.builtins.insert(name, tool);
    }

    /// Add an MCP server config (does not connect yet).
    pub fn add_mcp_server(&mut self, cfg: McpServerConfig) {
        self.mcp.add_server(cfg);
    }

    /// Spawn every registered MCP server and pull their tool list.
    pub async fn connect_mcp(&mut self) -> Result<()> {
        self.mcp.connect_all().await
    }

    /// Every tool currently available across both built-ins and connected MCP
    /// servers. Built-ins shadow MCP tools on name collision (built-ins are
    /// trusted code shipping with the app).
    pub fn list_tools(&self) -> Vec<ToolDefinition> {
        let mut out: Vec<ToolDefinition> = self.builtins.values().map(|t| t.definition()).collect();
        for mcp_tool in self.mcp.available_tools() {
            if !self.builtins.contains_key(&mcp_tool.name) {
                out.push(mcp_tool);
            }
        }
        // Stable ordering helps the system-prompt schema not flap between turns.
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    /// `instructions` sent by connected MCP servers during `initialize`.
    pub fn mcp_instructions(&self) -> Vec<ServerInstructions> {
        self.mcp.server_instructions()
    }

    /// Resolve and invoke a tool by name.
    pub async fn call(&self, name: &str, arguments: serde_json::Value) -> Result<ToolResult> {
        if let Some(tool) = self.builtins.get(name) {
            return tool.call(arguments).await;
        }
        // Fall through to MCP.
        match self.mcp.call_tool(name, arguments).await {
            Ok(r) => Ok(r),
            Err(ClowdError::Tool(msg)) if msg.starts_with("Tool not found") => Err(
                ClowdError::Tool(format!("Tool '{}' is not registered", name)),
            ),
            Err(e) => Err(e),
        }
    }

    /// Render a system-prompt prelude describing every tool the model can call.
    /// Returns `None` if no tools are available.
    pub fn render_system_prompt(&self) -> Option<String> {
        let tools = self.list_tools();
        if tools.is_empty() {
            return None;
        }
        let mut out = String::new();
        out.push_str(
            "You have access to tools. To call one, emit exactly:\n\
             <tool_call name=\"<tool_name>\">{\"arg\":\"value\"}</tool_call>\n\
             Wait for the tool result before continuing. Only call tools when you need them.\n\
             \n\
             Available tools:\n",
        );
        for t in tools {
            out.push_str(&format!(
                "- {}: {}\n  Args schema: {}\n",
                t.name, t.description, t.parameters
            ));
        }
        append_server_instructions(&mut out, &self.mcp.server_instructions());
        Some(out)
    }

    pub fn is_empty(&self) -> bool {
        self.builtins.is_empty() && self.mcp.available_tools().is_empty()
    }
}

/// Add each MCP server's own usage instructions, labelled by server name.
fn append_server_instructions(out: &mut String, instructions: &[ServerInstructions]) {
    if instructions.is_empty() {
        return;
    }
    out.push_str("\nInstructions from connected MCP servers:\n");
    for si in instructions {
        out.push_str(&format!(
            "\n<server_instructions server=\"{}\">\n{}\n</server_instructions>\n",
            si.server, si.instructions
        ));
    }
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_instructions_are_labelled() {
        let mut out = String::from("Available tools:\n");
        append_server_instructions(
            &mut out,
            &[ServerInstructions {
                server: "carveout".into(),
                instructions: "Call check_promotion before answering.".into(),
            }],
        );
        assert!(out.contains("Instructions from connected MCP servers:"));
        assert!(out.contains(
            "<server_instructions server=\"carveout\">\nCall check_promotion before answering.\n</server_instructions>"
        ));
    }

    #[test]
    fn no_instructions_adds_nothing() {
        let mut out = String::from("x");
        append_server_instructions(&mut out, &[]);
        assert_eq!(out, "x");
    }
}
