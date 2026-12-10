<#
  KiCad Engineering Desktop neu bauen, waehrend das Programm geoeffnet bleibt
  (Einstellungen -> Version -> Neu bauen bzw. Update installieren).
  Ruft <Quellcode>\build\build.cmd /imlaufenden /ohnepause auf; die Ausgabe erscheint im Programm.
  Die laufende .exe wird dabei umbenannt (".alt.exe") und durch die neue ersetzt; die neue Version
  gilt nach dem naechsten Start.
#>
param([string]$LibraryRoot = "")
$ErrorActionPreference = "Continue"
if (-not $LibraryRoot) { $LibraryRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")).Path }
# build.cmd im Quellcode-Ordner: neben diesem Skript (<Quellcode>\scripts), sonst laut source.txt im
# Installationsordner, sonst Dokumente\KiCad\kicad-engineering-desktop
$cmd = Join-Path $PSScriptRoot "..\build\build.cmd"
$inst = if ($env:KED_INSTALL_DIR) { $env:KED_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA "Programs\KiCadEngineeringDesktop" }
$q = Join-Path $inst "source.txt"
if (-not (Test-Path -LiteralPath $cmd) -and (Test-Path -LiteralPath $q)) { $cmd = Join-Path ([IO.File]::ReadAllText($q).Trim()) "build\build.cmd" }
if (-not (Test-Path -LiteralPath $cmd)) { $cmd = Join-Path $env:USERPROFILE "Documents\KiCad\kicad-engineering-desktop\build\build.cmd" }
if (-not (Test-Path -LiteralPath $cmd)) {
    Write-Host "FEHLER: build.cmd nicht gefunden: $cmd" -ForegroundColor Red
    exit 1
}
Write-Host "Baue das Programm neu ($cmd)." -ForegroundColor Cyan
Write-Host "Das Programm bleibt geoeffnet; der Bau dauert je nach Aenderung einige Sekunden bis Minuten." -ForegroundColor DarkGray
Write-Host ""
& $cmd /imlaufenden /ohnepause 2>&1 | ForEach-Object {
    $l = "$_"
    if ($l -match '^\s*error(\[|:)|FEHLER|konnte nicht') { Write-Host $l -ForegroundColor Red }
    elseif ($l -match '^\s*warning') { Write-Host $l -ForegroundColor Yellow }
    elseif ($l -match '^\s*(Compiling|Finished|Fertig|Version)') { Write-Host $l -ForegroundColor Green }
    else { Write-Host $l }
}
$code = $LASTEXITCODE
if ($code -ne 0) { Write-Host ""; Write-Host "FEHLER: Bauen fehlgeschlagen (Code $code)." -ForegroundColor Red }
exit $code
