<#
  KiCad fuer diese Bibliothek einrichten (einmalig pro Rechner)

  Voraussetzung: KiCad 9.0 oder neuer ist installiert und GESCHLOSSEN.
  Aufruf:        KiCad Engineering Desktop -> Werkzeuge -> KiCad einrichten

  Was passiert:
   1. Pfadvariablen in KiCad setzen:
        KICAD_LIBRARY           = Bibliotheksordner (enthaelt symbols, footprints, ...)
        KICAD_USER_TEMPLATE_DIR = ${KICAD_LIBRARY}/templates
   2. Alle Symbolbibliotheken   (symbols\*.kicad_sym)  eintragen
   3. Alle Footprintbibliotheken (footprints\*.pretty) eintragen
      Name in KiCad = Dateiname ohne Endung, Pfad immer ${KICAD_LIBRARY}/...
   4. Seiteneinstellungen im Schaltplan: Haken bei "Firma" zum Uebertragen auf andere Blaetter setzen
  Vorhandene Eintraege mit gleichem Namen werden ersetzt, alle anderen bleiben.
  Gibt es noch keine Bibliothekstabelle (KiCad nie gestartet), kommen die Standardbibliotheken von KiCad mit hinein.
  Von jeder geaenderten Datei wird vorher eine Sicherung (.bak) angelegt.
  Das Skript kann beliebig oft ausgefuehrt werden.
#>
param(
    [string]$KicadVersion = "",     # leer = automatisch: neueste installierte KiCad-Version (z. B. 10.0)
    [string]$LibraryRoot = "",
    [string]$KicadDir = ""          # Ordner der Installation (enthaelt bin und share), leer = Standardordner
)
$ErrorActionPreference = "Stop"
$KED = [bool]$env:KED_HOST   # true, wenn das Skript aus KiCad Engineering Desktop gestartet wird

function Pause-End { if (-not $KED -and $Host.Name -eq "ConsoleHost") { try { Write-Host ""; Write-Host "Taste druecken zum Schliessen ..."; [void][Console]::ReadKey($true) } catch {} } }
function Write-Utf8([string]$Path, [string]$Text) { [IO.File]::WriteAllText($Path, $Text, (New-Object Text.UTF8Encoding $false)) }

# Bibliotheksordner suchen: vom Skriptordner aufwaerts bis zu einem Ordner mit "symbols" und "footprints"
function Find-LibraryRoot([string]$Start) {
    $d = $Start
    while ($d) {
        if ((Test-Path (Join-Path $d "symbols")) -and (Test-Path (Join-Path $d "footprints"))) { return $d }
        $p = Split-Path $d -Parent; if ($p -eq $d) { break }; $d = $p
    }
    throw "Bibliotheksordner nicht gefunden (Ordner mit 'symbols' und 'footprints'). Bitte -LibraryRoot angeben."
}
if (-not $LibraryRoot) { $LibraryRoot = Find-LibraryRoot $PSScriptRoot }
$Lib = (Resolve-Path $LibraryRoot).Path
$LibFwd = $Lib -replace '\\', '/'
# KiCad-Version (= Name des Einstellungsordners %APPDATA%\kicad\<Version>) aus den Installationen erkennen
if (-not $KicadVersion) {
    $vers = @()
    foreach ($pf in @($env:ProgramW6432, $env:ProgramFiles, ${env:ProgramFiles(x86)}, (Join-Path $env:LOCALAPPDATA "Programs"))) {
        if ($pf -and (Test-Path (Join-Path $pf "KiCad"))) {
            $vers += @(Get-ChildItem (Join-Path $pf "KiCad") -Directory | Where-Object { Test-Path (Join-Path $_.FullName "bin\kicad.exe") } | ForEach-Object { $_.Name })
        }
    }
    $best = $vers | Where-Object { $_ -match '^\d+\.\d+' } | Sort-Object { [version](($_ -split '\.')[0..1] -join '.') } -Descending | Select-Object -First 1
    if (-not $best) { $best = "10.0" }
    $KicadVersion = (($best -split '\.')[0..1] -join '.')
    Write-Host "KiCad-Version:   $KicadVersion (automatisch erkannt)" -ForegroundColor DarkGray
}
$Cfg = Join-Path $env:APPDATA "kicad\$KicadVersion"

Write-Host ""
Write-Host "Bibliothek:      $Lib" -ForegroundColor Cyan
Write-Host "KiCad-Einstellungen: $Cfg" -ForegroundColor Cyan
Write-Host ""

