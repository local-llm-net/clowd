# Tools

Clowd lets the model call tools — either **built-ins** that ship with the app, or external **MCP servers** you configure.

## Enabling tools

Open **Settings → Tools**. Each toggle controls one capability:

- **Calculator** (on by default) — precedence-aware expression evaluator.
- **Web search** (off) — DuckDuckGo HTML, with optional Brave API key fallback.
- **File tools** (off) — sandboxed read/write of `~/.clowd/workspace/`.
- **MCP servers** — add stdio MCP servers (see below).

When tools are enabled, Clowd injects a system-prompt schema listing them. After the model responds, Clowd parses for `<tool_call>` markers and executes — up to `Max tool turns` (default 5) per user message.

## Built-in tools

### Calculator

```
<tool_call name="calculator">
  {"expression": "(13 + 7) * 4"}
</tool_call>
```

Supports `+ - * /` and parentheses with precedence.

### Web search

```
<tool_call name="web_search">
  {"query": "claude opus 4.7 release date", "num_results": 5}
</tool_call>
```

Returns up to 10 results with title/URL/snippet. Uses Brave if `Settings → Tools → Brave API key` is set; otherwise scrapes DuckDuckGo HTML.

### Fetch URL

```
<tool_call name="fetch_url">
  {"url": "https://example.com/article"}
</tool_call>
```

Capped at 2 MB; HTML content is stripped to text.

### File read / write

```
<tool_call name="file_read">  {"path": "notes.md"} </tool_call>
<tool_call name="file_write"> {"path": "notes.md", "content": "..."} </tool_call>
```

Both operate inside `~/.clowd/workspace/`. Paths that try to escape (`..`) are rejected.

## MCP servers

Clowd is an MCP client. It speaks the stdio transport of the [Model Context Protocol](https://modelcontextprotocol.io/) and discovers tools from any compliant server.

Add one in **Settings → Tools → MCP servers**:

| Field | Example |
| --- | --- |
| Name | `filesystem` |
| Command | `npx` |
| Args | `-y @modelcontextprotocol/server-filesystem /Users/you/notes` |

On save, Clowd spawns the server, sends `initialize`, queries `tools/list`, and merges the result into the available tool set. Tool calls route automatically to the right server.

What Clowd supports:

- **Protocol versions**: Clowd offers MCP `2025-06-18` and also accepts `2025-03-26` and `2024-11-05` if the server answers with one of those. It refuses a server that answers with any other version, and logs the reason.
- **Server instructions**: if a server returns `instructions` from `initialize`, Clowd adds them to the model's tool prompt, labelled with the server name. Each server's instructions are capped at 4,000 characters.
- **Tool results**: text, embedded text resources and resource links reach the model as text. Images, audio and binary resources are described with a placeholder (MIME type and size), because Clowd's tool loop passes only text to the model. If a result has no content items, Clowd passes `structuredContent` as JSON.
- **Timeout**: each request to a server, tool calls included, times out after 30 seconds by default. For slow tools, set `timeoutSecs` on that server's entry in `~/.clowd/settings.json`:

```json
{ "name": "builds", "command": "my-mcp-server", "args": [], "timeoutSecs": 300 }
```

See [Custom MCP server](../guides/custom-mcp-server.md) for writing your own.

## Caveats

- Tool calling quality depends on the model. Larger models (8B+) follow the schema reliably; tiny models often skip tool calls.
- Tool output is appended verbatim to the conversation; the model may quote or paraphrase it.
- Web search uses public endpoints; expect rate limits if you query rapidly.
