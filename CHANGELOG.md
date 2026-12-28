# Changelog

All notable changes to this project will be documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

- Group weekly Dependabot minor and patch updates by ecosystem and limit routine updates to two open pull requests per update block.
- Add a local Agent Client Protocol (ACP) adapter for streaming text chat and cancellation, with a Zed setup preset in Windows Connect Tools.

- Integrate window controls into Clowd on Windows. Drag the top strip or logo to move the window, or double-click to maximize and restore.

- Add Ministral 3 Instruct 3B, 8B and 14B and move the Flutter companion to [clowd-mobile](https://github.com/local-llm-net/clowd-mobile). Windows users can approve paired requests for model switching, document search, image questions, tools and desktop actions.

### Added
- Windows preview: switch models in Chat, open external GGUFs, read replies aloud with a local voice, and ask about a picture with a compatible vision model and projector.
- Windows preview: search the public MCP Registry from Settings and review an installed plugin before enabling it.
- Windows: review folders for local search, approve file moves and renames, switch windows, launch common apps, and browse public pages with local summaries and link suggestions.
- Windows: open Connect Tools from the tray and copy local chat settings for OpenCode, Continue, PowerShell and OpenAI-compatible clients without copying bearer tokens.
- Windows: the native tray menu shows chat status and offers Open, Hide, New Conversation, Stop Generating, Models, Performance, Settings, Updates and Quit.
- Windows: check for stable releases on demand in Settings → Appearance, identify local builds, and respect keyboard focus, contrast themes and reduced motion. The setup helper checks installer type, SHA-256 and Authenticode before offering to run an update.
- Windows: optional launch at sign-in, power-aware automatic CPU threads, native title-bar theme and accent, graphics adapter and GPU backend reporting, and a PowerShell setup helper.

### Fixed
- Windows: size the model budget from installed RAM, recheck free memory at load time, and adapt Auto threads to power and sustained system load without discarding the conversation cache.
- Windows: sample CPU usage across refreshes, restore minimized windows from one tray icon, report model restore failures, retry transient file locks, and suppress short or cancelled chat notifications. GPU-enabled builds retry model loading on CPU.
- MCP client: pass each server's `initialize` instructions to the model (#67).
- MCP client: offer protocol version 2025-06-18 and accept 2025-03-26 or 2024-11-05; refuse unsupported versions with a clear error (#68).
- MCP client: per-server `timeoutSecs` setting instead of a fixed 30-second timeout (#69).
- MCP client: describe image, audio and resource tool results and use `structuredContent` instead of dropping them (#70).

## [0.2.0] — 2026-05-19

First public release.

### Added
- Streaming chat UI with markdown rendering (`markdown-it` + DOMPurify), syntax highlighting (Shiki), copy-to-clipboard code blocks, blinking cursor, auto-scroll, jump-to-latest pill, tok/s readout, regenerate action, and prompt-starter empty state.
- OpenAI-, Anthropic-, and Ollama-compatible local HTTP API server with real SSE streaming, bearer-token auth, CORS, and a `/v1/models` listing that includes loaded + locally downloaded GGUFs.
- Built-in tools: DuckDuckGo / Brave web search, URL fetch with HTML-to-text, sandboxed file read/write, and a precedence-aware calculator.
- MCP stdio JSON-RPC 2.0 client with `initialize`, `tools/list`, `tools/call`, multi-server fan-out, and routing by tool name.
- Settings persistence to `~/.clowd/settings.json` (atomic write + corrupt-file backup), MCP server registry, tool toggles, privacy switches.
- Bundle metadata, signing entitlement scaffolding, and `dmg` / `msi` / `nsis` / `appimage` / `deb` targets in `tauri.conf.json`.
- `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, issue/PR templates, brand logo.
- User-facing mkdocs-material documentation site at `documentation/`.
- GitHub Actions workflows for CI (matrix build + clippy + tests + frontend typecheck) and release (signed Tauri bundles + GitHub Release).

### Changed
- README rewritten with badges, tagline, screenshots, install table, editor-integration snippet, and roadmap.
- Workspace version bumped to `0.2.0`; product name → `Clowd`.

### Fixed
- Streaming SSE chunks now emit a leading role delta and trailing `finish_reason: "stop"` chunk before `[DONE]`, matching what OpenAI clients expect.

## [0.1.0] — 2026-04

Internal preview. Tauri shell, chat token-streaming pipeline, RAG ingestion, document management, model catalog, system tray.
