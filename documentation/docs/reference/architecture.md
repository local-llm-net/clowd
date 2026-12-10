# Architecture

A short tour. For deeper design notes, see the in-repo [`/docs`](https://github.com/local-llm-net/clowd/tree/main/docs).

## Stack

```
┌──────────────────────────────────────────────────────┐
│  Vue 3 + Pinia + Tailwind frontend (Vite, TS)        │
├──────────────────────────────────────────────────────┤
│  Tauri 2 webview ⇄ Rust core (IPC commands + events) │
├──────────────────────────────────────────────────────┤
│  ┌─────────────────┐  ┌────────────────────────────┐ │
│  │ clowd-inference │  │ clowd-search   clowd-tools │ │
│  │ (mullama)       │  │ (Tantivy)      (MCP)       │ │
│  └────────┬────────┘  └─────────┬──────────────────┘ │
│  ┌────────┴──────────────────────┴─────────────────┐ │
│  │ clowd-storage (SQLite + sqlite-vec)             │ │
│  └─────────────────────────────────────────────────┘ │
│  ┌─────────────────────────────────────────────────┐ │
│  │ clowd-api (OpenAI-/Anthropic-/Ollama-compat)    │ │
│  └─────────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────┘
```

## Streaming pipeline

When you send a chat message:

1. Frontend calls `invoke('send_message')`.
2. `clowd-ui::commands::chat::send_message` retrieves session history from SQLite, builds the prompt (with optional RAG context).
3. `InferenceEngine::generate_chat_streaming()` returns an `mpsc::Receiver<ChatToken>`.
4. A spawned task forwards each token to the frontend via `window.emit("chat:token", TokenEvent { ... })`.
5. The Pinia store listens, appends the token to the assistant message, and Vue re-renders.
6. On done, `is_done: true` flips `isStreaming` off; rate tracker stops.

The same `generate_chat_streaming` powers the API server's SSE endpoint.

## RAG pipeline

```
file → text extract → chunk → embed → write to sqlite-vec
                            ↘ Tantivy index
query → tokenize → Tantivy + vector top-N → RRF merge → top-K chunks → prompt
```

## Tools loop

```
user msg → tool schema injected → model → parse <tool_call> markers
                                       → execute via builtin or MCP
                                       → append result to context
                                       → re-prompt (≤ N turns)
                                       → user-visible reply
```

## Persistence boundaries

- **Operational** (sessions, messages, documents, chunks): SQLite.
- **Vectors**: `sqlite-vec` extension on a separate database file.
- **Full-text**: Tantivy directory.
- **Settings**: a single JSON file at `~/.clowd/settings.json`.
- **Models**: GGUF files in `~/.clowd/models/`.
- **Analytics**: DuckDB (currently lightly used).

## Process model

A single Tauri process hosts both the webview and the Rust core. The API server runs as a tokio task in the same process. MCP servers are *child processes* of the main app, started/stopped via `tokio::process::Command`.
