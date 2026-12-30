<#
  Stueckliste (BOM) eines KiCad-Schaltplans exportieren

  Erzeugt neben dem Schaltplan im Unterordner "bom" die mit -Dateien gewaehlten Listen:
    LCSC    <Projekt>_LCSC.csv     Stueckliste zum Hochladen im LCSC-BOM-Tool (lcsc.com/bom):
                                   Quantity (= Menge pro Platine x Anzahl Platinen), LCSC Part Number,
                                   Manufacture Part Number, Manufacturer, Comment, Designator, Footprint
    BOM     <Projekt>_BOM.csv      Kostenuebersicht mit Hersteller, MPN, LCSC, Lieferant, Lagerbestand, eigenem Lager,
                                   Einzelpreis, Zeilensumme und Gesamtsumme (fuer Excel, Trennzeichen ;)
    Mouser  <Projekt>_Mouser.csv   Bestellliste fuer das Mouser-BOM-Tool
    JLCPCB  <Projekt>_JLCPCB.csv   Bestueckungs-Stueckliste im JLCPCB-Format (PCBA):
                                   Comment, Designator, Footprint, LCSC Part # (Mengen pro Platine)
  Fiducials und Testpunkte sind keine Bauteile und stehen in keiner dieser Listen.

  - Preise und Lagerbestaende kommen aus der aktuellen Bibliothek (<LIBRARY>\symbols, per LCSC-Nummer, ohne
    LCSC-Nummer per MPN und Hersteller). Fehlt der Preis von LCSC, gilt der von Mouser. Die Werte sind
    so, wie Check_Prices sie zuletzt eingetragen hat. (Der Feldname "Price LCSC (EUR, <Menge> pcs)"
    enthaelt ein Komma und laesst sich deshalb nicht direkt ueber kicad-cli exportieren.)
  - Bauteile mit "Nicht bestuecken" (DNP) oder "Von Stueckliste ausschliessen" werden weggelassen.
  - Gruppiert wird nach LCSC-Nummer, Wert und Footprint, ohne LCSC-Nummer auch nach MPN und Hersteller.

  Aufruf:  KiCad Engineering Desktop -> Werkzeuge -> BOM erzeugen
           (oder Schaltplan/Projekt auf "KiCadEngineeringDesktop.exe" ziehen)
           Optionen: -Platinen 10  (Anzahl Platinen: Bestellmenge je Position = Menge pro Platine x Platinen)
                     -Dateien "LCSC,BOM,Mouser,JLCPCB"  (welche Listen; Standard LCSC,BOM)
                     -KeinOrdner   (Ausgabeordner am Ende nicht oeffnen)
#>
param(
    [Parameter(Position = 0)][string]$Pfad = "",
    [int]$Platinen = 0,
    [string]$LibraryRoot = "",
    [ValidateSet("LCSC")][string]$Format = "LCSC",
    [string]$EigenesLager = "",    # JSON-Datei mit eigenem Bestand (LCSC-Nummer oder Bibliothek:Symbol -> Stueck); wird von der Bestellmenge abgezogen
    [switch]$MouserListe,          # zusaetzlich <Projekt>_Mouser.csv fuer das Mouser-BOM-Tool (wie "Mouser" in -Dateien)
    [string]$Dateien = "",         # Komma-Liste: LCSC, BOM, Mouser, JLCPCB (leer = LCSC,BOM)
    [switch]$KeinOrdner
)
$ErrorActionPreference = "Stop"
$KED = [bool]$env:KED_HOST   # true, wenn das Skript aus KiCad Engineering Desktop gestartet wird
$Inv = [Globalization.CultureInfo]::InvariantCulture
$De = [Globalization.CultureInfo]::GetCultureInfo("de-DE")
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
$want = @{}
foreach ($d in (($(if ($Dateien) { $Dateien } else { "LCSC,BOM" })) -split '[,;\s]+')) { if ($d) { $want[$d.Trim().ToUpperInvariant()] = $true } }
if ($MouserListe) { $want["MOUSER"] = $true }