# KiCad darf nicht laufen: es ueberschreibt sonst beim Beenden die hier geschriebenen Einstellungen
$running = @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -match '^(kicad|eeschema|pcbnew|pl_editor|gerbview|bitmap2component|pcb_calculator)$' })
if ($running.Count) {
    $names = ($running | ForEach-Object { $_.ProcessName + '.exe' } | Sort-Object -Unique) -join ', '
    Write-Host "ABGEBROCHEN: KiCad ist noch geoeffnet ($names)." -ForegroundColor Red
    Write-Host "Es wurde nichts geaendert. Bitte KiCad vollstaendig schliessen und 'KiCad einrichten' erneut starten." -ForegroundColor Red
    Pause-End; exit 1
}
New-Item -ItemType Directory -Force -Path $Cfg | Out-Null

# ---- 1. Pfadvariablen --------------------------------------------------------
$common = Join-Path $Cfg "kicad_common.json"
if (Test-Path $common) {
    Copy-Item $common "$common.bak" -Force
    $j = Get-Content -Raw -Encoding UTF8 $common | ConvertFrom-Json
} else {
    $j = [pscustomobject]@{}
}
if (-not ($j.PSObject.Properties.Name -contains "environment") -or -not $j.environment) {
    $j | Add-Member -Force -NotePropertyName environment -NotePropertyValue ([pscustomobject]@{})
}
if (-not ($j.environment.PSObject.Properties.Name -contains "vars") -or -not $j.environment.vars) {
    $j.environment | Add-Member -Force -NotePropertyName vars -NotePropertyValue ([pscustomobject]@{})
}
$j.environment.vars | Add-Member -Force -NotePropertyName "KICAD_LIBRARY" -NotePropertyValue $LibFwd
$j.environment.vars | Add-Member -Force -NotePropertyName "KICAD_USER_TEMPLATE_DIR" -NotePropertyValue '${KICAD_LIBRARY}/templates'
Write-Utf8 $common ($j | ConvertTo-Json -Depth 100)
Write-Host "[OK] Pfadvariablen gesetzt" -ForegroundColor Green
Write-Host "     KICAD_LIBRARY           = $LibFwd"
Write-Host '     KICAD_USER_TEMPLATE_DIR = ${KICAD_LIBRARY}/templates'

# ---- 2./3. Bibliothekstabellen ----------------------------------------------
$Descr = @{
    "sym:Widerstand"           = "Chip resistors 0402-0603 (thick film, thin film, 0 Ohm jumpers)"
    "sym:Kondensator"          = "MLCC capacitors 0201-1210"
    "sym:ELKO"                 = "Polarized capacitors (tantalum polymer, aluminum polymer, electrolytic)"
    "sym:Shunt"                = "Current sense shunt resistors 1206/2512 (metal alloy)"
    "sym:Sicherung"            = "Fuses: PTC resettable fuses 1206/1812/2920, fuse holders 5x20 and mini blade"
    "sym:Ferrit"               = "Ferrite beads 0402-1812 (multilayer, 100mA-8A)"
    "sym:Batterie"             = "CR2032 coin cell holders (SMD retainer and holders)"
    "sym:Mechanik"             = "Mechanical / board-only items, not populated: fiducials, test points, programming pads (AVR ISP, ARM SWD)"
    "sym:Power"                = "Power supply symbols (+24V ... +0V8, VCC, VDD, VBAT, VIN, VSYS, VUSB, VCON)"
    "sym:Ground"               = "Ground symbols (GND, CGND, AGND, DGND, BATGND)"
    "sym:Power-Flag"           = "PWR_FLAG symbol for ERC"
    "sym:Microcontroller"      = "Microcontrollers and MCU modules (AVR ATmega/ATtiny incl. ATmega128RFA1, Raspberry Pi RP2040/RP2350/RP2354, Microchip SAM D21/D51/C21, STM32F030, Espressif ESP32-C61, ESP32-S3-WROOM-1)"
    "sym:Steckverbinder"       = "Connectors (USB-C, USB-A 2.0/3.0 single and stacked, HDMI, DisplayPort, pin headers 1x10/1x15/1x20, Faston tab)"
    "sym:Taster"               = "Tactile switches SPST (top and side actuated)"
    "sym:LED"                  = "Indicator LEDs 0603/0805 (red, orange, yellow, green, blue, white), white 2835 (OSRAM DURIS E), RGB LEDs"
    "sym:Diode"                = "Diodes (Schottky single/dual, TVS/ESD)"
    "sym:Transistor"           = "MOSFETs N/P-channel (SOT-23, SC-70, TO-252, DFN 3x3, DFN 5x6)"
    "sym:Spannungsregler"      = "Voltage regulators (LDO AMS1117)"
    "sym:Taktgeber"            = "Clock sources: crystals, crystal oscillators (XO, CMOS) and ceramic resonators"
    "sym:Peripherie"           = "Peripheral ICs (USB-UART interface FT232RQ)"
    "fp:Widerstand"            = "Chip resistor footprints 0402/0603 (KiCad 10.0.8 originals)"
    "fp:Kondensator"           = "MLCC footprints 0201-1210 (KiCad 10.0.8 originals)"
    "fp:ELKO"                  = "Polarized capacitor footprints: tantalum, aluminum SMD, radial THT (KiCad 10.0.8 originals)"
    "fp:Shunt"                 = "Current sense shunt footprints per manufacturer land patterns"
    "fp:Sicherung"             = "Fuse and fuse holder footprints per manufacturer land patterns"
    "fp:Ferrit"                = "Ferrite bead footprints 0402-1812"
    "fp:Batterie"              = "CR2032 coin cell holders (SMD retainer and holders)"
    "fp:Mechanik"              = "Board-only footprints: fiducials, test points, programming pads for pogo-pin adapters"
    "fp:Microcontroller"       = "Microcontroller packages (TQFP-32, LQFP-48, QFN-20/40/48/56/60/64/80, ESP32-S3-WROOM-1)"
    "fp:Steckverbinder"        = "Connector footprints (USB-C, USB-A 2.0/3.0, HDMI, DisplayPort, pin headers, Faston tab)"
    "fp:Taster"                = "Tactile switch footprints (SMD 3x4 to 6x6 mm, side push)"
    "fp:LED"                   = "LED packages 0603, 0805, 2835 (OSRAM), RGB 1616/3227/3528/side view"
    "fp:Diode"                 = "Diode packages (SOD-123, SOD-523, SOT-23, SMA, SMB-FL)"
    "fp:Transistor"            = "Transistor packages (SOT-23, SOT-323, TO-252, PowerDI3333-8, TDSON-8, KiCad 10.0.8 originals)"
    "fp:Spannungsregler"       = "Voltage regulators (SOT-223)"
    "fp:Taktgeber"             = "Clock source packages: crystals SMD 2016/3215/3225, oscillators SMD 2016/3225, Murata ceramic resonators CSTNE/CSTCR"
    "fp:Peripherie"            = "Peripheral IC packages (QFN-32)"
}

