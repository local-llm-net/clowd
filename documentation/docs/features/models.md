# Models

Clowd runs GGUF-quantized models locally via `mullama` (a `llama.cpp` wrapper). Models are stored in `~/.clowd/models/`.

## Catalog

The **Models** tab shows recommended chat and embedding models with a **Compatibility** badge based on your free RAM.

Models in the default catalog:

- **Chat** — Llama 3.2 3B, Qwen 2.5 1.5B, Phi 3.5 Mini
- **Embedding** — Snowflake Arctic Embed XS (22M, 384 dims; default), Nomic Embed v1.5
- **Audio** — Whisper Small

You can also drop any GGUF file into `~/.clowd/models/` and Clowd will pick it up.

## Pulling a model

Click **Pull** on a catalog row. Progress is reported per-chunk; you can navigate away while it downloads. Cancelling is currently not supported (planned).

## Loading & unloading

Loading allocates the model into RAM and sets it as the *active* chat model. Only one chat model is loaded at a time by default; the embedding model loads alongside.

Use the **Active model** indicator in the header to see what's hot. **Unload** frees RAM.

## Defaults

Set a default chat + embedding model in the **Models → Defaults** panel. They auto-load on startup if **Auto-load on startup** is on.

## Adding custom models

1. Drop a `.gguf` file into `~/.clowd/models/`.
2. Restart Clowd (or click **Refresh** in the Models tab).
3. The file appears in the Local models list; click **Load**.

If your custom model expects a non-Llama chat template, set it explicitly in Settings → Inference → **Chat template** (advanced).

## Quantizations

Clowd supports any quantization `llama.cpp` does:

- **Q4_K_M** — best size/quality balance for chat. Default for everything in the catalog.
- **Q5_K_M / Q6_K** — higher quality, more RAM.
- **Q8_0** — near-FP16 quality.
- **f16** — full precision (large).

For embeddings, **f16** is recommended unless RAM is tight.
