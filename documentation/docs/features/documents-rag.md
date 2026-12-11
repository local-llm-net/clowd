# Documents & RAG

Clowd ingests your documents into a hybrid index and uses retrieved chunks to ground answers when **Smart Search** is enabled.

## How it works

1. **Ingest** — drag a file into the Documents tab. Text is extracted (PDFs via `pdf-extract`, images via Tesseract OCR), chunked, and stored in SQLite.
2. **Index** — each chunk is added to a Tantivy full-text index and embedded into a sqlite-vec vector store.
3. **Retrieve** — at query time, the query is run against both indices; results are merged via Reciprocal Rank Fusion (RRF).
4. **Inject** — the top-`k` chunks are prepended to the prompt as a Smart Search context block.

## Ingesting a file

In the **Documents** tab:

1. Click **Add Document** (or drag-and-drop into the list).
2. Pick the file(s). Supported: `.pdf`, `.txt`, `.md`, `.png`, `.jpg`, `.gif`, `.webp`.
3. The status flips through **Processing → Chunking → Embedding → Ready**.

Big PDFs may take a minute. Embedding is the slow step on CPU.

## Asking grounded questions

In the **Chat** tab:

1. Toggle **Smart Search ON** (top-left of the input area).
2. Ask your question.
3. The footer shows the **retrieval pill** with the doc titles used.
4. Hover the pill to see the exact snippets.

## Tuning

Open **Settings → Retrieval**:

- **Keyword weight** / **Semantic weight** — RRF weighting (default 0.5/0.5).
- **Top-k** — number of chunks injected (default 5).
- **RRF k** — RRF constant (default 60; lower = more aggressive rerank).

And **Settings → Chunking**:

- **Chunk size** — characters per chunk (default 1000, about 250 tokens).
- **Chunk overlap** — characters shared by adjacent chunks (default 150).
- **Min chunk size** — discard chunks smaller than this (default 100).

Re-ingest documents to apply changes.

## Where data lives

- SQLite operational data: `~/.clowd/clowd.db`
- Tantivy index: `~/.clowd/search_index/`
- Vector store: `~/.clowd/vectors.db`

See [file locations](../reference/file-locations.md).
