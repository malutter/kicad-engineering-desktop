<#
  KED_Status.ps1  -  Bauteilstatus (Lifecycle) fuer Ausgaben von KiCad Engineering Desktop

  Wird von Export_BOM, Manufacturing, Package und Check_Project per Punkt-Aufruf geladen.
  Status steht im Symbolfeld "Lifecycle" der Bibliothek: Mass Production | NRND | EOL | Gesperrt
  (gesetzt im Reiter Bauteile per Rechtsklick oder automatisch von "Preise pruefen" aus Mouser/LCSC).
  Woher der Status stammt und was zuletzt automatisch ermittelt wurde, steht nicht in den Symbolen, sondern in
  %APPDATA%\KiCadEngineeringDesktop\part_status.txt ("Bibliothek:Symbol<Tab>Feld<Tab>Wert"; dieselbe Datei nutzt das Programm).
  Fuer die Bauteile eines Schaltplans gilt der aktuelle Wert der Bibliothek; fehlt das Symbol dort,
  der beim Platzieren kopierte Wert im Schaltplan.

  Get-PartStatusIssues  -> Bauteile mit NRND, EOL oder Gesperrt (ohne DNP / nicht in der Stueckliste)
  Write-PartStatusNote  -> rote Hinweise im Protokoll + HINWEIS_Bauteilstatus.txt im Ausgabeordner
#>

$script:KedStatusRank = @{ "Mass Production" = 0; "NRND" = 1; "EOL" = 2; "Gesperrt" = 3 }

$script:KedStatusFields = @("Lifecycle Source", "Lifecycle Auto", "Lifecycle Auto Source", "Lifecycle 2 Source", "Lifecycle 3 Source")

function Get-KedStatusFile { return (Join-Path $env:APPDATA "KiCadEngineeringDesktop\part_status.txt") }

# "Bibliothek:Symbol" -> Hashtable Feld -> Wert; Gross- und Kleinschreibung zaehlt (R_1m ist nicht R_1M)
function Read-KedStatusStore {
    $s = New-Object System.Collections.Hashtable ([StringComparer]::Ordinal)
    $f = Get-KedStatusFile
    if (-not (Test-Path -LiteralPath $f)) { return , $s }
    foreach ($ln in [IO.File]::ReadAllLines($f, [Text.Encoding]::UTF8)) {
        $c = $ln.Split([char[]]"`t", 3)
        if ($c.Count -lt 3 -or $script:KedStatusFields -cnotcontains $c[1] -or -not $c[2].Trim()) { continue }
        if (-not $s.ContainsKey($c[0])) { $s[$c[0]] = @{} }
        $s[$c[0]][$c[1]] = $c[2].Trim()
    }
    return , $s
}

# geaenderte Werte eintragen: $New wie bei Read-KedStatusStore; alle anderen Eintraege bleiben
function Update-KedStatusStore($New) {
    if (-not $New.Count) { return }
    $s = Read-KedStatusStore
    foreach ($k in $New.Keys) {
        if (-not $s.ContainsKey($k)) { $s[$k] = @{} }
        foreach ($n in $New[$k].Keys) { $s[$k][$n] = $New[$k][$n] }
    }
    $keys = [string[]]@($s.Keys)
    [Array]::Sort($keys, [StringComparer]::Ordinal)
    $lines = New-Object System.Collections.Generic.List[string]
    $lines.Add("# Bauteilstatus: Herkunft und zuletzt ermittelter Wert (KiCad Engineering Desktop)")
    foreach ($k in $keys) {
        foreach ($n in ($s[$k].Keys | Sort-Object)) {
            $v = ([string]$s[$k][$n] -replace '[\t\r\n]', ' ').Trim()
            if ($v) { $lines.Add("$k`t$n`t$v") }
        }
    }
    $f = Get-KedStatusFile
    New-Item -ItemType Directory -Force -Path (Split-Path $f -Parent) | Out-Null
    [IO.File]::WriteAllText($f + ".neu", (($lines -join "`n") + "`n"), (New-Object Text.UTF8Encoding $false))
    Move-Item -LiteralPath ($f + ".neu") -Destination $f -Force
}

