# Your first chat

A quick walkthrough from a fresh install to a streaming response.

## 1. Pick a model

Open the **Models** tab. You'll see a catalog of recommended GGUF models tagged by RAM tier.

| Model | RAM | Speed | Quality | Good for |
| --- | --- | --- | --- | --- |
| `llama-3.2-3b` | ~4 GB | ⚡⚡⚡ | ⭐⭐⭐ | First-time, everyday chat |
| `qwen2.5-1.5b` | ~2 GB | ⚡⚡⚡⚡ | ⭐⭐ | Lower-spec laptops |
| `phi-3.5-mini` | ~3 GB | ⚡⚡⚡ | ⭐⭐⭐⭐ | Reasoning, code |

Click **Pull** on the row you want. The download runs in the background; you can switch tabs.

??? tip "What's the difference between Pull and Load?"
    *Pull* downloads the model file to `~/.clowd/models/`. *Load* keeps it in RAM, ready to serve.
    A model must be pulled once, then loaded on each session. Clowd auto-loads your default model on startup.

## 2. Open a chat

Switch to the **Chat** tab and click **New Conversation** (or `Ctrl/Cmd+K` → "New chat").

You'll see four prompt starters. Click one to pre-fill the input, or just type your own message.

## 3. Send a message

Type something and press **Enter**. Watch tokens stream in.

- **`Shift+Enter`** — newline without sending.
- **`Esc`** — stop generation.
- Hover over any assistant message for **Copy** / **Regenerate** actions.

The footer shows live **tok/s** while generating. With the recommended Qwen3.5 4B on a laptop CPU expect roughly 8–12 tok/s (11 tok/s on an Intel i9-12950HX using its 8 performance cores); Apple Silicon with Metal is several times faster. Follow-up messages reuse the conversation's KV cache, so they start answering almost immediately.

## 4. Try a code question

Ask: *"Write a Python function to flatten a nested list."*

You'll get a syntax-highlighted code block with a **Copy** button in the top-right of the block.

## What next

- [Documents & RAG](../features/documents-rag.md) — ground answers in your own files.
- [Coding & API](../features/coding.md) — use Clowd as a backend for Cursor or Continue.
- [Tools](../features/tools.md) — let the model use web search, file I/O, MCP servers.
