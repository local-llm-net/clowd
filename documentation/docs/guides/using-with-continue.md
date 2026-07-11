# Using Clowd with Continue

[Continue](https://continue.dev) is an open-source autopilot for VS Code and JetBrains IDEs. Clowd's OpenAI-compatible API is a drop-in backend.

## Setup

1. In Clowd: **Coding → API Server → Start**.
2. In your IDE: install the **Continue** extension.
3. Click the Continue icon in the sidebar → **Configure** → opens `~/.continue/config.json`.

Add Clowd under `models`:

```json
{
  "models": [
    {
      "title": "Clowd Local",
      "provider": "openai",
      "model": "clowd",
      "apiBase": "http://localhost:11434/v1",
      "apiKey": "not-needed",
      "completionOptions": {
        "temperature": 0.7,
        "maxTokens": 2048
      }
    }
  ]
}
```

If you set a bearer token in Clowd, replace `"not-needed"` with it.

## Autocomplete (tab-completion)

Continue's tab autocomplete uses a different model entry. Add to your `config.json`:

```json
{
  "tabAutocompleteModel": {
    "title": "Clowd Local (FIM)",
    "provider": "openai",
    "model": "clowd",
    "apiBase": "http://localhost:11434/v1",
    "apiKey": "not-needed"
  }
}
```

Best results: load a code-specialized model like `qwen2.5-coder-1.5b` or `deepseek-coder-1.3b`.

## Embeddings (for @codebase)

```json
{
  "embeddingsProvider": {
    "provider": "openai",
    "model": "clowd-embed",
    "apiBase": "http://localhost:11434/v1",
    "apiKey": "not-needed"
  }
}
```

Make sure an embedding model is loaded in Clowd (default: Snowflake Arctic Embed XS).

## Verify

In Continue, type `@docs` then ask anything. You should see a streaming reply from Clowd.

## Caveats

- Continue auto-detects model capabilities; if a small model can't follow Continue's prompt format, replies will look off. Try a 7B+ model.
- `temperature: 0` for autocomplete; default 0.7 for chat.