# Fiducials (Passermarken), Testpunkte und Programmierports (AVR ISP, ARM SWD) sind keine Bauteile zum Bestuecken: sie stehen in keiner
# Stueckliste/BOM (nur in den Bestueckungsdaten, dort zaehlen Position und Winkel), haben immer den
# Status "Mass Production" und werden bei Preisen und Lager nicht beruecksichtigt.
# Erkannt an der Referenz (FID…, TP…) oder an Wert, Footprint bzw. Symbol (Fiducial, TestPoint, PROG_…, AVR ISP, ARM SWD).
function Test-KedNonPart([string]$Ref, [string]$Value = "", [string]$Footprint = "", [string]$LibId = "") {
    $r = @(([string]$Ref) -split '[,\s]+' | Where-Object { $_ })
    if ($r.Count -and $r[0] -match '^(FID|TP)\d*$') { return $true }
    return (($Value + " " + $Footprint + " " + $LibId) -match '(?i)fiducial|test[ _-]?point|testpunkt|passermarke|^prog_|[ :_]prog_|avr[ _-]?isp|arm[ _-]?swd|\bswd\b|\bisp\b|programmierport|programming[ _-]?port')
}

# kicad-cli gruppiert auch nach MPN und Hersteller, damit verschiedene Teile ohne LCSC-Nummer getrennte Positionen bleiben.
# Mit LCSC-Nummer ist das Teil eindeutig: Zeilen mit derselben Nummer, demselben Wert und Footprint kommen wieder zusammen.
function Merge-KedBomRows($Rows) {
    $seen = @{}
    $out = New-Object System.Collections.Generic.List[object]
    foreach ($r in @($Rows)) {
        $lc = ([string]$r.LCSC).Trim()
        $k = @($lc, $r.Value, $r.Footprint) -join "`t"
        if (-not $lc -or -not $seen.ContainsKey($k)) { $out.Add($r); if ($lc) { $seen[$k] = $r }; continue }
        $o = $seen[$k]
        $o.Ref = (@(($o.Ref + "," + $r.Ref) -split '\s*,\s*' | Where-Object { $_ }) | Sort-Object { [regex]::Replace($_, '\d+', { param($m) $m.Value.PadLeft(6, '0') }) }) -join ", "
        $o.Qty = [string]([int]("0" + ($o.Qty -replace '\D', '')) + [int]("0" + ($r.Qty -replace '\D', '')))
        foreach ($n in "MPN", "Manufacturer", "Mouser") { if (-not $o.$n) { $o.$n = $r.$n } }
    }
    return $out.ToArray()
}

function ConvertTo-KedLifecycle([string]$s) {
    $t = $s.Trim().ToLowerInvariant()
    if (-not $t) { return "" }
    if ($t -match 'gesperrt|blocked|locked') { return "Gesperrt" }
    if ($t -match 'not recommended|nrnd') { return "NRND" }
    if ($t -match 'obsolete|end of life|^eol|last time buy|discontinu') { return "EOL" }
    if ($t -match 'mass production|production|active|aktiv') { return "Mass Production" }
    return ""
}

function Get-KedStatusText([string]$st) {
    switch ($st) {
        "NRND" { "NRND - nicht fuer Neuentwicklungen empfohlen" }
        "EOL" { "EOL - abgekuendigt / nicht mehr lieferbar" }
        "Gesperrt" { "Gesperrt - darf nicht verwendet werden" }
        default { $st }
    }
}

