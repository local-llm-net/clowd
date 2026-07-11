# Hardware

Clowd targets **CPU-first** inference. You don't need a GPU. You do need enough RAM to hold the model.

## Rule of thumb

> Model file size + ~1 GB headroom = RAM required to load.

A 4-bit quantized 3B model is around 2 GB on disk, so 3–4 GB free RAM is comfortable. Llama 3.1 8B at Q4 is ~5 GB on disk; expect ~6–7 GB RAM.

## Recommended tiers

| Free RAM | Best model size | Examples |
| --- | --- | --- |
| **2 GB** | 1.5–2B | `qwen2.5-1.5b`, `tinyllama-1.1b` |
| **4 GB** | 3B | `llama-3.2-3b`, `phi-3.5-mini` |
| **8 GB** | 7–8B | `llama-3.1-8b`, `qwen2.5-7b`, `mistral-7b` |
| **16 GB+** | 13B | `codellama-13b`, `qwen2.5-14b` |

## CPU

Any 64-bit x86_64 or Apple Silicon CPU works. Apple Silicon (M1/M2/M3/M4) and modern AMD Zen / Intel Core chips with AVX2 see the best throughput thanks to `llama.cpp`'s SIMD kernels.

Tweak `n_threads` in [Settings](../reference/settings.md#inference) — defaults to 4. On a 10-core machine, try 6–8.

## GPU (optional)

If your build of `mullama` was compiled with Metal / CUDA / Vulkan support, Clowd will pick that up automatically. Enable **Prefer GPU** in Settings.

The default desktop bundle prioritizes broad compatibility and ships **CPU-only**. To get GPU support, build from source with the appropriate `mullama` features:

```bash
# Apple Silicon (Metal)
cargo tauri build -p clowd-ui --features metal

# NVIDIA (CUDA)
cargo tauri build -p clowd-ui --features cuda
```

## Disk

- App binary: ~150 MB
- Each downloaded model: ~0.5–10 GB depending on quant
- Indices and vectors (RAG): ~1–10 MB per 1k pages

Clowd never automatically pulls a model; you decide what gets downloaded.
