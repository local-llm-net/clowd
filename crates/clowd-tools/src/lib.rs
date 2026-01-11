//! clowd-tools: Tool framework and MCP client.

pub mod builtin;
pub mod mcp;

pub use builtin::{Calculator, WebSearchTool};
pub use mcp::McpClient;
