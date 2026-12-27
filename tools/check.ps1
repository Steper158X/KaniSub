# Everything that has to pass before a change lands. From the repository root:
#   powershell -ExecutionPolicy Bypass -File tools\check.ps1 [-Gpui]
# -Gpui also checks the GPUI host, which takes several minutes the first time.
param([switch]$Gpui)
$failed = @()
function Invoke-Check([string]$Name, [string[]]$Cargo) {
    Write-Host "== $Name"
    & cargo @Cargo
    if ($LASTEXITCODE -ne 0) { $script:failed += $Name }
}
Push-Location (Split-Path $PSScriptRoot)
try {
    # The tests need these DLLs; nothing happens when they are there.
    & "$PSScriptRoot\ffmpeg\fetch.ps1"
    & "$PSScriptRoot\libass\fetch.ps1"
    Invoke-Check 'format' @('fmt', '--all', '--check')
    Invoke-Check 'lints' @('clippy', '--all-targets', '--', '-D', 'warnings')
    Invoke-Check 'tests' @('test')
    if (Get-Command cargo-deny -ErrorAction SilentlyContinue) {
        Invoke-Check 'licences' @('deny', 'check', 'licenses', 'bans', 'sources')
        # Only the program itself is for Linux, not the one on GPUI.
        Invoke-Check 'licences on Linux' @('deny', '--manifest-path', 'crates/kanisub/Cargo.toml', '--target', 'x86_64-unknown-linux-gnu', 'check', 'licenses', 'bans', 'sources')
        # The same rules have to refuse a GPL dependency.
        Write-Host '== licences refuse GPL'
        # Through cmd: PowerShell 5 makes errors of what a program prints there.
        $said = cmd /c 'cargo deny --config deny.toml --manifest-path tools/gpl-sample/Cargo.toml check licenses 2>&1' | Out-String
        if ($LASTEXITCODE -eq 0 -or $said -notmatch 'GPL-3\.0-only') { $failed += 'licences refuse GPL' }
    } else {
        $failed += 'licences (run: cargo install cargo-deny --locked)'
    }
    # The patch has to say all that was changed in the copy of nsh-base.
    Write-Host '== nsh-base.patch'
    & git apply --reverse --check vendor/nsh-base.patch
    if ($LASTEXITCODE -ne 0) { $failed += 'nsh-base.patch' }
    # What others want said has to be whole: portable.ps1 puts it into the packages.
    Write-Host '== notices'
    & python tools/win/notices.py target/THIRD-PARTY-NOTICES.txt
    if ($LASTEXITCODE -ne 0) { $failed += 'notices' }
    # No file may tell where somebody made it.
    Write-Host '== folders of users'
    & python tools/paths.py
    if ($LASTEXITCODE -ne 0) { $failed += 'folders of users' }
    # Building the web page takes minutes; a word that stops it is found at once.
    Write-Host '== words for the web page'
    & python tools/web_words.py
    if ($LASTEXITCODE -ne 0) { $failed += 'words for the web page' }
    # These have to run in a browser too. rust-toolchain.toml installs the target.
    Invoke-Check 'core for the web' @('build', '-p', 'kanisub-core', '-p', 'kanisub-media', '--target', 'wasm32-unknown-unknown')
    if ($Gpui) { Invoke-Check 'GPUI host' @('clippy', '-p', 'kanisub-gpui', '--', '-D', 'warnings') }
} finally { Pop-Location }
if ($failed) { Write-Host "Failed: $($failed -join ', ')"; exit 1 }
Write-Host 'All checks passed.'
