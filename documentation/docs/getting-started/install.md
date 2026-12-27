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

For WinGet, Chocolatey and enterprise deployment status, see [Windows distribution](../guides/windows-packages.md).

1. Download the x64 `.msi` or `-setup.exe` and `SHA256SUMS.txt` from the same release. In PowerShell, run `Get-FileHash .\Clowd_<version>_x64-setup.exe` with the actual filename. Check that the SHA-256 matches the corresponding line.
2. Check **Properties → Digital Signatures** and the publisher. A matching checksum detects a changed download but does not establish the publisher's identity. Current releases are unsigned. Follow Windows security prompts and your organization's policy; if a trusted signature is required, wait for a signed release.
3. Launch Clowd from the Start menu. To update, choose **Quit Clowd** in the tray and use the same installer type as before.

### Update Clowd on Windows

1. Open **Settings → Appearance → Check for updates**. This contacts GitHub only when requested. Offline mode blocks both the check and the release link. No chat, model or account data is included in the request.
2. Compare your version with the latest stable release. **Open latest release in browser** uses the default browser. Keep the same installer type (EXE or MSI) and installation scope. If unsure, run the offline check below. On managed PCs, use your organization's software deployment process.
3. Save your work and right-click the tray icon → **Quit Clowd**. Back up your Clowd data folder to a private location while Clowd is closed. It contains chats, settings and possibly access tokens. Keep the previous trusted installer.
4. Verify the download as above. Run the matching installer in place. Leave elevation to Windows and the installer. Avoid uninstalling first. Reopen Clowd, confirm the version in Appearance, check your conversations and try a local chat.

**Local builds:** A commit on `main` does not publish a release. A local build can share a version with a published package. To identify a clean local build, set `$env:CLOWD_BUILD_REVISION = git rev-parse --short HEAD` before `cargo tauri build --bundles nsis`. The revision appears in Appearance. Use the resulting local installer to refresh a same-version EXE installation; the release checker only offers strictly newer versions.

**Recovery:** If an update fails, first check **Settings → Apps → Installed apps** for the installed version. Quit Clowd before repairing or reinstalling it. If you need an older version and Windows refuses an in-place downgrade, uninstall the application through Installed apps and reinstall the previous trusted package. Preserve the current data folder separately and restore the matching pre-update backup before opening the older build. Do not overwrite newer conversations or assume an older build can read a migrated database.

### Windows setup helper

From a source checkout, run `.\scripts\windows-setup.ps1` in 64-bit PowerShell. The default check runs offline and reports the OS, processor, WebView2, Visual C++ runtime and installed Clowd version. On Windows 10 version 2004 or newer it also checks AVX2. Follow any runtime download links it prints if needed.

- `.\scripts\windows-setup.ps1 -Action CheckForUpdates` queries GitHub for a stable release without downloading an installer. The standalone helper runs independently of the app's privacy settings. Use the default `Check` for offline operation.
- `.\scripts\windows-setup.ps1 -Action Update` selects the existing installer type, skips equal or older versions, verifies the SHA-256 checksum and requires a valid Authenticode signature. It displays the signing identity for your approval before opening the installer. Verify the publisher independently. The helper refuses to launch unsigned packages, including the current release.
- `.\scripts\windows-setup.ps1 -Action Install` uses the same safeguards for a first installation (EXE).
- `.\scripts\windows-setup.ps1 -Action Uninstall` opens **Installed apps**. Select Clowd to remove it. Disable launch at sign-in first, or remove the Clowd shortcut from `shell:startup`. Models and conversations live separately in `%USERPROFILE%\.clowd` unless you set `CLOWD_HOME`.
- Add `-WhatIf` to preview either action. Follow your organization's PowerShell script policy.

### Windows desktop controls

- **Settings → Appearance**: start at sign-in is off by default. Changing it immediately adds or removes a shortcut in your account's Startup folder. The native title bar follows the selected theme. Buttons use the Windows accent, adjusted for white text.
- **Settings → Performance** shows the automatic profile and thread counts for generating replies and processing prompts. On AC, **Performance** gives prompt processing more threads on machines with at least six physical cores, 16 GiB of RAM and 8 GiB available. **Balanced** leaves capacity for other apps. **Efficiency** reduces threads on battery, in energy saver or when memory is limited. **Under load** reduces CPU use after three consecutive five-second samples of high CPU use by other processes or low available RAM. It also requires three recovery samples. Changing threads applies to subsequent generations and preserves the conversation cache. Set a manual thread count to override Auto. Context length, model choice and GPU preference stay under your control.
- **Models** calculates the model budget from detected RAM. Clowd checks available memory again when loading a model. The CPU indicator measures the whole system and needs two samples.
- **Models** lists Windows graphics adapters. **Prefer GPU** requires a GPU-enabled runtime and takes effect when a model loads. A detected adapter alone does not enable acceleration. If GPU model loading fails, Clowd retries on CPU. Developers with the Vulkan SDK and a compatible driver can build with `cargo tauri build --features mullama/vulkan` from `crates/clowd-ui`.
- **Settings → Models** controls automatic loading of the last chat model. If the file moved, select it again in **Models**. Unload the model before moving or replacing it.
- Closing the window keeps Clowd running. Left-click the Clowd tray icon to restore the window. If the icon is hidden, expand the notification area next to the clock. Background chat replies taking at least ten seconds can trigger a Windows notification without message content.
- If Windows PowerShell or scripting is restricted, the adapter list or Startup control may be unavailable. File permission errors can also indicate Controlled folder access; use a writable data folder.

### Main window controls

Drag the blank area along the top or the Clowd logo to move the main window. Double-click either area to maximize or restore it. Drag an edge or corner to resize. Press **Win+Z** on Windows 11 for Snap layouts. The top-right buttons minimize, maximize or restore, and close to the tray. **Alt+F4** also closes to the tray.

### Windows tray menu

Right-click the Clowd icon to see the current model and whether a chat reply is in progress. The menu never shows message content.

- **Open Clowd** restores the window. **Hide Clowd** keeps the model and background tasks active.
- **New Conversation** opens a fresh chat when idle. **Stop Generating** cancels the current chat reply without opening the window.
- **Models**, **Performance** and **Settings** open the corresponding controls. Performance shows the current automatic profile or the saved manual thread count. Save or discard pending settings before opening a new chat or Models.
- **Updates** opens the update controls in Appearance. Checking GitHub requires another click.
- **Quit Clowd** exits the application and stops its local services.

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
