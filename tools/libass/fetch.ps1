# Builds libass and FriBidi into .tools\libass, where `cargo run` and the tests
# look:
#   powershell -ExecutionPolicy Bypass -File tools\libass\fetch.ps1
# The sources are the exact releases Aegisub uses, checked against the hashes
# below, and so are Meson and NASM, which stay in .tools too. Needs Visual
# Studio's C++ tools, ninja and Python on PATH. A new version changes these
# lines and what crates/kanisub-media/src/subtitles/libass.rs expects.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$sources = @(
    @{ Name = 'libass-0.17.5'; Folder = 'libass'
       Url = 'https://github.com/libass/libass/releases/download/0.17.5/libass-0.17.5.tar.xz'
       Hash = '2dca25c0e0c837ddf00b52011b3f82cac1e4ddd3ad018227806b0c2288864acc' },
    @{ Name = 'fribidi-1.0.17'; Folder = 'fribidi'
       Url = 'https://github.com/fribidi/fribidi/releases/download/v1.0.17/fribidi-1.0.17.tar.xz'
       Hash = '6949dcde27d41cebad1fd741fcafc36d55a1020d2d872d4a6eb3914caabbada2' },
    @{ Name = 'harfbuzz-14.5.1'; Folder = 'harfbuzz'
       Url = 'https://github.com/harfbuzz/harfbuzz/releases/download/14.5.1/harfbuzz-14.5.1.tar.xz'
       Hash = '7e2fa4e8c7c98e8d8140671f5772542afaaa6acccfbd746506886b6d85f7f8d6' },
    @{ Name = 'freetype-2.14.3'; Folder = 'freetype'
       Url = 'https://downloads.sourceforge.net/project/freetype/freetype2/2.14.3/freetype-2.14.3.tar.xz'
       Hash = '36bc4f1cc413335368ee656c42afca65c5a3987e8768cc28cf11ba775e785a5f' }
)
$meson = @{ Url = 'https://files.pythonhosted.org/packages/03/61/c3c6dffe016ccdbb39811912124207cbc184720c37db79fc16536c738038/meson-1.13.1-py3-none-any.whl'
            Hash = 'a00d772ab99f1388b360f9641563927261b27856f61d0f34e3efee791967acf7' }
$nasm = @{ Url = 'https://www.nasm.us/pub/nasm/releasebuilds/3.02/win64/nasm-3.02-win64.zip'
           Hash = '161d0bfaff53c2f9e9f3e69fd0672323ebabafd1268976a5cec11be92a19aee7' }

$root = Split-Path (Split-Path $PSScriptRoot)
$folder = Join-Path $root '.tools\libass'
# What the DLLs were made from, and how: another version of this file or of
# meson.build makes them again.
$recipe = (Get-FileHash $PSCommandPath, "$PSScriptRoot\meson.build" -Algorithm SHA256).Hash -join ' '
if ((Test-Path "$folder\version.txt") -and (Get-Content "$folder\version.txt") -eq $recipe) { Write-Host 'libass is there.'; return }

$part = "$folder.part"
if (Test-Path $part) { Remove-Item $part -Recurse -Force }
New-Item -ItemType Directory "$part\downloads", "$part\project\subprojects", "$part\tools" | Out-Null
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
# What was fetched stays, so that a build that fails can go on from there.
$store = Join-Path $root '.tools\downloads'
New-Item -ItemType Directory $store -Force | Out-Null
function Get-Checked($What, [string]$To) {
    $kept = Join-Path $store $What.Hash
    if (-not (Test-Path $kept)) {
        # Without a browser's name SourceForge sends the file and not a page.
        Invoke-WebRequest $What.Url -OutFile $To -UseBasicParsing -UserAgent 'curl'
        Move-Item $To $kept
    }
    $found = (Get-FileHash $kept -Algorithm SHA256).Hash
    if ($found -ne $What.Hash) { Remove-Item $kept; throw "wrong hash for $($What.Url): $found" }
    Copy-Item $kept $To
}
foreach ($source in $sources) {
    $archive = "$part\downloads\$($source.Folder).tar.xz"
    Get-Checked $source $archive
    # Without the tests: some of HarfBuzz's have names too long for Windows.
    & "$env:SystemRoot\System32\tar.exe" -xf $archive -C "$part\project\subprojects" --exclude "$($source.Name)/test"
    if ($LASTEXITCODE) { throw "$($source.Name) does not unpack" }
    Move-Item "$part\project\subprojects\$($source.Name)" "$part\project\subprojects\$($source.Folder)"
}
Get-Checked $meson "$part\tools\meson.zip"
Expand-Archive "$part\tools\meson.zip" "$part\tools\meson"
Get-Checked $nasm "$part\tools\nasm.zip"
Expand-Archive "$part\tools\nasm.zip" "$part\tools\nasm"
Copy-Item "$PSScriptRoot\meson.build" "$part\project"

