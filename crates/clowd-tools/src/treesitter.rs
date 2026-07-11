//! Tree-sitter powered code-structure tool.
//!
//! Exposes a single `code_structure` tool to coding models: given a source
//! snippet (and a language or filename), it parses the code with tree-sitter
//! and returns a nested outline of the definitions it contains — functions,
//! types, classes, methods, interfaces — each with its line number.
//!
//! This gives a model a fast, reliable structural map of a file without having
//! to read every line, which is useful before navigating or editing code.

use crate::mcp::{Tool, ToolDefinition, ToolResult};
use async_trait::async_trait;
use clowd_core::Result;
use serde_json::json;
use tree_sitter::{Language, Node, Parser};

/// Languages the tool can parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lang {
    Rust,
    Python,
    JavaScript,
    TypeScript,
    Tsx,
    Go,
}

impl Lang {
    /// Resolve a language from an explicit name or a filename extension.
    fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "rust" | "rs" => Some(Lang::Rust),
            "python" | "py" => Some(Lang::Python),
            "javascript" | "js" | "jsx" | "mjs" | "cjs" => Some(Lang::JavaScript),
            "typescript" | "ts" => Some(Lang::TypeScript),
            "tsx" => Some(Lang::Tsx),
            "go" => Some(Lang::Go),
            _ => None,
        }
    }

    /// Infer a language from a filename's extension.
    fn from_filename(filename: &str) -> Option<Self> {
        let ext = filename.rsplit('.').next()?;
        Self::parse(ext)
    }

    fn ts_language(self) -> Language {
        match self {
            Lang::Rust => tree_sitter_rust::LANGUAGE.into(),
            Lang::Python => tree_sitter_python::LANGUAGE.into(),
            Lang::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
            Lang::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Lang::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Lang::Go => tree_sitter_go::LANGUAGE.into(),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Lang::Rust => "rust",
            Lang::Python => "python",
            Lang::JavaScript => "javascript",
            Lang::TypeScript => "typescript",
            Lang::Tsx => "tsx",
            Lang::Go => "go",
        }
    }
}

/// A single extracted definition.
struct Symbol {
    kind: &'static str,
    name: String,
    line: usize,
    depth: usize,
}

/// Tree-sitter code-structure extraction tool.
pub struct CodeStructureTool;

impl CodeStructureTool {
    pub fn new() -> Self {
        Self
    }
}

impl Default for CodeStructureTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for CodeStructureTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "code_structure".to_string(),
            description: "Parse source code with tree-sitter and return a nested outline of its \
                definitions (functions, types, classes, methods, interfaces) with line numbers. \
                Supported languages: rust, python, javascript, typescript, tsx, go. Provide the \
                source in `code` and either a `language` or a `filename` to infer it from."
                .to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "code": {
                        "type": "string",
                        "description": "The source code to analyze"
                    },
                    "language": {
                        "type": "string",
                        "description": "Language: rust, python, javascript, typescript, tsx, or go",
                        "enum": ["rust", "python", "javascript", "typescript", "tsx", "go"]
                    },
                    "filename": {
                        "type": "string",
                        "description": "Optional filename; language is inferred from its extension if `language` is omitted"
                    }
                },
                "required": ["code"]
            }),
        }
    }

    async fn call(&self, arguments: serde_json::Value) -> Result<ToolResult> {
        let code = arguments.get("code").and_then(|v| v.as_str()).unwrap_or("");
        if code.trim().is_empty() {
            return Ok(err("`code` is required and must be non-empty"));
        }

        // Resolve language from `language`, else from `filename`.
        let lang = arguments
            .get("language")
            .and_then(|v| v.as_str())
            .and_then(Lang::parse)
            .or_else(|| {
                arguments
                    .get("filename")
                    .and_then(|v| v.as_str())
                    .and_then(Lang::from_filename)
            });

        let lang = match lang {
            Some(l) => l,
            None => {
                return Ok(err(
                    "Could not determine language. Pass `language` (rust, python, javascript, \
                     typescript, tsx, go) or a `filename` with a recognized extension.",
                ))
            }
        };

        let outline = match extract_outline(code, lang) {
            Ok(o) => o,
            Err(e) => return Ok(err(&e)),
        };

        Ok(ToolResult {
            success: true,
            content: outline,
            error: None,
        })
    }
}

fn err(msg: &str) -> ToolResult {
    ToolResult {
        success: false,
        content: String::new(),
        error: Some(msg.to_string()),
    }
}

