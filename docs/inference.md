# Inference and Model Management

## Goals
- Fast, stable local inference on CPU.
- Predictable behavior across machines.
- Clear model selection and benchmarking.

## Mullama integration
- Use Mullama as the Rust runtime for local SLM inference.
- Provide a thin adapter layer for prompt formatting and token streaming.
- Capture latency and throughput metrics for each run.

## Model lifecycle
- Model catalog provides curated, CPU-friendly models.
- Install, validate, and benchmark on first run.
- Track compatibility, size, quantization, and best-use tags.

## Runtime behavior
- Load models lazily to reduce startup time.
- Maintain a small LRU cache of active models.
- Stream tokens to the UI with backpressure support.

## Prompt management
- Use structured prompt templates per workflow.
- Keep system prompts short and deterministic.
- Store templates in SQLite for user customization.

## Performance targets
- Token throughput targets by model class.
- Memory ceiling displayed before load.
- Cold-start inference within 2 seconds after load on mid-tier CPUs.

## Safety and guardrails
- Local-only by default.
- Optional content filters for enterprise builds.
- Clear visibility into model provenance and license.
