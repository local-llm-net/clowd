# Windows distribution

For a personal PC, [download Clowd from GitHub Releases](https://github.com/local-llm-net/clowd/releases/latest) and follow the [Windows instructions](../getting-started/install.md#windows). Keep the same installer type for upgrades. Quit Clowd from the tray first.

The v0.2.0 x64 MSI is unsigned. Its SHA-256 checksum verifies the download against the published release, but does not authenticate a Windows publisher. Follow your organization's software policy.

## Distribution channels

| Channel | Status and next step |
| --- | --- |
| WinGet | Proposed ID `LocalLLMNet.Clowd`. The v0.2.0 manifest passed local validation. Test on clean Windows machines and [submit the manifests](https://learn.microsoft.com/windows/package-manager/package/repository) to `microsoft/winget-pkgs`. |
| Chocolatey | Proposed ID `clowd`. Build and test the package, then submit it with a maintainer account for [community moderation](https://docs.chocolatey.org/en-us/community-repository/). |
| Intune and Configuration Manager | Administrators can evaluate the machine-wide MSI directly. Use the MSI product code and version for detection. Test WebView2 availability, upgrades and removal under the deployment account. |
| Scoop | A portable build still needs testing. Publish a versioned, checksummed ZIP with a shortcut and WebView2 requirements. Verify that upgrades use Scoop and leave user data intact before proposing it to [Extras](https://github.com/ScoopInstaller/Extras). |
| Microsoft Store | A separate [Partner Center submission](https://learn.microsoft.com/windows/apps/publish/) requires a publisher account. For an EXE/MSI listing, prepare signed binaries, a stable versioned installer URL, silent install instructions, screenshots and privacy disclosures. |

## Prepare a release for review

From a checkout on Windows with PowerShell and WinGet, use a new output directory for each run. Install the Chocolatey CLI first if you also want a `.nupkg`.

```powershell
$out = Join-Path $env:TEMP "clowd-packages-$([guid]::NewGuid())"
.\scripts\windows-packages.ps1 -Version 0.2.0 -OutputDirectory $out
```

The script accepts a stable GitHub release, checks the MSI against both the GitHub asset digest and `SHA256SUMS.txt`, reads installer metadata, generates `manifests` and `chocolatey` directories, and runs `winget validate`. It does not install Clowd or submit packages. A signature warning requires publisher review.

1. Verify release provenance and the expected signing identity. Review the generated package IDs and publisher, confirm the upgrade code is stable and check for conflicting listings.
2. In separate disposable Windows environments, test install, launch, upgrade from the previous MSI, and uninstall. Test with Clowd running and with WebView2 missing. Check shortcuts, tray shutdown, Installed Apps detection and preservation of a sample `.clowd` directory. Avoid mixing MSI and EXE installations.
3. Submit only the generated manifest directory to WinGet. Submit the tested `.nupkg` through Chocolatey. Keep publishing credentials outside this repository.
4. Once accepted, verify the public listings on a clean machine before adding install commands to the README. Repeat for each stable version. Keep published installer URLs immutable.
