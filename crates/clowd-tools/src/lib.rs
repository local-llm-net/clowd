//! clowd-tools: Tool framework, built-ins, MCP client, and parser.

pub mod builtin;
pub mod mcp;
pub mod parser;
#[cfg(windows)]
pub mod reader;
pub mod registry;
pub mod treesitter;

pub use builtin::{
    Calculator, FetchUrlTool, FileReadTool, FileTools, FileWriteTool, WebSearchTool,
};
pub use mcp::{
    McpClient, McpServerConfig, ServerInstructions, Tool, ToolCall, ToolDefinition, ToolResult,
};
pub use parser::{parse_tool_calls, ParsedToolCall};
pub use registry::ToolRegistry;
pub use treesitter::CodeStructureTool;
