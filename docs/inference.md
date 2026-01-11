# Inference and Model Management

## Goals
- Fast, stable local inference on CPU.
- Predictable behavior across machines.
- Clear model selection and benchmarking.
- Guide users to models that run well on their hardware.

## Mullama integration
- Use Mullama as the Rust runtime for local inference, embeddings, vision, and audio.
- Mullama integrates with Hugging Face for model discovery and downloads.
- Provide a thin adapter layer for prompt formatting and token streaming.
- Generate embeddings for document chunks during ingestion.
- Capture latency and throughput metrics for each run.

## Model types

| Type | Purpose | Examples |
|------|---------|----------|
| Chat/SLM | Conversational AI, reasoning | llama-3.2-3b, phi-3-mini, mistral-7b |
| Embedding | Document vectorization | nomic-embed-text, bge-small |
| Vision | Image understanding | llava, moondream |
| Audio | Speech-to-text | whisper-tiny, whisper-small, whisper-large |

All models are fetched from Hugging Face via Mullama's built-in integration.

## Model lifecycle
- Browse available models from Hugging Face via Mullama.
- Filter models by compatibility with user's hardware.
- Download with progress, pause/resume, and integrity verification.
- Benchmark on first run to measure actual tok/s on user's system.
- Track compatibility, size, quantization, and best-use tags.

## Resource detection and guidance

### System profiling
On startup and periodically, detect:
- Available RAM (total and free)
- CPU cores and model (for performance estimation)
- GPU presence, vendor, and VRAM capacity
- Available storage
- Current memory pressure from other applications

### GPU support
| Vendor | Backend | Notes |
|--------|---------|-------|
| NVIDIA | CUDA | Best performance, widest model support |
| AMD | ROCm/Vulkan | Good performance on supported cards |
| Apple Silicon | Metal | Unified memory, excellent efficiency |
| Intel Arc | SYCL/Vulkan | Emerging support |
| None | CPU only | Always available fallback |

**GPU detection**:
- Identify GPU vendor and model automatically
- Query VRAM capacity (dedicated or unified)
- Benchmark GPU inference on first run
- Fall back to CPU if GPU initialization fails

**Inference routing**:
- Prefer GPU when model fits in VRAM
- Use CPU offloading for models larger than VRAM
- Allow user override (force CPU or GPU)
- Show which backend is active in status bar

### Compatibility calculation
For each model, calculate:
- **Memory required**: Model size + inference overhead (RAM or VRAM)
- **Estimated tok/s**: Based on CPU/GPU benchmark and model parameters
- **Compatibility tier**: Runs well / May be slow / Won't fit
- **Recommended backend**: GPU (fast) / CPU (compatible) / Hybrid (partial offload)

### Guidance principles
- Never let users download models that won't run.
- Always show expected performance before download.
- Recommend the best model for their hardware, not the biggest.
- Prefer GPU when available; show expected speedup.
- Warn when other applications are consuming resources.
- Suggest alternatives when performance degrades.

## Runtime behavior
- Load models lazily to reduce startup time.
- Maintain a small LRU cache of active models.
- Stream tokens to the UI with backpressure support.

## Prompt management
- Use structured prompt templates per workflow.
- Keep system prompts short and deterministic.
- Store templates in SQLite for user customization.

## Performance targets

### Throughput tiers (CPU)
| Tier | tok/s | User experience |
|------|-------|-----------------|
| Excellent | 15+ | Feels instant, great for chat |
| Good | 8-15 | Comfortable, minor waits |
| Usable | 4-8 | Noticeable delay, still functional |
| Slow | <4 | Frustrating, suggest smaller model |

### Throughput tiers (GPU)
| Tier | tok/s | User experience |
|------|-------|-----------------|
| Excellent | 60+ | Near-instant, larger models viable |
| Good | 30-60 | Very responsive, great for chat |
| Usable | 15-30 | Comfortable, comparable to fast CPU |
| Slow | <15 | Consider CPU offloading or smaller model |

GPU performance varies significantly by vendor, VRAM, and model quantization. These tiers are approximate baselines for mid-range GPUs (RTX 3060, RX 6700, M1 Pro).

### Timing targets
- Cold-start inference within 2 seconds after model load on mid-tier CPUs.
- Total cold-start (app launch to first token) targets 5 seconds per vision.md.
- Streaming should begin within 500ms of request on warm model.

### Live indicators
- Show tok/s during generation in status bar.
- Display RAM usage relative to system total.
- Warn if tok/s drops below expected range for the model.

## Safety and guardrails
- Local-only by default.
- Optional content filters for enterprise builds.
- Clear visibility into model provenance and license.
