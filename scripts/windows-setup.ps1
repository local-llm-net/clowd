#Requires -Version 5.1
<#
.SYNOPSIS
Check Windows prerequisites offline, check GitHub on request, or open the appropriate installer or Windows Settings.
#>
[CmdletBinding(SupportsShouldProcess)]
param([ValidateSet('Check','CheckForUpdates','Install','Update','Uninstall')][string]$Action = 'Check')

$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Run this script on Windows.' }

if ($Action -eq 'Uninstall') {
    if ($PSCmdlet.ShouldProcess('Installed apps', 'Open Windows Settings')) {
        Start-Process 'ms-settings:appsfeatures'
        Write-Host 'Select Clowd > Uninstall. Your .clowd data directory is separate.'
    }
    return
}

$os = Get-CimInstance Win32_OperatingSystem
$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
if ([version]$os.Version -lt [version]'10.0' -or $cpu.Architecture -ne 9) {
    throw 'Clowd requires Windows 10 or newer on an x64 processor.'
}
Write-Host "$($os.Caption) / $($cpu.Name)"
if (-not ('Clowd.WindowsCpu' -as [type])) {
    Add-Type -Namespace Clowd -Name WindowsCpu -MemberDefinition @'
    [System.Runtime.InteropServices.DllImport("kernel32.dll")]
    public static extern bool IsProcessorFeaturePresent(uint feature);
'@
}
# PF_AVX2_INSTRUCTIONS_AVAILABLE was added in Windows 10 version 2004.
if ([int]$os.BuildNumber -lt 19041) {
    Write-Warning 'Check your processor for AVX2 support before installation.'
} elseif (![Clowd.WindowsCpu]::IsProcessorFeaturePresent(40)) {
    throw 'This Windows build does not report AVX2 support. Clowd requires AVX2.'
}

$webview = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
$roots = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients', 'HKCU:\Software\Microsoft\EdgeUpdate\Clients'
$runtime = $roots | ForEach-Object {
    Get-ItemPropertyValue -LiteralPath "$_\$webview" -Name pv -ErrorAction SilentlyContinue
} | Where-Object { $_ -and $_ -ne '0.0.0.0' } | Select-Object -First 1
if ($runtime) { Write-Host "WebView2 $runtime" }
else { Write-Warning 'Install WebView2 Evergreen: https://developer.microsoft.com/microsoft-edge/webview2/' }
$vc = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64' -ErrorAction SilentlyContinue
if ($vc.Installed) { Write-Host "Visual C++ x64 $($vc.Version)" }
else { Write-Warning 'If MSVCP140 or VCRUNTIME140 is missing, install https://aka.ms/vs/17/release/vc_redist.x64.exe' }

$locations = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*',
    'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
    'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*'
$entries = @(Get-ItemProperty $locations -ErrorAction SilentlyContinue |
    Where-Object DisplayName -eq 'Clowd')
if ($entries.Count -gt 1) { throw 'Multiple Clowd installations found. Review Installed apps before updating.' }
$installed = $entries | Select-Object -First 1
$msi = $installed.WindowsInstaller -eq 1
$format = if ($msi) { 'MSI' } else { 'EXE' }
if ($installed) { Write-Host "Installed: Clowd $($installed.DisplayVersion) ($format)" }
else { Write-Host 'Clowd is not installed.' }
if ($Action -eq 'Check') { return }
if ($Action -eq 'Update' -and !$installed) { throw 'Use -Action Install for the first installation.' }
if (!$PSCmdlet.ShouldProcess('GitHub', 'Check the latest stable Clowd release')) { return }

$base = 'https://github.com/local-llm-net/clowd/releases/download'
$release = Invoke-RestMethod 'https://api.github.com/repos/local-llm-net/clowd/releases/latest'
if ($release.tag_name -notmatch '^v(\d+\.\d+\.\d+)$') { throw 'Unexpected release version.' }
$version = $Matches[1]
$file = if ($msi) { "Clowd_${version}_x64_en-US.msi" } else { "Clowd_${version}_x64-setup.exe" }
if ($release.draft -or $release.prerelease -or $file -cnotin $release.assets.name -or 'SHA256SUMS.txt' -cnotin $release.assets.name) {
    throw 'The stable release does not include the expected installer and checksums.'
}
Write-Host "Stable release: $version ($file)"
if ($installed -and [version]$installed.DisplayVersion -ge [version]$version) {
    Write-Host 'No newer stable version. Local builds can share a version with a release.'
    return
}
Write-Host "Release notes: https://github.com/local-llm-net/clowd/releases/tag/v$version"
if ($Action -eq 'CheckForUpdates') { return }
if (Get-Process clowd -ErrorAction SilentlyContinue) { throw 'Choose Quit Clowd from the tray before updating.' }
if (!$PSCmdlet.ShouldProcess($file, 'Download and verify Windows installer')) { return }
$sums = Invoke-RestMethod "$base/v$version/SHA256SUMS.txt"
if ($sums -notmatch "(?m)^([a-fA-F0-9]{64}) +\*?$([regex]::Escape($file))\r?$") {
    throw 'No matching release checksum.'
}
$expected = $Matches[1]
$dir = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid().ToString()))
try {
    $path = Join-Path $dir.FullName $file
    Invoke-WebRequest -UseBasicParsing -Uri "$base/v$version/$file" -OutFile $path
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $expected) { throw 'Installer checksum mismatch.' }
    $signature = Get-AuthenticodeSignature -LiteralPath $path
    if ($signature.Status -ne 'Valid') {
        throw "Windows signature status: $($signature.Status). Installer was not launched. Review the release in your browser."
    }
    $publisher = $signature.SignerCertificate.Subject
    if (!$PSCmdlet.ShouldContinue("Run $file signed by $publisher? Verify the publisher before proceeding.", 'Clowd setup')) { return }
    if (Get-Process clowd -ErrorAction SilentlyContinue) { throw 'Quit Clowd before installing.' }
    if ($msi) {
        $process = Start-Process "$env:SystemRoot\System32\msiexec.exe" -ArgumentList "/i `"$path`" /norestart" -PassThru -Wait
    } else {
        $process = Start-Process -FilePath $path -PassThru -Wait
    }
    if ($process.ExitCode -eq 3010) { Write-Warning 'Restart Windows to finish installing.'; return }
    if ($process.ExitCode -ne 0) { throw "Installer exited with code $($process.ExitCode)." }
    $updated = Get-ItemProperty $locations -ErrorAction SilentlyContinue |
        Where-Object { $_.DisplayName -eq 'Clowd' -and [version]$_.DisplayVersion -ge [version]$version }
    if (!$updated) { throw 'The new version could not be confirmed. Review Installed apps.' }
    Write-Host "Windows reports Clowd $($updated.DisplayVersion) installed."
} finally {
    Remove-Item -LiteralPath $dir.FullName -Recurse -Force
}
