# Settings reference

Settings live at `~/.clowd/settings.json` (atomic write, JSON pretty-printed). All defaults can be reset via **Settings → Reset to defaults**.

## Inference

| Field | Type | Default | Description |
| --- | --- | --- | --- |
| `preferGpu` | bool | `true` | Use GPU if `mullama` was built with GPU support. |
| `useMmap` | bool | `true` | Memory-map model files (faster load, less RAM duplication). |
| `nThreads` | u32 | `4` | CPU threads for inference. |
| `defaultContextSize` | u32 | `4096` | Max context window. |
| `maxTokens` | u32 | `2048` | Default max tokens per generation. |
| `batchSize` | u32 | `512` | Prompt-evaluation batch size. |
| `temperature` | f32 | `0.7` | Sampling temperature. |
| `topP` | f32 | `0.9` | Nucleus sampling cutoff. |
| `topK` | u32 | `40` | Top-K sampling cutoff. |

## Models

| Field | Type | Default | Description |
| --- | --- | --- | --- |
| `embeddingModelId` | string | `snowflake-arctic-embed-xs` | Default embedding model id. |
| `customEmbeddingPath` | string | `""` | Override path for a custom embedding GGUF. |
| `autoDownloadEmbedding` | bool | `true` | Pull the default embedding model on first launch. |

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
| `chunkSize` | `512` | Tokens per chunk. |
| `chunkOverlap` | `50` | Token overlap between chunks. |
| `minChunkSize` | `100` | Drop chunks below this size. |

## Retrieval (RAG)

| Field | Default | Description |
| --- | --- | --- |
| `keywordWeight` | `0.5` | RRF weight for full-text hits. |
| `semanticWeight` | `0.5` | RRF weight for vector hits. |
| `retrievalTopK` | `5` | Chunks injected into the prompt. |
| `rrfK` | `60` | RRF constant. |

## API server

| Field | Default | Description |
| --- | --- | --- |
| `apiEnabled` | `false` | Start the OpenAI-compatible API server. |
| `apiPort` | `11434` | TCP port. |
| `apiHost` | `127.0.0.1` | Bind address. |
| `authToken` | `""` | Bearer token; empty = no auth. |
| `corsOrigins` | `["http://localhost:*", "http://127.0.0.1:*"]` | Allowed CORS origins. |

## Tools

| Field | Default | Description |
| --- | --- | --- |
| `mcpServers` | `[]` | List of MCP server configs. |
| `enableWebSearch` | `false` | Enable DuckDuckGo / Brave web search tool. |
| `braveApiKey` | `""` | Optional Brave Search API key. |
| `enableCalculator` | `true` | Built-in calculator. |
| `enableFileTools` | `false` | Sandboxed file read/write. |
| `maxToolTurns` | `5` | Cap on tool-call iterations per user message. |

## Privacy

| Field | Default | Description |
| --- | --- | --- |
| `telemetryEnabled` | `false` | Off — Clowd does not collect telemetry. |
| `offlineMode` | `true` | Refuse network operations except explicit model downloads / tools. |

## Appearance

| Field | Default | Description |
| --- | --- | --- |
| `theme` | `dark` | `dark` only for now. |
| `fontSize` | `14` | Body font size in px. |
