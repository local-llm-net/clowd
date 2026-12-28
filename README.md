<div align="center">

<img src="assets/brand/logo.svg" alt="Clowd" width="120" />

# Clowd

### Chat with local AI, search your documents, and connect your tools.

**[Download](https://github.com/local-llm-net/clowd/releases/latest)** · **[Quickstart](#quickstart)** · **[Docs](documentation/docs/index.md)** · **[Project site](https://www.local-llm.net)**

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

<img src="docs/images/clowd-chat.png" alt="The Clowd desktop app in dark mode: the chat view with conversation history on the left, a question asking for a Python palindrome function, and Qwen3.5 4B's streamed answer with a syntax-highlighted code block and a two-sentence explanation" width="820" />

</div>

---

Clowd runs small language models on your Windows, macOS or Linux computer. Ask a question, find information in a PDF, or use the same model in your editor. **No account or dedicated GPU is required.** After downloading a model, you can chat and search local documents offline.

> **Windows preview:** The v0.2.0 release predates the Desktop page, folder review, expanded tray menu and Connect Tools. This development build also adds [model switching, read-aloud and image questions](documentation/docs/features/chat.md#switch-models-on-windows). See the [changelog](CHANGELOG.md).

## Highlights

- 💬 **Streaming chat** with markdown, syntax-highlighted code blocks, copy buttons, tok/s readout, and message regeneration.
- 📚 **Document search** — add files, turn on Smart Search, and inspect the excerpts used in a reply.
- 🖥️ **Windows desktop preview** — switch windows, launch common apps, review a folder, or summarize a public web page with the local model.
- 🧑‍💻 **Coding integration** — connect OpenCode, Continue and other local clients through an optional OpenAI-, Anthropic- and Ollama-compatible API.
- 🛠 **Tool calling** — MCP server support over stdio, plus built-in web search (DuckDuckGo / Brave), URL fetch, sandboxed file I/O, and calculator.
- 🎙 **Voice in** — push-to-talk transcription via Whisper.
- 🔒 **Local storage** — chats and indexed text live in `~/.clowd/` by default. Web search sends queries to a search provider, and opening a page contacts the website. Check third-party tool settings before sharing sensitive information.
- ⚡ **CPU-first** — designed for small, quantized models that run great on laptops without a GPU.

## Screenshots

### Windows preview

**Desktop.** Ask for an action, review the suggestion, then approve it once. App shortcuts also work without a model. [Desktop guide →](documentation/docs/features/windows-desktop.md)

![Clowd Desktop on Windows with “Open sound settings” entered, web search controls and app shortcuts](documentation/docs/assets/images/clowd-desktop.png)

**Folders.** Choose **Documents → Add folder**, review the files and select which ones to index. Moving or renaming an original requires separate confirmation. [Folder guide →](documentation/docs/features/documents-rag.md#adding-a-folder-on-windows)

![Reviewing four sample trip documents before adding them to local search](documentation/docs/assets/images/clowd-folder.png)

**Connect Tools.** Right-click the tray icon or open **Coding → API Server** for client setup. [OpenCode and other tools →](documentation/docs/guides/local-tools.md)

![Clowd’s local API running on 127.0.0.1 with the OpenCode setup selected](documentation/docs/assets/images/clowd-connections.png)

### Linux

<p align="center">
  <img src="docs/images/clowd-models.png" alt="The Clowd Models page in light mode: system information (CPU, RAM, GPU, storage), memory usage of the loaded model, and the model catalog with Qwen3.5 0.8B, 2B and the recommended Qwen3.5 4B, each with download size and a Pull button" width="820" />
</p>

<p align="center">
  <img src="docs/images/clowd-api.png" alt="A terminal running curl against Clowd's OpenAI-compatible endpoint at localhost:11435/v1/chat/completions, showing the JSON reply from qwen3.5-4b with finish reason stop and token usage" width="820" />
</p>

_Real screenshots of the Linux build (Qwen3.5 4B on a laptop CPU), taken under Xvfb._

## How Clowd compares

Like [LM Studio](https://lmstudio.ai), [Jan](https://jan.ai) and [GPT4All](https://www.nomic.ai/gpt4all), Clowd downloads and runs local models. Clowd focuses on small models that fit on laptop CPUs, document search and a single local server for three API formats. It is MIT-licensed and built on [mullama](https://github.com/local-llm-net/mullama) (llama.cpp).

## Install

### Download

Get the installer for your platform from the **[latest GitHub release](https://github.com/local-llm-net/clowd/releases/latest)**. For unreleased changes, [build from source](#build-from-source) using the branch that contains the feature.

| Platform | File | Notes |
| --- | --- | --- |
| macOS 10.15+, Apple Silicon | `Clowd_<version>_aarch64.dmg` | open the .dmg, drag Clowd to Applications |
| macOS 10.15+, Intel | `Clowd_<version>_x64.dmg` | |
| Windows 10/11 | `Clowd_<version>_x64_en-US.msi` or `Clowd_<version>_x64-setup.exe` | x86_64 |
| Linux (Debian/Ubuntu) | `Clowd_<version>_amd64.deb` | `sudo apt install ./Clowd_*.deb` |
| Linux (any distro) | `Clowd_<version>_amd64.AppImage` | `chmod +x` and run |

**Windows package managers:** Use the GitHub installer for now. The proposed WinGet and Chocolatey packages are awaiting testing and submission. See [Windows distribution](documentation/docs/guides/windows-packages.md) for package status and managed deployment.

**Verify the download.** Each release has a `SHA256SUMS.txt` and a signed SLSA build-provenance attestation:

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing
gh attestation verify Clowd_<version>_amd64.deb -R local-llm-net/clowd
```

**Unsigned builds.** The installers are not code-signed yet, so the OS warns on first launch:

- macOS (Gatekeeper, "Clowd can't be opened" / "is damaged"): right-click Clowd in Applications → **Open** → **Open**, or run `xattr -dr com.apple.quarantine /Applications/Clowd.app`.
- Windows: review the download source, checksum and publisher. Respect SmartScreen and your organization’s software policy. See [Windows installation and updates](documentation/docs/getting-started/install.md#windows).

### Build from source

Requirements to run: a 64-bit CPU with AVX2 (any x86-64 laptop from the last ~10 years; Apple Silicon on macOS), and about 4 GB of free RAM for the recommended model (8 GB machines: pick Qwen3.5 2B or 0.8B). No GPU needed.

Requirements to build: a recent stable **Rust** toolchain (1.92+, required by the Tauri dependencies), **Node 20.19+** (or 22.12+), **CMake** and a C/C++ compiler (llama.cpp and whisper.cpp are compiled from source), the [Tauri CLI](https://v2.tauri.app/reference/cli/) (`cargo install tauri-cli --version "^2"`), and on Linux the WebKitGTK libraries. [mullama](https://github.com/local-llm-net/mullama) is a git dependency pinned to a commit in `Cargo.toml`, so cargo fetches it; no separate clone is needed.

```bash
# Linux only
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev

git clone https://github.com/local-llm-net/clowd.git
cd clowd/crates/clowd-ui
(cd frontend && npm ci)

cargo tauri dev      # development build with hot reload
cargo tauri build    # installers land in target/release/bundle/
# Linux: add the bundle config so the .deb/AppImage ship the llama.cpp libraries
cargo tauri build --config tauri.bundle-linux.conf.json
```

On Linux, llama.cpp is built as shared libraries with runtime CPU-variant selection (AVX2 / AVX-512 / AVX-VNNI ...); the .deb and AppImage bundle them under `usr/lib/Clowd`, and `target/release/clowd` finds them next to itself, so no `LD_LIBRARY_PATH` is needed.

See the [install guide](./documentation/docs/getting-started/install.md) and [CONTRIBUTING.md](./CONTRIBUTING.md) for details.

## Quickstart

1. **Install** Clowd (see above).
2. **Pick a model**: Models → Model Catalog → **Qwen3.5 4B** (marked Recommended; Apache-2.0, 3.3 GB download, ~4 GB RAM, about 10 tok/s on 8 laptop performance cores). Or load any GGUF you put in `~/.clowd/models/`. Clowd reloads it on the next start.
3. **Chat.** Start a conversation and ask a question. Follow-up messages can reuse cached conversation context.

- **Ask about files:** Add documents in **Documents**, then enable **Smart Search** in Chat.
- **Connect an editor:** In **Coding → API Server**, choose **Start Server**. Clowd remembers this across restarts. Choose **Stop Server** to disable it.
- **Dictate a message:** Download Whisper base.en (148 MB) under **Settings → Models → Voice input**.
- **Try Windows desktop actions:** In the preview build, open **Desktop** and try “Open sound settings”. Check the suggestion before choosing **Approve once**.

### Defaults

Tuned for small models on a laptop CPU; everything is adjustable in Settings ([reference](./documentation/docs/reference/settings.md)).

| Setting | Default | Why |
| --- | --- | --- |
| Threads | Auto | The Windows preview adjusts generation and prompt threads for CPU load, memory and battery power. Set a manual count to override Auto. |
| Context | 8192 tokens, 8-bit KV cache, flash attention | Room for chat + RAG excerpts at half the KV memory |
| Sampling | temperature 0.7, top-p 0.95, top-k 40, min-p 0.05, repeat penalty off | Current llama.cpp practice; penalties hurt code and lists |
| RAG | 1000-char chunks, 150 overlap, BM25 + vectors fused with RRF (k=60), top 5 | ~250-token excerpts, five fit next to the chat |
| API | `127.0.0.1:11435`, off until started, localhost-only CORS | Next to Ollama's 11434 so both run; refuses non-loopback without a token |
| Theme | follows the system | Light and dark |

## Use it with your editor

**Agent Client Protocol (ACP preview):** Use Clowd in Zed or another ACP editor with the [standalone Node.js adapter](crates/clowd-ui/frontend/src/agents/clowd-acp.mjs). It streams text from the loaded model over the local API and supports cancellation. On Windows, **Connect Tools → ACP** includes the adapter source and a Zed preset. [Setup and limits](documentation/docs/guides/local-tools.md#agent-client-protocol-acp).

**OpenCode V2 (Windows preview):** Choose **Connect Tools → OpenCode** after starting the server. Merge `providers.clowd` into `opencode.jsonc`, save, then select `clowd/clowd` in `/models`. This preset supports text chat and streaming. Structured agent tool calls are disabled. [Setup and authentication](documentation/docs/guides/local-tools.md).

**Other local Chat Completions clients:** use these connection values:

```yaml
baseURL: http://127.0.0.1:11435/v1  # default port; change it under Settings -> API
apiKey:  not-needed                 # or set a bearer token in Clowd's Settings
model:   clowd                      # any name works; Clowd answers with the loaded model
```

Clowd implements OpenAI's `/v1/chat/completions` (streaming SSE), `/v1/completions`, `/v1/embeddings`, and `/v1/models`, plus Anthropic `/v1/messages` (with SSE streaming) and Ollama `/api/chat`, `/api/generate` (NDJSON streaming) and `/api/tags`. Requests use the model's own chat template; sampling parameters you send override Settings.

Full integration recipes are in the [Cursor](./documentation/docs/guides/using-with-cursor.md) and [Continue](./documentation/docs/guides/using-with-continue.md) guides.

## Mobile companion (beta)

Chat with the model running in Clowd from your phone. Turn on **Settings → Remote access (beta)**, choose **Local network** and/or **Tailscale**, and scan the QR code with [Clowd Mobile for Android and iOS](https://github.com/local-llm-net/clowd-mobile). The phone streams replies using a per-install bearer token and can read them aloud. On the Windows preview, you can also request model changes, search documents, ask about an image and open apps or websites with approval on the PC.

The Models catalog includes **Ministral 3 Instruct** in 3B, 8B and 14B sizes. Start with 3B on smaller machines. [Model and projector guide](documentation/docs/features/models.md#ministral-3).

<p align="center">
  <img src="docs/images/clowd-remote-access.png" alt="Clowd Settings, Remote access (beta) tab: pairing QR code, pairing link, the LAN and Tailscale addresses it encodes, Local network and Tailscale modes, and the hidden access token (addresses, link and QR blurred)" width="820" />
</p>
<p align="center"><sub>Addresses, pairing link and QR code blurred in this screenshot.</sub></p>

Local-network traffic is plain HTTP, so use it on networks you trust; Tailscale is encrypted, and Clowd can add an `https://<host>.ts.net` address via `tailscale serve` (never Funnel). Setup, security notes and troubleshooting: [Remote access & mobile companion](./documentation/docs/guides/remote-access.md).

## Documentation

Docs: **[`documentation/docs`](./documentation/docs)** (MkDocs sources; the hosted site at docs.local-llm.net is coming soon).

- [Getting started](./documentation/docs/getting-started/install.md)
- [Features](./documentation/docs/features/chat.md) — chat, models, RAG, coding, tools, voice
- [API reference](./documentation/docs/reference/api.md)
- [Remote access & mobile companion (beta)](./documentation/docs/guides/remote-access.md)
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
| `clowd-audio` | Whisper transcription (vendored whisper.cpp built against mullama's ggml) |
| `clowd-analytics` | DuckDB analytics |
| `clowd-core` | Shared types, chunking, OCR (ocrs), hardware detection |
| `clowd-scripting` | Rhai scripting engine |

## Roadmap

- [x] Streaming chat, RAG, local API server
- [x] MCP tool calling, built-in web search
- [x] Switch the active chat model without restarting (Windows preview)
- [x] Read replies aloud with a local Windows voice (Windows preview)
- [x] Ask about a single image with a local vision GGUF and matching projector (Windows preview)
- [ ] Validate additional LLaVA and Qwen-VL model/projector pairs
- [x] Mobile companion app (beta)
- [x] [Browse the MCP Registry](documentation/docs/guides/custom-mcp-server.md#find-plugins-on-windows) and connect installed tools (Windows preview)
- [ ] Plugin marketplace with managed installation and updates

## Contributing

Pull requests and issues welcome. Start with [CONTRIBUTING.md](./CONTRIBUTING.md), then pick a [good first issue](https://github.com/local-llm-net/clowd/labels/good%20first%20issue).

## Community

- [Issues](https://github.com/local-llm-net/clowd/issues) — bug reports, questions, and feature ideas
- [local-llm.net](https://www.local-llm.net) — guides and tools for the wider local-LLM ecosystem
- Contact: [contact@local-llm.net](mailto:contact@local-llm.net)

## License

[MIT](LICENSE) — © 2026 Neul Labs.

## Which local-llm.net project should I use?

| If you want to... | Use |
|---|---|
| Run local models today: a production server and in-process bindings, backed by llama.cpp | [mullama](https://github.com/local-llm-net/mullama) |
| Run many model architectures in pure Rust | [unillm](https://github.com/local-llm-net/unillm) |
| Understand GPU serving, with every inference step an inspectable micro-op | [rullur](https://github.com/local-llm-net/rullur) |
| Run GGUF models from .NET | [llmdot](https://github.com/local-llm-net/llmdot) |
| Run models on-device in a Flutter / mobile app | [llamafu](https://github.com/local-llm-net/llamafu) |
| Use a desktop app to chat with local models and your documents | [clowd](https://github.com/local-llm-net/clowd) |
| Explore an experiment: LLM inference in a bare-metal unikernel | [cllm](https://github.com/local-llm-net/cllm) |
| Learn how LLMs work by building one | [zigllm](https://github.com/local-llm-net/zigllm) |

---

## Part of the local-llm.net stack

**[local-llm.net](https://www.local-llm.net)** builds open-source LLM inference for every language and every device — *LLM inference, everywhere.* This project is one of eight:

| Project | Language | What it does |
|---|---|---|
| [mullama](https://github.com/local-llm-net/mullama) | Python · Node · Go · PHP · Rust · C | Local LLM runtime & server, drop-in Ollama alternative |
| [unillm](https://github.com/local-llm-net/unillm) | Rust | Modular pure-Rust inference runtime, 47 architectures implemented (LLaMA validated with real weights) |
| [llamafu](https://github.com/local-llm-net/llamafu) | Dart / Flutter | On-device inference for mobile apps |
| [llmdot](https://github.com/local-llm-net/llmdot) | C# / .NET | Local GGUF inference for the .NET ecosystem |
| [cllm](https://github.com/local-llm-net/cllm) | C | Bare-metal unikernel — boots and serves HTTP; linking inference in is in progress |
| [zigllm](https://github.com/local-llm-net/zigllm) | Zig | Learn LLMs by building one, from tensors to text |
| clowd **(this project)** | Rust / Tauri | CPU-first desktop AI assistant with document RAG and MCP tools |
| [rullur](https://github.com/local-llm-net/rullur) | Rust | Transparent inference engine, every step an inspectable micro-op |

Related: [smid](https://github.com/skelf-labs/smid), from Skelf Labs, compiles a known LLM deployment into an immutable .smid bundle under an exact-quality contract.

[www.local-llm.net](https://www.local-llm.net) · docs.local-llm.net (coming soon) · [github.com/local-llm-net](https://github.com/local-llm-net)
