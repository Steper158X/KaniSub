# Puts FFmpeg's DLLs in .tools\ffmpeg, where `cargo run` and the tests look:
#   powershell -ExecutionPolicy Bypass -File tools\ffmpeg\fetch.ps1
# One exact build, checked against the hash below. A new version changes these
# lines, configure.txt and what crates/kanisub-media/src/ffmpeg/abi.rs expects.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$build = 'autobuild-2026-11-30-12-45'
$name = 'ffmpeg-n9.1-7-gb19b76de55-win64-lgpl-shared-9.1'
$hash = '6a8af335105d39a89a4314b03d913e5e2d37a54301ba3c88e9d4a02b04fdced7'
$url = "https://github.com/BtbN/FFmpeg-Builds/releases/download/$build/$name.zip"

$root = Split-Path (Split-Path $PSScriptRoot)
$folder = Join-Path $root '.tools\ffmpeg'
if ((Test-Path "$folder\version.txt") -and (Get-Content "$folder\version.txt") -eq $name) { Write-Host "$name is there."; return }

$part = "$folder.part"
if (Test-Path $part) { Remove-Item $part -Recurse -Force }
New-Item -ItemType Directory $part | Out-Null
$zip = "$part\ffmpeg.zip"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Invoke-WebRequest $url -OutFile $zip -UseBasicParsing
$found = (Get-FileHash $zip -Algorithm SHA256).Hash
if ($found -ne $hash) { Remove-Item $part -Recurse -Force; throw "wrong hash for ${name}: $found" }
Expand-Archive $zip $part
# Only what KaniSub loads, the headers to check its structures by, and the licence.
New-Item -ItemType Directory "$part\bin" | Out-Null
foreach ($library in 'avutil', 'avcodec', 'avformat', 'swresample') { Move-Item "$part\$name\bin\$library-*.dll" "$part\bin" }
Move-Item "$part\$name\include" "$part\include"
Move-Item "$part\$name\LICENSE.txt" "$part\LICENSE.txt"
Remove-Item "$part\$name" -Recurse -Force
Remove-Item $zip
Set-Content "$part\version.txt" $name
if (Test-Path $folder) { Remove-Item $folder -Recurse -Force }
Move-Item $part $folder
Write-Host "$name is in $folder"
