# API reference

When the API server is started (Coding → API Server → Start), Clowd serves OpenAI-, Anthropic-, and Ollama-compatible endpoints on `http://<host>:<port>`.

Base URL examples: `http://localhost:11435`, `http://localhost:11435/v1` (OpenAI).

## Authentication

If `authToken` is set in Settings, requests to protected paths must include:

```
Authorization: Bearer <token>
```

`/health` and `/` are always open. A missing or wrong token on any other path returns `401`:

```json
{"error": {"message": "Invalid or missing bearer token", "type": "authentication_error", "code": "invalid_api_key"}}
```

Tokens are compared in constant time. **Remote access** (Settings → Remote access, beta) always uses a token; see [Remote access & mobile companion](../guides/remote-access.md).

## Windows companion preview

When `GET /health` includes `"companion": 1`, the [Flutter companion](https://github.com/local-llm-net/clowd-mobile) can send authenticated JSON to `POST /v1/companion`. Remote access must be enabled. A successful response contains `{"text":"..."}`. The desktop asks for one-time approval before sharing content or performing an action. Do not retry an action automatically after a timeout.

| Action | `value` |
| --- | --- |
| `switch` | Installed model ID from `/v1/models`. The switch applies to all clients. |
| `documents`, `plugins`, `search` | Search query for the document index, MCP Registry or desktop browser. |
| `tools`, `tool` | Empty for discovery; for execution, a JSON string with `name` and `arguments`. |
| `vision` | Question. Also supply `image` as base64 JPEG, PNG or WebP (4 MiB decoded maximum). |
| `page`, `summary`, `reader`, `browser` | Public HTTPS address. |
| `focus` | Exact window title. |
| `calculator`, `notepad`, `paint`, `explorer`, `folder`, `settings`, `display`, `sound` | Empty. Folder selection takes place on the PC. |

`value` is limited to 2,048 UTF-8 bytes with no control characters. Chat requests can include `"clowd_require_model": true` to reject a stale named selection after a switch. The `clowd` alias follows the active model.

## OpenAI-compatible

### `POST /v1/chat/completions`

Request:

```json
{
  "model": "clowd",
  "messages": [
    {"role": "system", "content": "You are helpful."},
    {"role": "user",   "content": "Hi"}
  ],
  "max_tokens": 256,
  "temperature": 0.7,
  "stream": true
}
```

`stream: false` → single JSON response:

```json
{
  "id": "chatcmpl-…",
  "object": "chat.completion",
  "created": 1700000000,
  "model": "clowd",
  "choices": [{
    "index": 0,
    "message": {"role": "assistant", "content": "Hi there!"},
    "finish_reason": "stop"
  }],
  "usage": {"prompt_tokens": 0, "completion_tokens": 0, "total_tokens": 0}
}
```

`stream: true` → SSE stream of `chat.completion.chunk` events:

```
data: {"id":"…","object":"chat.completion.chunk","choices":[{"index":0,"delta":{"role":"assistant"},"finish_reason":null}]}

data: {"id":"…","object":"chat.completion.chunk","choices":[{"index":0,"delta":{"content":"Hi"},"finish_reason":null}]}

data: {"id":"…","object":"chat.completion.chunk","choices":[{"index":0,"delta":{"content":" there"},"finish_reason":null}]}

data: {"id":"…","object":"chat.completion.chunk","choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}

data: [DONE]
```

### `POST /v1/completions`

Plain text completion:

```json
{"model": "clowd", "prompt": "Once upon a time", "max_tokens": 64}
```

### `POST /v1/embeddings`

```json
{"model": "clowd-embed", "input": ["hello", "world"]}
```

Returns 384-dim vectors (default embedding model).

### `GET /v1/models`

```json
{"object": "list", "data": [
  {"id": "clowd", "object": "model", "created": 1700000000, "owned_by": "clowd"},
  {"id": "llama-3.2-3b", "object": "model", "created": 1700000000, "owned_by": "clowd"}
]}
```

Includes the loaded model + any GGUF files in `~/.clowd/models/`.

## Anthropic-compatible

### `POST /v1/messages`

```json
{
  "model": "clowd",
  "messages": [{"role": "user", "content": "Hi"}],
  "max_tokens": 256,
  "system": "You are helpful.",
  "stream": false
}
```

Returns Anthropic's `Message` shape with `content: [{"type":"text","text":"…"}]`.

## Ollama-compatible

| Path | Purpose |
| --- | --- |
| `GET /api/tags` | List models in Ollama's shape |
| `POST /api/chat` | Chat (Ollama format) |
| `POST /api/generate` | Generation (Ollama format) |

## Health

```bash
curl http://localhost:11435/health
# {"status":"ok","kind":"clowd","service":"clowd-api","version":"0.2.0","model_loaded":true}
```

## Errors

```json
{
  "error": {
    "message": "No model loaded. Please load a model first.",
    "type": "model_error",
    "code": null
  }
}
```

| Status | Reason |
| --- | --- |
| `401` | Missing or wrong bearer token |
| `500` | Internal error (inference, embedding) |
| `503` | No model loaded |