# KiCad legt die Tabellen mit seinen Standardbibliotheken nur an, solange sie fehlen. Beim ersten Anlegen gehoeren sie
# deshalb dazu: ab KiCad 10 als Verweis auf die mitgelieferte Tabelle (Typ "Table"), davor als Kopie ihrer Eintraege.
function Get-StockLines([string]$TableFile) {
    $dirs = @($KicadDir)
    foreach ($pf in @($env:ProgramW6432, $env:ProgramFiles, $(if ($env:LOCALAPPDATA) { Join-Path $env:LOCALAPPDATA "Programs" }))) {
        if ($pf) { $dirs += Join-Path $pf "KiCad\$KicadVersion" }
    }
    foreach ($d in $dirs) {
        if (-not $d) { continue }
        $f = Join-Path $d "share\kicad\template\$TableFile"
        if (-not (Test-Path $f)) { continue }
        if ([int]($KicadVersion -split '\.')[0] -ge 10) {
            return @('(lib (name "KiCad")(type "Table")(uri "{0}")(options "")(descr "KiCad Default Libraries"))' -f ($f -replace '\\', '/'))
        }
        return @(Get-Content -Encoding UTF8 $f)
    }
    Write-Host "     Hinweis: Standardbibliotheken von KiCad nicht gefunden ($TableFile)" -ForegroundColor Yellow
    return @()
}

function Update-LibTable([string]$TableFile, [string]$Root, [string]$Kind, $Entries) {
    $path = Join-Path $Cfg $TableFile
    $keep = @(); $version = "(version 7)"
    $names = $Entries | ForEach-Object { $_.Name }
    if (Test-Path $path) {
        Copy-Item $path "$path.bak" -Force
        $lines = @(Get-Content -Encoding UTF8 $path)
    } else {
        $lines = @(Get-StockLines $TableFile)
    }
    foreach ($line in $lines) {
        $t = $line.Trim()
        if ($t -match '^\(version\s+\d+\)$') { $version = $t; continue }
        $m = [regex]::Match($t, '^\(lib\s+\(name\s+"?([^")]+)"?\)')
        if ($m.Success) {
            # geloeschte Bibliotheken dieser Library nicht weiter eintragen
            $own = $t -match '\(uri\s+"?\$\{KICAD_LIBRARY\}/(symbols|footprints)/'
            if ($names -notcontains $m.Groups[1].Value -and -not $own) { $keep += "  " + $t }
        }
    }
    $out = @("($Root", "  $version") + $keep
    foreach ($e in $Entries) {
        $d = $Descr["${Kind}:$($e.Name)"]; if (-not $d) { $d = "" }
        $out += ('  (lib (name "{0}")(type "KiCad")(uri "{1}")(options "")(descr "{2}"))' -f $e.Name, $e.Uri, $d)
    }
    $out += ")"
    Write-Utf8 $path (($out -join "`n") + "`n")
}

