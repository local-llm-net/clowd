# Clowd Companion (Beta)

Chat with the model running on **your own computer** from your phone. Clowd Companion
talks to the [Clowd](../README.md) desktop app or a
[mullama](https://github.com/local-llm-net/mullama) server over your local network or
[Tailscale](https://tailscale.com). The phone does no inference, and nothing goes through a
cloud service.

> **Beta.** The pairing format, storage layout and UI may still change. Please report bugs
> and ideas at <https://github.com/local-llm-net/clowd/issues>.

<p>
  <img src="docs/images/onboarding.png" width="24%" alt="Onboarding: what the app is, BETA badge, pairing options, a mullama server discovered on the network, Tailscale help">
  <img src="docs/images/servers.png" width="24%" alt="Servers: two paired mullama servers, one on the local network and one over Tailscale, both online with version and model status">
  <img src="docs/images/chat-streaming.png" width="24%" alt="A reply streaming in from qwen2.5-0.5b-instruct, with the stop button">
  <img src="docs/images/chat.png" width="24%" alt="A finished reply with a Python code block, copy button, regenerate and model label">
</p>

<sub>Real screenshots of the Linux build at phone size (412×892), paired by pasting the link
printed by `mullama serve --lan` and `mullama serve --tailscale`, chatting with
Qwen2.5-0.5B-Instruct. The tokens were throwaways and the servers are gone.</sub>

## Features

- **Pairing**: scan the QR code shown by Clowd or mullama, paste the pairing link, or enter
  the URL and token by hand. Servers on your Wi-Fi are **discovered** automatically
  (mDNS/DNS-SD `_localllm._tcp`); the token is never broadcast, so a discovered server still
  needs the code or token.
- **Multiple servers** with a live status dot, the active route (**Local network**,
  **Tailscale (encrypted)** or **Tailscale**), kind and version, and whether a model is loaded.
  Rename, re-pair or remove them.
- **Automatic routing**: every address in the pairing link is probed with `/health` in
  parallel (2.5 s timeout), earlier addresses win, the last working route is remembered, and
  routes are re-checked when the network changes, when the app resumes and when a request
  fails.
- **Chat**: streaming replies with a stop button, regenerate/retry, Markdown with code blocks
  and a copy button, a model picker fed by `/v1/models` (remembered per server), and a system
  prompt and temperature per chat (default 0.7). The full conversation is sent, oldest turns
  are trimmed when it gets very long.
- **History stays on the phone** (JSON files in the app's private storage). Clear it any time
  in Settings.
- **Private by design**: the app talks only to servers you paired. No accounts, no analytics,
  no third-party services. Tokens live in the Android Keystore / iOS Keychain
  (`flutter_secure_storage`).
- Material 3, light and dark mode following the system.

## Pair with Clowd

1. In Clowd on your computer, load a model and open **Settings → Remote access**.
2. Turn remote access on and choose **Local network**, **Tailscale**, or both.
3. In the app, tap **Scan QR code** (or **Paste pairing link**) and confirm.

See Clowd's [remote access guide](https://github.com/local-llm-net/clowd/blob/main/documentation/docs/guides/remote-access.md) for the
firewall ports, Tailscale HTTPS and troubleshooting.

## Pair with mullama

```bash
mullama serve --lan --model llama3.2:1b                # same Wi-Fi
mullama serve --tailscale --model llama3.2:1b          # anywhere on your tailnet
mullama serve --lan --tailscale --model llama3.2:1b    # both
mullama remote pair                                    # show the QR code/link again
```

The banner prints a QR code and a `localllm://pair?...` link. Scan or paste it in the app.

## Using it away from home (Tailscale)

1. Install [Tailscale](https://tailscale.com/download) on your phone and on the computer.
2. Sign in to the **same tailnet** on both.
3. Enable Tailscale mode in Clowd (or start mullama with `--tailscale`) and pair (or re-pair)
   **after** that, so the pairing link also contains the Tailscale address.
4. At home the app uses the LAN address; elsewhere it switches to Tailscale automatically. The
   Servers screen shows which route is active. Tailscale traffic is encrypted with WireGuard;
   an `https://….ts.net` address (Clowd's "Use Tailscale HTTPS" or mullama's
   `--tailscale-https`) shows as **Tailscale (encrypted)**.

## Pairing link (spec v1)

```text
localllm://pair?v=1&kind=clowd|mullama&name=<name>&token=<token>&u=<base url>&u=<base url>…
```

`u` values are in preference order: LAN `http` first, then the Tailscale MagicDNS `https`
URL, then the Tailscale IP. Base URLs have no trailing slash and no `/v1`. Links with `v`
greater than 1 are rejected with an "update the app" message. The app calls `GET /health`
(no token), `GET /v1/models` and `POST /v1/chat/completions` with `stream: true`
(`Authorization: Bearer <token>`); it also accepts non-streaming replies. HTTP 401 asks you
to re-pair, 503 means no model is loaded on the computer.

## Build and run

Requires Flutter 3.47+ (Dart 3.13).

```bash
cd mobile
flutter pub get
flutter analyze
flutter test

flutter run                       # a connected Android/iOS device or emulator
flutter build apk --release       # Android (signed with the debug key for now)
flutter build ios --release       # iOS, on macOS with Xcode (set your signing team)
flutter build linux --release     # Linux desktop, for testing (phone-sized window)
```

The Linux build needs `libgtk-3-dev` and `libsecret-1-dev`. QR scanning is phone-only; on the
desktop, paste the pairing link instead. `CLOWD_THEME=dark|light` forces a theme on the
desktop build.

Icons and the splash screen are generated from `assets/brand/` (the local-llm.net chip logo):
`dart run flutter_launcher_icons && dart run flutter_native_splash:create`.

### Layout

```text
lib/
  core/        api client, SSE parsing, route probing, storage, theme
  features/
    pairing/   pairing link parser, discovery, pairing screens and flow
    servers/   paired servers, reachability, Servers tab
    chat/      conversations, chat controller, chat UI
    onboarding/ settings/ home/
test/          unit tests (pairing, SSE, client, prober, context trimming,
               chat controller) and widget tests (onboarding, chat)
```

State is managed with Riverpod.

## Platform notes

- **Android**: permissions `INTERNET`, `ACCESS_NETWORK_STATE` (re-probe on network changes),
  `CHANGE_WIFI_MULTICAST_STATE` (mDNS) and `CAMERA` (QR scanning; the camera is optional).
  Cleartext HTTP is allowed by `res/xml/network_security_config.xml` because LAN servers are
  reached by private IP over plain HTTP, and Android cannot scope cleartext to IP ranges. The
  file explains the trade-off; user-installed CAs are not trusted.
- **iOS**: `NSLocalNetworkUsageDescription`, `NSBonjourServices` (`_localllm._tcp`),
  `NSCameraUsageDescription`, and ATS `NSAllowsLocalNetworking`. `NSAllowsArbitraryLoads` is
  deliberately **not** set: the app's HTTP goes through `dart:io` sockets, which App Transport
  Security does not govern, and the Tailscale MagicDNS route is HTTPS anyway. If the client is
  ever moved to `NSURLSession` (e.g. `cupertino_http`), plain-HTTP Tailscale IPs (`100.x`)
  would need an ATS exception. iOS asks for Local Network permission the first time the app
  looks for servers. Discovery uses the system Bonjour API (no multicast entitlement needed).
- Bundle id / application id: `net.localllm.companion`.

## Known limitations

- Beta: no message editing, attachments, images or voice yet.
- Only chat completions are used; reasoning/"thinking" output that servers send outside
  `content` is not shown.
- History is per device and not synced or encrypted at rest beyond the OS app sandbox.
- The Android release build is signed with the debug key; there is no store listing yet.
- The iOS project is configured but has not been built in CI (it needs macOS/Xcode).
- The Linux build is for testing; on a desktop without a Secret Service (e.g. a headless
  session) tokens fall back to a `0600` file in the app's data directory.
- Discovery on Android relies on the system NSD service; some routers and guest networks block
  mDNS, and networks with client isolation block the connection itself (use Tailscale there).
