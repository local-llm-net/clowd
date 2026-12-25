# OpenCode and local tools on Windows

**Windows preview:** The client presets and Connect Tools tray shortcut are available in the development build. With v0.2.0, configure your client manually using the [API server settings](../features/coding.md).

Clowd can serve the model you have loaded to other apps on this PC. The API is off by default.

1. Load a chat model in **Models**. In **Settings → API**, keep the host at `127.0.0.1` for local use. Save any changes.
2. Right-click the tray icon and choose **Connect Tools**, or open **Coding → API Server**. Choose **Start Server**. This also starts the API on future launches.
3. Choose **Check server** to confirm Clowd responds and a chat model is loaded. This checks `/health` without sending a prompt or testing authentication.
4. Pick a client and copy its setup. The model ID `clowd` follows the loaded model. The usual base URL is `http://127.0.0.1:11435/v1`.

![API Server with the OpenCode preset selected and a copyable configuration](../assets/images/clowd-connections.png)

## OpenCode V2

Copy the OpenCode example into a new `opencode.jsonc` in your project, or merge just `providers.clowd` into the existing `providers` object. For all projects, use `~/.config/opencode/opencode.jsonc`. Preserve other providers and your default model. Save and choose **Clowd · loaded model** (`clowd/clowd`) in `/models`. Use `/reload` if needed.

Try asking for a short explanation of a pasted function. This preset supports text chat and streaming. It disables tool calling because Clowd's chat completions endpoint does not return structured tool calls. Keep prompts within the loaded model's context. Copy the example again after changing the server address, authentication or token limits.

## Other clients

- **Continue (VS Code):** append the model entry to `models` in `~/.continue/config.yaml`. Keep only one `models:` heading.
- **PowerShell:** run the copied example to send `Hello!` and display the response.
- **OpenAI-compatible:** enter the base URL, model and key in a client that sends Chat Completions requests from this PC. Cloud-hosted clients cannot reach your loopback address.

If you configured a bearer token, set `CLOWD_API_KEY` in the OpenCode server or PowerShell environment, or in Continue's local secrets. The copied examples omit the token. Without authentication, other local apps can use the API. Check the client’s own privacy settings before sharing code.

Choose **Stop Server** to disable automatic startup. If Remote access is enabled, disable it first to stop its listener. Remove the Clowd provider entry to disconnect a client.
