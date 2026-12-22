# Contributing to Clowd

Thanks for considering a contribution. Clowd is an early-stage project; small fixes, doc improvements, and feature work are all welcome.

## Code of conduct

By participating you agree to abide by the [Code of Conduct](./CODE_OF_CONDUCT.md).

## Quick links

- 🐛 [Report a bug](https://github.com/local-llm-net/clowd/issues/new?template=bug.yml)
- ✨ [Request a feature](https://github.com/local-llm-net/clowd/issues/new?template=feature.yml)
- 💬 [Ask a question](https://github.com/local-llm-net/clowd/discussions)
- 🟢 [Good first issues](https://github.com/local-llm-net/clowd/labels/good%20first%20issue)

## Prerequisites

- **Rust** 1.78+ (`rustup install stable`)
- **Node** 20+ (`nvm use 20`)
- **System libs** (Linux only):
  ```bash
  sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev
  ```
- **CMake** and a C/C++ compiler (llama.cpp and whisper.cpp build from source). mullama is a git dependency pinned in `Cargo.toml`; no separate checkout is needed.

## Setup

```bash
git clone https://github.com/local-llm-net/clowd.git
cd clowd/crates/clowd-ui/frontend && npm ci && cd -
cargo tauri dev -p clowd-ui   # or: cd crates/clowd-ui && cargo tauri dev
```

Frontend-only loop:

```bash
cd crates/clowd-ui/frontend
npm run dev
```

## Project layout

See the [README](./README.md#how-its-built). A short tour:

- `crates/clowd-ui/src/main.rs` — Tauri app entry point + plugin/tray setup.
- `crates/clowd-ui/src/commands/` — Tauri commands invoked from the frontend.
- `crates/clowd-ui/src/api/` — OpenAI/Anthropic/Ollama-compatible HTTP server.
- `crates/clowd-ui/frontend/src/views/` — Vue 3 views.
- `crates/clowd-ui/frontend/src/stores/` — Pinia stores.
- `crates/clowd-inference/` — Model loading, generation, embedding via mullama.
- `crates/clowd-search/` — Tantivy full-text + hybrid retrieval.
- `crates/clowd-tools/` — Built-in tools and MCP stdio client.

## Conventions

- **Commits** — present-tense, imperative. `fix: handle empty model dir`, not `Fixed thing`.
- **Branches** — short, descriptive: `fix/empty-model-dir`, `feat/voice-input`.
- **Rust** — `cargo fmt`, `cargo clippy --workspace -- -D warnings` before pushing.
- **TypeScript** — `npm run typecheck` must pass. Use Pinia composition API + `defineStore('name', () => {...})`.
- **No comments that restate code.** Comment the *why*, not the *what*.

## Running the tests

```bash
cargo test --workspace
cd crates/clowd-ui/frontend && npm run typecheck && npm run build
```

## Pull request checklist

- [ ] Tests pass locally (`cargo test --workspace`).
- [ ] `cargo fmt --all` + `cargo clippy --workspace -- -D warnings` are clean.
- [ ] Frontend `npm run typecheck && npm run build` is clean if you touched frontend.
- [ ] You updated the docs at `documentation/` if user-facing behavior changed.
- [ ] You added a note to `CHANGELOG.md` under `## [Unreleased]`.
- [ ] PR title follows the commit-message convention.

## Releasing

1. Move the `## [Unreleased]` entries in [CHANGELOG.md](CHANGELOG.md) under a new `## [X.Y.Z] — YYYY-MM-DD` heading, and bump the version in `Cargo.toml` and `crates/clowd-ui/tauri.conf.json`.
2. Tag the release commit `vX.Y.Z` and push the tag (`git tag vX.Y.Z && git push origin vX.Y.Z`).
3. The Release workflow builds the installers and creates the GitHub Release; its notes start with that changelog section. If the section is missing, the release job fails and no release is made.

## Security

Please don't report security vulnerabilities in a public issue. Use this repository's **Security** tab and choose **Report a vulnerability**, so the report stays private until a fix is ready. [SECURITY.md](./SECURITY.md) covers scope and response times.

## Where to ask

If anything is unclear, **open a discussion**. We'd rather answer questions than have anyone get stuck.

## License

Contributions are dual-licensed under [MIT](./LICENSE).
