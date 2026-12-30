# Normal-mode installer integration test. Only run on a fresh disposable GitHub-hosted Windows VM.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$PackageDirectory)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'This integration test requires a fresh GitHub-hosted Windows runner.'
}
$package = (Resolve-Path -LiteralPath $PackageDirectory).Path
$setup = @(Get-ChildItem -LiteralPath $package -Filter '*-setup.exe' -File)
if ($setup.Count -ne 1) { throw 'Expected one installer.' }
foreach ($line in Get-Content -LiteralPath (Join-Path $package 'SHA256SUMS.txt')) {
    $digest, $name = $line -split '  ', 2
    if ((Get-FileHash -LiteralPath (Join-Path $package $name)).Hash -ne $digest) {
        throw "Package digest mismatch: $name"
    }
}

$installed = [IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA 'Programs/MeetingCopilotNativePreview'))
$bin = Join-Path $installed 'MeetingCopilot.exe'
$icon = Join-Path $installed 'MeetingCopilot.ico'
$logoHash = (Get-FileHash -LiteralPath (Join-Path $PSScriptRoot '../build/icon.ico')).Hash
$uninstaller = Join-Path $installed 'Uninstall.exe'
$desktop = [Environment]::GetFolderPath('DesktopDirectory')
$programs = [Environment]::GetFolderPath('Programs')
$link = Join-Path $desktop 'MeetingCopilot Native.lnk'
$startLink = Join-Path $programs 'MeetingCopilot Native.lnk'
$legacyStart = Join-Path $programs 'MeetingCopilot Native Preview.lnk'
$legacyDesktop = Join-Path $desktop 'MeetingCopilot.lnk'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\MeetingCopilotNativePreview'
if (-not (Test-Path -LiteralPath $desktop -PathType Container) -or
    -not (Test-Path -LiteralPath $programs -PathType Container)) {
    throw 'Current-user shell folders are unavailable.'
}
foreach ($path in @($installed, $link, $startLink, $legacyStart, $legacyDesktop, $key)) {
    if (Test-Path -LiteralPath $path) { throw "Expected a clean runner: $path" }
}

$shell = New-Object -ComObject WScript.Shell
function Assert-Shortcut([string]$path) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Missing shortcut: $path" }
    $shortcut = $shell.CreateShortcut($path)
    if ($shortcut.TargetPath -ne $bin -or $shortcut.WorkingDirectory -ne $installed -or $shortcut.Arguments) {
        throw "Incorrect shortcut target or working directory: $path"
    }
    if ($shortcut.IconLocation -ne "$icon,0" -or (Get-FileHash -LiteralPath $icon).Hash -ne $logoHash) {
        throw "Missing or incorrect shortcut logo: $path"
    }
    if ((Get-ItemPropertyValue -LiteralPath $key -Name DisplayIcon) -ne $icon) {
        throw 'Incorrect logo for the installed app.'
    }
}
function Invoke-Setup([string]$exe, [string]$label) {
    $p = Start-Process -FilePath $exe -ArgumentList '/S' -PassThru -Wait
    if ($p.ExitCode -ne 0) { throw "$label failed: $($p.ExitCode)" }
}

$oldShortcut = $shell.CreateShortcut($legacyDesktop)
$oldShortcut.TargetPath = Join-Path $env:SystemRoot 'System32/notepad.exe'
$oldShortcut.Save()
$legacyHash = (Get-FileHash -LiteralPath $legacyDesktop).Hash
$sentinel = Join-Path $installed 'user-note.txt'
Invoke-Setup $setup[0].FullName 'Install'
if (-not (Test-Path -LiteralPath $bin -PathType Leaf) -or -not (Test-Path -LiteralPath $key)) {
    throw 'Normal installation did not create the expected files/registry key.'
}
Assert-Shortcut $link
Assert-Shortcut $startLink
Write-Output 'Install: both shortcuts target the installed executable and use the project logo.'

# Reinstall the same version after the user removes the desktop entry.
Remove-Item -LiteralPath $link
Remove-Item -LiteralPath $icon
$oldStart = $shell.CreateShortcut($startLink)
$oldStart.IconLocation = "$bin,0"
$oldStart.Save()
Set-Content -LiteralPath $sentinel -Value 'kept'
Invoke-Setup $setup[0].FullName 'Reinstall'
Assert-Shortcut $link
Assert-Shortcut $startLink
if ((Get-Content -LiteralPath $sentinel) -ne 'kept') { throw 'Reinstall lost an unrelated file.' }
Write-Output 'Reinstall: missing desktop link and logo restored, Start menu icon repaired, unrelated file retained.'

