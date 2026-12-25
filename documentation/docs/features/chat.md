# Chat

The Chat tab is the primary surface. It's a streaming conversation view backed by your selected local model.

## Switch models on Windows

In the Windows preview, use **Chat model** at the top of Chat to change the model for the next message. Finish or stop the current reply first. Your draft and conversation stay in place. Clowd rebuilds the conversation context with the new model. The active model also serves new local API requests.

Use **Models → Open GGUF…** to load a trusted local file in place. External models stay in the picker during this run. If automatic restore is enabled, Clowd remembers the last active model for the next launch. Keep the file in the same location.

Switching can briefly require memory for both models. If loading fails, the previous model remains available. On a low-memory PC, use **Models → Unload** first to free memory.

## Read aloud on Windows

Select **Read aloud** under a completed reply. **Pause**, **Resume** and **Stop reading** control playback. Reading another reply or leaving Chat stops the previous one. Code blocks are skipped.

Clowd uses the default installed Windows desktop voice, via Windows PowerShell and `System.Speech`. It passes plain text through standard input and plays the generated audio from memory. This works offline. If unavailable, check installed Windows speech voices and your organization's PowerShell policy.

## Streaming

Tokens arrive over a Tauri event channel from the inference engine and render live with a blinking caret. The footer shows **tok/s** updated every ~250 ms.

To interrupt, press **`Esc`** or click **Stop**. Image processing may finish its current step before the CPU becomes idle.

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
| `.png`, `.jpg`, `.jpeg`, `.gif`, `.webp` | OCR extracts text by default |

### Ask about a picture on Windows

1. Get a vision model and its matching `mmproj` projector from the same trusted publisher. For example, the [SmolVLM 256M GGUF repository](https://huggingface.co/ggml-org/SmolVLM-256M-Instruct-GGUF) offers `SmolVLM-256M-Instruct-Q8_0.gguf` and `mmproj-SmolVLM-256M-Instruct-Q8_0.gguf`.
2. In **Models → Open GGUF…**, select the model file. In **Chat**, attach **one** PNG, JPEG or WebP picture up to 12 MiB.
3. Select **Use vision…** beside the file and choose the matching `mmproj` GGUF. Ask a question such as “What objects are on the table?” and send. Choose **Use OCR** instead if you just need printed text.

The Windows preview processes the picture locally, scaling the longest side to at most 1,024 pixels. Vision replies cannot call tools. The conversation records the filename, question and reply. Attach the picture again for another visual question. Large images and long conversations can exceed the model's context. Try a new chat or a smaller image.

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
