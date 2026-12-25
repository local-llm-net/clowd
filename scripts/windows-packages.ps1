# Prepare release candidates only. Never install or publish from this script.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
    [Parameter(Mandatory)][string]$OutputDirectory
)
$ErrorActionPreference = 'Stop'
$repo = 'https://github.com/local-llm-net/clowd'
$file = "Clowd_${Version}_x64_en-US.msi"
$base = "$repo/releases/download/v$Version"
$release = Invoke-RestMethod "https://api.github.com/repos/local-llm-net/clowd/releases/tags/v$Version"
$asset = @($release.assets | Where-Object name -CEQ $file)
if ($release.draft -or $release.prerelease -or $asset.Count -ne 1 -or
    $asset[0].browser_download_url -cne "$base/$file") { throw 'Expected one stable x64 MSI.' }
$sums = Invoke-RestMethod "$base/SHA256SUMS.txt"
$entries = @($sums -split '\r?\n' | Where-Object { $_ -cmatch "^[a-fA-F0-9]{64} [ *]$([regex]::Escape($file))$" })
if ($entries.Count -ne 1) { throw 'Expected one MSI checksum.' }
$hash = $entries[0].Substring(0,64).ToUpperInvariant()
if ($asset[0].digest -ne "sha256:$hash") { throw 'GitHub digest mismatch.' }
$out = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$msi = Join-Path $out $file
Invoke-WebRequest -UseBasicParsing "$base/$file" -OutFile $msi
if ((Get-FileHash $msi).Hash -ne $hash) { throw 'MSI checksum mismatch.' }
$signature = (Get-AuthenticodeSignature $msi).Status
if ($signature -ne 'Valid') { Write-Warning "MSI signature: $signature. Hold publication pending publisher review." }
$installer = New-Object -ComObject WindowsInstaller.Installer
$db = $installer.OpenDatabase($msi,0)
$view = $db.OpenView('SELECT `Property`, `Value` FROM `Property`')
$view.Execute()
$props = @{}
while ($row = $view.Fetch()) { $props[$row.StringData(1)] = $row.StringData(2) }
$view.Close()
if ($props.ProductName -cne 'Clowd' -or $props.Manufacturer -cne 'Clowd Contributors' -or
    $props.ProductVersion -cne $Version -or $props.ALLUSERS -ne '1') { throw 'Review changed MSI metadata.' }
$code = ([guid]::Parse($props.ProductCode)).ToString('B').ToUpperInvariant()
$upgrade = ([guid]::Parse($props.UpgradeCode)).ToString('B').ToUpperInvariant()
$id = 'LocalLLMNet.Clowd'
$dir = (New-Item -ItemType Directory "$out\manifests\l\LocalLLMNet\Clowd\$Version").FullName
@"
# yaml-language-server: `$schema=https://aka.ms/winget-manifest.version.1.9.0.schema.json
PackageIdentifier: $id
PackageVersion: $Version
DefaultLocale: en-US
ManifestType: version
ManifestVersion: 1.9.0
"@ | Set-Content "$dir\$id.yaml" -Encoding ascii
@"
# yaml-language-server: `$schema=https://aka.ms/winget-manifest.defaultLocale.1.9.0.schema.json
PackageIdentifier: $id
PackageVersion: $Version
PackageLocale: en-US
Publisher: Clowd Contributors
PublisherUrl: https://github.com/local-llm-net
PublisherSupportUrl: $repo/issues
PackageName: Clowd
PackageUrl: $repo
License: MIT
LicenseUrl: $repo/blob/v$Version/LICENSE
ShortDescription: Run small language models locally for chat, document search and editor integration.
Moniker: clowd
Tags:
- ai
- llm
- local
ReleaseNotesUrl: $repo/releases/tag/v$Version
ManifestType: defaultLocale
ManifestVersion: 1.9.0
"@ | Set-Content "$dir\$id.locale.en-US.yaml" -Encoding ascii
@"
# yaml-language-server: `$schema=https://aka.ms/winget-manifest.installer.1.9.0.schema.json
PackageIdentifier: $id
PackageVersion: $Version
InstallerType: wix
Scope: machine
UpgradeBehavior: install
Installers:
- Architecture: x64
  InstallerUrl: $base/$file
  InstallerSha256: $hash
  ProductCode: '$code'
  AppsAndFeaturesEntries:
  - DisplayName: Clowd
    Publisher: Clowd Contributors
    ProductCode: '$code'
    UpgradeCode: '$upgrade'
ManifestType: installer
ManifestVersion: 1.9.0
"@ | Set-Content "$dir\$id.installer.yaml" -Encoding ascii
$choco = "$out\chocolatey"
New-Item -ItemType Directory "$choco\tools" | Out-Null
@"
<package>
  <metadata>
    <id>clowd</id>
    <version>$Version</version>
    <title>Clowd</title>
    <authors>Clowd Contributors</authors>
    <projectUrl>$repo</projectUrl>
    <licenseUrl>$repo/blob/v$Version/LICENSE</licenseUrl>
    <requireLicenseAcceptance>false</requireLicenseAcceptance>
    <tags>ai llm local desktop x64</tags>
    <description>Run small language models locally for chat, document search and editor integration. Requires 64-bit Windows and WebView2.</description>
    <releaseNotes>$repo/releases/tag/v$Version</releaseNotes>
  </metadata>
  <files><file src="tools\**" target="tools" /></files>
</package>
"@ | Set-Content "$choco\clowd.nuspec" -Encoding ascii
@"
`$ErrorActionPreference = 'Stop'
if (!(Get-OSArchitectureWidth -Compare 64)) { throw 'Clowd requires 64-bit Windows.' }
Install-ChocolateyPackage -PackageName 'clowd' -FileType 'msi' -SilentArgs '/qn /norestart' ``
    -Url64bit '$base/$file' -Checksum64 '$hash' -ChecksumType64 'sha256' -ValidExitCodes @(0,3010)
"@ | Set-Content "$choco\tools\chocolateyinstall.ps1" -Encoding ascii
@"
`$ErrorActionPreference = 'Stop'
Uninstall-ChocolateyPackage -PackageName 'clowd' -FileType 'msi' -SilentArgs '$code /qn /norestart' -ValidExitCodes @(0,1605,3010)
"@ | Set-Content "$choco\tools\chocolateyuninstall.ps1" -Encoding ascii
winget validate --manifest $dir
if ($LASTEXITCODE) { throw 'WinGet validation failed.' }
if (Get-Command choco -ErrorAction SilentlyContinue) {
    choco pack "$choco\clowd.nuspec" --outputdirectory $out
    if ($LASTEXITCODE) { throw 'Chocolatey pack failed.' }
} else { Write-Warning 'Chocolatey CLI missing; package source only.' }
