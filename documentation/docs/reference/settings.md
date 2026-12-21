# Settings reference

Settings live at `~/.clowd/settings.json` (atomic write, JSON pretty-printed; `$CLOWD_HOME` overrides `~/.clowd`). All defaults can be reset via **Settings → Reset to defaults**. Saving applies changes immediately: the inference context is rebuilt on the next message and the API server is started, stopped or restarted to match.

Files written by Clowd 0.2.0 are migrated on load (`version` < 2): inference, chunking and offline-mode values that still equal the old defaults are moved to the new defaults, because 0.2.0 saved them but never applied them. Values you changed, and the API port/host/token, are kept.

## Inference

| Field | Type | Default | Description |
| --- | --- | --- | --- |
| `preferGpu` | bool | `true` | Use GPU if `mullama` was built with GPU support. |
| `useMmap` | bool | `true` | Memory-map model files (faster load, less RAM duplication). |
| `nThreads` | u32 | `0` (auto) | CPU threads. Auto = physical performance cores (P-cores only on Intel hybrid CPUs). Token generation is memory-bound: on a 12th-gen i9 laptop, 8 P-cores give 13.6 tok/s on a 3B model while all 24 hardware threads give 2.3 tok/s. |
| `defaultContextSize` | u32 | `8192` | Context window in tokens (capped at the model's training length). Long chats are trimmed from the oldest message. |
| `maxTokens` | u32 | `2048` | Max tokens per reply (API requests may override). |
| `batchSize` | u32 | `2048` | Logical prompt-processing batch (llama.cpp's default; the physical micro-batch is 512). |
| `temperature` | f32 | `0.7` | Sampling temperature. |
| `topP` | f32 | `0.95` | Nucleus cutoff, a loose safety net. |
| `topK` | u32 | `40` | Top-K cutoff. |
| `minP` | f32 | `0.05` | Min-P filter (drops tokens < 5% as likely as the best); does most of the filtering, as in current llama.cpp. |
| `repeatPenalty` | f32 | `1.0` | Off. Repetition penalties hurt code, lists and structured output in modern instruct models. |
| `flashAttention` | bool | `true` | Flash attention (needed for the 8-bit KV cache). |
| `kvCacheType` | string | `q8_0` | KV-cache precision: `q8_0` halves conversation memory vs `f16` with no measurable quality loss. |

Conversations keep their KV cache between turns: a follow-up only evaluates the new tokens. Hybrid models (Qwen3.5, Granite 4-H) restore a state snapshot instead.

## Models

| Field | Type | Default | Description |
| --- | --- | --- | --- |
| `embeddingModelId` | string | `potion-base-8M` | Embedding model (Model2Vec static embeddings, 256 dims, ~30 MB, CPU-only). |
| `customEmbeddingPath` | string | `""` | Override path for a custom embedding model. |
| `autoDownloadEmbedding` | bool | `true` | Fetch the embedder on first launch. |
| `lastChatModel` | string | `""` | Chat model to reload at startup (set when you load one, cleared when you unload). |
| `autoLoadLastModel` | bool | `true` | Reload `lastChatModel` at startup. |

## Storage

Read-only paths that reflect the resolved data dir.

| Field | Default |
| --- | --- |
| `sqliteFilename` | `clowd.db` |
| `duckdbFilename` | `analytics.duckdb` |
| `dataDirectory` | `~/.clowd` |
| `modelsDirectory` | `~/.clowd/models` |

## Chunking (RAG)

| Field | Default | Description |
| --- | --- | --- |
| `chunkSize` | `1000` | Characters per chunk (~250 tokens): enough context per excerpt, and five excerpts still fit an 8K window next to the chat. |
| `chunkOverlap` | `150` | Characters shared by adjacent chunks (15%). |
| `minChunkSize` | `100` | Merge chunks below this size. |

## Retrieval (RAG)

| Field | Default | Description |
| --- | --- | --- |
| `keywordWeight` | `0.5` | RRF weight for BM25 (Tantivy) hits. |
| `semanticWeight` | `0.5` | RRF weight for vector hits. Equal weights are the robust default for hybrid search. |
| `retrievalTopK` | `5` | Chunks injected into the prompt. |
| `rrfK` | `60` | RRF constant (the standard value from Cormack et al.). |

## API server

| Field | Default | Description |
| --- | --- | --- |
| `apiEnabled` | `false` | Run the API server (remembered across restarts once you start it). |
| `apiPort` | `11435` | TCP port, next to Ollama's 11434 so both can run. Settings saved by 0.2.0 keep their port (it was 3000). |
| `apiHost` | `127.0.0.1` | Bind address. Clowd refuses to listen on a non-loopback address without an auth token. |
| `authToken` | `""` | Bearer token; empty = no auth (fine on loopback). |
| `corsOrigins` | `["http://localhost:*", "http://127.0.0.1:*"]` | Allowed browser origins (`:*` = any port), so arbitrary websites cannot drive your local model. |

## Remote access (beta)

Applied immediately from **Settings → Remote access** (no Save needed). See [Remote access & mobile companion](../guides/remote-access.md).

| Field | Default | Description |
| --- | --- | --- |
| `remote.enabled` | `false` | Make the API reachable from other devices (also keeps the API server running). Generates `authToken` if empty. |
| `remote.lan` | `true` | Local network mode: listen on `0.0.0.0` and advertise `_localllm._tcp` over mDNS. |
| `remote.tailscale` | `true` | Tailscale mode: include Tailscale addresses in the pairing link; with `lan` off, listen on `127.0.0.1` + the Tailscale IP only. |
| `remote.tailscaleHttps` | `false` | Keep a `tailscale serve --https=443` mapping to the API port while remote access and Tailscale mode are on. |

## Tools

| Field | Default | Description |
| --- | --- | --- |
| `mcpServers` | `[]` | List of MCP server configs: `name`, `command`, `args`, `env`, `enabled`, and optional `timeoutSecs` (seconds per request, default 30). |
| `enableWebSearch` | `false` | Enable DuckDuckGo / Brave web search tool. |
| `braveApiKey` | `""` | Optional Brave Search API key. |
| `enableCalculator` | `true` | Built-in calculator. |
| `enableFileTools` | `false` | Sandboxed file read/write. |
| `maxToolTurns` | `5` | Cap on tool-call iterations per user message. |

## Privacy

| Field | Default | Description |
| --- | --- | --- |
| `telemetryEnabled` | `false` | Off — Clowd does not collect telemetry. |
| `offlineMode` | `false` | Block every request Clowd makes: model pulls, the embedder's first download, web search. Off by default because nothing is ever sent without a user action. |

## Appearance

| Field | Default | Description |
| --- | --- | --- |
| `theme` | `system` | `system` (follows the OS, live), `light` or `dark`. |
| `fontSize` | `14` | Body font size in px. |