$sym = @(Get-ChildItem -Path (Join-Path $Lib "symbols") -Filter *.kicad_sym -File -ErrorAction SilentlyContinue | Sort-Object Name | ForEach-Object {
    [pscustomobject]@{ Name = $_.BaseName; Uri = '${KICAD_LIBRARY}/symbols/' + $_.Name } })
$fp = @(Get-ChildItem -Path (Join-Path $Lib "footprints") -Filter *.pretty -Directory -ErrorAction SilentlyContinue | Sort-Object Name | ForEach-Object {
    [pscustomobject]@{ Name = ($_.Name -replace '\.pretty$', ''); Uri = '${KICAD_LIBRARY}/footprints/' + $_.Name } })

Update-LibTable "sym-lib-table" "sym_lib_table" "sym" $sym
Write-Host ("[OK] {0} Symbolbibliotheken eingetragen: {1}" -f $sym.Count, (($sym | ForEach-Object { $_.Name }) -join ", ")) -ForegroundColor Green
Update-LibTable "fp-lib-table" "fp_lib_table" "fp" $fp
Write-Host ("[OK] {0} Footprintbibliotheken eingetragen: {1}" -f $fp.Count, (($fp | ForEach-Object { $_.Name }) -join ", ")) -ForegroundColor Green

# ---- 4. Seiteneinstellungen im Schaltplan ------------------------------------
# Nur dieser eine Wert wird im Text geaendert, damit alle anderen Einstellungen Zeichen fuer Zeichen gleich bleiben.
function Set-CompanyExport([string]$Path) {
    if (-not (Test-Path $Path)) {
        # KiCad noch nie gestartet: fehlende Werte ergaenzt KiCad selbst, die Formatnummer 3 gilt fuer KiCad 9 und 10
        Write-Utf8 $Path "{`n  `"meta`": {`n    `"filename`": `"eeschema.json`",`n    `"version`": 3`n  },`n  `"page_settings`": {`n    `"export_company`": true`n  }`n}`n"
        return
    }
    $text = [IO.File]::ReadAllText($Path)
    $s = $text | ConvertFrom-Json
    if ($s -isnot [Management.Automation.PSCustomObject]) { throw "unbekannter Aufbau" }
    if ($s.page_settings.export_company -eq $true) { return }
    $key = [regex]'("export_company"\s*:\s*)(false|null)'
    $block = [regex]'("page_settings"\s*:\s*\{)(\s*\})?'
    if ($key.Matches($text).Count -eq 1) {
        $new = $key.Replace($text, '${1}true')
    } elseif ($block.Matches($text).Count -eq 1) {
        $new = $block.Replace($text, { param($m) $m.Groups[1].Value + "`n    `"export_company`": true" + $(if ($m.Groups[2].Success) { "`n  }" } else { "," }) })
    } else {
        $rest = $text.Substring($text.IndexOf('{') + 1)
        $new = "{`n  `"page_settings`": {`n    `"export_company`": true`n  }" + $(if ($rest.Trim() -eq '}') { "`n" } else { "," }) + $rest
    }
    if (($new | ConvertFrom-Json).page_settings.export_company -ne $true) { throw "Eintrag nicht gefunden" }
    Copy-Item $Path "$Path.bak" -Force
    Write-Utf8 $Path $new
}
try {
    Set-CompanyExport (Join-Path $Cfg "eeschema.json")
    Write-Host '[OK] Seiteneinstellungen: "Firma" wird auf andere Blaetter uebertragen' -ForegroundColor Green
} catch {
    # kein Grund zum Abbruch, die Bibliothek ist eingerichtet
    Write-Host ('     Hinweis: Der Haken bei "Firma" in den Seiteneinstellungen wurde nicht gesetzt: ' + $_.Exception.Message) -ForegroundColor Yellow
}

# Git: Zeilenende-Warnungen ("LF will be replaced by CRLF") abschalten, die Git GUI als Fehler anzeigt
$git = Get-Command git.exe -ErrorAction SilentlyContinue
if ($git -and (Test-Path (Join-Path $Lib ".git"))) {
    & $git.Source -C $Lib config core.safecrlf false
    Write-Host "[OK] Git: core.safecrlf = false (keine Zeilenende-Warnungen mehr)" -ForegroundColor Green
}
Write-Host ""
Write-Host "Fertig. KiCad kann jetzt gestartet werden." -ForegroundColor Cyan
Pause-End