# wirksamer Status eines Symbolblocks: von Hand gesetzt ("Lifecycle Source" beginnt mit "Benutzer") gilt immer,
# sonst der beste Status aus Hauptquelle ("Lifecycle") und weiteren Quellen ("Lifecycle 2" / "Lifecycle 3")
# $Entry: Angaben zum Symbol aus part_status.txt; "Gesperrt" setzt nur der Nutzer
function Get-KedEffectiveStatus([string]$Blk, $Entry = $null) {
    $st = ConvertTo-KedLifecycle ([regex]::Match($Blk, '\(property "Lifecycle" "([^"]*)"').Groups[1].Value)
    $src = [regex]::Match($Blk, '\(property "Lifecycle Source" "([^"]*)"').Groups[1].Value
    if (-not $src -and $Entry) { $src = [string]$Entry["Lifecycle Source"] }
    if (-not $src -and $st -eq "Gesperrt") { $src = "Benutzer" }
    if ($src.StartsWith("Benutzer")) { return [pscustomobject]@{ Status = $st; Quelle = $src } }
    foreach ($n in 2, 3) {
        if (-not ([regex]::IsMatch($Blk, '\(property "(Manufacturer|MPN|LCSC|Mouser) ' + $n + '" "[^"]+"'))) { continue }
        $a = ConvertTo-KedLifecycle ([regex]::Match($Blk, '\(property "Lifecycle ' + $n + '" "([^"]*)"').Groups[1].Value)
        if ($a -and (-not $st -or $script:KedStatusRank[$a] -lt $script:KedStatusRank[$st])) {
            $st = $a
            $src = "$n. Quelle"
        }
    }
    return [pscustomobject]@{ Status = $st; Quelle = $src }
}

# "Bibliothek:Symbol" -> Status aus symbols\*.kicad_sym
function Get-LibStatusMap([string]$LibraryRoot) {
    $map = @{}
    if (-not $LibraryRoot) { $LibraryRoot = [string]$env:KICAD_LIBRARY }
    if (-not $LibraryRoot) { return $map }
    $symDir = Join-Path $LibraryRoot "symbols"
    if (-not (Test-Path -LiteralPath $symDir)) { return $map }
    $store = Read-KedStatusStore
    foreach ($f in Get-ChildItem -LiteralPath $symDir -Filter "*.kicad_sym") {
        $txt = [IO.File]::ReadAllText($f.FullName, [Text.Encoding]::UTF8)
        if (-not $txt.Contains('(property "Lifecycle')) { continue }
        $heads = [regex]::Matches($txt, '(?m)^\t\(symbol "([^"]+)"')
        for ($k = 0; $k -lt $heads.Count; $k++) {
            $end = if ($k + 1 -lt $heads.Count) { $heads[$k + 1].Index } else { $txt.Length }
            $blk = $txt.Substring($heads[$k].Index, $end - $heads[$k].Index)
            $e = Get-KedEffectiveStatus $blk $store[$f.BaseName + ":" + $heads[$k].Groups[1].Value]
            if (-not $e.Status) { continue }
            $map[$f.BaseName + ":" + $heads[$k].Groups[1].Value] = $e
        }
    }
    return $map
}

# Bauteile des Schaltplans (alle .kicad_sch im selben Ordner = Unterblaetter) mit Status NRND/EOL/Gesperrt
function Get-PartStatusIssues([string]$LibraryRoot, [string]$Schematic) {
    $res = New-Object System.Collections.Generic.List[object]
    if (-not $Schematic -or -not (Test-Path -LiteralPath $Schematic)) { return $res }
    $lib = Get-LibStatusMap $LibraryRoot
    $seen = @{}
    $files = @(Get-ChildItem -LiteralPath (Split-Path $Schematic -Parent) -Filter "*.kicad_sch")
    foreach ($f in $files) {
        $txt = [IO.File]::ReadAllText($f.FullName, [Text.Encoding]::UTF8)
        foreach ($m in [regex]::Matches($txt, '(?ms)^\t\(symbol\s*\r?\n(.*?)^\t\)')) {
            $b = $m.Groups[1].Value
            $libId = [regex]::Match($b, '\(lib_id "([^"]+)"').Groups[1].Value
            if (-not $libId) { continue }
            if ($b -match '\(dnp yes\)' -or $b -match '\(in_bom no\)') { continue }
            $ref = [regex]::Match($b, '\(property "Reference" "([^"]*)"').Groups[1].Value
            if (-not $ref -or $ref.StartsWith("#")) { continue }
            $val = [regex]::Match($b, '\(property "Value" "([^"]*)"').Groups[1].Value
            $fpv = [regex]::Match($b, '\(property "Footprint" "([^"]*)"').Groups[1].Value
            if (Test-KedNonPart $ref $val $fpv $libId) { continue }   # Fiducials, Testpunkte: immer Mass Production
            # mehrfach verwendete Unterblaetter: Referenzen aus den instances
            $refs = @([regex]::Matches($b, '\(reference "([^"]+)"') | ForEach-Object { $_.Groups[1].Value } | Select-Object -Unique)
            if ($refs.Count -eq 0) { $refs = @($ref) }
            $st = ""; $src = ""
            if ($lib.ContainsKey($libId)) { $st = $lib[$libId].Status; $src = $lib[$libId].Quelle }
            else {
                $e = Get-KedEffectiveStatus $b
                if ($e.Status) { $st = $e.Status; $src = "Schaltplan" }
            }
            if (-not $st -or $st -eq "Mass Production") { continue }
            foreach ($r in $refs) {
                if ($seen.ContainsKey($r)) { continue }
                $seen[$r] = $true
                $res.Add([pscustomobject]@{ Ref = $r; Symbol = $libId; Status = $st; Quelle = $src })
            }
        }
    }
    return $res
}

