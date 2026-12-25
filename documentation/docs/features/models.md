# Models

Clowd runs GGUF-quantized models locally via `mullama` (a `llama.cpp` wrapper). Models are stored in `~/.clowd/models/`.

## Catalog

The **Models** tab shows recommended chat and embedding models with a **Compatibility** badge based on your free RAM.

Models in the default catalog:

- **Chat** — **Qwen3.5 4B** (recommended: Apache-2.0, 2.7 GB download, ~4 GB RAM, ~10 tok/s on 8 laptop P-cores), Qwen3.5 2B and 0.8B for smaller machines, Qwen3 4B Instruct 2507, plus Llama, Gemma, Phi, Mistral and DeepSeek variants
- **Embedding** — Potion Base 8M (Model2Vec, 256 dims, ~30 MB; default, downloaded on first launch)
- **Audio** — Whisper base.en (148 MB; **Settings → Models → Voice input → Download**)

Catalog models are pulled from the Ollama registry into mullama's shared cache (`~/.cache/mullama/ollama` on Linux) and appear under **Local Models** next to the GGUFs in `~/.clowd/models/`.

You can also drop any GGUF file into `~/.clowd/models/` and Clowd will pick it up.

### Ministral 3

Choose **Ministral 3 Instruct** in Models. The [Ollama tags](https://ollama.com/library/ministral-3/tags) are `ministral-3:3b`, `ministral-3:8b` and `ministral-3:14b`. For manual downloads, Mistral publishes Q4_K_M files for [3B](https://huggingface.co/mistralai/Ministral-3-3B-Instruct-2512-GGUF) (2.15 GB), [8B](https://huggingface.co/mistralai/Ministral-3-8B-Instruct-2512-GGUF) (5.20 GB) and [14B](https://huggingface.co/mistralai/Ministral-3-14B-Instruct-2512-GGUF) (8.24 GB). Allow additional memory for context and image processing.

For Windows image questions, select the `BF16-mmproj.gguf` from the same size and release as your model. This is a separate download. Qwen3.5 4B remains the default.

The Windows CPU preview has been tested with the 3B Q4_K_M model and its BF16 projector. Image processing can take several minutes. The 8B and 14B pairs still need live validation.

## Pulling a model

Click **Pull** on a catalog row. Progress is reported per-chunk; you can navigate away while it downloads. Cancelling is currently not supported (planned).

## Loading & unloading

Loading allocates the model into RAM and sets it as the *active* chat model. Only one chat model is loaded at a time by default; the embedding model loads alongside.

Use the **Active model** indicator in the header to see what's hot. **Unload** frees RAM.

## Defaults

The chat model you load last is reloaded at the next start (**Settings → Models → Reload last model at startup**, on by default). Unloading a model clears it.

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
