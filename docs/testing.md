# How to help test Clowd

You don't need to write code to help Clowd. Running it on your own machine and telling us what happened is one of the most useful contributions there is: it shows where Clowd works, where it breaks, and how fast it is on hardware we don't have.

## What to run

Install Clowd with [Build from source](../README.md#build-from-source) until the first release is published. Then:

1. Models → Model Catalog → download Qwen3.5 2B (Qwen3.5 0.8B on 8 GB machines) and chat
2. Note the tokens/s shown, RAM use and model load time
3. Optional: ingest a PDF in Documents and ask with Smart Search on; start Coding → API Server and call `http://localhost:11435/v1/models`

Write down the tokens/s, peak memory and load time if they're shown, plus every step that didn't work as documented.

## How to report

- **Open a [Test report](https://github.com/local-llm-net/clowd/issues/new?template=test-report.yml)** issue. The form asks for OS, CPU, GPU, RAM, version, model, command, tokens/s, result and logs, and labels it `test-report`.
- Or comment on the **[community test matrix](https://github.com/local-llm-net/clowd/issues/30)** with the same details; it tracks which platforms have been tested.
- If something is clearly a bug (a crash, wrong output, an error message), a bug report with the logs is even better.

Reports that say "it works" are as valuable as failures.

## What we're especially looking for

- Operating systems and CPU architectures that CI doesn't cover (Windows, macOS, ARM64)
- Low-memory machines (8 GB RAM or less)
- Popular models and quantizations not mentioned in the README
- Install friction on a clean machine

Issues labelled [`testing`](https://github.com/local-llm-net/clowd/labels/testing) list specific things to try, and some of them are about writing tests if you'd rather code.
