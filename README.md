<div align="center">

<img src="assets/brand/logo.svg" alt="Clowd" width="120" />

# Clowd

### Run local LLMs on your laptop. Privately. Fast. Beautifully.

[![Build](https://img.shields.io/github/actions/workflow/status/local-llm-net/clowd/ci.yml?branch=main&label=build&logo=github)](https://github.com/local-llm-net/clowd/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/local-llm-net/clowd?logo=github&label=release)](https://github.com/local-llm-net/clowd/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/local-llm-net/clowd/total?logo=github&label=downloads)](https://github.com/local-llm-net/clowd/releases)
[![License](https://img.shields.io/github/license/local-llm-net/clowd?color=blue)](LICENSE)
[![Stars](https://img.shields.io/github/stars/local-llm-net/clowd?style=flat&logo=github)](https://github.com/local-llm-net/clowd/stargazers)

![macOS](https://img.shields.io/badge/macOS-12+-000?logo=apple&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-10+-0078D4?logo=windows&logoColor=white)
![Linux](https://img.shields.io/badge/Linux-deb/AppImage-FCC624?logo=linux&logoColor=black)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%202-24C8DB?logo=tauri&logoColor=white)](https://tauri.app)
[![Made with Rust](https://img.shields.io/badge/made%20with-Rust-CE412B?logo=rust&logoColor=white)](https://www.rust-lang.org)

<br/>

<img src="assets/brand/screenshot.png" alt="Clowd chat screenshot" width="820" />

</div>

---

Clowd is a CPU-first desktop runtime for **small language models**. It runs entirely on your machine, ships as a native installer, and gives you a fast, beautiful chat UI on top of a local OpenAI-compatible API your editor can plug into. No accounts, no cloud, no telemetry.

## Highlights

- 💬 **Streaming chat** with markdown, syntax-highlighted code blocks, copy buttons, tok/s readout, and message regeneration.
- 📚 **Document RAG** — drop in PDFs, text, or images (OCR), ask questions with citations. Hybrid Tantivy + vector retrieval.
- 🧑‍💻 **Coding integration** — built-in OpenAI/Anthropic/Ollama-compatible API server for Cursor, Continue, VS Code, and any tool that speaks `chat/completions`.
- 🛠 **Tool calling** — MCP server support over stdio, plus built-in web search (DuckDuckGo / Brave), URL fetch, sandboxed file I/O, and calculator.
- 🎙 **Voice in** — push-to-talk transcription via Whisper.
- 🔒 **Private by default** — offline mode on by default; no telemetry; data lives in `~/.clowd/`.
- ⚡ **CPU-first** — designed for small, quantized models that run great on laptops without a GPU.

## Install

| Platform | Download | Notes |
| --- | --- | --- |
| macOS (Apple Silicon + Intel) | [Clowd.dmg](https://github.com/local-llm-net/clowd/releases/latest) | Signed + notarized |
| Windows 10/11 | [Clowd.msi](https://github.com/local-llm-net/clowd/releases/latest) | Signed installer |
| Linux | [Clowd.AppImage](https://github.com/local-llm-net/clowd/releases/latest) / `.deb` | x86_64 |
| Build from source | See [docs](./documentation/docs/getting-started/install.md) | Rust 1.78+ and Node 20+ |

## Quickstart

1. **Install** Clowd from the link above.
2. **Pick a model** from the Models tab (`Llama 3.2 3B` is a good first choice — runs in ~4 GB RAM).
3. **Chat.** That's it.

Need RAG? Drop documents into the Documents tab. Need an API? Flip on the API server in the Coding tab and point Cursor at `http://localhost:11434/v1`.

## Use it with your editor

**Cursor / Continue / VS Code Copilot Chat** — set:

```yaml
baseURL: http://localhost:11434/v1
apiKey:  not-needed     # or set a bearer token in Clowd's Settings
model:   clowd
```

Clowd implements OpenAI's `/v1/chat/completions` (streaming SSE), `/v1/embeddings`, and `/v1/models`, plus Anthropic `/v1/messages` and Ollama `/api/chat` for compatibility.

Full integration recipes are in the [Cursor](./documentation/docs/guides/using-with-cursor.md) and [Continue](./documentation/docs/guides/using-with-continue.md) guides.

## Documentation

- [Getting started](./documentation/docs/getting-started/install.md)
- [Features](./documentation/docs/features/chat.md) — chat, models, RAG, coding, tools, voice
- [API reference](./documentation/docs/reference/api.md)
- [Settings](./documentation/docs/reference/settings.md)
- [Troubleshooting](./documentation/docs/troubleshooting.md)

Internal design notes live in [`/docs`](./docs).

## How it's built

Rust workspace, Tauri 2 shell, Vue 3 + Pinia frontend, Tailwind theme.

| Crate | Purpose |
| --- | --- |
| `clowd-ui` | Tauri app, frontend, OpenAI-compat API server |
| `clowd-inference` | LLM + embedding engines (built on [mullama](https://github.com/local-llm-net/mullama) / llama.cpp) |
| `clowd-storage` | SQLite + sqlite-vec (sessions, messages, vectors) |
| `clowd-search` | Tantivy full-text + hybrid retrieval |
| `clowd-tools` | MCP client, built-in tools |
| `clowd-audio` | Whisper transcription |
| `clowd-analytics` | DuckDB analytics |
| `clowd-core` | Shared types, chunking, OCR, hardware detection |
| `clowd-scripting` | Rhai scripting engine |

## Roadmap

- [x] Streaming chat, RAG, local API server
- [x] MCP tool calling, built-in web search
- [ ] Multi-model swap without restart
- [ ] Voice-out (TTS)
- [ ] Vision models (LLaVA / Qwen-VL)
- [ ] Mobile companion app
- [ ] Plugin marketplace

## Contributing

Pull requests and issues welcome. Start with [CONTRIBUTING.md](./CONTRIBUTING.md), then pick a [good first issue](https://github.com/local-llm-net/clowd/labels/good%20first%20issue).

## Community

- [GitHub Discussions](https://github.com/local-llm-net/clowd/discussions) — questions, ideas
- [Issues](https://github.com/local-llm-net/clowd/issues) — bug reports

## License

[MIT](LICENSE) — © 2026 Neul Labs.

---

### Part of [local-llm.net](https://www.local-llm.net)

Open-source runtimes for running LLMs on your own hardware:

- [**mullama**](https://github.com/local-llm-net/mullama) — local LLM server + library, 6 native language bindings (clowd's inference engine)
- [**unillm**](https://github.com/local-llm-net/unillm) — modular Rust inference runtime, 47 architectures
- [**rullur**](https://github.com/local-llm-net/rullur) — transparent inference engine, inspectable micro-ops
- [**smid**](https://github.com/local-llm-net/smid) — compile a known LLM deployment into an immutable .smid bundle
- [**llmdot**](https://github.com/local-llm-net/llmdot) — local GGUF inference for .NET
- [**llamafu**](https://github.com/local-llm-net/llamafu) — on-device LLMs for Flutter
- [**cllm**](https://github.com/local-llm-net/cllm) — bare-metal C unikernel
- [**zigllm**](https://github.com/local-llm-net/zigllm) — learn LLMs by building one in Zig

🌐 [clowd.local-llm.net](https://clowd.local-llm.net) · Guides, tool directory and calculators: [local-llm.net](https://www.local-llm.net)
