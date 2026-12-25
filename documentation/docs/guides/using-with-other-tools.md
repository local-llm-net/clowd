# Using Clowd with Open WebUI, Aider, LangChain and LlamaIndex

Clowd's API server speaks the OpenAI API at `http://localhost:11435/v1`. This page has the settings for some popular tools that accept an OpenAI-compatible base URL. Editors have their own guides: [Cursor](using-with-cursor.md) and [Continue](using-with-continue.md).

## Before you start

1. In Clowd: **Coding → API Server → Start**. The server stays off until you start it, and Clowd remembers the setting across restarts.
2. Load a chat model (and, for embeddings, keep the embedding model loaded).
3. Check that it answers: `curl http://localhost:11435/v1/models`.

Clowd answers with the chat model that is currently loaded, whatever `model` name the request sends. The examples use `clowd`. If you set a bearer token in **Settings → API**, use it as the API key. Otherwise any non-empty string works.

!!! note "Use the OpenAI-compatible option"
    Clowd also serves Ollama-style `/api/tags`, `/api/chat` and `/api/generate`, but Open WebUI's Ollama connection and Ollama client libraries need more endpoints than that ([#33](https://github.com/local-llm-net/clowd/issues/33), [#34](https://github.com/local-llm-net/clowd/issues/34)). Pick the OpenAI-compatible option in each tool for now.

## Open WebUI

In **Admin Settings → Connections → OpenAI → Add connection**:

| Setting | Value |
|---|---|
| **URL** | `http://localhost:11435/v1` |
| **API Key** | your Clowd token, or anything if none is set |

Clowd's API listens on `127.0.0.1` and refuses non-loopback clients that don't send a token. If Open WebUI runs in Docker on Linux, give the container host networking so its requests come from loopback:

```bash
docker run -d --network=host -v open-webui:/app/backend/data \
  -e OPENAI_API_BASE_URL=http://127.0.0.1:11435/v1 -e OPENAI_API_KEY=not-needed \
  --name open-webui ghcr.io/open-webui/open-webui:main
# Open WebUI is now on http://localhost:8080
```

## Aider

```bash
export OPENAI_API_BASE=http://localhost:11435/v1
export OPENAI_API_KEY=not-needed
aider --model openai/clowd
```

Aider will warn that it doesn't know the context window of `openai/clowd`. That warning is harmless. To silence it and set the real limits, add a `.aider.model.metadata.json`:

```json
{
  "openai/clowd": {
    "max_input_tokens": 8192,
    "max_output_tokens": 2048,
    "litellm_provider": "openai",
    "mode": "chat"
  }
}
```

Aider's default edit formats are plain text, so they work without tool calling. Small models do best with `--edit-format whole`.

## LangChain

```python
from langchain_openai import ChatOpenAI, OpenAIEmbeddings

llm = ChatOpenAI(base_url="http://localhost:11435/v1", api_key="not-needed", model="clowd")
print(llm.invoke("Summarise RAG in one sentence.").content)

embeddings = OpenAIEmbeddings(
    base_url="http://localhost:11435/v1",
    api_key="not-needed",
    model="clowd-embed",
    check_embedding_ctx_length=False,  # skip tiktoken, which only knows OpenAI models
)
```

Streaming works. `bind_tools()` does not: Clowd's API does not return tool calls yet ([#35](https://github.com/local-llm-net/clowd/issues/35)).

## LlamaIndex

```python
from llama_index.llms.openai_like import OpenAILike
from llama_index.embeddings.openai_like import OpenAILikeEmbedding

llm = OpenAILike(
    api_base="http://localhost:11435/v1",
    api_key="not-needed",
    model="clowd",
    is_chat_model=True,
    context_window=8192,
)
embed_model = OpenAILikeEmbedding(
    api_base="http://localhost:11435/v1",
    api_key="not-needed",
    model_name="clowd-embed",
)
```

Leave `is_function_calling_model` at its default (`False`) until tool calls are supported.
