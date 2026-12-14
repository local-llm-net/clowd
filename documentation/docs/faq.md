# FAQ

## Is Clowd free?

Yes — MIT-licensed. No accounts, no subscriptions, no telemetry.

## Does Clowd send data anywhere?

No. The only network requests Clowd makes by default are:

1. Pulling a model file from Hugging Face *when you click Pull*.
2. Tool calls *when you explicitly invoke them* (web search, fetch URL, MCP servers).

Telemetry is off and there's no analytics endpoint. The local API server only listens on `127.0.0.1` unless you change `apiHost`.

## How is Clowd different from Ollama?

Ollama is a model-runner daemon with a CLI. Clowd is a desktop app:

- One-click installer instead of a `curl | sh` daemon.
- Full chat UI, document RAG, prompt history.
- Same OpenAI-compatible API endpoint, plus Anthropic and Ollama API shapes.
- Tool calling and MCP support are first-class.

Ollama users can switch their editor config from `http://localhost:11434/v1` (Ollama) to `http://localhost:11435/v1` (Clowd); both can run at the same time.

## How is Clowd different from LM Studio?

LM Studio is a strong polished desktop app. Clowd is open source (MIT), Rust-based, and adds first-class document RAG and MCP tool calling.

## Can it use my GPU?

If `mullama` was compiled with GPU support. The default desktop bundle is CPU-only for compatibility. Build from source with `--features metal` / `--features cuda` to enable.

## What models work?

Any GGUF that `llama.cpp` supports — Llama, Qwen, Phi, Mistral, Mixtral, DeepSeek, Gemma, and many more. Drop the file into `~/.clowd/models/`.

## Can I use Clowd offline?

Yes. Once a model is downloaded nothing needs the network, and the **offline mode** switch in Settings → Privacy blocks outbound calls entirely (no model downloads, no web tools).

## Does it support vision models?

Image OCR works today (Tesseract). True vision inference depends on `mullama` exposing the relevant `llama.cpp` capabilities; on the roadmap.

## Can I run Clowd headless?

The Tauri shell needs a display server. For headless use, you can run the API server portion in a separate process (planned: `cargo run --bin clowd-server`). For now, run Clowd in a desktop session and have your other tools call the API.

## What does the name mean?

Friendly + cloud, minus the cloud. The product runs *on* your hardware — there is no cloud.
