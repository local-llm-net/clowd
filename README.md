<div align="center">

<img src="assets/brand/logo.svg" alt="Clowd" width="120" />

# Clowd

### Run local LLMs on your laptop. Privately. Fast. Beautifully.

**[Website](https://clowd.local-llm.net)** · **[Docs](https://docs.local-llm.net/clowd/)** · **[GitHub](https://github.com/local-llm-net/clowd)** · **[Releases](https://github.com/local-llm-net/clowd/releases)**

[![Build](https://img.shields.io/github/actions/workflow/status/local-llm-net/clowd/ci.yml?branch=main&label=build&logo=github)](https://github.com/local-llm-net/clowd/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/local-llm-net/clowd?logo=github&label=release)](https://github.com/local-llm-net/clowd/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/local-llm-net/clowd/total?logo=github&label=downloads)](https://github.com/local-llm-net/clowd/releases)
[![License](https://img.shields.io/github/license/local-llm-net/clowd?color=blue)](LICENSE)
[![Stars](https://img.shields.io/github/stars/local-llm-net/clowd?style=flat&logo=github)](https://github.com/local-llm-net/clowd)

![macOS](https://img.shields.io/badge/macOS-10.15+-000?logo=apple&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-10+-0078D4?logo=windows&logoColor=white)
![Linux](https://img.shields.io/badge/Linux-deb/AppImage-FCC624?logo=linux&logoColor=black)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%202-24C8DB?logo=tauri&logoColor=white)](https://tauri.app)
[![Made with Rust](https://img.shields.io/badge/made%20with-Rust-CE412B?logo=rust&logoColor=white)](https://www.rust-lang.org)

<br/>

<img src="docs/images/site-home.png" alt="The Clowd website homepage at clowd.local-llm.net: headline 'Run local LLMs on your laptop. Privately. Fast. Beautifully.', a short description of the CPU-first Tauri 2 + Rust desktop runtime, and download and quickstart buttons" width="820" />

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

## Screenshots

<p align="center">
  <img src="docs/images/site-features.png" alt="The Clowd website features page: 'everything in the app' with cards for streaming chat, markdown and code, tok/s readout, regeneration, voice input and session history" width="820" />
</p>

_Screenshots of [clowd.local-llm.net](https://clowd.local-llm.net), built and served locally from the site repository._

## Install

Installers are built by the [release workflow](./.github/workflows/release.yml) for every `v*` tag and attached to [GitHub Releases](https://github.com/local-llm-net/clowd/releases). No release has been published yet, so for now [build from source](#build-from-source).

| Platform | Release artifacts | Notes |
| --- | --- | --- |
| macOS 10.15+ | `.dmg` / `.app` | Universal binary (Apple Silicon + Intel) |
| Windows 10/11 | `.msi` / NSIS `-setup.exe` | x86_64 |
| Linux | `.AppImage` / `.deb` | x86_64 |

### Build from source

Requirements: a recent stable **Rust** toolchain (1.92+, required by the Tauri dependencies), **Node 20.19+** (or 22.12+), **CMake** and a C/C++ compiler (llama.cpp and whisper.cpp are compiled from source), the [Tauri CLI](https://v2.tauri.app/reference/cli/) (`cargo install tauri-cli --version "^2"`), and on Linux the WebKitGTK libraries. Clowd depends on [mullama](https://github.com/local-llm-net/mullama) as a path dependency, so clone it next to this repo:

```bash
# Linux only
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev

git clone https://github.com/local-llm-net/mullama.git
git clone https://github.com/local-llm-net/clowd.git
cd clowd/crates/clowd-ui
(cd frontend && npm ci)

cargo tauri dev      # development build with hot reload
cargo tauri build    # installers land in target/release/bundle/
```

See the [install guide](./documentation/docs/getting-started/install.md) and [CONTRIBUTING.md](./CONTRIBUTING.md) for details.

## Quickstart

1. **Install** Clowd (see above).
2. **Pick a model** from the Models tab (`Llama 3.2 3B` is a good first choice — runs in ~4 GB RAM).
3. **Chat.** That's it.

Need RAG? Drop documents into the Documents tab. Need an API? Start the API server in the Coding tab and point your editor at `http://localhost:3000/v1` (the port is configurable under Settings → API).

## Use it with your editor

**Cursor / Continue / VS Code Copilot Chat** — set:

```yaml
baseURL: http://localhost:3000/v1   # default port; change it under Settings -> API
apiKey:  not-needed                 # or set a bearer token in Clowd's Settings
model:   clowd                      # any name works; Clowd answers with the loaded model
```

Clowd implements OpenAI's `/v1/chat/completions` (streaming SSE), `/v1/completions`, `/v1/embeddings`, and `/v1/models`, plus Anthropic `/v1/messages` and Ollama `/api/chat`, `/api/generate`, and `/api/tags` for compatibility.

Full integration recipes are in the [Cursor](./documentation/docs/guides/using-with-cursor.md) and [Continue](./documentation/docs/guides/using-with-continue.md) guides.

## Documentation

Hosted docs: **[docs.local-llm.net/clowd](https://docs.local-llm.net/clowd/)** (built from [`documentation/`](./documentation) with MkDocs).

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
| `clowd-ui` | Tauri 2 app shell (binary `clowd`), Tauri commands, Vue frontend |
| `clowd-api` | OpenAI / Anthropic / Ollama-compatible HTTP server (axum) |
| `clowd-inference` | LLM + embedding engines (built on [mullama](https://github.com/local-llm-net/mullama) / llama.cpp) |
| `clowd-storage` | SQLite + sqlite-vec (sessions, messages, vectors) |
| `clowd-search` | Tantivy full-text + hybrid retrieval |
| `clowd-tools` | MCP client, built-in tools |
| `clowd-audio` | Whisper transcription |
| `clowd-analytics` | DuckDB analytics |
| `clowd-core` | Shared types, chunking, OCR (ocrs), hardware detection |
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

- [Issues](https://github.com/local-llm-net/clowd/issues) — bug reports, questions, and feature ideas
- [local-llm.net](https://www.local-llm.net) — guides and tools for the wider local-LLM ecosystem
- Contact: [contact@local-llm.net](mailto:contact@local-llm.net)

## License

[MIT](LICENSE) — © 2026 Neul Labs.

---

### Part of [local-llm.net](https://www.local-llm.net)

Open-source runtimes for running LLMs on your own hardware:

- [**mullama**](https://github.com/local-llm-net/mullama) — local LLM server + library, 6 native language bindings (clowd's inference engine)
- [**unillm**](https://github.com/local-llm-net/unillm) — modular Rust inference runtime with a pluggable model architecture
- [**rullur**](https://github.com/local-llm-net/rullur) — transparent inference engine, inspectable micro-ops
- [**smid**](https://github.com/local-llm-net/smid) — compile a known LLM deployment into an immutable .smid bundle
- [**llmdot**](https://github.com/local-llm-net/llmdot) — local GGUF inference for .NET
- [**llamafu**](https://github.com/local-llm-net/llamafu) — on-device LLMs for Flutter
- [**cllm**](https://github.com/local-llm-net/cllm) — bare-metal C unikernel
- [**zigllm**](https://github.com/local-llm-net/zigllm) — learn LLMs by building one in Zig

🌐 [clowd.local-llm.net](https://clowd.local-llm.net) · Guides, tool directory and calculators: [local-llm.net](https://www.local-llm.net)
