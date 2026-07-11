# Chat

The Chat tab is the primary surface. It's a streaming conversation view backed by your selected local model.

## Streaming

Tokens arrive over a Tauri event channel from the inference engine and render live with a blinking caret. The footer shows **tok/s** updated every ~250 ms.

If you want to interrupt, press **`Esc`** or click **Stop**. The model halts within one token.

## Markdown & code

Assistant replies are rendered as Markdown:

- **Bold**, *italic*, `inline code`, [links](https://example.com)
- Tables, blockquotes, ordered/unordered lists
- Fenced code blocks with **syntax highlighting** (Shiki) and a one-click **Copy** button

User messages are rendered as plain text (no Markdown) so your input round-trips exactly.

## Actions

Hover any message to reveal:

- :material-content-copy: **Copy** — copies the raw text.
- :material-refresh: **Regenerate** — only on the latest assistant message; re-prompts with the same user input.

## Sessions

The left sidebar lists past conversations. Click to switch; click **+** to start a new one.

Sessions persist in `~/.clowd/clowd.db`. To delete one, right-click it (planned) or remove the underlying row from SQLite.

## Attachments

Click the paper-clip to attach files. Supported:

| Type | Handling |
| --- | --- |
| `.pdf`, `.txt`, `.md` | Text extracted; appended to the prompt |
| `.png`, `.jpg`, `.gif`, `.webp` | OCR'd via Tesseract; OCR text appended |

For Vision models (when supported by `mullama`), attached images bypass OCR and go straight to the model.

## Smart Search (RAG)

Toggle **Smart Search ON** to pull relevant chunks from your ingested documents into the prompt. See [Documents & RAG](documents-rag.md) for details.

## Keyboard shortcuts

| Key | Action |
| --- | --- |
| `Enter` | Send |
| `Shift+Enter` | Newline |
| `Esc` | Stop generation |
| `Alt+K` | Open command palette |
| `Cmd/Ctrl+N` | New conversation |

See [keyboard shortcuts](../guides/keyboard-shortcuts.md) for the full list.
