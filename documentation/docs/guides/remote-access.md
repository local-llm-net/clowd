# Remote access & mobile companion (beta)

!!! warning "Beta"
    Remote access is new. It is off by default, and nothing listens beyond `127.0.0.1` until you turn it on.
    Local-network traffic is not encrypted (HTTP). Use Tailscale for encrypted access, and only enable on networks you trust.

Remote access lets [Clowd Mobile](https://github.com/local-llm-net/clowd-mobile) chat with the model running on your computer over your local network or [Tailscale](https://tailscale.com). The phone sends requests to Clowd's [OpenAI-compatible API](../reference/api.md) and streams replies.

### Windows companion preview

Use the chat model picker to request a switch for all clients. The desktop asks before loading another installed model. This leaves the next-start preference unchanged. Select `clowd` to follow the current desktop model.

Tap the monitor icon to request document excerpts, inspect tools, search the MCP Registry, read a public page, open a Windows app or send a single image. Approve each request on the PC. For images (JPEG, PNG or WebP up to 4 MiB), first load a vision model and choose its matching projector on the PC when prompted. Review results before inserting them into your draft. Registry and web access respect offline mode.

`POST /v1/companion` uses the same bearer token as chat. Anyone holding that token can request approval. Decline unexpected prompts and rotate the token if necessary. Use Tailscale for sensitive images and documents.

**Run a connected tool** takes a registered tool name and JSON arguments, for example `calculator` and `{"expression":"2+2"}`. Only the calculator is available offline. Built-in file access and raw URL fetching are excluded. Connected MCP plugins can have their own file or network access. Review the exact arguments and any side effects before approving. Install and configure plugins on the PC.

![Settings → Remote access with the pairing QR code, the pairing link, the list of addresses, Local network and Tailscale modes, and the access token (addresses, link and QR blurred)](../assets/images/clowd-remote-access.png)

*Addresses, pairing link and QR code are blurred in this screenshot.*

## How it works

1. **Settings → Remote access** turns on the API server and makes it reachable from other devices.
2. Clowd shows a **QR code**. It encodes a pairing link with this computer's name, an access token, and every address it can be reached at.
3. The app scans the code (or you paste the link), tries the addresses in order and remembers the first that answers.
4. Every request from the app carries the token (`Authorization: Bearer …`). Requests without it get `401`.

On the local network Clowd also announces itself over mDNS (Bonjour), so the app can list it before you scan anything; you still need the QR code or link for the token.

## Turn it on

1. Load a model (any model works; a small one such as Qwen3.5 2B keeps answers quick).
2. Open **Settings → Remote access** and switch **Remote access** on.
3. Choose the modes you want: **Local network**, **Tailscale**, or both.
4. In the companion app: **Pair with your computer → Scan QR code** (or **Servers → Pair server** to add another), and point the camera at the code. **Paste pairing link** works too.

Changes on this page apply immediately; there is no Save button. Turning remote access on generates an access token if you don't have one yet (the same token as **Settings → API**).

## Local network

With **Local network** on, Clowd listens on all network interfaces (`0.0.0.0:11435`; localhost keeps working) and advertises the service `_localllm._tcp` over mDNS.

- Your phone must be on the **same network** (same Wi-Fi, not a guest network).
- The settings page lists the LAN addresses it found, for example `192.168.1.20 (wlan0)`. Docker, VM, VPN and Tailscale interfaces are skipped because a phone cannot reach them.
- The pairing link lists LAN addresses first, since they are the fastest when you are at home.

Traffic on the local network is **plain HTTP**: anyone on the same network who can capture traffic can read your prompts, the answers and the token. Use it on networks you trust (your home Wi-Fi), not on café, hotel or conference Wi-Fi. Use Tailscale there.

## Tailscale

[Tailscale](https://tailscale.com) connects your devices in a private network (a *tailnet*) with WireGuard encryption, wherever they are.

1. Install Tailscale on the computer and on the phone, and sign in to the **same tailnet** on both.
2. In **Settings → Remote access**, tick **Tailscale**. Clowd shows the detected state, for example *Connected as laptop.tail1234.ts.net (100.101.102.103)*. It reads `tailscale status --json`; if the CLI is not installed it falls back to a Tailscale address found on a network interface.
3. Scan the QR code. The link includes `http://100.x.y.z:11435` after any LAN addresses.

If only **Tailscale** is on (Local network off), Clowd listens on `127.0.0.1` and on its Tailscale address only, so devices on your LAN cannot reach it. If Tailscale connects after Clowd started, the settings page notices and restarts the server on the new address.

### MagicDNS and HTTPS (optional)

Traffic over Tailscale is already encrypted end to end. If you also want a regular `https://` address with a valid certificate (`https://laptop.tail1234.ts.net`), Clowd can set up [`tailscale serve`](https://tailscale.com/kb/1312/serve) for you:

1. In the [Tailscale admin console](https://login.tailscale.com/admin/dns), enable **MagicDNS** and **HTTPS Certificates** (DNS page).
2. In Clowd, click **Use Tailscale HTTPS (tailscale serve)**.

Clowd then runs:

```bash
tailscale serve --bg --https=443 http://127.0.0.1:11435
```

and adds the `https://` address to the pairing link, before the Tailscale IP address. Re-scan the QR code to pick it up.

What Clowd does and does not do with `tailscale serve`:

- It first reads `tailscale serve status --json`. If HTTPS port 443 is already used by anything else, it changes nothing and shows the conflict.
- **Stop** removes only Clowd's mapping (`tailscale serve --https=443 off`). It never runs `tailscale serve reset`, so your other serve mappings are untouched.
- It **never uses Funnel**: the address is reachable only from devices in your tailnet, not from the internet.
- The mapping is persistent (`--bg`), like any `tailscale serve --bg`. Clowd removes it when you turn off remote access or Tailscale mode, and restores it when you turn them back on.
- On Linux, changing serve settings requires being a Tailscale *operator*. If Clowd reports "not allowed", run `sudo tailscale set --operator=$USER` once.
- If HTTPS is not enabled for your tailnet, Clowd shows a message with the link to enable it.

## What is listening where

| Remote access | Clowd listens on | Pairing link addresses |
| --- | --- | --- |
| Off (default) | Settings → API host (`127.0.0.1:11435`) | none |
| Local network | `0.0.0.0:11435` | LAN IPs, then Tailscale (if ticked) |
| Tailscale only | `127.0.0.1:11435` and `100.x.y.z:11435` | `https://…ts.net` (if serving), then `http://100.x.y.z:11435` |
| Tailscale HTTPS | `tailscale serve` on 443 → `127.0.0.1:11435` | `https://…ts.net` |

## The access token

- 32 random bytes from the operating system's secure random generator, base64url-encoded (43 characters).
- Compared in constant time on every request. `GET /health` is the only unauthenticated endpoint the app uses, and it returns only `status`, `kind`, `version` and whether a model is loaded.
- **Regenerate** (Settings → Remote access → Access token) restarts the server with a new token: every paired phone and API client must pair again. Do this if a phone is lost or the link was shared by mistake.
- The token is in the QR code and the pairing link: treat both like a password. It is never put in the mDNS announcement.

## Security notes

- Remote access is off by default. Clowd refuses to listen on anything other than loopback without a token.
- CORS stays restricted to localhost origins. The companion app is a native app and does not need CORS; websites you visit still cannot call your local model through the browser.
- Anyone with the token and a route to your computer can use your model (and see its answers), but cannot read your conversations, documents or files: the API only runs completions and embeddings and lists models.
- Prefer Tailscale over the local network on shared networks. Turn remote access off when you don't need it.

## Pairing link format

The QR code encodes the shared pairing link (version 1), which the companion app and [mullama](https://github.com/local-llm-net/mullama) also understand:

```text
localllm://pair?v=1&kind=clowd&name=<computer name>&token=<token>&u=<base URL>&u=<base URL>…
```

Every value is URL-encoded. There is one `u` per base URL, in order of preference (LAN, then Tailscale HTTPS, then Tailscale IP), with no trailing slash and no `/v1`. The app uses `GET /health`, `GET /v1/models` and `POST /v1/chat/completions` (streaming and non-streaming).

mDNS: service type `_localllm._tcp`, instance name = computer name, TXT records `v=1`, `kind=clowd`, `name=<computer name>`, `tls=0`.

## Troubleshooting

### The phone can't connect over the local network

- **Same network?** The phone must be on the same Wi-Fi as the computer. Guest networks and many office, campus and hotel networks enable **client (AP) isolation**, which blocks devices from talking to each other. Use Tailscale there.
- **Firewall.** Allow incoming TCP **11435** (or your API port), and UDP **5353** for mDNS discovery:
    - Ubuntu/Pop!_OS (ufw): `sudo ufw allow 11435/tcp` and `sudo ufw allow 5353/udp`
    - Fedora (firewalld): `sudo firewall-cmd --add-port=11435/tcp --add-service=mdns --permanent && sudo firewall-cmd --reload`
    - macOS: System Settings → Network → Firewall → Options → allow incoming connections for Clowd.
    - Windows: accept the firewall prompt for Clowd on **Private** networks, and make sure your Wi-Fi is set to *Private*, not *Public*.
- **Test from another device:** `curl http://<computer-ip>:11435/health` should print `{"status":"ok","kind":"clowd",…}`.
- **Address changed.** If your router gave the computer a new IP, the settings page shows the new one; scan the QR code again (or let the app rediscover it over mDNS).

### iOS: the app finds nothing / can't connect on Wi-Fi

iOS asks for **Local Network** permission the first time the app looks for computers. If you declined, enable it in **Settings → Privacy & Security → Local Network → Local LLM**. Without it, LAN addresses and mDNS discovery fail silently; Tailscale addresses still work.

### Android: can't connect on Wi-Fi

- Make sure the phone is on the same Wi-Fi network (not mobile data, not a guest SSID) and that the router has no "AP isolation" / "client isolation" setting enabled.
- Some phones switch to mobile data when Wi-Fi "has no internet". Turn mobile data off briefly to test.
- Private DNS and VPN apps other than Tailscale can block local addresses; pause them to test.

### The computer isn't discovered, but the QR code works

mDNS uses multicast, which some routers and mesh systems filter. Pairing with the QR code or link works without discovery. On Linux, `avahi-browse -rt _localllm._tcp` shows whether the announcement is visible on the network.

### Tailscale address doesn't answer

- Both devices must be signed in to the same tailnet and online (`tailscale status`).
- Check that [ACLs](https://tailscale.com/kb/1018/acls) allow the phone to reach the computer on port 11435 (or 443 for HTTPS).
- `curl http://100.x.y.z:11435/health` from another tailnet device should answer.

### "HTTPS is not enabled for your tailnet"

Enable **MagicDNS** and **HTTPS Certificates** in the admin console's DNS page, then click **Use Tailscale HTTPS** again. The first request to the `https://` address can take a few seconds while Tailscale gets the certificate.

### "HTTPS port 443 is already served"

Another `tailscale serve` mapping uses port 443 on this computer. Clowd doesn't replace it. Remove that mapping yourself if you no longer need it (`tailscale serve status` shows it), or keep using the Tailscale IP address, which is just as encrypted.

### The app says "unauthorized" (401)

The token changed (regenerated, or settings reset). Scan the QR code again.
