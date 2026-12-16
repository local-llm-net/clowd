# AGENTS.md

Guidance for coding agents (and people) working on clowd. Read `CONTRIBUTING.md` too.

## What this is

clowd is a CPU-first desktop AI assistant: a Tauri 2 app with a Rust core and a Vue 3 frontend, built on the [mullama](https://github.com/local-llm-net/mullama) inference library. There is also a beta Flutter companion app in `mobile/`.

## Setup

- mullama is a **git dependency pinned to a commit** in the root `Cargo.toml`; cargo fetches it. To work against a local mullama checkout, use the `[patch]` snippet in the comment above that line (do not commit it).
- Rust 1.92+ (the Tauri dependencies need it), Node 20.19+ or 22.12+, CMake and a C/C++ compiler (llama.cpp and whisper.cpp build from source).
- Linux packages used by CI: `libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev`, plus `libssl-dev pkg-config`.

## Commands CI runs (`.github/workflows/ci.yml`)

Rust (Ubuntu 22.04, macOS, Windows):

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --no-fail-fast
```

Frontend (`crates/clowd-ui/frontend`):

```bash
npm ci
npm run typecheck
npm run build
```

Docs (`documentation/`, MkDocs):

```bash
pip install -r documentation/requirements.txt
cd documentation && mkdocs build --strict
```

Mobile (`mobile/`, Flutter 3.47.5):

```bash
flutter pub get && flutter analyze && flutter test
```

Run the app locally with `cd crates/clowd-ui && cargo tauri dev` after `npm ci` in the frontend directory.

## Layout

- `crates/clowd-ui/`: the Tauri shell (binary `clowd`). `src/commands/` holds the Tauri commands the frontend calls, `src/api/` the local HTTP API, `src/models/` model management, `frontend/` the Vue 3 + Pinia + Tailwind app.
- `crates/clowd-core/`: shared types, chunking, OCR, hardware detection.
- `crates/clowd-inference/`: mullama wrapper (chat, embeddings, model catalog).
- `crates/clowd-storage/`: SQLite and sqlite-vec. `crates/clowd-search/`: Tantivy and hybrid retrieval. `crates/clowd-analytics/`: DuckDB.
- `crates/clowd-tools/`: built-in tools (calculator, web search, URL fetch, sandboxed file read/write) and the MCP client.
- `crates/clowd-api/`: OpenAI-, Anthropic- and Ollama-compatible API types and server.
- `crates/clowd-audio/`: whisper.cpp speech-to-text, linked against mullama's ggml.
- `crates/clowd-scripting/`: Rhai scripting. `crates/clowd-remote/`: LAN/Tailscale pairing and mDNS.
- `mobile/`: Flutter companion app (beta). `documentation/`: user docs (MkDocs). `docs/`: older internal design notes.

## Conventions

- Commit messages: present tense, imperative (`fix: handle empty model dir`).
- Add a line to `CHANGELOG.md` under `## [Unreleased]` for user-facing changes, and update `documentation/` when behaviour changes.
- Privacy defaults matter: telemetry off, the API server off and bound to `127.0.0.1` when on, offline mode on, tools limited to the app's data directory. Don't loosen a default without an issue that agrees to it.

## What not to touch

- `.github/workflows/release.yml`, signing settings and `tauri.conf.json` bundle and updater settings: release changes are decided by the maintainers.
- `Cargo.lock` and `package-lock.json`, except as the result of a dependency change you were asked to make.
- mullama itself: changes go to the mullama repository; bump the pinned `rev` here afterwards.
- Security problems: don't describe them in a public issue or PR. Use the repository's **Security** tab and choose **Report a vulnerability**.

## Picking work

Issues labelled [`agent-ready`](https://github.com/local-llm-net/clowd/issues?q=is%3Aissue+is%3Aopen+label%3Aagent-ready) name the files involved and say when the work is done. All open work is on the [local-llm-net roadmap board](https://github.com/orgs/local-llm-net/projects/1). Comment on an issue before starting, and link it from your PR.
