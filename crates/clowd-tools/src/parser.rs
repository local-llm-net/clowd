//! Tool-call marker parser.
//!
//! The convention the model is told to emit:
//!
//! ```text
//! <tool_call name="calculator">{"expression": "2+2"}</tool_call>
//! ```
//!
//! We keep the syntax intentionally simple so any base model can produce it
//! without function-calling fine-tuning. The parser is forgiving: malformed
//! JSON or unclosed tags are skipped silently rather than crashing the loop.

use serde_json::Value;

/// One parsed tool-call invocation.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedToolCall {
    pub name: String,
    pub arguments: Value,
}

/// Extract every well-formed `<tool_call …>…</tool_call>` block from text,
/// in document order. Malformed blocks are skipped.
pub fn parse_tool_calls(text: &str) -> Vec<ParsedToolCall> {
    let mut out = Vec::new();
    let mut cursor = 0usize;

    while let Some(open_rel) = text[cursor..].find("<tool_call") {
        let open = cursor + open_rel;
        // Find end of opening tag
        let Some(open_end_rel) = text[open..].find('>') else {
            break;
        };
        let open_end = open + open_end_rel + 1;
        let open_tag = &text[open..open_end];

        // Extract name="..."
        let Some(name) = extract_attr(open_tag, "name") else {
            cursor = open_end;
            continue;
        };

        // Look for closing tag
        let Some(close_rel) = text[open_end..].find("</tool_call>") else {
            break;
        };
        let close = open_end + close_rel;
        let body = text[open_end..close].trim();

        // Body should be JSON. Be lenient: empty body → empty object.
        let arguments = if body.is_empty() {
            Value::Object(Default::default())
        } else {
            match serde_json::from_str::<Value>(body) {
                Ok(v) => v,
                Err(_) => {
                    // Try to recover by stripping markdown code fences (```json … ```)
                    let stripped = strip_code_fence(body);
                    match serde_json::from_str::<Value>(stripped) {
                        Ok(v) => v,
                        Err(_) => {
                            cursor = close + "</tool_call>".len();
                            continue;
                        }
                    }
                }
            }
        };

        out.push(ParsedToolCall { name, arguments });
        cursor = close + "</tool_call>".len();
    }

    out
}

fn extract_attr(tag: &str, attr: &str) -> Option<String> {
    let needle = format!("{}=\"", attr);
    let start = tag.find(&needle)? + needle.len();
    let rest = &tag[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn strip_code_fence(s: &str) -> &str {
    let trimmed = s.trim();
    if let Some(rest) = trimmed.strip_prefix("```json") {
        return rest.trim_end_matches("```").trim();
    }
    if let Some(rest) = trimmed.strip_prefix("```") {
        return rest.trim_end_matches("```").trim();
    }
    trimmed
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn single_call() {
        let calls = parse_tool_calls(
            r#"sure: <tool_call name="calculator">{"expression":"2+2"}</tool_call> done."#,
        );
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].name, "calculator");
        assert_eq!(calls[0].arguments, json!({"expression":"2+2"}));
    }

    #[test]
    fn multiple_calls() {
        let calls = parse_tool_calls(
            r#"<tool_call name="a">{}</tool_call><tool_call name="b">{"x":1}</tool_call>"#,
        );
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].name, "a");
        assert_eq!(calls[1].name, "b");
        assert_eq!(calls[1].arguments, json!({"x":1}));
    }

    #[test]
    fn malformed_json_skipped() {
        let calls = parse_tool_calls(r#"<tool_call name="x">not json</tool_call>"#);
        assert!(calls.is_empty());
    }

    #[test]
    fn no_calls_in_plain_text() {
        let calls = parse_tool_calls("Hello, world.");
        assert!(calls.is_empty());
    }

    #[test]
    fn fenced_json_recovered() {
        let calls = parse_tool_calls(
            r#"<tool_call name="web_search">```json
{"query":"rust"}
```</tool_call>"#,
        );
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].arguments, json!({"query":"rust"}));
    }
}
