<#
  Fertigungsdaten aus einem KiCad-Projekt erzeugen (Leiterplatte = <Projekt>.kicad_pcb)

  -Aktion Gerber        Gerber-Dateien aller Kupfer-, Lötstopp-, Pasten-, Bestückungsdruck- und
                        Umrisslagen plus Bohrdaten (Excellon, getrennt PTH/NPTH) und Bohrplan
      -Format  Komma-Liste, jedes Format in einem eigenen Ordner unter cam-data:
         Standard  RS-274X mit X2-Attributen und Netzliste, Endung .gbr, Gerber-Jobdatei  -> gerber_standard\
         JLCPCB    Einstellungen nach JLCPCB-Empfehlung: Protel-Endungen (.GTL, .GBL ...),
                   ohne X2/Netzliste, Lötstopp vom Bestückungsdruck abgezogen, Bohrdaten in mm -> gerber_jlcpcb\
         ODB       ODB++-Archiv (alle Fertigungsdaten in einer Datei)                    -> odb\
         IPC2581   IPC-2581 Version C (XML mit Lagen, Bohrungen, Bauteilen, Stückliste)   -> ipc2581\
      Ausgabe:  <Projekt>\<Revision>\cam-data\<ordner>\  und je Format ...\cam-data\<Projekt>_<ordner>.zip

  -Aktion Bestueckung   Bestückungsdaten (Pick & Place) aller Bauteile: Referenz, Mittelpunkt X/Y (mm),
                        Drehwinkel, Seite sowie Wert, Footprint, Hersteller, MPN, LCSC, Mouser, Beschreibung
      -Format Allgemein <Projekt>_Bestueckung.csv  (alle Angaben, Komma-getrennt, Dezimalpunkt)
      -Format JLCPCB    <Projekt>_CPL_JLCPCB.csv (Designator, Mid X, Mid Y, Layer, Rotation)
                        und <Projekt>_BOM_JLCPCB.csv (Comment, Designator, Footprint, LCSC Part #)
      Ausgabe:  <Projekt>\<Revision>\production\bestueckung\

  Optionen: -KeinDRC (keine Designregelprüfung vor Gerber), -KeinZip, -NurSMD, -MitDNP, -KeinOrdner
  Alle Koordinaten beziehen sich auf den absoluten Nullpunkt der Leiterplatte (Gerber, Bohrdaten und
  Bestückungsdaten passen damit zusammen).
#>
param(
    [string]$Pfad = "",
    [ValidateSet("Gerber", "Bestueckung")][string]$Aktion = "Gerber",
    [string]$Format = "Standard",
    [string]$LibraryRoot = "",
    [switch]$KeinDRC,
    [switch]$KeinZip,
    [switch]$NurSMD,
    [switch]$MitDNP,
    [switch]$KeinOrdner
)
$ErrorActionPreference = "Stop"
$KED = [bool]$env:KED_HOST
$Inv = [Globalization.CultureInfo]::InvariantCulture

try {
    # ---- Projekt / Leiterplatte bestimmen ----------------------------------------------------
    if (-not $Pfad) { throw "kein Projekt angegeben" }
    $Pfad = (Resolve-Path -LiteralPath $Pfad).Path
    if (Test-Path -LiteralPath $Pfad -PathType Container) {
        $pro = @(Get-ChildItem -LiteralPath $Pfad -Filter "*.kicad_pro")
        if ($pro.Count -ne 1) { throw "im Ordner wurde keine eindeutige .kicad_pro gefunden" }
        $Pfad = $pro[0].FullName
    }
    $base = [IO.Path]::Combine([IO.Path]::GetDirectoryName($Pfad), [IO.Path]::GetFileNameWithoutExtension($Pfad))
    $pcb = $base + ".kicad_pcb"
    $sch = $base + ".kicad_sch"
    $name = [IO.Path]::GetFileName($base)
    if (-not (Test-Path -LiteralPath $pcb)) { throw "Leiterplatte nicht gefunden: $pcb (zuerst das Layout in KiCad anlegen)" }
    $projDir = Split-Path $pcb -Parent
    # Ausgabeordner: neue Struktur <Projekt>\<Revision>\cad-data (KiCad-Dateien) -> cam-data, production, .misc
    #                alte Projekte -> production bzw. fertigung neben den KiCad-Dateien
    if ((Split-Path $projDir -Leaf) -ieq "cad-data") {
        $revDir = Split-Path $projDir -Parent
        $camDir = Join-Path $revDir "cam-data"; $prodDir = Join-Path $revDir "production"; $miscDir = Join-Path $revDir ".misc"
    } else {
        $prodDir = Join-Path $projDir "production"
        if (-not (Test-Path -LiteralPath $prodDir) -and (Test-Path -LiteralPath (Join-Path $projDir "fertigung"))) { $prodDir = Join-Path $projDir "fertigung" }
        $camDir = $prodDir; $miscDir = $prodDir
    }
    Write-Host "Leiterplatte: $pcb"

    # ---- kicad-cli -----------------------------------------------------------------------------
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
    Write-Host "kicad-cli:    $cli" -ForegroundColor DarkGray

    # Bauteilstatus (EOL, NRND, Gesperrt) aus Bibliothek bzw. Schaltplan
    $stIssues = @()
    $stScript = Join-Path $PSScriptRoot "KED_Status.ps1"
    if (Test-Path -LiteralPath $stScript) { . $stScript; $stIssues = @(Get-PartStatusIssues $LibraryRoot $sch) }

    # Argumente selbst zusammensetzen (auch leere Werte); liefert den Exitcode, wirft bei Fehlern
    function Invoke-KiCadCli([string[]]$CliArgs, [switch]$AllowFail) {
        $q = foreach ($x in $CliArgs) { '"' + ($x -replace '(\\*)"', '$1$1\"' -replace '(\\+)$', '$1$1') + '"' }
        $psi = New-Object Diagnostics.ProcessStartInfo
        $psi.FileName = $cli; $psi.Arguments = ($q -join " ")
        $psi.UseShellExecute = $false; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
        $psi.CreateNoWindow = $true
        $pr = [Diagnostics.Process]::Start($psi)
        $so = $pr.StandardOutput.ReadToEnd(); $se = $pr.StandardError.ReadToEnd(); $pr.WaitForExit()
        if ($pr.ExitCode -ne 0 -and -not $AllowFail) { throw ("kicad-cli Fehler {0}: {1} {2}" -f $pr.ExitCode, $so.Trim(), $se.Trim()) }
        return $pr.ExitCode
    }

    $stamp = Get-Date -Format "dd.MM.yyyy HH:mm"
    $outFiles = @()

    if ($Aktion -eq "Gerber") {
        # Formate: Komma-Liste aus Standard, JLCPCB, ODB, IPC2581; jedes in einem eigenen Ordner unter cam-data
        $fmts = @()
        foreach ($x in ($Format -split '[,;\s]+')) {
            $k = switch -regex ($x.Trim()) { '^(?i)standard$' { "Standard" } '^(?i)jlcpcb$' { "JLCPCB" } '^(?i)odb(\+\+)?$' { "ODB" } '^(?i)ipc-?2581$' { "IPC2581" } default { "" } }
            if ($k -and $fmts -notcontains $k) { $fmts += $k }
        }
        if (-not $fmts.Count) { throw "kein Format gewaehlt (Standard, JLCPCB, ODB, IPC2581)" }
        $fmtText = @{ Standard = "Gerber Standard (RS-274X mit X2-Attributen)"; JLCPCB = "Gerber JLCPCB (Protel-Endungen, ohne X2, Bohrdaten in mm)"; ODB = "ODB++"; IPC2581 = "IPC-2581 (Version C)" }
        Write-Host ("Formate:      {0}" -f (($fmts | ForEach-Object { $fmtText[$_] }) -join ", "))
        Write-Host ""
        $step = 0

        # ---- Designregeln prüfen (einmal für alle Formate) -------------------------------------
        if (-not $KeinDRC) {
            $step++
            Write-Host ("{0}. Designregeln prüfen (DRC) ..." -f $step) -ForegroundColor Cyan
            $rep = Join-Path $env:TEMP ("drc_" + [guid]::NewGuid().ToString("N") + ".json")
            [void](Invoke-KiCadCli @("pcb", "drc", "--output", $rep, "--format", "json", "--severity-error", "--units", "mm", $pcb) -AllowFail)
            $nErr = 0; $nUnc = 0
            if (Test-Path $rep) {
                $j = Get-Content $rep -Raw -Encoding UTF8 | ConvertFrom-Json
                Remove-Item -LiteralPath $rep -Force -ErrorAction SilentlyContinue
                $nErr = @($j.violations).Count
                $nUnc = @($j.unconnected_items).Count
                foreach ($v in @($j.violations) | Select-Object -First 15) { Write-Host ("   " + $v.description) -ForegroundColor Red }
            }
            if ($nErr -gt 0 -or $nUnc -gt 0) {
                Write-Host ("FEHLER: DRC meldet {0} Fehler und {1} nicht verbundene Elemente." -f $nErr, $nUnc) -ForegroundColor Red
                Write-Host "   Bitte im Layout-Editor beheben (oder „Projekt prüfen“ für Details) oder die DRC-Prüfung im Werkzeug abschalten." -ForegroundColor Yellow
                exit 1
            }
            Write-Host "   keine Fehler" -ForegroundColor Green
        }

        # Lagen für die Gerber-Formate
        $txt = [IO.File]::ReadAllText($pcb, [Text.Encoding]::UTF8)
        $inner = @([regex]::Matches($txt, '\(\d+\s+"(In\d+\.Cu)"\s') | ForEach-Object { $_.Groups[1].Value } | Select-Object -Unique)
        $layers = @("F.Cu") + $inner + @("B.Cu", "F.Paste", "B.Paste", "F.Silkscreen", "B.Silkscreen", "F.Mask", "B.Mask", "Edge.Cuts")
        New-Item -ItemType Directory -Force -Path $camDir | Out-Null
        $total = 0

        foreach ($fm in $fmts) {
            $step++
            Write-Host ""
            Write-Host ("{0}. {1} ..." -f $step, $fmtText[$fm]) -ForegroundColor Cyan
            $sub = switch ($fm) { "Standard" { "gerber_standard" } "JLCPCB" { "gerber_jlcpcb" } "ODB" { "odb" } "IPC2581" { "ipc2581" } }
            $gdir = Join-Path $camDir $sub
            if (Test-Path $gdir) { Get-ChildItem $gdir -File | Remove-Item -Force }   # alte Dateien weg, damit nichts Veraltetes mitkommt
            New-Item -ItemType Directory -Force -Path $gdir | Out-Null

            if ($fm -eq "Standard" -or $fm -eq "JLCPCB") {
                $jlc = $fm -eq "JLCPCB"
                Write-Host ("   Lagen ({0} Kupferlagen): {1}" -f (2 + $inner.Count), ($layers -join ", ")) -ForegroundColor DarkGray
                $gargs = @("pcb", "export", "gerbers", "--output", ($gdir + "\"), "--layers", ($layers -join ","))
                if ($jlc) { $gargs += @("--subtract-soldermask", "--no-x2", "--no-netlist") }
                else      { $gargs += @("--no-protel-ext") }
                $gargs += $pcb
                [void](Invoke-KiCadCli $gargs)
                Write-Host "   Bohrdaten (Excellon, PTH/NPTH getrennt) und Bohrplan ..." -ForegroundColor DarkGray
                $dargs = @("pcb", "export", "drill", "--output", ($gdir + "\"), "--format", "excellon", "--drill-origin", "absolute",
                           "--excellon-units", "mm", "--excellon-zeros-format", "decimal", "--excellon-oval-format", "alternate",
                           "--excellon-separate-th", "--generate-map", "--map-format", "gerberx2", $pcb)
                [void](Invoke-KiCadCli $dargs)
            }
            elseif ($fm -eq "ODB") {
                [void](Invoke-KiCadCli @("pcb", "export", "odb", "--output", (Join-Path $gdir ($name + "_odb.zip")), "--compression", "zip", "--units", "mm", $pcb))
            }
            else {
                [void](Invoke-KiCadCli @("pcb", "export", "ipc2581", "--output", (Join-Path $gdir ($name + "_IPC2581.xml")), "--version", "C", "--units", "mm",
                    "--bom-col-mfg-pn", "MPN", "--bom-col-mfg", "Manufacturer", "--bom-col-dist-pn", "LCSC", $pcb))
            }

            $files = @(Get-ChildItem $gdir -File)
            foreach ($f in $files) { Write-Host ("   " + $f.Name) -ForegroundColor Gray }
            if ($files.Count -eq 0) { throw ("{0}: es wurden keine Dateien erzeugt" -f $fmtText[$fm]) }
            $total += $files.Count
            $outFiles += $gdir

            # ZIP zum Hochladen (ODB++ ist bereits ein Archiv)
            if (-not $KeinZip -and $fm -ne "ODB") {
                $zip = Join-Path $camDir ($name + "_" + $sub + ".zip")
                if (Test-Path $zip) { Remove-Item $zip -Force }
                Compress-Archive -Path (Join-Path $gdir "*") -DestinationPath $zip -Force
                Write-Host ("   ZIP: {0}" -f $zip) -ForegroundColor DarkGray
            }
        }
        Write-Host ""
        Write-Host ("Fertig: {0} Dateien in {1} Format{2}" -f $total, $fmts.Count, $(if ($fmts.Count -ne 1) { "en" } else { "" })) -ForegroundColor Green
        if ($fmts -contains "JLCPCB" -and -not $KeinZip) { Write-Host "Die ZIP-Datei von gerber_jlcpcb kann direkt bei JLCPCB hochgeladen werden (Gerber-Upload)." -ForegroundColor DarkGray }
        if ($outFiles.Count -gt 1) { $outFiles = @($camDir) }
    }
    else {
        # ================================ Bestückungsdaten ==========================================
        $jlc = $Format -eq "JLCPCB"
        $bdir = Join-Path $prodDir "bestueckung"
        New-Item -ItemType Directory -Force -Path $bdir | Out-Null
        Write-Host ("Format:       {0}" -f $(if ($jlc) { "JLCPCB (CPL + BOM)" } else { "Allgemein (alle Bauteildaten)" }))
        Write-Host ""

        # 1. Positionen aus der Leiterplatte
        Write-Host "1. Positionen aus der Leiterplatte lesen ..." -ForegroundColor Cyan
        $tmpPos = Join-Path $env:TEMP ("pos_" + [guid]::NewGuid().ToString("N") + ".csv")
        $pargs = @("pcb", "export", "pos", "--output", $tmpPos, "--format", "csv", "--units", "mm", "--side", "both")
        if ($NurSMD) { $pargs += "--smd-only" }
        if (-not $MitDNP) { $pargs += "--exclude-dnp" }
        $pargs += $pcb
        [void](Invoke-KiCadCli $pargs)
        $pos = @(Import-Csv -LiteralPath $tmpPos -Encoding UTF8)
        Remove-Item -ErrorAction SilentlyContinue $tmpPos
        if ($pos.Count -eq 0) { throw "keine Bauteile auf der Leiterplatte gefunden" }

        $stByRef = @{}
        if ($stIssues.Count) { $stByRef = Get-PartStatusByRef $stIssues }

        # 2. Bauteildaten aus dem Schaltplan (eine Zeile pro Referenz)
        $info = @{}
        if (Test-Path -LiteralPath $sch) {
            Write-Host "2. Bauteildaten aus dem Schaltplan lesen ..." -ForegroundColor Cyan
            $tmpB = Join-Path $env:TEMP ("bomp_" + [guid]::NewGuid().ToString("N") + ".csv")
            [void](Invoke-KiCadCli @("sch", "export", "bom", "--output", $tmpB,
                "--fields", "Reference,Value,Footprint,Manufacturer,MPN,LCSC,Mouser,Description",
                "--labels", "Ref,Value,Footprint,Manufacturer,MPN,LCSC,Mouser,Description",
                "--group-by", "", "--field-delimiter", ",", "--string-delimiter", '"', "--ref-delimiter", ",", "--ref-range-delimiter", "", $sch))
            foreach ($r in @(Import-Csv -LiteralPath $tmpB -Encoding UTF8)) {
                foreach ($ref in ([string]$r.Ref -split ',')) { $k = $ref.Trim(); if ($k) { $info[$k] = $r } }
            }
            Remove-Item -ErrorAction SilentlyContinue $tmpB
        } else {
            Write-Host "2. Kein Schaltplan gefunden - nur Daten aus der Leiterplatte." -ForegroundColor Yellow
        }

        function N([string]$v) { $d = 0.0; if ([double]::TryParse($v, [Globalization.NumberStyles]::Float, $Inv, [ref]$d)) { return $d.ToString("0.####", $Inv) }; return $v }
        $q = { param($v) '"' + ([string]$v).Replace('"', '""') + '"' }
        $rows = foreach ($p in ($pos | Sort-Object { [regex]::Replace($_.Ref, '\d+', { param($m) $m.Value.PadLeft(6, '0') }) })) {
            $i = $info[$p.Ref]
            [pscustomobject]@{
                Ref = $p.Ref; Val = $p.Val; Pkg = $p.Package; X = (N $p.PosX); Y = (N $p.PosY); Rot = (N $p.Rot)
                Side = $(if ($p.Side -match '^b') { "Bottom" } else { "Top" })
                Mfr = $(if ($i) { $i.Manufacturer } else { "" }); MPN = $(if ($i) { $i.MPN } else { "" })
                LCSC = $(if ($i) { $i.LCSC } else { "" }); Mouser = $(if ($i) { $i.Mouser } else { "" })
                Desc = $(if ($i) { $i.Description } else { "" }); Fp = $(if ($i) { ($i.Footprint -replace '^[^:]*:', '') } else { $p.Package })
            }
        }
        $nTop = @($rows | Where-Object { $_.Side -eq "Top" }).Count
        Write-Host ("   {0} Bauteile ({1} oben, {2} unten)" -f @($rows).Count, $nTop, (@($rows).Count - $nTop))

        Write-Host "3. Dateien schreiben ..." -ForegroundColor Cyan
        if ($jlc) {
            $cpl = Join-Path $bdir ($name + "_CPL_JLCPCB.csv")
            $l = @("Designator,Mid X,Mid Y,Layer,Rotation")
            foreach ($r in $rows) { $l += (@($r.Ref, ($r.X + "mm"), ($r.Y + "mm"), $r.Side, $r.Rot) | ForEach-Object { & $q $_ }) -join "," }
            [IO.File]::WriteAllText($cpl, (($l -join "`r`n") + "`r`n"), (New-Object Text.UTF8Encoding $false))
            # passende JLCPCB-Stückliste (gleiche Bauteile, gruppiert nach LCSC-Nummer/Wert/Footprint, ohne Nummer auch nach MPN)
            $bom = Join-Path $bdir ($name + "_BOM_JLCPCB.csv")
            # Fiducials und Testpunkte: in der CPL (Position und Winkel), aber nicht in der Stückliste
            $bomRows = @($rows | Where-Object { -not ((Get-Command Test-KedNonPart -ErrorAction SilentlyContinue) -and (Test-KedNonPart $_.Ref $_.Val $_.Fp)) })
            $g = $bomRows | Group-Object { $_.LCSC + "|" + $(if (-not $_.LCSC) { $_.MPN }) + "|" + $_.Val + "|" + $_.Fp }
            $l = @("Comment,Designator,Footprint,LCSC Part #")
            foreach ($x in $g) { $f = $x.Group[0]; $l += (@($f.Val, (($x.Group | ForEach-Object { $_.Ref }) -join ","), $f.Fp, $f.LCSC) | ForEach-Object { & $q $_ }) -join "," }
            [IO.File]::WriteAllText($bom, (($l -join "`r`n") + "`r`n"), (New-Object Text.UTF8Encoding $false))
            $outFiles += @($cpl, $bom)
            $noLcsc = @($bomRows | Where-Object { -not $_.LCSC })
            if ($noLcsc.Count) { Write-Host ("   ohne LCSC-Nummer (werden von JLCPCB nicht bestückt): " + (($noLcsc | ForEach-Object { $_.Ref }) -join ", ")) -ForegroundColor Yellow }
            Write-Host "   Hinweis: JLCPCB zeigt die Drehwinkel in der Vorschau; einzelne Footprints müssen dort ggf. gedreht werden." -ForegroundColor DarkGray
        } else {
            $out = Join-Path $bdir ($name + "_Bestueckung.csv")
            $l = @("Designator,Value,Footprint,Mid X (mm),Mid Y (mm),Rotation,Layer,Manufacturer,MPN,LCSC,Mouser,Description,Status")
            foreach ($r in $rows) { $l += (@($r.Ref, $r.Val, $r.Fp, $r.X, $r.Y, $r.Rot, $r.Side, $r.Mfr, $r.MPN, $r.LCSC, $r.Mouser, $r.Desc, $stByRef[$r.Ref]) | ForEach-Object { & $q $_ }) -join "," }
            [IO.File]::WriteAllText($out, (($l -join "`r`n") + "`r`n"), (New-Object Text.UTF8Encoding $true))
            $outFiles += $out
        }
        foreach ($f in $outFiles) { Write-Host ("   " + $f) -ForegroundColor Gray }
        Write-Host ""
        Write-Host ("Fertig ({0}) - Koordinaten in mm bezogen auf den Nullpunkt der Leiterplatte." -f $stamp) -ForegroundColor Green
    }

    if (Get-Command Write-PartStatusNote -ErrorAction SilentlyContinue) {
        Write-PartStatusNote $stIssues $(if ($Aktion -eq "Gerber") { $camDir } else { $bdir }) ("{0} - {1}" -f $name, $(if ($Aktion -eq "Gerber") { "Gerber- und Bohrdaten" } else { "Bestueckungsdaten" }))
    }
    if (-not $KeinOrdner -and $outFiles.Count) {
        $first = $outFiles[0]
        if (Test-Path $first -PathType Leaf) { Start-Process explorer.exe -ArgumentList ('/select,"' + $first + '"') }
        else { Start-Process explorer.exe -ArgumentList ('"' + $first + '"') }
    }
} catch {
    Write-Host ""
    Write-Host ("FEHLER: {0}" -f $_.Exception.Message) -ForegroundColor Red
    exit 1
}
exit 0
