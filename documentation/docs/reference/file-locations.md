# File locations

All Clowd state lives under one directory.

| OS | Path |
| --- | --- |
| macOS | `~/.clowd/` |
| Linux | `~/.clowd/` |
| Windows | `%USERPROFILE%\.clowd\` |

## Layout

```
~/.clowd/
├── settings.json          # User settings (atomic-written)
├── settings.json.bak      # Backup if a load fails to parse
├── clowd.db               # SQLite: sessions, messages, documents, chunks
├── vectors.db             # sqlite-vec: chunk embeddings
├── analytics.duckdb       # DuckDB: usage stats
├── search_index/          # Tantivy full-text index
├── models/                # Downloaded GGUF files
│   ├── llama-3.2-3b.gguf
│   └── snowflake-arctic-embed-xs-f16.gguf
└── workspace/             # File-tool sandbox (created on demand)
```

## What's safe to delete

| Path | Effect of deletion |
| --- | --- |
| `settings.json` | Resets to defaults on next launch. |
| `models/*.gguf` | Frees disk; you'll need to re-pull. |
| `search_index/` | RAG index lost; re-ingest documents. |
| `vectors.db` | Vector store lost; re-ingest documents. |
| `clowd.db` | **Destroys chat history and document records.** |
| `analytics.duckdb` | Loses usage stats only. |

## Backup

A reasonable backup target is the entire `~/.clowd/` directory, **excluding `models/`** (those are re-downloadable). On macOS:

```bash
tar --exclude='models' -czf clowd-backup.tar.gz -C ~ .clowd
```

## Migration

If you move to a new machine, copy `~/.clowd/` over and re-install Clowd. Pulled models from the same OS/arch work as-is.
