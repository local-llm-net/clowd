# Vision and Scope

## Product vision
Clowd is a stable, CPU-first local AI assistant that feels simple and reliable. The core experience is fast local inference, easy ingestion of personal knowledge, and precise retrieval without cloud dependencies.

## Target users
- Regular users who want a private local AI assistant.
- Developers who want a local AI workflow and APIs.

## Core goals
- Run well on CPU-only laptops and desktops.
- Ship a polished desktop experience with minimal setup.
- Provide consistent, predictable behavior across machines.
- Keep the scope narrow and clear: chat, retrieval, and automation of local knowledge.

## Non-goals
- Compete with GPU-heavy large-model frontends.
- Provide a general agent framework for the entire OS.
- Replace cloud APIs for every workflow on day one.

## Product principles
- Offline-first: network is optional, not required.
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
- One-click model install and validation.
- Local chat with streamable responses.
- Document ingestion with retrieval that works offline.
- Simple desktop UI covering the core workflow.
