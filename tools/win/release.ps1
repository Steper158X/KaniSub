# Makes the two packages of KaniSub for Windows, and their SHA-256 sums for
# tools\sign.py, in dist\release:
#   powershell -ExecutionPolicy Bypass -File tools\win\release.ps1 [-To folder]
# KaniSub-<version>-windows-x64-portable.zip, one folder that runs as it is and
# keeps its data beside the program, and KaniSub-<version>-windows-x64-setup.exe,
# the same files with an installer. Both
# come from the folder portable.ps1 makes, and the version from Cargo.toml. Needs
# what portable.ps1 needs, and Inno Setup 6.6 or later (https://jrsoftware.org).
# It publishes nothing and installs nothing.
param([string]$To)
$ErrorActionPreference = 'Stop'
trap { Write-Host "$_" -ForegroundColor Red; exit 1 }
$root = Split-Path (Split-Path $PSScriptRoot)
if (-not $To) { $To = Join-Path $root 'dist\release' }
$To = [IO.Path]::GetFullPath($To).TrimEnd('\')
$work = Join-Path $root 'target\release-packages'
$folder = Join-Path $work 'KaniSub'

$iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 6", "${env:ProgramFiles(x86)}\Inno Setup 6", "$env:ProgramFiles\Inno Setup 6") |
    ForEach-Object { Join-Path $_ 'ISCC.exe' } | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 is not installed: https://jrsoftware.org/isdl.php' }
# What is published can be found again: only a whole commit is packed.
if (& git -C $root status --porcelain) { throw 'There are changes that are not committed. Commit them first.' }

# Its own folder, where nothing ever runs and so nothing is added.
if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
& powershell -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\portable.ps1" -To $folder
if ($LASTEXITCODE) { throw 'The folder was not made, so there are no packages.' }
$version = [regex]::Match([IO.File]::ReadAllText("$root\Cargo.toml"), '(?m)^version = "(.+)"').Groups[1].Value
$shown = (Get-Item -LiteralPath "$folder\KaniSub.exe").VersionInfo.ProductVersion
if ($shown -ne $version) { throw "KaniSub.exe says it is $shown, and Cargo.toml $version." }

& python "$PSScriptRoot\private.py" $folder
if ($LASTEXITCODE) { throw 'Something of this computer is in the files, see above.' }

$name = "KaniSub-$version-windows-x64"
$made = Join-Path $work 'made'
New-Item -ItemType Directory $made | Out-Null
& python "$PSScriptRoot\zip.py" $folder "$made\$name-portable.zip" "$(& git -C $root log -1 --format=%ct)" "KaniSub-$version" "$root\tools\portable.txt"
if ($LASTEXITCODE) { throw 'The zip was not made.' }
& $iscc /Qp "/DVersion=$version" "/DFolder=$folder" "/DTo=$made" "$PSScriptRoot\setup.iss"
if ($LASTEXITCODE) { throw 'The installer was not made.' }
& python "$PSScriptRoot\private.py" $made
if ($LASTEXITCODE) { throw 'Something of this computer is in the packages, see above.' }

$sums = foreach ($file in "$name-portable.zip", "$name-setup.exe") { "$((Get-FileHash -LiteralPath "$made\$file" -Algorithm SHA256).Hash.ToLower())  $file" }
[IO.File]::WriteAllText("$made\$name.sha256", ($sums -join "`n") + "`n")
New-Item -ItemType Directory $To -Force | Out-Null
Get-ChildItem -LiteralPath $made | Copy-Item -Destination $To -Force
$sums
Write-Host "They are in $To, made from $(& git -C $root rev-parse --short HEAD)."
