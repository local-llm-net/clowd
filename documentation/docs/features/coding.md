# Coding & API server

The **Coding** tab turns Clowd into a local OpenAI-compatible backend you can point editors at.

## Start the server

In the **Coding → API Server** tab:

1. Set a port (default `11435`, next to Ollama's 11434).
2. (Optional) Set a **Bearer token** if you want auth.
3. Click **Start**.

The status pill turns green. The server now listens on `http://127.0.0.1:<port>`.

## Endpoints

OpenAI-compatible:

| Path | Description |
| --- | --- |
| `POST /v1/chat/completions` | Chat completions, streaming SSE supported |
| `POST /v1/completions` | Text completions |
| `POST /v1/embeddings` | Embeddings |
| `GET /v1/models` | List loaded + locally downloaded models |

Anthropic-compatible:

| Path | Description |
| --- | --- |
| `POST /v1/messages` | Messages API |

Ollama-compatible:

| Path | Description |
| --- | --- |
| `GET /api/tags` | List models |
| `POST /api/chat` | Chat |
| `POST /api/generate` | Generation |

Plus `GET /health` and `GET /` for service discovery.

See the full schema in the [API reference](../reference/api.md).

## Authentication

If a bearer token is set in Settings, every request to the protected paths must include:

```
Authorization: Bearer <your-token>
```

`/health` and `/` stay open. Without a token, all paths are open (intended for purely local use).

## Editor integration

The Coding tab includes one-click copy snippets for Cursor, Continue, VS Code, and `curl`. See:

- [Using with Cursor](../guides/using-with-cursor.md)
- [Using with Continue](../guides/using-with-continue.md)

## Quick test

```bash
curl -N http://localhost:11435/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "clowd",
    "stream": true,
    "messages": [{"role": "user", "content": "Hello!"}]
  }'
```

You should see a stream of SSE chunks ending in `data: [DONE]`.
