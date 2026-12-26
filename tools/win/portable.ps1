# Fills dist\KaniSub with the program and all it needs: a folder to open with a
# double click, on any Windows 10 or 11, without installing anything.
#   powershell -ExecutionPolicy Bypass -File tools\win\portable.ps1
# It builds what is checked out here. The new folder takes the place of the old
# one only when it is whole, and not while KaniSub runs from there. What others
# have put into the old folder moves to the new one.
param([string]$To)
$ErrorActionPreference = 'Stop'
# Only the words, not where in this script they come from.
trap { Write-Host "$_" -ForegroundColor Red; exit 1 }
$ProgressPreference = 'SilentlyContinue'
$root = Split-Path (Split-Path $PSScriptRoot)
if (-not $To) { $To = Join-Path $root 'dist\KaniSub' }
$To = [IO.Path]::GetFullPath($To).TrimEnd('\')
$old = "$To.old"
$near = "$To.new"
$work = Join-Path $root 'target\portable'
$stage = Join-Path $work 'folder'
# Names every file this script made, with its hash: only those are ever deleted.
$list = 'licences\files.txt'

function Test-Link([string]$Path) { [bool]([IO.File]::GetAttributes($Path) -band [IO.FileAttributes]::ReparsePoint) }

# The files this script put into `Folder`, or nothing if it did not make it.
function Get-Made([string]$Folder) {
    $file = Join-Path $Folder $list
    if (-not [IO.File]::Exists($file)) { return $null }
    $made = @{ $list = $null }
    foreach ($line in [IO.File]::ReadAllLines($file)) { if ($line) { $hash, $name = $line -split '  ', 2; $made[$name] = $hash } }
    $made
}

# Whether it can take the place of `Folder`: no file of it is in use.
function Test-Free([string]$Folder) {
    if (-not [IO.Directory]::Exists($Folder)) { return $true }
    foreach ($name in (Get-Made $Folder).Keys) {
        $file = Join-Path $Folder $name
        if (-not [IO.File]::Exists($file)) { continue }
        # A program that runs cannot be opened for writing.
        try { [IO.File]::Open($file, 'Open', 'ReadWrite', 'None').Dispose() } catch { return $false }
    }
    $true
}

# Takes the files this script made out of `$old`, and hands the others on.
function Clear-Old {
    if (-not [IO.Directory]::Exists($old)) { return }
    $made = Get-Made $old
    Move-Rest $made ''
    # Last, so that a run that was stopped here can go on from it.
    [IO.File]::Delete("$old\$list")
    [IO.Directory]::Delete((Split-Path "$old\$list"))
    [IO.Directory]::Delete($old)
}

function Move-Rest($Made, [string]$Inside) {
    foreach ($path in [IO.Directory]::GetFileSystemEntries((Join-Path $old $Inside))) {
        $name = $path.Substring($old.Length + 1)
        if ($name -eq $list) { continue }
        # A link is never followed: it moves as it is.
        if (-not (Test-Link $path)) {
            if ([IO.Directory]::Exists($path)) {
                if ($Made.Keys | Where-Object { $_.StartsWith("$name\", 'OrdinalIgnoreCase') }) {
                    Move-Rest $Made $name
                    if (-not [IO.Directory]::GetFileSystemEntries($path)) { [IO.Directory]::Delete($path) }
                    continue
                }
            } elseif ($Made.ContainsKey($name) -and (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -eq $Made[$name]) {
                [IO.File]::Delete($path)
                continue
            }
        }
        $place, $n = "$To\$name", 1
        while ([IO.File]::Exists($place) -or [IO.Directory]::Exists($place)) { $n++; $place = "$To\$name.$n" }
        [IO.Directory]::CreateDirectory((Split-Path $place)) | Out-Null
        [IO.Directory]::Move($path, $place)
        Write-Host "Not made by this script, so kept: $place"
    }
}

# Another drive cannot take a folder over by a move: the new one is copied there
# first, whole and checked, and then moved beside the old one like any other.
function Copy-Near {
    Clear-Near
    [IO.Directory]::CreateDirectory("$near\licences") | Out-Null
    # The list first: it says whose the folder is if this is stopped.
    Copy-Item -LiteralPath "$stage\$list" "$near\$list"
    $made = Get-Made $stage
    foreach ($name in $made.Keys) {
        if ($name -eq $list) { continue }
        [IO.Directory]::CreateDirectory((Split-Path "$near\$name")) | Out-Null
        Copy-Item -LiteralPath "$stage\$name" "$near\$name"
        if ((Get-FileHash -LiteralPath "$near\$name" -Algorithm SHA256).Hash -ne $made[$name]) { throw "$name did not arrive whole." }
    }
}

# Takes away a copy that was not finished.
function Clear-Near {
    if (-not [IO.Directory]::Exists($near)) { return }
    $made = Get-Made $near
    foreach ($name in $made.Keys) { if ($name -ne $list -and [IO.File]::Exists("$near\$name")) { [IO.File]::Delete("$near\$name") } }
    foreach ($folder in [IO.Directory]::GetDirectories($near, '*', 'AllDirectories') | Sort-Object Length -Descending) {
        if (-not [IO.Directory]::GetFileSystemEntries($folder)) { [IO.Directory]::Delete($folder) }
    }
    $left = [IO.Directory]::GetFileSystemEntries($near, '*', 'AllDirectories') | Where-Object { $_ -notin "$near\licences", "$near\$list" }
    if ($left) { throw "$near has files this script did not make. Move it away or rename it, and run this again." }
    if ($made) { [IO.File]::Delete("$near\$list"); [IO.Directory]::Delete("$near\licences") }
    [IO.Directory]::Delete($near)
}

foreach ($folder in (Split-Path $To), $To, $old, $near) {
    if ([IO.Directory]::Exists($folder) -and (Test-Link $folder)) { throw "$folder is a link to another place. Nothing was changed." }
}
foreach ($folder in $To, $old, $near) {
    if ([IO.Directory]::Exists($folder) -and [IO.Directory]::GetFileSystemEntries($folder) -and -not (Get-Made $folder)) {
        throw "$folder was not made by this script, so it is left alone. Move it away or rename it, and run this again."
    }
}
$busy = "KaniSub is open from $To, or an AI program such as Claude uses it. Close it and run this again. Nothing in that folder was changed."
if (-not (Test-Free $To)) { Write-Host "KaniSub is open from $To, or an AI program such as Claude uses it. The new one is built meanwhile; close it before that is done." }

Push-Location $root
$flags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    & "$root\tools\ffmpeg\fetch.ps1"
    & "$root\tools\libass\fetch.ps1"
    # With the Visual C++ runtime inside: not every Windows has it. The rest of
    # the C runtime is a part of Windows 10, and a crate asks for that one. And
    # without the places on this computer the program was built from.
    $crates = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
    $env:CARGO_ENCODED_RUSTFLAGS = @('-Ctarget-feature=+crt-static', "--remap-path-prefix=$crates=cargo", "--remap-path-prefix=$root=KaniSub") -join [char]0x1f
    & cargo rustc --release --locked -p kanisub --bin kanisub --target-dir $work -- '-Clink-arg=/NODEFAULTLIB:libucrt.lib' '-Clink-arg=/DEFAULTLIB:ucrt.lib'
    if ($LASTEXITCODE) { throw 'KaniSub does not build. The folder was not changed.' }
} finally { $env:CARGO_ENCODED_RUSTFLAGS = $flags; Pop-Location }

# In the folder of builds, where nobody else puts anything.
if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
New-Item -ItemType Directory "$stage\ffmpeg", "$stage\libass", "$stage\licences\ffmpeg", "$stage\licences\libass" | Out-Null
Copy-Item "$work\release\kanisub.exe" "$stage\KaniSub.exe"
Copy-Item "$root\.tools\ffmpeg\bin\*.dll" "$stage\ffmpeg"
Copy-Item "$root\.tools\libass\bin\*.dll" "$stage\libass"
Copy-Item "$root\LICENSE" "$stage\licences\KaniSub.txt"
Copy-Item "$root\.tools\ffmpeg\LICENSE.txt" "$stage\licences\ffmpeg\LGPL-3.0.txt"
Copy-Item "$root\tools\ffmpeg\GPL-3.0.txt" "$stage\licences\ffmpeg\GPL-3.0.txt"
Copy-Item "$root\tools\ffmpeg\configure.txt" "$stage\licences\ffmpeg\source.txt"
Copy-Item "$root\tools\ffmpeg\licences\*.txt" "$stage\licences\ffmpeg"
Copy-Item "$root\tools\libass\licences\*.txt" "$stage\licences\libass"
Copy-Item "$PSScriptRoot\licences\*.txt" "$stage\licences"
Copy-Item "$(& rustc --print sysroot)\share\doc\rust\COPYRIGHT-library.html" "$stage\licences\rust-standard-library.html"
Copy-Item "$root\crates\kanisub-core\data\README_en_US.txt" "$stage\licences\en_US.txt"
& python "$PSScriptRoot\notices.py" "$stage\licences\THIRD-PARTY-NOTICES.txt"
if ($LASTEXITCODE) { throw 'The notices of the parts could not be written. The folder was not changed.' }
$program = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes("$stage\KaniSub.exe"))
if ($program -match 'VCRUNTIME140|MSVCP140') { throw 'KaniSub.exe wants the Visual C++ runtime. The folder was not changed.' }

# What it was built from. Notepad knows the encoding by its mark.
$commit = "$(& git -C $root rev-parse --short HEAD)"
if (& git -C $root status --porcelain) { $commit += '+' }
$version = [regex]::Match([IO.File]::ReadAllText("$root\Cargo.toml"), '(?m)^version = "(.+)"').Groups[1].Value
$id = ([IO.File]::ReadAllText("$root\crates\kanisub-ui\nsh.json") | ConvertFrom-Json).id
foreach ($text in Get-ChildItem "$PSScriptRoot\portable" -Filter *.txt) {
    $words = [IO.File]::ReadAllText($text.FullName).Replace('{version}', $version).Replace('{commit}', $commit).Replace('{id}', $id)
    [IO.File]::WriteAllText("$stage\$($text.Name)", ($words -replace "`r?`n", "`r`n"), (New-Object Text.UTF8Encoding $true))
}
$files = Get-ChildItem $stage -Recurse -File | ForEach-Object { "$((Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash)  $($_.FullName.Substring($stage.Length + 1))" }
[IO.File]::WriteAllLines("$stage\$list", [string[]]$files)

# One that was stopped between the two moves below.
if ([IO.Directory]::Exists($old) -and -not [IO.Directory]::Exists($To)) { [IO.Directory]::Move($old, $To) }
Clear-Old
if (-not (Test-Free $To)) { throw $busy }
[IO.Directory]::CreateDirectory((Split-Path $To)) | Out-Null
$new = $stage
if ([IO.Path]::GetPathRoot($stage) -ne [IO.Path]::GetPathRoot($To)) {
    try { Copy-Near; $new = $near }
    catch {
        $why = $_
        try { Clear-Near } catch { Write-Host "$_" }
        throw "The new folder could not be copied to its drive. Nothing in $To was changed: $why"
    }
}
if ([IO.Directory]::Exists($To)) {
    try { [IO.Directory]::Move($To, $old) }
    catch { try { Clear-Near } catch { Write-Host "$_" }; throw "$To is in use, maybe by KaniSub or an open Explorer window. Close them and run this again. Nothing in that folder was changed." }
}
try { [IO.Directory]::Move($new, $To) }
catch {
    $why = $_
    if ([IO.Directory]::Exists($old)) { [IO.Directory]::Move($old, $To) }
    try { Clear-Near } catch { Write-Host "$_" }
    throw "The new folder could not be put in place, so the old one is back: $why"
}
Clear-Old
$size = (Get-ChildItem -LiteralPath $To -Recurse -File | Measure-Object Length -Sum).Sum / 1MB
Write-Host ("KaniSub {0} ({1}) is in {2}, {3:N0} MB. Open KaniSub.exe there." -f $version, $commit, $To, $size)
