# Shows the page in the folder "page" beside this file on this computer alone, as
# Cloudflare would: a browser runs no .wasm from a page opened from the disk.
#   powershell -ExecutionPolicy Bypass -File serve.ps1 [-Port 8790] [-Quiet]
# Windows PowerShell 5.1 has all it needs. -Quiet opens no browser.
param([int]$Port = 8790, [switch]$Quiet)
$ErrorActionPreference = 'Stop'
$page = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot 'page'))
$types = @{
    '.html' = 'text/html; charset=utf-8'; '.js' = 'text/javascript; charset=utf-8'; '.css' = 'text/css; charset=utf-8'
    '.txt' = 'text/plain; charset=utf-8'; '.wasm' = 'application/wasm'; '.svg' = 'image/svg+xml'; '.png' = 'image/png'
    '.webmanifest' = 'application/manifest+json'; '.json' = 'application/json'
}

# The rules of the file _headers: where each holds, and what it adds.
$rules = @()
foreach ($line in [IO.File]::ReadAllLines("$page\_headers")) {
    if ($line -match '^/') { $rules += [pscustomobject]@{ For = '^' + [regex]::Escape($line.Trim()).Replace('\*', '.*') + '$'; Adds = @() } }
    elseif ($line -match '^\s+\S+:') { $rules[-1].Adds += $line.Trim() }
}

function Get-Answer([string]$Request) {
    $method, $path, $null = $Request -split ' '
    if ($method -notin 'GET', 'HEAD') { return '405 Method Not Allowed', @(), [byte[]]@() }
    $path = [Uri]::UnescapeDataString(($path -split '\?')[0])
    $file = [IO.Path]::GetFullPath($page + $path.Replace('/', '\'))
    if ($path.EndsWith('/')) { $file = Join-Path $file 'index.html' }
    # Nothing outside of the page, and not the rules.
    $isThere = $file.StartsWith("$page\") -and [IO.File]::Exists($file) -and $path -ne '/_headers'
    if (-not $isThere) { return '404 Not Found', @(), [byte[]]@() }
    $type = $types[[IO.Path]::GetExtension($file).ToLowerInvariant()]
    if (-not $type) { $type = 'application/octet-stream' }
    $adds = @("Content-Type: $type") + @($rules | Where-Object { $path -cmatch $_.For } | ForEach-Object { $_.Adds })
    if (-not ($adds -match '^Cache-Control:')) { $adds += 'Cache-Control: public, max-age=0, must-revalidate' }
    '200 OK', $adds, [IO.File]::ReadAllBytes($file)
}

# Of this computer alone. The next number if somebody has this one.
for ($last = $Port + 20; ; $Port++) {
    $server = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback), $Port
    $server.ExclusiveAddressUse = $true
    try { $server.Start(); break } catch { if ($Port -ge $last) { throw } }
}
$address = "http://127.0.0.1:$Port/"
Write-Host "KaniSub: $address"
Write-Host 'Close this window to stop it.'
if (-not $Quiet) { Start-Process $address }

# A browser opens connections it may not use, so none is waited for.
$guests = New-Object Collections.ArrayList
try {
    while ($true) {
        while ($server.Pending()) { [void]$guests.Add(@{ Client = $server.AcceptTcpClient(); Since = [DateTime]::UtcNow; Text = '' }) }
        foreach ($guest in @($guests)) {
            $client = $guest.Client
            try {
                $isLate = ([DateTime]::UtcNow - $guest.Since).TotalSeconds -gt 30
                if ($client.Available -eq 0) {
                    # Gone, or never asked for anything.
                    $isGone = $client.Client.Poll(0, 'SelectRead') -and $client.Available -eq 0
                    if ($isGone -or $isLate) { $client.Close(); $guests.Remove($guest) }
                    continue
                }
                $stream = $client.GetStream()
                $stream.WriteTimeout = 30000
                $some = New-Object byte[] $client.Available
                $guest.Text += [Text.Encoding]::ASCII.GetString($some, 0, $stream.Read($some, 0, $some.Length))
                if ($guest.Text.Length -gt 65536) { throw 'too long' }
                if (-not $guest.Text.Contains("`r`n`r`n")) { continue }
                $request = ($guest.Text -split "`r`n")[0]
                $status, $adds, $body = Get-Answer $request
                $head = @("HTTP/1.1 $status") + $adds + @("Content-Length: $($body.Length)", 'Connection: close', '', '')
                $bytes = [Text.Encoding]::ASCII.GetBytes($head -join "`r`n")
                $stream.Write($bytes, 0, $bytes.Length)
                if (-not $request.StartsWith('HEAD ')) { $stream.Write($body, 0, $body.Length) }
                $client.Close(); $guests.Remove($guest)
            } catch { $client.Close(); $guests.Remove($guest) }
        }
        Start-Sleep -Milliseconds 5
    }
} finally { $server.Stop() }