# Referenz -> Status (fuer eine Status-Spalte in Stuecklisten)
function Get-PartStatusByRef($Issues) {
    $h = @{}
    foreach ($i in @($Issues)) { $h[$i.Ref] = $i.Status }
    return $h
}

# schlechtester Status einer Referenzliste "R1, R2, R5"
function Get-WorstStatus($ByRef, [string]$RefList) {
    $best = ""; $rank = -1
    foreach ($r in ($RefList -split '[,\s]+')) {
        if ($r -and $ByRef.ContainsKey($r) -and $script:KedStatusRank[$ByRef[$r]] -gt $rank) { $best = $ByRef[$r]; $rank = $script:KedStatusRank[$best] }
    }
    return $best
}

function Get-PartStatusLines($Issues) {
    $lines = New-Object System.Collections.Generic.List[string]
    foreach ($g in (@($Issues) | Group-Object Status | Sort-Object { - $script:KedStatusRank[$_.Name] })) {
        $byPart = $g.Group | Group-Object Symbol
        $lines.Add(("{0}  ({1} Bauteile):" -f (Get-KedStatusText $g.Name), $g.Count))
        foreach ($p in $byPart) {
            $refs = ($p.Group | ForEach-Object { $_.Ref } | Sort-Object { [regex]::Replace($_, '\d+', { param($x) $x.Value.PadLeft(6, '0') }) }) -join ", "
            $q = [string]$p.Group[0].Quelle
            $lines.Add(("   {0,-34} {1}{2}" -f $p.Name, $refs, $(if ($q) { "   [Quelle: " + $q + "]" } else { "" })))
        }
    }
    return $lines
}

# Hinweis ins Protokoll und als Textdatei in den Ausgabeordner (ohne Probleme: alte Hinweisdatei entfernen)
function Write-PartStatusNote($Issues, [string]$OutDir, [string]$Title) {
    $file = if ($OutDir) { Join-Path $OutDir "HINWEIS_Bauteilstatus.txt" } else { $null }
    if (@($Issues).Count -eq 0) {
        if ($file -and (Test-Path -LiteralPath $file)) { Remove-Item -LiteralPath $file -Force -ErrorAction SilentlyContinue }
        return
    }
    $lines = Get-PartStatusLines $Issues
    Write-Host ""
    Write-Host ("ACHTUNG: Auf der Platine sind {0} Bauteile mit Status EOL, NRND oder Gesperrt:" -f @($Issues).Count) -ForegroundColor Red
    foreach ($l in $lines) { Write-Host ("   " + $l) -ForegroundColor Red }
    if ($file) {
        $txt = @("HINWEIS BAUTEILSTATUS - " + $Title, ("erzeugt " + (Get-Date -Format "dd.MM.yyyy HH:mm") + " von KiCad Engineering Desktop"), "",
            "Auf dieser Platine befinden sich Bauteile mit Status EOL, NRND oder Gesperrt.",
            "Bitte vor Bestellung und Fertigung pruefen bzw. Alternativen einsetzen.", "") + $lines
        [IO.File]::WriteAllText($file, (($txt -join "`r`n") + "`r`n"), (New-Object Text.UTF8Encoding $true))
        Write-Host ("   Hinweis gespeichert: {0}" -f $file) -ForegroundColor Red
    }
}
