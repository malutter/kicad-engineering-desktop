<#
  Check_Project.ps1  -  Prüfung eines KiCad-Projekts vor der Fertigung

  Prüft Schaltplan (ERC), Leiterplatte (DRC inkl. Abgleich mit dem Schaltplan) und liest die Stückliste.
  Das Ergebnis (JSON) geht nach -Ergebnis (Standard: %TEMP%); die App bewertet daraus zusammen mit den
  Preisen und Lagerbeständen der Bibliothek die Ampel und die Kosten und schreibt den Prüfbericht als
  HTML-Datei nach <Projekt>\<Revision>\.misc\<Projekt>_Pruefbericht.html. Im Projekt entstehen sonst
  keine Dateien (ERC- und DRC-Berichte liegen nur vorübergehend in %TEMP%).
#>
param(
    [string]$Pfad = "",
    [string]$LibraryRoot = "",
    [string]$Ergebnis = ""
)
$ErrorActionPreference = "Stop"
$KED = [bool]$env:KED_HOST
try {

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

    # ---- Projekt -------------------------------------------------------------------------------
    if (-not $Pfad) { throw "kein Projekt angegeben" }
    $Pfad = (Resolve-Path -LiteralPath $Pfad).Path
    if (Test-Path -LiteralPath $Pfad -PathType Container) {
        $pro = @(Get-ChildItem -LiteralPath $Pfad -Filter "*.kicad_pro")
        if ($pro.Count -ne 1) { throw "im Ordner wurde keine eindeutige .kicad_pro gefunden" }
        $Pfad = $pro[0].FullName
    }
    $base = [IO.Path]::Combine([IO.Path]::GetDirectoryName($Pfad), [IO.Path]::GetFileNameWithoutExtension($Pfad))
    $sch = $base + ".kicad_sch"
    $pcb = $base + ".kicad_pcb"
    $name = [IO.Path]::GetFileName($base)
    $projDir = [IO.Path]::GetDirectoryName($Pfad)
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
    New-Item -ItemType Directory -Force -Path $miscDir | Out-Null
    # Dateien früherer Versionen (JSON-Ergebnis, ERC-/DRC-Berichte) entfernen: es bleibt nur der HTML-Bericht
    foreach ($old in @("pruefung.json", ($name + "_ERC.json"), ($name + "_DRC.json"))) {
        $op = Join-Path $miscDir $old
        if (Test-Path -LiteralPath $op) { Remove-Item -LiteralPath $op -Force -ErrorAction SilentlyContinue }
    }
    if (-not $Ergebnis) { $Ergebnis = Join-Path $env:TEMP "KED_pruefung.json" }
    # Verstöße für den Bericht: Schwere, Art, Text, Blatt/Gruppe, betroffene Elemente mit Position
    function ConvertTo-Findings($list, [string]$group = "", [string]$sheet = "") {
        $out = @()
        foreach ($v in @($list | Where-Object { $_ }) | Select-Object -First 400) {
            $its = @(foreach ($it in @($v.items)) { if ($it) { [ordered]@{ d = [string]$it.description; x = $(if ($it.pos) { [math]::Round([double]$it.pos.x, 2) } else { $null }); y = $(if ($it.pos) { [math]::Round([double]$it.pos.y, 2) } else { $null }) } } })
            $out += [ordered]@{ sev = [string]$v.severity; type = [string]$v.type; desc = [string]$v.description; group = $group; sheet = $sheet; items = $its }
        }
        return ,$out
    }

    function Get-Rev([string]$f) {
        if (-not (Test-Path -LiteralPath $f)) { return "" }
        $t = [IO.File]::ReadAllText($f, [Text.Encoding]::UTF8)
        $m = [regex]::Match($t, '\(title_block[\s\S]*?\(rev "([^"]*)"')
        if ($m.Success) { return $m.Groups[1].Value } else { return "" }
    }

    Write-Host ("Projekt:      {0}" -f $name)
    $rev = Get-Rev $sch
    if ($rev) { Write-Host ("Revision:     {0}" -f $rev) }
    Write-Host ""
    $res = [ordered]@{ name = $name; dir = $projDir; rev = $rev; sch = (Test-Path -LiteralPath $sch); pcb = (Test-Path -LiteralPath $pcb) }

    # Verstöße ausführlich ins Protokoll: Art, Beschreibung, betroffene Elemente mit Position (mm)
    function Write-Violations($list, [string]$title, [string]$sheet = "") {
        $list = @($list | Where-Object { $_ })
        if (-not $list.Count) { return }
        if ($title) { Write-Host ("   {0}:" -f $title) -ForegroundColor DarkGray }
        $n = 0
        foreach ($v in $list) {
            $n++
            if ($n -gt 150) { Write-Host ("   … und {0} weitere (alle im Prüfbericht)" -f ($list.Count - 150)) -ForegroundColor DarkGray; break }
            $sev = [string]$v.severity
            $col = if ($sev -eq "error") { "Red" } else { "Yellow" }
            $sevTxt = if ($sev -eq "error") { "Fehler" } elseif ($sev) { "Warnung" } else { "Hinweis" }
            $type = if ($v.type) { " [" + [string]$v.type + "]" } else { "" }
            Write-Host ("   {0}{1}: {2}{3}" -f $sevTxt, $type, [string]$v.description, $(if ($sheet) { "  (Blatt " + $sheet + ")" } else { "" })) -ForegroundColor $col
            foreach ($it in @($v.items)) {
                if (-not $it) { continue }
                $pos = ""
                if ($it.pos) { $pos = "  @ ({0:0.##} mm, {1:0.##} mm)" -f [double]$it.pos.x, [double]$it.pos.y }
                Write-Host ("      - {0}{1}" -f [string]$it.description, $pos) -ForegroundColor Gray
            }
        }
    }

    # ---- 1. ERC ---------------------------------------------------------------------------------
    Write-Host "1. Schaltplan prüfen (ERC) ..." -ForegroundColor Cyan
    $erc = [ordered]@{ ran = $false; errors = 0; warnings = 0; items = @(); list = @() }
    if ($res.sch) {
        $rep = Join-Path $env:TEMP ("erc_" + [guid]::NewGuid().ToString("N") + ".json")
        [void](Invoke-KiCadCli @("sch", "erc", "--output", $rep, "--format", "json", "--severity-error", "--severity-warning", "--units", "mm", $sch) -AllowFail)
        if (Test-Path $rep) {
            $j = Get-Content $rep -Raw -Encoding UTF8 | ConvertFrom-Json
            Remove-Item -LiteralPath $rep -Force -ErrorAction SilentlyContinue
            foreach ($s in @($j.sheets)) { $erc.list += (ConvertTo-Findings $s.violations "" ([string]$s.path)) }
            $all = @(); foreach ($s in @($j.sheets)) { $all += @($s.violations) }
            $erc.ran = $true
            $erc.errors = @($all | Where-Object { $_.severity -eq "error" }).Count
            $erc.warnings = @($all | Where-Object { $_.severity -ne "error" }).Count
            $erc.items = @($all | Select-Object -First 25 | ForEach-Object { [string]$_.severity + ": " + [string]$_.description })
        }
        $c = if ($erc.errors) { "Red" } elseif ($erc.warnings) { "Yellow" } else { "Green" }
        Write-Host ("   {0} Fehler, {1} Warnungen" -f $erc.errors, $erc.warnings) -ForegroundColor $c
        if ($erc.ran) { foreach ($s in @($j.sheets)) { Write-Violations $s.violations "" ([string]$s.path) } }
    } else { Write-Host "   kein Schaltplan" -ForegroundColor Yellow }

    # ---- 2. DRC ---------------------------------------------------------------------------------
    Write-Host "2. Leiterplatte prüfen (DRC, Abgleich mit dem Schaltplan) ..." -ForegroundColor Cyan
    $drc = [ordered]@{ ran = $false; errors = 0; warnings = 0; unconnected = 0; parity = 0; items = @(); list = @() }
    if ($res.pcb) {
        $rep = Join-Path $env:TEMP ("drc_" + [guid]::NewGuid().ToString("N") + ".json")
        [void](Invoke-KiCadCli @("pcb", "drc", "--output", $rep, "--format", "json", "--schematic-parity", "--severity-error", "--severity-warning", "--units", "mm", $pcb) -AllowFail)
        if (Test-Path $rep) {
            $j = Get-Content $rep -Raw -Encoding UTF8 | ConvertFrom-Json
            Remove-Item -LiteralPath $rep -Force -ErrorAction SilentlyContinue
            $drc.list = @((ConvertTo-Findings $j.violations "Designregeln") + (ConvertTo-Findings $j.unconnected_items "Nicht verbunden") + (ConvertTo-Findings $j.schematic_parity "Abgleich mit dem Schaltplan"))
            $v = @($j.violations)
            $drc.ran = $true
            $drc.errors = @($v | Where-Object { $_.severity -eq "error" }).Count
            $drc.warnings = @($v | Where-Object { $_.severity -ne "error" }).Count
            $drc.unconnected = @($j.unconnected_items).Count
            $drc.parity = @($j.schematic_parity).Count
            $drc.items = @(($v + @($j.schematic_parity)) | Select-Object -First 25 | ForEach-Object { [string]$_.severity + ": " + [string]$_.description })
        }
        $c = if ($drc.errors -or $drc.unconnected) { "Red" } elseif ($drc.warnings -or $drc.parity) { "Yellow" } else { "Green" }
        Write-Host ("   {0} Fehler, {1} Warnungen, {2} nicht verbunden, {3} Abweichungen zum Schaltplan" -f $drc.errors, $drc.warnings, $drc.unconnected, $drc.parity) -ForegroundColor $c
        if ($drc.ran) {
            Write-Violations $j.violations "Designregeln"
            Write-Violations $j.unconnected_items "Nicht verbunden"
            Write-Violations $j.schematic_parity "Abweichungen zum Schaltplan"
        }
    } else { Write-Host "   noch keine Leiterplatte" -ForegroundColor Yellow }

    # ---- 3. Stückliste --------------------------------------------------------------------------
    Write-Host "3. Stückliste lesen ..." -ForegroundColor Cyan
    $bom = @()
    if ($res.sch) {
        $tmp = Join-Path $env:TEMP ("bomp_" + [guid]::NewGuid().ToString("N") + ".csv")
        [void](Invoke-KiCadCli @("sch", "export", "bom", "--output", $tmp,
            "--fields", 'Reference,Value,Footprint,${QUANTITY},LCSC,MPN,Manufacturer,Mouser',
            "--labels", "Ref,Value,Footprint,Qty,LCSC,MPN,Manufacturer,Mouser",
            "--group-by", "LCSC,MPN,Manufacturer,Value,Footprint", "--exclude-dnp",
            "--field-delimiter", ",", "--string-delimiter", '"', "--ref-delimiter", ", ", "--ref-range-delimiter", "", $sch))
        $stScript0 = Join-Path $PSScriptRoot "KED_Status.ps1"
        $raw = @(Import-Csv -LiteralPath $tmp -Encoding UTF8)
        if (Test-Path -LiteralPath $stScript0) { . $stScript0; $raw = @(Merge-KedBomRows $raw) }
        $bom = @($raw | ForEach-Object {
            [ordered]@{ ref = $_.Ref; value = $_.Value; footprint = $_.Footprint; qty = [int]("0" + ($_.Qty -replace '\D', '')); lcsc = ([string]$_.LCSC).Trim(); mpn = $_.MPN; manufacturer = $_.Manufacturer; mouser = $_.Mouser }
        })
        # Fiducials und Testpunkte sind keine Bauteile (keine Bestellung, keine Preise)
        if (Test-Path -LiteralPath $stScript0) { $bom = @($bom | Where-Object { -not (Test-KedNonPart $_.ref $_.value $_.footprint) }) }
        Remove-Item -ErrorAction SilentlyContinue $tmp
        Write-Host ("   {0} Positionen" -f $bom.Count)
    }

    # ---- 4. Gerber-Daten aktuell? ---------------------------------------------------------------
    $ger = [ordered]@{ exists = $false; outdated = $false; dir = "" }
    if ($res.pcb) {
        $dirs = @(Get-ChildItem -LiteralPath $camDir -Directory -Filter "gerber_*" -ErrorAction SilentlyContinue)
        if ($dirs.Count) {
            $newest = $dirs | Sort-Object LastWriteTime -Descending | Select-Object -First 1
            $ger.exists = $true; $ger.dir = $newest.FullName
            $ger.outdated = (Get-Item -LiteralPath $pcb).LastWriteTime -gt $newest.LastWriteTime
        }
    }
    Write-Host ("4. Gerber-Daten: {0}" -f $(if (-not $ger.exists) { "noch nicht erzeugt" } elseif ($ger.outdated) { "älter als die Leiterplatte" } else { "aktuell" })) -ForegroundColor $(if ($ger.exists -and -not $ger.outdated) { "Green" } else { "Yellow" })

    # ---- 5. Bauteilstatus (EOL, NRND, Gesperrt) ---------------------------------------------------
    $stat = @()
    $stScript = Join-Path $PSScriptRoot "KED_Status.ps1"
    if ($res.sch -and (Test-Path -LiteralPath $stScript)) {
        . $stScript
        $iss = @(Get-PartStatusIssues $LibraryRoot $sch)
        $stat = @($iss | ForEach-Object { [ordered]@{ ref = $_.Ref; symbol = $_.Symbol; status = $_.Status; source = $_.Quelle } })
        if ($iss.Count) { Write-PartStatusNote $iss $null $name }
        else { Write-Host "5. Bauteilstatus: alle Bauteile ohne EOL, NRND oder Gesperrt" -ForegroundColor Green }
    }
    $res.status = $stat

    $res.erc = $erc; $res.drc = $drc; $res.bom = $bom; $res.gerber = $ger
    $res.misc = $miscDir
    $res.generated = (Get-Date -Format "yyyy-MM-ddTHH:mm:ss")
    $od = Split-Path $Ergebnis -Parent
    if ($od) { New-Item -ItemType Directory -Force -Path $od | Out-Null }
    [IO.File]::WriteAllText($Ergebnis, ($res | ConvertTo-Json -Depth 8), (New-Object Text.UTF8Encoding $false))
} catch {
    Write-Host ("FEHLER: {0}" -f $_.Exception.Message) -ForegroundColor Red
    exit 1
}
