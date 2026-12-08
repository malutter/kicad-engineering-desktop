# ==========================================================================
#  Versionsnummer der Tauri-Oberflaeche automatisch hochzaehlen
#  Aufruf durch build\build.cmd:
#    -Mode Prepare  vor dem Bauen: hat sich seit dem letzten erfolgreichen Bau etwas
#                   geaendert, wird die letzte Stelle erhoeht (2.0.0 -> 2.0.1)
#    -Mode Done     nach erfolgreichem Bau: Stand merken (src-tauri\build-hash.txt)
#  Beruecksichtigt: ui\*, src-tauri\src\*, capabilities, icons, build.rs,
#  Cargo.toml-Abhaengigkeiten und die eingebetteten Skripte (scripts\*.ps1).
#  Die Nummer steht in src-tauri\Cargo.toml und src-tauri\tauri.conf.json.
# ==========================================================================
param([ValidateSet('Prepare', 'Done')][string]$Mode = 'Prepare')
$ErrorActionPreference = 'Stop'

$root   = Split-Path $PSScriptRoot -Parent     # Repository-Ordner (dieses Skript liegt in build\)
$src    = Join-Path $root 'src-tauri'
$cargo  = Join-Path $src 'Cargo.toml'
$conf   = Join-Path $src 'tauri.conf.json'
$state  = Join-Path $src 'build-hash.txt'
$utf8   = New-Object System.Text.UTF8Encoding($false)
$verRx  = '(?m)^version\s*=\s*"(\d+)\.(\d+)\.(\d+)"'

function Get-SourceHash {
    $files = @()
    foreach ($d in @((Join-Path $root 'ui'), (Join-Path $src 'src'), (Join-Path $src 'capabilities'), (Join-Path $src 'icons'))) {
        if (Test-Path -LiteralPath $d) { $files += Get-ChildItem -LiteralPath $d -Recurse -File }
    }
    $scripts = Join-Path $root 'scripts'
    if (Test-Path -LiteralPath $scripts) { $files += Get-ChildItem -LiteralPath $scripts -Filter *.ps1 -File }
    $files += Get-Item -LiteralPath (Join-Path $src 'build.rs')
    $sb = New-Object System.Text.StringBuilder
    foreach ($f in ($files | Sort-Object FullName)) {
        [void]$sb.Append($f.Name).Append('=').Append((Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256).Hash).Append("`n")
    }
    # Cargo.toml ohne die eigene Versionszeile (sonst zaehlt jede Erhoehung als Aenderung)
    [void]$sb.Append((([regex]$verRx).Replace([IO.File]::ReadAllText($cargo), '', 1)))
    $sha = [System.Security.Cryptography.SHA256]::Create()
    -join ($sha.ComputeHash($utf8.GetBytes($sb.ToString())) | ForEach-Object { $_.ToString('x2') })
}

$text = [IO.File]::ReadAllText($cargo)
$m = [regex]::Match($text, $verRx)
if (-not $m.Success) { throw "Keine Versionszeile in $cargo gefunden." }
$version = '{0}.{1}.{2}' -f $m.Groups[1].Value, $m.Groups[2].Value, $m.Groups[3].Value
$hash = Get-SourceHash

$oldHash = ''; $oldVer = ''
if (Test-Path -LiteralPath $state) {
    $p = ([IO.File]::ReadAllText($state)).Trim() -split '\|'
    $oldHash = $p[0]
    if ($p.Count -gt 1) { $oldVer = $p[1] }
}

if ($Mode -eq 'Done') {
    [IO.File]::WriteAllText($state, "$hash|$version`r`n", $utf8)
    exit 0
}

# Prepare: bisher gebaute .exe als alte Version aufheben (build\versionen), damit man zurueck kann
$exe = Join-Path $root 'KiCad Engineering Desktop.exe'
if ($oldVer -and (Test-Path -LiteralPath $exe)) {
    $arch = Join-Path $PSScriptRoot 'versionen'
    $dest = Join-Path $arch "KiCad Engineering Desktop $oldVer.exe"
    if (-not (Test-Path -LiteralPath $dest)) {
        New-Item -ItemType Directory -Force -Path $arch | Out-Null
        Copy-Item -LiteralPath $exe -Destination $dest
        Write-Host "Vorherige Version aufgehoben: build\versionen\KiCad Engineering Desktop $oldVer.exe"
    }
}

# Prepare: nur erhoehen, wenn sich etwas geaendert hat UND der letzte erfolgreiche Bau noch
# diese Nummer hatte (nach einem fehlgeschlagenen Bau wird also nicht doppelt gezaehlt)
if ($oldHash -and $hash -ne $oldHash -and $version -eq $oldVer) {
    $new = '{0}.{1}.{2}' -f $m.Groups[1].Value, $m.Groups[2].Value, ([int]$m.Groups[3].Value + 1)
    $text = ([regex]$verRx).Replace($text, "version = `"$new`"", 1)
    [IO.File]::WriteAllText($cargo, $text, $utf8)
    $c = [IO.File]::ReadAllText($conf)
    $c = ([regex]'"version"\s*:\s*"[^"]*"').Replace($c, "`"version`": `"$new`"", 1)
    [IO.File]::WriteAllText($conf, $c, $utf8)
    Write-Host "Version: $version -> $new (Aenderungen seit dem letzten Bau)"
} elseif (-not $oldHash) {
    Write-Host "Version: $version (erster Bau)"
} elseif ($hash -eq $oldHash) {
    Write-Host "Version: $version (keine Aenderungen seit dem letzten Bau)"
} else {
    Write-Host "Version: $version"
}
exit 0
