# Writing a custom MCP server

Clowd is an [MCP](https://modelcontextprotocol.io) client. Any executable that speaks the MCP stdio JSON-RPC protocol works.

## Find plugins on Windows

In the Windows preview, go to **Settings → Tools → Browse MCP plugins**. Search sends your keywords to the public MCP Registry when online. Clowd shows up to 20 current stdio listings from the first 50 results. The registry provides descriptions and package identifiers. A listing does not guarantee that a program is trustworthy.

Install the tool separately after checking its source and publisher. **Connect installed app…** opens a Windows picker for an executable and prepares a disabled entry. Review its path and add the arguments its publisher documents. For tools that require an interpreter, use **Add** to configure the executable and arguments manually.

**Test** runs the selected program immediately, even for a disabled entry. Enable only trusted programs, save the entry and save your settings. Choose **Apply changes (reload)** to reconnect your tools. These programs run with your account permissions and may use the network or access files independently of Clowd.

## The basics

MCP servers communicate with the client over their **stdin/stdout** as line-delimited JSON-RPC 2.0. Clowd:

1. Spawns the server process with your configured command/args.
2. Sends `initialize` offering protocol version `2025-06-18`. Your server may answer with `2025-06-18`, `2025-03-26` or `2024-11-05`; if it returns `instructions`, the model sees them alongside your tools.
3. Sends a `notifications/initialized` heartbeat.
4. Calls `tools/list` to discover capabilities.
5. Calls `tools/call` whenever the model invokes one of your tools.

## A minimal Python server

```python title="weather_server.py"
import json
import sys

def reply(id, result=None, error=None):
    msg = {"jsonrpc": "2.0", "id": id}
    if error is not None:
        msg["error"] = {"code": -32000, "message": error}
    else:
        msg["result"] = result
    sys.stdout.write(json.dumps(msg) + "\n")
    sys.stdout.flush()

for line in sys.stdin:
    req = json.loads(line)
    method = req.get("method")
    rid = req.get("id")

    if method == "initialize":
        reply(rid, {
            "protocolVersion": "2024-11-05",
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "weather", "version": "0.1"}
        })

    elif method == "tools/list":
        reply(rid, {
            "tools": [{
                "name": "get_weather",
                "description": "Get current weather for a city.",
                "inputSchema": {
                    "type": "object",
                    "properties": {"city": {"type": "string"}},
                    "required": ["city"]
                }
            }]
        })

    elif method == "tools/call":
        args = req["params"]["arguments"]
        city = args.get("city", "unknown")
        reply(rid, {
            "content": [{"type": "text", "text": f"Sunny in {city}, 22°C."}]
        })
```

## Register it in Clowd

**Settings → Tools → MCP servers → Add:**

| Field | Value |
| --- | --- |
| Name | `weather` |
| Command | `python3` |
| Args | `/path/to/weather_server.py` |

Save. The status flips to ✅ Connected. Your `get_weather` tool is now in the catalog.

## Test it

In the Chat: *"What's the weather in Tokyo?"* — the model should call `get_weather`. Watch Clowd's logs (`RUST_LOG=clowd=debug`) for the JSON-RPC frames.

## Existing servers

The MCP community maintains many ready-to-use servers. Try:

- `@modelcontextprotocol/server-filesystem` — read/write files
- `@modelcontextprotocol/server-github` — interact with GitHub
- `@modelcontextprotocol/server-postgres` — query Postgres
- `@modelcontextprotocol/server-puppeteer` — browser automation

```text title="example for filesystem MCP"
Command: npx
Args:    -y @modelcontextprotocol/server-filesystem /Users/you/Documents
```

## Debugging

- Run the server standalone first: `echo '{"jsonrpc":"2.0","id":1,"method":"initialize"}' | python3 weather_server.py`
- Set `RUST_LOG=clowd_tools=debug` to see every JSON-RPC frame Clowd sends and receives.
- Server `stderr` is forwarded to Clowd's log.
