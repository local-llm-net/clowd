# Install

Clowd ships as a signed native installer for macOS, Windows, and Linux.

## Download

| Platform | File | Notes |
| --- | --- | --- |
| macOS 12+ | [`Clowd_<version>_universal.dmg`](https://github.com/local-llm-net/clowd/releases/latest) | Apple Silicon + Intel, notarized |
| Windows 10/11 | [`Clowd_<version>_x64-setup.msi`](https://github.com/local-llm-net/clowd/releases/latest) | x86_64, signed |
| Linux (Debian/Ubuntu) | [`Clowd_<version>_amd64.deb`](https://github.com/local-llm-net/clowd/releases/latest) | x86_64 |
| Linux (universal) | [`Clowd_<version>_amd64.AppImage`](https://github.com/local-llm-net/clowd/releases/latest) | x86_64 |

The latest release is also at [github.com/local-llm-net/clowd/releases/latest](https://github.com/local-llm-net/clowd/releases/latest).

## macOS

1. Double-click the downloaded `.dmg`.
2. Drag **Clowd** into **Applications**.
3. Eject the disk image and launch Clowd from the Applications folder.

First launch may take a few seconds while macOS verifies the notarization.

## Windows

1. Double-click the `.msi` installer.
2. Click **Install** when prompted (the installer is signed).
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

# Clone the mullama dep next to clowd
git clone https://github.com/local-llm-net/mullama.git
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
