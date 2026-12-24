# Exercise the real installer and built app without touching the live installation or profile.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PackageDirectory,
    [string]$Python = 'C:/ProgramData/miniconda3/python.exe',
    [switch]$PositionPointer
)
$ErrorActionPreference = 'Stop'
$package = (Resolve-Path -LiteralPath $PackageDirectory).Path
$setup = @(Get-ChildItem -LiteralPath $package -Filter '*-setup.exe' -File)
if ($setup.Count -ne 1) { throw 'Expected one preview installer.' }
$archive = @(Get-ChildItem -LiteralPath $package -Filter '*.zip' -File)
if ($archive.Count -ne 1) { throw 'Expected one portable zip.' }
foreach ($item in Get-Content -LiteralPath (Join-Path $package 'SHA256SUMS.txt') -Encoding utf8) {
    $digest, $name = $item -split '  ',2
    if ((Get-FileHash -LiteralPath (Join-Path $package $name)).Hash -ne $digest) { throw "Digest mismatch $name" }
}
$temp = Join-Path ([IO.Path]::GetTempPath()) ('mc-package-' + [guid]::NewGuid())
$installed = Join-Path $temp '安装 预览版'
$unzipped = Join-Path $temp '便携 预览版'
[IO.Compression.ZipFile]::ExtractToDirectory($archive[0].FullName, $unzipped)
$sentinel = Join-Path $installed 'user-note.txt'
$bin = Join-Path $installed 'MeetingCopilot.exe'
$icon = Join-Path $installed 'MeetingCopilot.ico'
$logoHash = (Get-FileHash -LiteralPath (Join-Path $PSScriptRoot '../build/icon.ico')).Hash
$expected = Get-ChildItem -LiteralPath $unzipped -Recurse -File
if ($expected.Count -ne 9 -or -not (Test-Path -LiteralPath (Join-Path $unzipped 'LICENSE-Sonora.txt'))) { throw 'Unexpected payload.' }
foreach ($run in 1,2) {
    $p = Start-Process -FilePath $setup[0].FullName -ArgumentList "/S /SMOKE /D=$installed" -WindowStyle Hidden -PassThru
    if (-not $p.WaitForExit(30000) -or $p.ExitCode) { throw "Install $run failed" }
    if ((Get-FileHash -LiteralPath $icon).Hash -ne $logoHash) { throw 'Missing or incorrect installed logo.' }
    foreach ($file in $expected) {
        $rel = [IO.Path]::GetRelativePath($unzipped, $file.FullName)
        if ((Get-FileHash -LiteralPath $file.FullName).Hash -ne (Get-FileHash -LiteralPath (Join-Path $installed $rel)).Hash) {
            throw "Installed file mismatch $rel"
        }
    }
    if ($run -eq 1) { Set-Content -LiteralPath $sentinel -Value 'kept' -Encoding utf8 }
}
Write-Output 'Install, reinstall, logo and payload digests passed.'
$windowOptions = @()
if ($PositionPointer) { $windowOptions += '--position-pointer' }
& $Python (Join-Path $PSScriptRoot 'test-window.py') $bin @windowOptions
if ($LASTEXITCODE) { throw 'App test failed.' }
$uninstaller = Join-Path $installed 'Uninstall.exe'
$p = Start-Process -FilePath $uninstaller -ArgumentList '/S' -WindowStyle Hidden -PassThru
if (-not $p.WaitForExit(30000) -or $p.ExitCode) { throw 'Uninstall failed.' }
for ($i=0; $i -lt 80; $i++) {
    if (-not (Test-Path -LiteralPath $uninstaller)) { break }
    Start-Sleep -Milliseconds 150
}
if ((Get-Content -LiteralPath $sentinel -Encoding utf8) -ne 'kept' -or @(Get-ChildItem -LiteralPath $installed -Force).Count -ne 1) {
    throw 'Unexpected uninstall result.'
}
Write-Output "Uninstall preserved the sentinel. Evidence directory $temp"
