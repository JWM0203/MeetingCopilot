[CmdletBinding()]
param(
    [switch]$Offline,
    [switch]$PortableOnly,
    [string]$MakeNSIS
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$manifest = Join-Path $PSScriptRoot 'Cargo.toml'
$flags = @('--locked', '--manifest-path', $manifest)
if ($Offline) { $flags += '--offline' }
& cargo test @flags | Out-Host
if ($LASTEXITCODE) { throw 'Native tests failed' }
& cargo build --release @flags | Out-Host
if ($LASTEXITCODE) { throw 'Native build failed' }
$metadata = & cargo metadata --format-version 1 --no-deps @flags | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Unable to locate the build directory' }
$target = $metadata.target_directory
$version = $metadata.packages[0].version
if ([System.Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64' -or $env:CARGO_BUILD_TARGET) {
    throw 'Use an x64 developer shell without a cross-compilation target.'
}
$prefix = "MeetingCopilot-Native-$version-win-x64"
$output = Join-Path $root ("release/native/" + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$stage = Join-Path $output 'portable'
$null = New-Item -ItemType Directory -Path (Join-Path $stage 'tools')
Copy-Item -LiteralPath (Join-Path $target 'release/meeting-copilot-native.exe') -Destination (Join-Path $stage 'MeetingCopilot.exe')
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'LICENSE-Sonora.txt') -Destination $stage
$files = @(
    'LICENSE', 'requirements-funasr.txt', 'requirements-moss.txt',
    'tools/funasr_stream_server.py', 'tools/funasr_device.py',
    'tools/moss_asr_server.py', 'tools/moss_asr_utils.py'
)
foreach ($name in $files) {
    Copy-Item -LiteralPath (Join-Path $root $name) -Destination (Join-Path $stage $name)
}
$archive = Join-Path $output "$prefix.zip"
[System.IO.Compression.ZipFile]::CreateFromDirectory($stage, $archive)
$zip = [System.IO.Compression.ZipFile]::OpenRead($archive)
try {
    $entries = @($zip.Entries | ForEach-Object { $_.FullName.Replace('\','/') })
    $expected = $files + 'MeetingCopilot.exe' + 'LICENSE-Sonora.txt'
    if (Compare-Object $expected $entries -CaseSensitive) { throw 'Unexpected portable files' }
} finally { $zip.Dispose() }
$artifacts = @($archive)
if (-not $PortableOnly) {
    if (-not $MakeNSIS) {
        $MakeNSIS = (Get-Command makensis.exe -ErrorAction SilentlyContinue).Source
    }
    if (-not $MakeNSIS) {
        $MakeNSIS = Get-ChildItem -Path "$env:LOCALAPPDATA/electron-builder/Cache/nsis-*/nsis-*/makensis.exe" -File -Force -ErrorAction SilentlyContinue |
            Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
    }
    if (-not $MakeNSIS) { throw 'Set -MakeNSIS to makensis.exe or pass -PortableOnly.' }
    $installer = Join-Path $output "$prefix-setup.exe"
    & $MakeNSIS '/V2' '/INPUTCHARSET' 'UTF8' "/DSTAGE=$stage" "/DOUTFILE=$installer" "/DVERSION=$version" (Join-Path $PSScriptRoot 'installer.nsi')
    if ($LASTEXITCODE -or -not (Test-Path -LiteralPath $installer)) { throw 'Installer build failed' }
    $artifacts += $installer
}
$artifacts | ForEach-Object {
    $digest = (Get-FileHash -Algorithm SHA256 -LiteralPath $_).Hash.ToLowerInvariant()
    "$digest  $([IO.Path]::GetFileName($_))"
} | Set-Content -LiteralPath (Join-Path $output 'SHA256SUMS.txt') -Encoding ascii
Write-Output $output
