# OpenCode and local tools on Windows

**Windows preview:** The client presets and Connect Tools tray shortcut are available in the development build. With v0.2.0, configure your client manually using the [API server settings](../features/coding.md).

Clowd can serve the model you have loaded to other apps on this PC. The API is off by default.

1. Load a chat model in **Models**. In **Settings → API**, keep the host at `127.0.0.1` for local use. Save any changes.
2. Right-click the tray icon and choose **Connect Tools**, or open **Coding → API Server**. Choose **Start Server**. This also starts the API on future launches.
3. Choose **Check server** to confirm Clowd responds and a chat model is loaded. This checks `/health` without sending a prompt or testing authentication.
4. Pick a client and copy its setup. The model ID `clowd` follows the loaded model. The usual base URL is `http://127.0.0.1:11435/v1`.

![API Server with the OpenCode preset selected and a copyable configuration](../assets/images/clowd-connections.png)

## Agent Client Protocol (ACP)

An ACP editor can launch Clowd’s adapter as a local process and exchange JSON-RPC messages over standard input and output. The adapter uses the existing API on this computer. It does not open another port.

1. Install Node.js 22 or later. Load a chat model and start the Clowd API as described above.
2. In **Connect Tools → ACP**, choose **Copy adapter source**. Save it as `clowd-acp.mjs` in a trusted folder outside your projects. The same file is available at `crates/clowd-ui/frontend/src/agents/clowd-acp.mjs` in the repository. No npm install is needed.
3. In Zed, merge the **Copy ACP setup** example into your user settings. Replace the example path with the absolute path to your saved file. Other ACP clients can run `node` with the same file as its only argument.
4. If authentication is enabled, set `CLOWD_API_KEY` in the environment inherited by the editor and restart it. Keep the token out of project settings. The adapter accepts only HTTP URLs on `127.0.0.1` or `[::1]` and defaults to the address below.

```json
{
  "agent_servers": {
    "Clowd": {
      "type": "custom",
      "command": "node",
      "args": ["C:/path/to/clowd-acp.mjs"],
      "env": { "CLOWD_API_BASE": "http://127.0.0.1:11435/v1" }
    }
  }
}
```

Start a new Clowd thread in the editor and paste a function to explain. Replies stream as text. Cancel stops the request and discards the partial turn. Each session keeps up to 16 completed turns in memory; closing it or exiting the adapter clears that history. Start a new thread after changing models or reaching the context limit.

This preview treats resource links as references only. Paste the text you want the model to see. The adapter ignores supplied MCP servers and cannot open files, run commands, edit your workspace or control the desktop.

## OpenCode V2

Copy the OpenCode example into a new `opencode.jsonc` in your project, or merge just `providers.clowd` into the existing `providers` object. For all projects, use `~/.config/opencode/opencode.jsonc`. Preserve other providers and your default model. Save and choose **Clowd · loaded model** (`clowd/clowd`) in `/models`. Use `/reload` if needed.

Try asking for a short explanation of a pasted function. This preset supports text chat and streaming. It disables tool calling because Clowd's chat completions endpoint does not return structured tool calls. Keep prompts within the loaded model's context. Copy the example again after changing the server address, authentication or token limits.

## Other clients

- **Continue (VS Code):** append the model entry to `models` in `~/.continue/config.yaml`. Keep only one `models:` heading.
- **PowerShell:** run the copied example to send `Hello!` and display the response.
- **OpenAI-compatible:** enter the base URL, model and key in a client that sends Chat Completions requests from this PC. Cloud-hosted clients cannot reach your loopback address.

If you configured a bearer token, set `CLOWD_API_KEY` in the OpenCode server or PowerShell environment, or in Continue's local secrets. The copied examples omit the token. Without authentication, other local apps can use the API. Check the client’s own privacy settings before sharing code.

Choose **Stop Server** to disable automatic startup. If Remote access is enabled, disable it first to stop its listener. Remove the Clowd provider entry to disconnect a client.
