# Troubleshooting

If you hit something not covered here, please [open a discussion](https://github.com/local-llm-net/clowd/discussions) or [file an issue](https://github.com/local-llm-net/clowd/issues).

## App won't launch

- **macOS** — first launch is slow while macOS verifies notarization. Give it 10s.
- **Windows SmartScreen** — click "More info" → "Run anyway". The installer is signed but new releases take time to build SmartScreen reputation.
- **Linux** — make sure `libwebkit2gtk-4.1-0` is installed.

## "No model loaded" in the chat

You haven't loaded a model yet. Go to **Models** → click **Load** on a downloaded one. If the list is empty, **Pull** a model first.

## Generation is slow

- Check **Settings → Inference → `nThreads`**. Set it to ≤ your physical core count.
- Smaller / lower-quant model = faster. Q4_K_M is the sweet spot.
- On macOS, build from source with `--features metal` for GPU acceleration.
- Avoid running other heavy apps — `llama.cpp` is RAM-bandwidth-bound.

## "Out of memory" / app crashes

The model is too big for your RAM. Pick a smaller model or a more aggressive quantization (Q4_K_M instead of Q8_0).

To check: **Models** tab shows a green/yellow/red **Compatibility** badge per model based on free RAM.

## Streaming stops mid-response

Usually the model hit its `maxTokens` limit. Bump it in **Settings → Inference → `maxTokens`** (default 2048).

## API server won't start

- **Port in use** — change the port in **Coding → API Server**. `lsof -i :11435` shows what's holding it.
- **Permission denied** — ports < 1024 need elevated privileges. Use 11435 or another port above 1024.

## Phone companion can't connect

See the troubleshooting section of [Remote access & mobile companion](guides/remote-access.md#troubleshooting): firewall ports, iOS Local Network permission, Android Wi-Fi / AP isolation, and Tailscale.

## Cursor / Continue says "model not found"

Make sure the **model** field in your editor config matches what `/v1/models` returns:

```bash
curl http://localhost:11435/v1/models
```

Both `clowd` (alias) and the loaded model's filename work.

## RAG returns nothing relevant

- Re-ingest the document; check it landed (Documents tab shows chunk count > 0).
- Bump **Settings → Retrieval → Top-k** to 10.
- Try **Settings → Retrieval → Keyword weight 0.7 / Semantic 0.3** for exact-term docs (logs, code), or the inverse for prose.
- Lower **Min chunk size** to keep more granular hits.

## Voice button is greyed out

Pull a Whisper model in the **Models** tab. Audio support also requires microphone permission; on macOS check System Settings → Privacy → Microphone → Clowd.

## MCP server doesn't show its tools

- Check the server runs standalone: `python3 server.py < /dev/null` should not error immediately.
- Set `RUST_LOG=clowd_tools=debug` and re-launch Clowd; watch the log for `initialize` and `tools/list` frames.
- Ensure your server actually responds to `tools/list` (not just `initialize`).

## Reset everything

```bash
# Quit Clowd first
rm -rf ~/.clowd
```

Re-launch — a fresh settings file and empty database will be created.
