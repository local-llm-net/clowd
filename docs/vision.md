# Vision and Scope

## Product vision
clowd is a stable, hardware-adaptive local AI assistant that feels simple and reliable. The core experience is fast local inference, easy ingestion of personal knowledge, and precise retrieval without cloud dependencies. It runs well on any hardware—CPU or GPU—automatically using the best available resources.

## Target users
- Regular users who want a private local AI assistant.
- Developers who want a local AI workflow and APIs.

## Core goals
- Run well on any hardware, from CPU-only laptops to GPU-accelerated desktops.
- Automatically detect and use the best available resources (CPU, GPU, unified memory).
- Ship a polished desktop experience with minimal setup.
- Provide consistent, predictable behavior across machines.
- Keep the scope narrow and clear: chat, retrieval, and automation of local knowledge.

## Non-goals
- Require expensive hardware to be useful.
- Provide a general agent framework for the entire OS.
- Replace cloud APIs for every workflow on day one.

## Product principles
- Offline-first: core functionality works without network. Optional tools (web search, remote MCP servers) can use network when available.
- Hardware-adaptive: works great on whatever you have, better with more resources.
- Reliability over novelty: prioritize correctness and stability.
- Opinionated defaults: fewer choices, better outcomes.
- Narrow scope: do a small set of workflows exceptionally well.
- Transparent performance: show model cost and capability clearly.

## Success metrics
- Local install to first successful chat in under 5 minutes.
- Median cold-start time below 5 seconds on common hardware.
- Retrieval results that beat naive keyword search on held-out docs.
- Low crash rate and consistent UI responsiveness.

## Release criteria for v1
- One-click model install with hardware-appropriate recommendations.
- Local chat with streamable responses on CPU or GPU.
- Document ingestion with hybrid retrieval (keyword + semantic).
- Image input support with vision-capable models.
- Voice input with local Whisper transcription.
- MCP tools: web search, file system, calculator.
- Simple desktop UI covering the core workflow.
- Stable daily-driver experience with performance visibility.
