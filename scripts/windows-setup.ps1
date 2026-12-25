#Requires -Version 5.1
<#
.SYNOPSIS
Check Windows prerequisites offline, install/update from GitHub, or open Windows uninstall settings.
#>
[CmdletBinding(SupportsShouldProcess)]
param([ValidateSet('Check','Install','Uninstall')][string]$Action = 'Check')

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
$installed = Get-ItemProperty $locations -ErrorAction SilentlyContinue |
    Where-Object DisplayName -eq 'Clowd' | Select-Object -First 1
if ($installed) { Write-Host "Installed: Clowd $($installed.DisplayVersion)" }
if ($Action -eq 'Check') { return }
if ($installed.WindowsInstaller) { throw 'Update this MSI installation using the new MSI from https://github.com/local-llm-net/clowd/releases/latest.' }
if (!$PSCmdlet.ShouldProcess('Clowd', 'Download and run the latest Windows installer')) { return }

$base = 'https://github.com/local-llm-net/clowd/releases/download'
$release = Invoke-RestMethod 'https://api.github.com/repos/local-llm-net/clowd/releases/latest'
if ($release.tag_name -notmatch '^v(\d+\.\d+\.\d+)$') { throw 'Unexpected release version.' }
$version = $Matches[1]
if ($installed -and [version]$installed.DisplayVersion -ge [version]$version) {
    Write-Host 'Clowd is already up to date.'
    return
}
if (Get-Process clowd -ErrorAction SilentlyContinue) { throw 'Choose Quit Clowd from the tray before updating.' }
$file = "Clowd_${version}_x64-setup.exe"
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
    $process = Start-Process -FilePath $path -PassThru -Wait
    if ($process.ExitCode -ne 0) { throw "Installer exited with code $($process.ExitCode)." }
} finally {
    Remove-Item -LiteralPath $dir.FullName -Recurse -Force
}
