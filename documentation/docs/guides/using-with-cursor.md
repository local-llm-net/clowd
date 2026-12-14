# Using Clowd with Cursor

[Cursor](https://cursor.sh) is an AI-first IDE. You can point it at Clowd's local API to get the same workflow without sending your code to a remote provider.

## Setup

1. In Clowd: **Coding → API Server → Start**. Note the port (default `11435`) and bearer token (if you set one).
2. In Cursor: **Settings (`⌘,`) → Models**.
3. Add a custom model:
   - **Name**: `clowd-local`
   - **Provider**: `OpenAI`
   - **Base URL**: `http://localhost:11435/v1`
   - **API Key**: your bearer token, or `not-needed` if you didn't set one
   - **Model name**: `clowd` (or the name of the loaded GGUF)
4. Save. Pick `clowd-local` from the model selector in the chat sidebar.

## Test it

In the Cursor chat: *"Explain what `useEffect` does."* You should see streaming tokens in Cursor sourced from Clowd.

## Tips

- **Larger context windows** — Cursor sometimes sends very long prompts. Bump `Inference → Context size` to 8192 or 16384 in Clowd if the model supports it.
- **Speed > quality** — for autocomplete-style use, pick a fast small model (Qwen3.5 2B). For chat-with-codebase, use a 7B+ model.
- **Embeddings** — Cursor's "@codebase" feature wants an embedding endpoint. Clowd's `/v1/embeddings` works; configure the same Base URL.

## Caveats

- Cursor uses some OpenAI-specific features (function calling, image input) that small local models may not handle. Stick to plain chat for now.
- If Cursor times out on the first call, the model probably needs to load. Watch Clowd's status bar; once it's green, retry.