try {
    if (-not ($want["LCSC"] -or $want["BOM"] -or $want["MOUSER"] -or $want["JLCPCB"])) { throw "keine Datei zum Erzeugen gewaehlt" }
    # ---- 1. Schaltplan bestimmen ---------------------------------------------------------
    if (-not $Pfad -and $KED) { throw "kein Schaltplan angegeben" }
    if (-not $Pfad) {
        Add-Type -AssemblyName System.Windows.Forms
        $dlg = New-Object System.Windows.Forms.OpenFileDialog
        $dlg.Title = "KiCad-Schaltplan oder -Projekt waehlen"
        $dlg.Filter = "KiCad-Schaltplan/Projekt (*.kicad_sch;*.kicad_pro)|*.kicad_sch;*.kicad_pro"
        if ($dlg.ShowDialog() -ne [System.Windows.Forms.DialogResult]::OK) { throw "keine Datei gewaehlt" }
        $Pfad = $dlg.FileName
    }
    $Pfad = (Resolve-Path -LiteralPath $Pfad).Path
    if (Test-Path -LiteralPath $Pfad -PathType Container) {
        $pro = @(Get-ChildItem -LiteralPath $Pfad -Filter "*.kicad_pro")
        if ($pro.Count -ne 1) { throw "im Ordner wurde keine eindeutige .kicad_pro gefunden" }
        $Pfad = $pro[0].FullName
    }
    if ($Pfad -like "*.kicad_pro") { $Pfad = [IO.Path]::ChangeExtension($Pfad, ".kicad_sch") }
    if (-not ($Pfad -like "*.kicad_sch") -or -not (Test-Path -LiteralPath $Pfad)) { throw "Schaltplan nicht gefunden: $Pfad" }
    $name = [IO.Path]::GetFileNameWithoutExtension($Pfad)
    $pdir = Split-Path $Pfad -Parent
    if ((Split-Path $pdir -Leaf) -ieq "cad-data") {
        $outDir = Join-Path (Split-Path $pdir -Parent) "production\bom"      # <Projekt>\<Revision>\production\bom
    } else {
        $outDir = Join-Path $pdir "production\bom"
        if (-not (Test-Path -LiteralPath (Join-Path $pdir "production")) -and (Test-Path -LiteralPath (Join-Path $pdir "bom"))) { $outDir = Join-Path $pdir "bom" }   # alte Projektstruktur
    }
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    Write-Host "Schaltplan: $Pfad"

    if ($Platinen -le 0 -and $KED) { $Platinen = 1 }
    if ($Platinen -le 0) {
        $a = Read-Host "Anzahl Platinen [1]"
        $Platinen = 1; if ($a -match '^\s*(\d+)\s*$' -and [int]$Matches[1] -gt 0) { $Platinen = [int]$Matches[1] }
    }

    # ---- 2. kicad-cli suchen -------------------------------------------------------------
    $cli = $env:KED_KICAD_CLI   # vom Programm gefunden
    if (-not $cli -or -not (Test-Path -LiteralPath $cli)) { $cli = (Get-Command kicad-cli.exe -ErrorAction SilentlyContinue | Select-Object -First 1).Source }
    if (-not $cli) {
        $cands = @()
        foreach ($pf in @($env:ProgramFiles, ${env:ProgramFiles(x86)}, (Join-Path $env:LOCALAPPDATA "Programs"))) {
            if ($pf -and (Test-Path (Join-Path $pf "KiCad"))) { $cands += @(Get-ChildItem (Join-Path $pf "KiCad") -Directory | ForEach-Object { Join-Path $_.FullName "bin\kicad-cli.exe" } | Where-Object { Test-Path $_ }) }
        }
        $cli = $cands | Sort-Object { try { [version](Split-Path (Split-Path (Split-Path $_ -Parent) -Parent) -Leaf) } catch { [version]"0.0" } } -Descending | Select-Object -First 1
    }
    if (-not $cli) { throw "kicad-cli.exe nicht gefunden (KiCad installiert?)" }
    Write-Host "kicad-cli:  $cli" -ForegroundColor DarkGray

    # Argumente selbst zusammensetzen, damit auch leere Werte ("") korrekt ankommen
    function Invoke-KiCadCli([string[]]$CliArgs) {
        $q = foreach ($x in $CliArgs) { '"' + ($x -replace '(\\*)"', '$1$1\"' -replace '(\\+)$', '$1$1') + '"' }
        $psi = New-Object Diagnostics.ProcessStartInfo
        $psi.FileName = $cli; $psi.Arguments = ($q -join " ")
        $psi.UseShellExecute = $false; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
        $pr = [Diagnostics.Process]::Start($psi)
        $so = $pr.StandardOutput.ReadToEnd(); $se = $pr.StandardError.ReadToEnd(); $pr.WaitForExit()
        if ($pr.ExitCode -ne 0) { throw ("kicad-cli Fehler {0}: {1} {2}" -f $pr.ExitCode, $so.Trim(), $se.Trim()) }
    }

    # ---- 3. Rohdaten aus dem Schaltplan holen ----------------------------------------------
    $tmp = Join-Path $env:TEMP ("bom_" + [guid]::NewGuid().ToString("N") + ".csv")
    Invoke-KiCadCli @("sch", "export", "bom", "--output", $tmp,
        "--fields", 'Reference,Value,Footprint,${QUANTITY},LCSC,MPN,Manufacturer,Mouser',
        "--labels", "Ref,Value,Footprint,Qty,LCSC,MPN,Manufacturer,Mouser",
        "--group-by", "LCSC,MPN,Manufacturer,Value,Footprint", "--exclude-dnp",
        "--field-delimiter", ",", "--string-delimiter", '"', "--ref-delimiter", ", ", "--ref-range-delimiter", "", $Pfad)
    $rows = @(Import-Csv -LiteralPath $tmp -Encoding UTF8)
    Remove-Item -ErrorAction SilentlyContinue $tmp

    # ---- 3b. Bauteilstatus (EOL, NRND, Gesperrt) ------------------------------------------
    $stIssues = @(); $stByRef = @{}
    $stScript = Join-Path $PSScriptRoot "KED_Status.ps1"
    if (Test-Path -LiteralPath $stScript) {
        . $stScript
        $stIssues = @(Get-PartStatusIssues $LibraryRoot $Pfad)
        $stByRef = Get-PartStatusByRef $stIssues
    }
    if (Get-Command Merge-KedBomRows -ErrorAction SilentlyContinue) { $rows = @(Merge-KedBomRows $rows) }
    # Fiducials und Testpunkte gehoeren in keine Stueckliste
    if (Get-Command Test-KedNonPart -ErrorAction SilentlyContinue) {
        $np = @($rows | Where-Object { Test-KedNonPart $_.Ref $_.Value $_.Footprint })
        if ($np.Count) {
            $rows = @($rows | Where-Object { -not (Test-KedNonPart $_.Ref $_.Value $_.Footprint) })
            Write-Host ("Nicht in der Stueckliste (Fiducials/Testpunkte): {0}" -f (($np | ForEach-Object { $_.Ref }) -join ", ")) -ForegroundColor DarkGray
        }
    }
    if ($rows.Count -eq 0) { throw "Stueckliste ist leer" }

    # ---- 4. Aktuelle Preise und Lagerbestaende aus der Bibliothek -------------------------
    $libInfo = @{}   # LCSC-Nummer -> Angaben
    $byMpn = @{}     # MPN -> Liste der Angaben
    function Get-MpnKey([string]$s) { $t = ($s -replace '[\s-]+', '').ToUpperInvariant(); if ($t -match '^(~|\?|N/?A|NONE|SEEDATASHEET)?$') { return "" }; return $t }
    # erstes Wort des Herstellers: "Ebyte" = "EBYTE (Chengdu ...)"
    function Get-MakerKey([string]$s) { return @($s.Trim().ToLowerInvariant() -split '[^\p{L}\p{N}]+' | Where-Object { $_ })[0] }
    $symDir = Join-Path $LibraryRoot "symbols"
    if (Test-Path $symDir) {
        foreach ($f in Get-ChildItem -Path $symDir -Filter "*.kicad_sym") {
            $txt = [IO.File]::ReadAllText($f.FullName, [Text.Encoding]::UTF8)
            $heads = [regex]::Matches($txt, '(?m)^\t\(symbol "([^"]+)"')
            for ($k = 0; $k -lt $heads.Count; $k++) {
                $end = if ($k + 1 -lt $heads.Count) { $heads[$k + 1].Index } else { $txt.Length }
                $blk = $txt.Substring($heads[$k].Index, $end - $heads[$k].Index)
                $l = [regex]::Match($blk, '\(property "LCSC" "(C\d+)"').Groups[1].Value
                $mk = Get-MpnKey ([regex]::Match($blk, '\(property "MPN" "([^"]*)"').Groups[1].Value)
                if (-not $l -and -not $mk) { continue }
                $e = [pscustomobject]@{
                    Key = $f.BaseName + ":" + $heads[$k].Groups[1].Value; LCSC = $l
                    Maker = Get-MakerKey ([regex]::Match($blk, '\(property "Manufacturer" "([^"]*)"').Groups[1].Value)
                    Price = [regex]::Match($blk, '\(property "Price (?:LCSC )?\(EUR, \d+ pcs\)" "([^"]*)"').Groups[1].Value
                    Qty   = [regex]::Match($blk, '\(property "Price (?:LCSC )?\(EUR, (\d+) pcs\)"').Groups[1].Value
                    Stock = [regex]::Match($blk, '\(property "Stock \(LCSC\)" "([^"]*)"').Groups[1].Value
                    Mouser = [regex]::Match($blk, '\(property "Mouser" "([^"]*)"').Groups[1].Value
                    MPrice = [regex]::Match($blk, '\(property "Price Mouser \(EUR, \d+ pcs\)" "([^"]*)"').Groups[1].Value
                    MQty   = [regex]::Match($blk, '\(property "Price Mouser \(EUR, (\d+) pcs\)"').Groups[1].Value
                    MStock = [regex]::Match($blk, '\(property "Stock \(Mouser\)" "([^"]*)"').Groups[1].Value
                }
                # LCSC fuehrt die Nummer nicht: ein alter Preis zaehlt nicht mehr
                if ($e.Stock -match '^\s*nicht gelistet') { $e.Price = ""; $e.Qty = "" }
                if ($l -and -not $libInfo.ContainsKey($l)) { $libInfo[$l] = $e }
                if ($mk) { $byMpn[$mk] = @($byMpn[$mk] | Where-Object { $_ }) + $e }
            }
        }
    }
    # Bauteil der Bibliothek zu einer Zeile: LCSC-Nummer, sonst MPN mit Hersteller, sonst eine eindeutige MPN
    function Find-LibInfo($r) {
        $lc = ([string]$r.LCSC).Trim()
        if ($lc -and $libInfo.ContainsKey($lc)) { return $libInfo[$lc] }
        $mk = Get-MpnKey ([string]$r.MPN)
        if (-not $mk -or -not $byMpn.ContainsKey($mk)) { return $null }
        $hits = @($byMpn[$mk] | Where-Object { -not $lc -or -not $_.LCSC })
        $man = Get-MakerKey ([string]$r.Manufacturer)
        $same = @($hits | Where-Object { $man -and $_.Maker -eq $man })
        if ($same.Count) { return $same[0] }
        if ($hits.Count -eq 1 -and (-not $man -or -not $hits[0].Maker)) { return $hits[0] }
        return $null
    }
    function Get-Number([string]$s) {
        $m = [regex]::Match($s, '\d+(?:[.,]\d+)?'); if (-not $m.Success) { return $null }
        return [double]::Parse($m.Value.Replace(",", "."), $Inv)
    }

    # ---- 4b. Eigenes Lager (KiCad Engineering Desktop: %APPDATA%\KiCadEngineeringDesktop\stock.json) -------------
    $own = New-Object System.Collections.Hashtable ([StringComparer]::Ordinal)   # Gross- und Kleinschreibung zaehlt (R_1m ist nicht R_1M)
    if ($EigenesLager -and (Test-Path -LiteralPath $EigenesLager)) {
        $oj = [IO.File]::ReadAllText($EigenesLager, [Text.Encoding]::UTF8)
        foreach ($m in [regex]::Matches($oj, '"((?:[^"\\]|\\.)*)"\s*:\s*(-?\d+)')) { $own[[regex]::Unescape($m.Groups[1].Value)] = [int]$m.Groups[2].Value }
        Write-Host ("Eigenes Lager: {0} Bauteile erfasst, Bestand wird von der Bestellmenge abgezogen" -f $own.Count)
    }
    # Schluessel wie im Programm: LCSC-Nummer, sonst "Bibliothek:Symbol". Mehrere Zeilen desselben Bauteils teilen sich den Bestand
    $ownLeft = $own.Clone()
    foreach ($r in $rows) {
        $e = Find-LibInfo $r
        $ok = ([string]$r.LCSC).Trim()
        if ((-not $ok -or -not $own.ContainsKey($ok)) -and $e) { $ok = $(if ($e.LCSC) { $e.LCSC } else { $e.Key }) }
        $need = [int](Get-Number $r.Qty) * $Platinen
        $has = $(if ($ok -and $own.ContainsKey($ok)) { $own[$ok] } else { $null })
        $take = $(if ($null -ne $has) { [math]::Min($need, [math]::Max(0, $ownLeft[$ok])) } else { 0 })
        if ($take) { $ownLeft[$ok] -= $take }
        $r | Add-Member -NotePropertyMembers @{ Lib = $e; Own = $has; Order = $need - $take } -Force
    }

    # ---- 5. Stueckliste mit Preisen schreiben --------------------------------------------
    $q = { param($v) '"' + ([string]$v).Replace('"', '""') + '"' }
    $hdr = @("Pos", "Anzahl/Platine")
    if ($Platinen -gt 1) { $hdr += "Anzahl gesamt ($Platinen Platinen)" }
    $hdr += @("Referenzen", "Wert", "Footprint", "Hersteller", "MPN", "LCSC", "Status", "Lieferant", "Lager", "Eigenes Lager", "Einzelpreis EUR", "Summe EUR")
    $lines = @(($hdr | ForEach-Object { & $q $_ }) -join ";")
    $total = 0.0; $pos = 0; $nParts = 0; $warn = @(); $noPrice = @(); $sup = @{}
    foreach ($r in $rows) {
        $pos++
        $qty = [int](Get-Number $r.Qty); $need = $qty * $Platinen; $nParts += $qty
        $lc = ([string]$r.LCSC).Trim()
        $e = $r.Lib
        $lPrice = $(if ($e) { Get-Number $e.Price }); $mPrice = $(if ($e) { Get-Number $e.MPrice })
        $lStock = $(if ($e) { Get-Number (($e.Stock -split '\(')[0]) }); $mStock = $(if ($e) { Get-Number (($e.MStock -split '\(')[0]) })
        # LCSC, wenn LCSC das Teil fuehrt; ohne Preis von LCSC gilt Mouser
        $listed = $lc -and -not ($e -and $e.Stock -match '^\s*nicht gelistet')
        $atMouser = $null -ne $mPrice -or $null -ne $mStock
        $lief = $(if ($listed -and ($null -ne $lPrice -or $null -eq $mPrice)) { "LCSC" } elseif ($atMouser) { "Mouser" } else { "kein Lieferant" })
        $price = $(if ($lief -eq "LCSC") { $lPrice } elseif ($lief -eq "Mouser") { $mPrice })
        $stock = $(if ($lief -eq "LCSC") { $lStock } elseif ($lief -eq "Mouser") { $mStock })
        if ($null -ne $price) { $sup[$lief] = $true } else { $noPrice += $r.Ref }
        $sum = if ($null -ne $price) { [math]::Round($price * $need, 4) } else { $null }
        if ($null -ne $sum) { $total += $sum }
        if (-not $lc) { $warn += "ohne LCSC-Nummer: $($r.Ref) ($($r.Value))" }
        elseif (-not $listed) { $warn += "bei LCSC nicht gelistet: $($r.Ref) ($lc)" }
        if ($null -eq $price) { $warn += "ohne Preis, nicht in der Summe enthalten: $($r.Ref) ($(if ($r.MPN) { $r.MPN } else { $r.Value }))" }
        $most = @($lStock, $mStock | Where-Object { $null -ne $_ } | Sort-Object -Descending)
        if ($r.Order -gt 0) {
            if ($most.Count -and $most[0] -lt $r.Order) { $warn += "Lager reicht nicht: $($r.Ref) ($(if ($lc) { $lc } else { $r.MPN })) braucht $($r.Order), Lager $($most[0])" }
            elseif ($lief -eq "kein Lieferant") { $warn += "kein Lieferant: $($r.Ref) ($(if ($r.MPN) { $r.MPN } else { $r.Value })), es fehlen $($r.Order)" }
        }
        $cells = @($pos, $qty)
        if ($Platinen -gt 1) { $cells += $need }
        $cells += @($r.Ref, $r.Value, ($r.Footprint -replace '^[^:]*:', ''), $r.Manufacturer, $r.MPN, $lc,
            $(if ($stByRef.Count) { Get-WorstStatus $stByRef $r.Ref } else { "" }),
            $lief,
            $(if ($null -ne $stock) { $stock.ToString("N0", $De) } else { "" }),
            $(if ($null -ne $r.Own) { ([int]$r.Own).ToString("N0", $De) } else { "" }),
            $(if ($null -ne $price) { $price.ToString("0.0000", $De) } else { "" }),
            $(if ($null -ne $sum) { $sum.ToString("0.00", $De) } else { "" }))
        $lines += (($cells | ForEach-Object { & $q $_ }) -join ";")
    }
    $empty = @(1..($hdr.Count - 1) | ForEach-Object { "" })
    $sumRow = $empty.Clone(); $sumRow[$hdr.Count - 2] = "Summe"; $sumRow += $total.ToString("0.00", $De)
    $lines += ""; $lines += (($sumRow | ForEach-Object { & $q $_ }) -join ";")
    if ($Platinen -gt 1) {
        $perRow = $empty.Clone(); $perRow[$hdr.Count - 2] = "pro Platine"; $perRow += ($total / $Platinen).ToString("0.00", $De)
        $lines += (($perRow | ForEach-Object { & $q $_ }) -join ";")
    }
    $qtys = @($rows | Where-Object { $_.Lib } | ForEach-Object { $_.Lib.Qty; if ($sup["Mouser"]) { $_.Lib.MQty } } | Where-Object { $_ } | Select-Object -Unique)
    $qtyText = if ($qtys.Count) { $qtys -join "/" } else { "?" }
    if ($stIssues.Count) {
        $lines += ""; $lines += (& $q ("ACHTUNG: Auf der Platine befinden sich {0} Bauteile mit Status EOL, NRND oder Gesperrt (Spalte Status, Details in HINWEIS_Bauteilstatus.txt)" -f $stIssues.Count))
    }
    if ($noPrice.Count) { $lines += ""; $lines += (& $q ("Ohne Preis, nicht in der Summe enthalten: " + ($noPrice -join ", "))) }
    $lines += ""; $lines += (& $q ("Preise: $(if ($sup["Mouser"]) { if ($sup["LCSC"]) { "LCSC bzw. Mouser" } else { "Mouser" } } else { "LCSC" }), Staffel $qtyText Stueck, Stand laut Bibliothek; erzeugt " + (Get-Date -Format "dd.MM.yyyy HH:mm")))
    $bomFile = $null
    if ($want["BOM"]) {
        $bomFile = Join-Path $outDir ($name + "_BOM.csv")
        [IO.File]::WriteAllText($bomFile, (($lines -join "`r`n") + "`r`n"), (New-Object Text.UTF8Encoding $true))
    }

    # ---- 6. Bestell-Stueckliste im gewaehlten Format ---------------------------------------
    # LCSC-BOM-Tool: CSV (Komma), mindestens "Quantity" und LCSC-Nummer bzw. Herstellernummer;
    # die Spalten werden beim Hochladen zugeordnet. Quantity = Bestellmenge fuer alle Platinen.
    $cq = { param($v) '"' + ([string]$v).Replace('"', '""') + '"' }
    $orderFile = $null
    if ($want["LCSC"]) {
        $orderFile = Join-Path $outDir ($name + "_LCSC.csv")
        $ol = @((@("Quantity", "LCSC Part Number", "Manufacture Part Number", "Manufacturer", "Comment", "Designator", "Footprint") | ForEach-Object { & $cq $_ }) -join ",")
        $saved = 0
        foreach ($r in $rows) {
            $order = $r.Order
            if ($order -le 0) { $saved++; continue }
            $ol += ((@($order, ([string]$r.LCSC).Trim(), $r.MPN, $r.Manufacturer, $r.Value, $r.Ref, ($r.Footprint -replace '^[^:]*:', '')) | ForEach-Object { & $cq $_ }) -join ",")
        }
        [IO.File]::WriteAllText($orderFile, (($ol -join "`r`n") + "`r`n"), (New-Object Text.UTF8Encoding $false))
        if ($saved -gt 0) { Write-Host ("{0} Positionen komplett aus dem eigenen Lager, nicht in der Bestellliste" -f $saved) -ForegroundColor Green }
    }

    # ---- 6b. Mouser-Bestellliste (Mouser-Nummer, sonst Herstellernummer) -----------------------
    $mouserFile = $null
    if ($want["MOUSER"]) {
        $mouserFile = Join-Path $outDir ($name + "_Mouser.csv")
        $ml = @((@("Mouser Part Number", "Manufacturer Part Number", "Manufacturer", "Quantity", "Customer Part Number") | ForEach-Object { & $cq $_ }) -join ",")
        $noNr = 0
        foreach ($r in $rows) {
            $order = $r.Order
            if ($order -le 0) { continue }
            $mnr = ([string]$r.Mouser).Trim()
            if (-not $mnr -and $r.Lib) { $mnr = $r.Lib.Mouser }
            if (-not $mnr -and -not $r.MPN) { $noNr++ }
            $ml += ((@($mnr, $r.MPN, $r.Manufacturer, $order, $r.Ref) | ForEach-Object { & $cq $_ }) -join ",")
        }
        [IO.File]::WriteAllText($mouserFile, (($ml -join "`r`n") + "`r`n"), (New-Object Text.UTF8Encoding $true))
        if ($noNr) { Write-Host ("   Mouser-Liste: {0} Positionen ohne Mouser- und Herstellernummer" -f $noNr) -ForegroundColor Yellow }
    }

    # ---- 6c. JLCPCB-Stueckliste fuer die Bestueckung (PCBA) ------------------------------------
    # Standardformat von JLCPCB: Comment, Designator, Footprint, LCSC Part # (Mengen ergeben sich aus den
    # Designatoren, pro Platine); passt zur CPL-Datei aus "Bestueckungsdaten erzeugen" (Format JLCPCB)
    $jlcFile = $null
    if ($want["JLCPCB"]) {
        $jlcFile = Join-Path $outDir ($name + "_JLCPCB.csv")
        $jl = @((@("Comment", "Designator", "Footprint", "LCSC Part #") | ForEach-Object { & $cq $_ }) -join ",")
        foreach ($r in $rows) {
            $jl += ((@($r.Value, (([string]$r.Ref) -replace '\s*,\s*', ','), ($r.Footprint -replace '^[^:]*:', ''), ([string]$r.LCSC).Trim()) | ForEach-Object { & $cq $_ }) -join ",")
        }
        [IO.File]::WriteAllText($jlcFile, (($jl -join "`r`n") + "`r`n"), (New-Object Text.UTF8Encoding $false))
    }

    # ---- 7. Zusammenfassung ------------------------------------------------------------------
    Write-Host ""
    Write-Host ("{0} Positionen, {1} Bauteile pro Platine" -f $rows.Count, $nParts)
    if ($Platinen -gt 1) {
        Write-Host ("Kosten Bauteile: {0} EUR fuer {1} Platinen ({2} EUR pro Platine)" -f $total.ToString("N2", $De), $Platinen, ($total / $Platinen).ToString("N2", $De)) -ForegroundColor Green
    } else {
        Write-Host ("Kosten Bauteile: {0} EUR pro Platine" -f $total.ToString("N2", $De)) -ForegroundColor Green
    }
    foreach ($w in $warn) { Write-Host ("   " + $w) -ForegroundColor Yellow }
    if (Get-Command Write-PartStatusNote -ErrorAction SilentlyContinue) { Write-PartStatusNote $stIssues $outDir ("Stueckliste " + $name) }
    Write-Host ""
    Write-Host "Gespeichert:"
    if ($orderFile) { Write-Host ("   {0}   (fuer das LCSC-BOM-Tool: lcsc.com/bom, Mengen fuer {1} Platine{2})" -f $orderFile, $Platinen, $(if ($Platinen -ne 1) { "n" } else { "" })) }
    if ($bomFile) { Write-Host ("   {0}   (Kostenuebersicht)" -f $bomFile) }
    if ($mouserFile) { Write-Host ("   {0}   (fuer das Mouser-BOM-Tool: mouser.de/BOMTool)" -f $mouserFile) }
    if ($jlcFile) { Write-Host ("   {0}   (JLCPCB-Bestueckung, Mengen pro Platine)" -f $jlcFile) }
    $first = @($orderFile, $bomFile, $mouserFile, $jlcFile) | Where-Object { $_ } | Select-Object -First 1
    if (-not $KeinOrdner -and $first) { Start-Process explorer.exe -ArgumentList ('/select,"' + $first + '"') }
} catch {
    Write-Host ""
    Write-Host ("FEHLER: {0}" -f $_.Exception.Message) -ForegroundColor Red
    if ($_.InvocationInfo) { Write-Host ("   Zeile {0}: {1}" -f $_.InvocationInfo.ScriptLineNumber, $_.InvocationInfo.Line.Trim()) -ForegroundColor DarkGray }
} finally {
    if (-not $KED) {
        Write-Host ""
        Write-Host "Fertig. Das Fenster kann mit 'exit' oder ueber das X geschlossen werden." -ForegroundColor DarkGray
    }
}