/// Parse `code` and render a nested outline string.
fn extract_outline(code: &str, lang: Lang) -> std::result::Result<String, String> {
    let mut parser = Parser::new();
    parser
        .set_language(&lang.ts_language())
        .map_err(|e| format!("Failed to set language: {}", e))?;

    let tree = parser
        .parse(code, None)
        .ok_or_else(|| "Failed to parse source".to_string())?;

    let mut symbols = Vec::new();
    collect(tree.root_node(), code.as_bytes(), lang, 0, &mut symbols);

    if symbols.is_empty() {
        return Ok(format!(
            "{} — no top-level definitions found ({} bytes parsed)",
            lang.label(),
            code.len()
        ));
    }

    let mut out = format!("{} — {} definitions\n", lang.label(), symbols.len());
    for s in &symbols {
        out.push_str(&format!(
            "{}{} {}  (L{})\n",
            "  ".repeat(s.depth + 1),
            s.kind,
            s.name,
            s.line
        ));
    }
    Ok(out.trim_end().to_string())
}

/// Recursively collect definition nodes, tracking nesting depth.
fn collect(node: Node, src: &[u8], lang: Lang, depth: usize, out: &mut Vec<Symbol>) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if let Some((kind, name)) = symbol_for(&child, src, lang) {
            out.push(Symbol {
                kind,
                name,
                line: child.start_position().row + 1,
                depth,
            });
            collect(child, src, lang, depth + 1, out);
        } else {
            collect(child, src, lang, depth, out);
        }
    }
}

/// If `node` is a definition of interest for `lang`, return (kind label, name).
fn symbol_for(node: &Node, src: &[u8], lang: Lang) -> Option<(&'static str, String)> {
    let kind = node.kind();
    let named = |label: &'static str| node_name(node, src).map(|n| (label, n));

    match lang {
        Lang::Rust => match kind {
            "function_item" => named("fn"),
            "struct_item" => named("struct"),
            "enum_item" => named("enum"),
            "union_item" => named("union"),
            "trait_item" => named("trait"),
            "mod_item" => named("mod"),
            "type_item" => named("type"),
            "const_item" => named("const"),
            "static_item" => named("static"),
            "macro_definition" => named("macro"),
            "impl_item" => Some(("impl", rust_impl_name(node, src))),
            _ => None,
        },
        Lang::Python => match kind {
            "function_definition" => named("def"),
            "class_definition" => named("class"),
            _ => None,
        },
        Lang::JavaScript => match kind {
            "function_declaration" | "generator_function_declaration" => named("function"),
            "class_declaration" => named("class"),
            "method_definition" => named("method"),
            _ => None,
        },
        Lang::TypeScript | Lang::Tsx => match kind {
            "function_declaration" | "generator_function_declaration" => named("function"),
            "class_declaration" | "abstract_class_declaration" => named("class"),
            "method_definition" => named("method"),
            "interface_declaration" => named("interface"),
            "type_alias_declaration" => named("type"),
            "enum_declaration" => named("enum"),
            _ => None,
        },
        Lang::Go => match kind {
            "function_declaration" => named("func"),
            "method_declaration" => named("method"),
            "type_spec" => named("type"),
            _ => None,
        },
    }
}

/// Extract the `name` field of a node as UTF-8 text.
fn node_name(node: &Node, src: &[u8]) -> Option<String> {
    node.child_by_field_name("name")
        .and_then(|n| n.utf8_text(src).ok())
        .map(|s| s.to_string())
}

/// Build a readable name for a Rust `impl` block: "Type" or "Trait for Type".
fn rust_impl_name(node: &Node, src: &[u8]) -> String {
    let type_txt = node
        .child_by_field_name("type")
        .and_then(|n| n.utf8_text(src).ok())
        .unwrap_or("?");
    match node
        .child_by_field_name("trait")
        .and_then(|n| n.utf8_text(src).ok())
    {
        Some(tr) => format!("{} for {}", tr, type_txt),
        None => type_txt.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rust_outline() {
        let tool = CodeStructureTool::new();
        let code = r#"
struct Foo { x: i32 }
impl Foo {
    fn new() -> Self { Foo { x: 0 } }
}
fn main() { let _ = Foo::new(); }
"#;
        let res = tool
            .call(json!({ "code": code, "language": "rust" }))
            .await
            .unwrap();
        assert!(res.success, "error: {:?}", res.error);
        assert!(res.content.contains("struct Foo"));
        assert!(res.content.contains("impl Foo"));
        assert!(res.content.contains("fn new"));
        assert!(res.content.contains("fn main"));
    }

    #[tokio::test]
    async fn infer_language_from_filename() {
        let tool = CodeStructureTool::new();
        let res = tool
            .call(json!({
                "code": "def hello():\n    pass\n",
                "filename": "greet.py"
            }))
            .await
            .unwrap();
        assert!(res.success, "error: {:?}", res.error);
        assert!(res.content.contains("def hello"));
    }

    #[tokio::test]
    async fn unknown_language_errors() {
        let tool = CodeStructureTool::new();
        let res = tool
            .call(json!({ "code": "x = 1", "language": "cobol" }))
            .await
            .unwrap();
        assert!(!res.success);
    }
}
