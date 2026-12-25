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

1. Download the x64 `.msi` or `-setup.exe` and `SHA256SUMS.txt` from the same release. In PowerShell, run `Get-FileHash .\Clowd_<version>_x64-setup.exe` with the actual filename. Check that the SHA-256 matches the corresponding line.
2. Double-click the verified installer. Windows may warn that the installer is unsigned. Only proceed if you trust the source.
3. Launch Clowd from the Start menu. To update, choose **Quit Clowd** in the tray and use the same installer type as before.

### Windows setup helper

From a source checkout, run `.\scripts\windows-setup.ps1` in 64-bit PowerShell. The default check runs offline and reports the OS, processor, WebView2, Visual C++ runtime and installed Clowd version. On Windows 10 version 2004 or newer it also checks AVX2. Follow any runtime download links it prints if needed.

- `.\scripts\windows-setup.ps1 -Action Install` checks GitHub for the latest stable release, verifies its EXE against the release checksum and opens the installer for a new installation or upgrade. It does not build the checkout. MSI users should update using the MSI.
- `.\scripts\windows-setup.ps1 -Action Uninstall` opens **Installed apps**. Select Clowd to remove it. Disable launch at sign-in first, or remove the Clowd shortcut from `shell:startup`. Models and conversations live separately in `%USERPROFILE%\.clowd` unless you set `CLOWD_HOME`.
- Add `-WhatIf` to preview either action. Follow your organization's PowerShell script policy.

### Windows desktop controls

- **Settings → Appearance**: start at sign-in is off by default. Changing it immediately adds or removes a shortcut in your account's Startup folder. The native title bar follows the selected theme. Buttons use the Windows accent, adjusted for white text.
- **Settings → Performance**: Auto leaves one physical core available on AC and uses half the physical cores on battery or in energy saver, with at least one thread. Power changes are checked every ten seconds and apply to subsequent generations. Set a thread count to override Auto. The CPU indicator measures the whole system and needs two samples.
- **Models** lists Windows graphics adapters. **Prefer GPU** requires a GPU-enabled runtime and takes effect when a model loads. A detected adapter alone does not enable acceleration. If GPU model loading fails, Clowd retries on CPU. Developers with the Vulkan SDK and a compatible driver can build with `cargo tauri build --features mullama/vulkan` from `crates/clowd-ui`.
- **Settings → Models** controls automatic loading of the last chat model. If the file moved, select it again in **Models**. Unload the model before moving or replacing it.
- Closing the window keeps Clowd running. Left-click the tray icon to restore the window or right-click for **New Conversation** and **Quit Clowd**. Background chat replies taking at least ten seconds can trigger a Windows notification without message content.
- If Windows PowerShell or scripting is restricted, the adapter list or Startup control may be unavailable. File permission errors can also indicate Controlled folder access; use a writable data folder.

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