# Exercise the installed native binary itself with only a fictional meeting.
# Preserve launch stderr; if it fails, try the checksum-pinned public stable
# portable on the same runner to distinguish a runner graphics limitation.
$frames = Join-Path $env:RUNNER_TEMP 'mc-feature-frames'
$null = New-Item -ItemType Directory -Path $frames
function Invoke-Demo([string]$exe, [string]$dir, [string]$label) {
    $null = New-Item -ItemType Directory -Path $dir -Force
    $stdout = Join-Path $frames "$label-stdout.log"
    $stderr = Join-Path $frames "$label-stderr.log"
    $demo = Start-Process -FilePath $exe -WorkingDirectory (Split-Path -Parent $exe) -ArgumentList ('--demo --record "' + $dir + '"') -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    if (-not $demo.WaitForExit(120000)) {
        $demo.Kill()
        $demo.WaitForExit()
        throw "$label demo timed out."
    }
    Write-Host "$label demo exit code: $($demo.ExitCode)"
    foreach ($log in @($stdout, $stderr)) {
        if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log | Write-Host }
    }
    return $demo.ExitCode
}
$demoError = $null
try {
    $exit = Invoke-Demo $bin $frames 'candidate'
    if ($exit -ne 0) { throw "Installed demo failed: $exit" }
    foreach ($index in 0..51) {
        $frame = Join-Path $frames ('{0:00}.png' -f $index)
        $bytes = [IO.File]::ReadAllBytes($frame)
        if ($bytes.Length -lt 24 -or [Convert]::ToHexString($bytes[0..7]) -ne '89504E470D0A1A0A') {
            throw "Invalid installed demo frame $index"
        }
    }
    if ((Get-FileHash (Join-Path $frames '49.png')).Hash -eq (Get-FileHash (Join-Path $frames '50.png')).Hash) {
        throw 'Support dialog transition not rendered.'
    }
    Write-Output 'Installed executable rendered 52 fictional demo frames.'
} catch {
    $demoError = $_.Exception.Message
    Write-Warning $demoError
    try {
        $baselineZip = Join-Path $env:RUNNER_TEMP 'mc-public-stable.zip'
        $baselineDir = Join-Path $env:RUNNER_TEMP 'mc-public-stable'
        $baselineFrames = Join-Path $frames 'baseline'
        Invoke-WebRequest -Uri 'https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0/MeetingCopilot-Native-0.3.0-win-x64.zip' -OutFile $baselineZip
        $expected = 'e4ebb81e69d55f71525ec93aa4cd2dcb4a11b46801dd84467c087a042aad9e1d'
        if ((Get-FileHash -LiteralPath $baselineZip -Algorithm SHA256).Hash.ToLowerInvariant() -ne $expected) {
            throw 'Public baseline checksum changed; do not execute.'
        }
        Expand-Archive -LiteralPath $baselineZip -DestinationPath $baselineDir
        $baselineExit = Invoke-Demo (Join-Path $baselineDir 'MeetingCopilot.exe') $baselineFrames 'baseline'
        $baselineCount = @(Get-ChildItem -LiteralPath $baselineFrames -Filter '*.png').Count
        Write-Output "Public stable baseline: exit=$baselineExit; frames=$baselineCount"
    } catch {
        Write-Warning "Baseline unavailable: $($_.Exception.Message)"
    }
}

Invoke-Setup $uninstaller 'Uninstall'
for ($i = 0; $i -lt 80 -and (Test-Path -LiteralPath $uninstaller); $i++) {
    Start-Sleep -Milliseconds 150
}
foreach ($path in @($bin, $icon, $uninstaller, $link, $startLink, $key)) {
    if (Test-Path -LiteralPath $path) { throw "Uninstall left a managed item: $path" }
}
if ((Get-Content -LiteralPath $sentinel) -ne 'kept') { throw 'Uninstall lost an unrelated file.' }
if ((Get-FileHash -LiteralPath $legacyDesktop).Hash -ne $legacyHash) { throw 'Legacy desktop shortcut changed.' }
if (@(Get-ChildItem -LiteralPath $installed -Force).Count -ne 1) { throw 'Unexpected files remained after uninstall.' }
Remove-Item -LiteralPath $legacyDesktop
Remove-Item -LiteralPath $sentinel
Remove-Item -LiteralPath $installed
Write-Output 'Uninstall: managed shortcuts and registration removed; unrelated file and legacy link retained.'

if ($demoError) { throw "Native launch acceptance remains unverified: $demoError" }
