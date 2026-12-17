# Create the README GIFs from egui's own framebuffer. Never read the Windows desktop.
[CmdletBinding()]
param(
    [Parameter(Mandatory, ParameterSetName='Windows')][string]$Executable,
    [Parameter(Mandatory, ParameterSetName='Mac')][string]$MacFrames
)
$ErrorActionPreference = 'Stop'
if ($MacFrames) {
    $frames = (Resolve-Path -LiteralPath $MacFrames).Path
    $assets = Join-Path $PSScriptRoot '../docs/macos/native'
} else {
    $exe = (Resolve-Path -LiteralPath $Executable).Path
    $frames = Join-Path ([IO.Path]::GetTempPath()) ('mc-demo-' + [guid]::NewGuid())
    $assets = Join-Path $PSScriptRoot '../docs/windows/native'
    $null = New-Item -ItemType Directory -Path $frames
    $p = Start-Process -FilePath $exe -ArgumentList ('--demo --record "' + $frames + '"') -PassThru -WindowStyle Hidden
    if (-not $p.WaitForExit(60000) -or $p.ExitCode) {
        throw 'The native demo did not finish recording.'
    }
}
foreach ($index in 0..47) {
    if (-not (Test-Path -LiteralPath (Join-Path $frames ('{0:00}.png' -f $index)))) {
        throw "Missing native frame $index"
    }
}
$null = New-Item -ItemType Directory -Force -Path $assets

function Write-PreviewAnimation([string]$Name, [string[]]$Timeline) {
    $list = Join-Path $frames "$Name.ffconcat"
    $file = Join-Path $assets "$Name.gif"
    $spec = @('ffconcat version 1.0')
    foreach ($entry in $Timeline) {
        $frame, $delay = $entry.Split(',')
        $spec += "file '$frame.png'"
        $spec += "duration $delay"
    }
    $spec += "file '$frame.png'"
    Set-Content -LiteralPath $list -Encoding ascii -Value $spec
    $filter = 'fps=8,scale=940:560:flags=lanczos,split[a][b];[a]palettegen=stats_mode=full[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle'
    & ffmpeg.exe -loglevel error -y -f concat -safe 0 -i $list -vf $filter -loop 0 $file
    if ($LASTEXITCODE) { throw "Could not encode $Name" }
    & ffprobe.exe -v error -select_streams v:0 -show_entries stream=width,height,duration,nb_frames -of csv $file
    if ($LASTEXITCODE) { throw "Could not validate $Name" }
}
if ($MacFrames) {
    Write-PreviewAnimation 'meeting' @('00,2.4','41,2.4','20,1.9','45,1.8','47,2.4','13,1.8')
} else {
    Write-PreviewAnimation 'meeting' @('00,2.6','01,2.4','41,2.5','02,2.2','13,1.8','47,2.5','19,2.4')
}
Write-PreviewAnimation 'shortcuts' @('42,1.4','43,1.2','44,0.8','45,2','46,1.8')
if (-not $MacFrames) {
    Copy-Item -LiteralPath (Join-Path $frames '24.png') -Destination (Join-Path $assets 'quick-appearance.png') -Force
    Write-PreviewAnimation 'setup' @('37,2.4','38,2.4','39,2.4','40,2.4')
    Write-PreviewAnimation 'models' @('23,2.4','20,2.0','22,2.2','21,2.0','11,2.2','15,2.0')
    Write-PreviewAnimation 'appearance' @('24,1.6','25,0.25','26,0.25','27,1.0','28,0.25','29,0.25','30,1.1','31,1.3','32,1.3','33,1.3','34,1.3','35,1.3','36,1.3','03,1.7','04,0.25','05,0.25','06,0.25','07,0.7','08,2.0')
}
Copy-Item -LiteralPath (Join-Path $frames '41.png') -Destination (Join-Path $assets 'meeting.png') -Force
Copy-Item -LiteralPath (Join-Path $frames '23.png') -Destination (Join-Path $assets 'speech.png') -Force
Copy-Item -LiteralPath (Join-Path $frames '47.png') -Destination (Join-Path $assets 'meeting-en.png') -Force
Copy-Item -LiteralPath (Join-Path $frames '45.png') -Destination (Join-Path $assets 'shortcuts.png') -Force
Write-Output $frames
