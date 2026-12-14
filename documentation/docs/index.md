---
hide:
  - navigation
  - toc
---

<div class="hero" markdown>

# Clowd

<p class="tagline">Run local LLMs on your laptop. Privately. Fast. Beautifully.</p>

[Download :material-download:](https://github.com/local-llm-net/clowd/releases/latest){ .md-button .md-button--primary }
[Quickstart :material-rocket-launch:](getting-started/install.md){ .md-button }

</div>

---

Clowd is a CPU-first desktop runtime for **small language models**. It runs entirely on your machine, ships as a native installer, and gives you a fast chat UI on top of a local OpenAI-compatible API your editor can plug into.

## What you can do

<div class="grid cards" markdown>

- :material-message-text:{ .lg .middle } **Chat with local models**

    Streaming markdown, code blocks with copy buttons, tok/s readout, regeneration, file attachments.

    [:octicons-arrow-right-24: Chat](features/chat.md)

- :material-book-open-variant:{ .lg .middle } **Document RAG**

    Drop in PDFs and text; ask questions with citations. Hybrid full-text + vector retrieval.

    [:octicons-arrow-right-24: Documents](features/documents-rag.md)

- :material-code-braces:{ .lg .middle } **Editor integration**

    Local OpenAI-compatible API. Point Cursor, Continue, or VS Code at `localhost`.

    [:octicons-arrow-right-24: Coding](features/coding.md)

- :material-tools:{ .lg .middle } **Tool calling**

    MCP servers, web search, URL fetch, sandboxed file I/O.

    [:octicons-arrow-right-24: Tools](features/tools.md)

- :material-microphone:{ .lg .middle } **Voice input**

    Push-to-talk transcription via Whisper.

    [:octicons-arrow-right-24: Voice](features/voice.md)

- :material-shield-lock:{ .lg .middle } **Private by default**

    No telemetry, no account, nothing sent without your action. Data lives in `~/.clowd/`.

    [:octicons-arrow-right-24: Privacy](privacy.md)

</div>

## Get started in 60 seconds

1. [Install Clowd](getting-started/install.md) for macOS, Windows, or Linux.
2. Open the **Models** tab and pull `llama-3.2-3b` (≈2 GB).
3. Switch to **Chat** and say hi.

Need help? See [troubleshooting](troubleshooting.md) or open a [GitHub Discussion](https://github.com/local-llm-net/clowd/discussions).