$path, $python = $env:PATH, $env:PYTHONPATH
try {
    $env:PATH = "$((Get-ChildItem "$part\tools\nasm" -Directory | Select-Object -First 1).FullName);$env:PATH"
    $env:PYTHONPATH = "$part\tools\meson"
    # Through cmd: PowerShell 5 makes errors of what a program prints there.
    # Without asserts: each keeps the name of its source file, with the folder it
    # was built in and so the name of who built it.
    $options = @(
        '--vsenv', '--buildtype=release', '--wrap-mode=nodownload', '--force-fallback-for=fribidi,freetype2,harfbuzz',
        '-Ddefault_library=static', '-Db_vscrt=mt', '-Db_ndebug=true', '-Dfribidi:default_library=shared', '-Dlibass:default_library=shared',
        '-Dfribidi:docs=false', '-Dfribidi:tests=false', '-Dfribidi:bin=false',
        '-Dfreetype:zlib=internal', '-Dfreetype:png=disabled', '-Dfreetype:brotli=disabled', '-Dfreetype:bzip2=disabled',
        '-Dfreetype:harfbuzz=disabled',
        '-Dharfbuzz:tests=disabled', '-Dharfbuzz:docs=disabled', '-Dharfbuzz:utilities=disabled', '-Dharfbuzz:glib=disabled',
        '-Dharfbuzz:icu=disabled', '-Dharfbuzz:cairo=disabled', '-Dharfbuzz:freetype=disabled',
        '-Dlibass:fontconfig=disabled', '-Dlibass:directwrite=enabled', '-Dlibass:asm=enabled', '-Dlibass:libunibreak=disabled'
    ) -join ' '
    cmd /c "python -m mesonbuild.mesonmain setup `"$part\build`" `"$part\project`" $options > `"$part\setup.txt`" 2>&1"
    if ($LASTEXITCODE) { Get-Content "$part\setup.txt" -Tail 30; throw 'libass cannot be set up' }
    cmd /c "python -m mesonbuild.mesonmain compile -C `"$part\build`" > `"$part\compile.txt`" 2>&1"
    if ($LASTEXITCODE) { Get-Content "$part\compile.txt" -Tail 40; throw 'libass does not build' }
} finally { $env:PATH, $env:PYTHONPATH = $path, $python }

New-Item -ItemType Directory "$part\bin", "$part\licences", "$part\include" | Out-Null
Get-ChildItem "$part\build\subprojects" -Recurse -Include 'ass*.dll', 'fribidi*.dll' | Copy-Item -Destination "$part\bin"
if ((Get-ChildItem "$part\bin").Count -ne 2) { throw 'libass and FriBidi are not both there' }
Copy-Item "$part\project\subprojects\libass\libass\*.h" "$part\include"
Copy-Item "$part\project\subprojects\libass\COPYING" "$part\licences\libass.txt"
Copy-Item "$part\project\subprojects\fribidi\COPYING" "$part\licences\fribidi.txt"
Copy-Item "$part\project\subprojects\harfbuzz\COPYING" "$part\licences\harfbuzz.txt"
Copy-Item "$part\project\subprojects\freetype\docs\FTL.TXT" "$part\licences\freetype.txt"
Remove-Item "$part\setup.txt", "$part\compile.txt", "$part\build", "$part\project", "$part\tools", "$part\downloads", $store -Recurse -Force
Set-Content "$part\version.txt" $recipe
if (Test-Path $folder) { Remove-Item $folder -Recurse -Force }
Move-Item $part $folder
Write-Host "libass is in $folder"
