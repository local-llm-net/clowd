# Privacy

Clowd runs entirely on your machine. The defaults are designed so that **doing nothing keeps you private**.

## What Clowd stores locally

- Chat sessions and messages → `~/.clowd/clowd.db` (SQLite).
- Ingested documents and their chunks → SQLite + Tantivy + sqlite-vec.
- Pulled model files → `~/.clowd/models/` (GGUF binaries).
- Settings → `~/.clowd/settings.json`.

## What Clowd sends over the network

Nothing automatically. Specifically:

| Action | Network call? |
| --- | --- |
| Launch the app | ❌ |
| Chat with a local model | ❌ |
| Ingest a document | ❌ |
| Smart Search (RAG) | ❌ |
| Pull a model from the catalog | ✅ — Hugging Face only; you initiate |
| Tool: Web search | ✅ — DuckDuckGo or Brave; you enable in Settings |
| Tool: Fetch URL | ✅ — the URL the tool was called with |
| MCP server | depends on the server you configured |
| API server (Coding tab) | binds to `127.0.0.1` only by default |

## Telemetry

There is no telemetry. No usage pings, no crash reports leaving the device, no `User-Agent` identifying you. Verify with any local network sniffer.

## Offline mode

Clowd only touches the network when you ask it to (pulling a model, the one-time embedder download, web search if you enable it). **Settings → Privacy → Offline mode** (off by default) blocks even those: model pulls and the Whisper download are refused, the embedder is loaded from the local cache only, and the web-search tool is not registered. Enable it for a hard guarantee.

## Logs

Clowd writes logs to stdout when run from a terminal (`RUST_LOG=...`). When run as a packaged app, logs go to your OS log directory:

- macOS: `~/Library/Logs/com.clowd.app/`
- Linux: `~/.local/state/clowd/`
- Windows: `%LOCALAPPDATA%\com.clowd.app\logs\`

Logs may contain prompt text. They are local-only — Clowd does not upload them.

## API server

The API server is **off by default**. When on, it binds to `127.0.0.1` (not reachable from your LAN). To expose it more broadly, change `apiHost` in Settings — but consider also setting an `authToken` bearer.

## Data export

To export your data:

```bash
cp -R ~/.clowd ~/clowd-export
```

To wipe:

```bash
rm -rf ~/.clowd
```

## Security disclosures

See [SECURITY.md](https://github.com/local-llm-net/clowd/blob/main/SECURITY.md).
