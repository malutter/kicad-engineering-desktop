<#
  KiCad Engineering Desktop neu bauen, waehrend das Programm geoeffnet bleibt
  (Einstellungen -> Version -> Neu bauen bzw. Update installieren).
  Ruft build\build.cmd /imlaufenden /ohnepause auf; die Ausgabe erscheint im Programm.
  Die laufende .exe wird dabei umbenannt (".alt.exe") und durch die neue ersetzt; die neue Version
  gilt nach dem naechsten Start.
#>
param([string]$LibraryRoot = "")
$ErrorActionPreference = "Continue"
# eigenes Repository: build\build.cmd liegt neben scripts\; sonst (alte Ablage) unter <Bibliothek>\.misc\app-tauri
$cmd = Join-Path (Split-Path $PSScriptRoot -Parent) "build\build.cmd"
if (-not (Test-Path -LiteralPath $cmd)) {
    if (-not $LibraryRoot) { $LibraryRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")).Path }
    $cmd = Join-Path $LibraryRoot ".misc\app-tauri\build\build.cmd"
}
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
