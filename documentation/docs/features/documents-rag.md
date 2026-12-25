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

## Adding a folder on Windows

**Windows preview:** Folder review is available in the development build. With v0.2.0, add documents individually.

1. In **Documents**, choose **Add folder**. Select **Include subfolders** if you want to review nested folders.
2. Choose a folder. Clowd checks file names and metadata. Review the list and uncheck anything you want to exclude.
3. Choose **Add to search**. Clowd saves extracted text in its local index. You can leave the page and come back, or stop after the current file. Use Smart Search in Chat to ask about imported text.

![Review files dialog with four sample trip documents selected and a Move or rename option for each](../assets/images/clowd-folder.png)

The review includes PDF, DOCX, RTF, HTML, Markdown and plain text files up to 25 MiB each. It skips previously added paths, empty files, hidden and system items, links, Windows reparse points (including some synced folders), and online-only files. If necessary, copy a document to a regular local folder first. Reviews stop at 500 new files, 10,000 entries or 10 levels of subfolders. Choose a smaller folder if the preview is incomplete.

**Move or rename** changes a new document on disk before import. Choose an existing folder from the review and edit the name, or ask the local model to suggest a name using only the file name. Check both paths in the Windows confirmation. The extension stays the same. Existing files are never replaced. Canceling the import does not undo an approved move.

Importing preserves originals. Clowd does not monitor the folder. Choose it again for new files. To refresh a changed document, remove its entry from Clowd and reimport it. Removing an entry leaves the original file on disk.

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
