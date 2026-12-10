# Changelog

The full changelog lives in the repo at [CHANGELOG.md](https://github.com/local-llm-net/clowd/blob/main/CHANGELOG.md). The most recent release is summarized below.

## 0.2.0 — 2026-05-19

First public release.

**New**

- Streaming chat UI with Markdown + Shiki syntax highlighting, copy buttons, tok/s readout, regenerate, auto-scroll, jump-to-latest.
- OpenAI- / Anthropic- / Ollama-compatible local API server with real SSE streaming, bearer-token auth, and a catalog-aware `/v1/models` listing.
- Built-in tools: DuckDuckGo + Brave web search, URL fetch with HTML→text, sandboxed file read/write, precedence-aware calculator.
- MCP stdio JSON-RPC 2.0 client (multi-server, tool routing).
- Persisted settings (`~/.clowd/settings.json`), MCP registry, tool toggles, privacy switches.
- Tauri bundle metadata for `dmg` / `msi` / `nsis` / `appimage` / `deb`.
- This documentation site.

**Fixed**

- SSE chunks now emit a leading role delta and a trailing `finish_reason: "stop"` chunk before `[DONE]`, matching OpenAI client expectations.
