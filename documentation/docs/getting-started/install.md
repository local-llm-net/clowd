# Install

Clowd ships as a native installer for macOS, Windows, and Linux. The installers are not code-signed yet; see the first-launch notes below.

## Download

| Platform | File | Notes |
| --- | --- | --- |
| macOS 10.15+ (Apple Silicon) | [`Clowd_<version>_aarch64.dmg`](https://github.com/local-llm-net/clowd/releases/latest) | not notarized |
| macOS 10.15+ (Intel) | [`Clowd_<version>_x64.dmg`](https://github.com/local-llm-net/clowd/releases/latest) | not notarized |
| Windows 10/11 | [`Clowd_<version>_x64_en-US.msi`](https://github.com/local-llm-net/clowd/releases/latest) or `Clowd_<version>_x64-setup.exe` | x86_64, unsigned |
| Linux (Debian/Ubuntu) | [`Clowd_<version>_amd64.deb`](https://github.com/local-llm-net/clowd/releases/latest) | x86_64 |
| Linux (universal) | [`Clowd_<version>_amd64.AppImage`](https://github.com/local-llm-net/clowd/releases/latest) | x86_64 |

The latest release is also at [github.com/local-llm-net/clowd/releases/latest](https://github.com/local-llm-net/clowd/releases/latest).

### Verify the download

Each release has a `SHA256SUMS.txt` and a SLSA build-provenance attestation:

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing
gh attestation verify Clowd_<version>_amd64.deb -R local-llm-net/clowd
```

## macOS

1. Double-click the downloaded `.dmg`.
2. Drag **Clowd** into **Applications**.
3. Eject the disk image and launch Clowd from the Applications folder.

The app is not notarized yet, so Gatekeeper blocks the first launch ("Clowd can't be opened" or "is damaged"). Right-click Clowd in Applications → **Open** → **Open**, or run `xattr -dr com.apple.quarantine /Applications/Clowd.app`. You only need to do this once.

## Windows

1. Double-click the `.msi` installer.
2. The installer is not signed yet, so SmartScreen shows "Windows protected your PC": click **More info** → **Run anyway**, then **Install**.
3. Launch Clowd from the Start menu.

## Linux

### `.deb` (Ubuntu/Debian)

```bash
sudo apt install ./Clowd_*.deb
```

### `.AppImage` (any distro)

```bash
chmod +x Clowd_*.AppImage
./Clowd_*.AppImage
```

To run AppImages with `appimagelauncher`, install [appimagelauncher](https://github.com/TheAssassin/AppImageLauncher) first.

## Build from source

You need **Rust 1.78+**, **Node 20+**, and (on Linux) the WebKit GTK system libs.

```bash
# Linux deps
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev

# mullama is a pinned git dependency; cargo fetches it
git clone https://github.com/local-llm-net/clowd.git
cd clowd

# Frontend deps
(cd crates/clowd-ui/frontend && npm ci)

# Dev loop
cargo tauri dev -p clowd-ui
```

To produce a distributable bundle:

```bash
cargo tauri build -p clowd-ui
# Artifacts land under target/release/bundle/

# On Linux, include the bundle config so the .deb/AppImage ship the
# llama.cpp/ggml shared libraries (needs a release build of them first):
cargo tauri build -p clowd-ui --config crates/clowd-ui/tauri.bundle-linux.conf.json
```

## What gets installed

- Application binary: standard OS app location.
- Models & data: `~/.clowd/` (macOS/Linux) or `%USERPROFILE%\.clowd\` (Windows).
- Settings file: `~/.clowd/settings.json` — see [file locations](../reference/file-locations.md).

## Uninstalling

- **macOS**: drag `Clowd.app` to Trash, optionally `rm -rf ~/.clowd`.
- **Windows**: Settings → Apps → Clowd → Uninstall.
- **Linux**: `sudo apt remove clowd`, or delete the AppImage.
