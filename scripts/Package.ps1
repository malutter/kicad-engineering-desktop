<#
  Package.ps1  -  Fertigungspaket mit einem Klick

  Erzeugt nacheinander Gerber- und Bohrdaten, Bestückungsdaten, Stückliste (LCSC + Kosten),
  den Schaltplan als PDF und das 3D-Modell (STEP) und legt alles in
      <Projekt>\<Revision>\production\paket_<Projekt>_Rev<Revision>_<Datum>\   und als ZIP daneben.
#>
param(
    [string]$Pfad = "",
    [string]$LibraryRoot = "",
    [string]$Format = "JLCPCB",
    [int]$Platinen = 1,
    [switch]$KeinDRC,
    [switch]$KeinStep,
    [switch]$MouserListe,
    [switch]$KeinOrdner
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
    New-Item -ItemType Directory -Force -Path $prodDir | Out-Null

    function Get-Rev([string]$f) {
        if (-not (Test-Path -LiteralPath $f)) { return "" }
        $t = [IO.File]::ReadAllText($f, [Text.Encoding]::UTF8)
        $m = [regex]::Match($t, '\(title_block[\s\S]*?\(rev "([^"]*)"')
        if ($m.Success) { return $m.Groups[1].Value } else { return "" }
    }

    $rev = Get-Rev $sch
    $revTxt = if ($rev) { "_Rev" + ($rev -replace '[\\/:*?"<>| ]', '') } else { "" }
    $pkgName = "paket_{0}{1}_{2}" -f $name, $revTxt, (Get-Date -Format "yyyy-MM-dd_HHmm")
    $pkg = Join-Path $prodDir $pkgName
    New-Item -ItemType Directory -Force -Path $pkg | Out-Null
    Write-Host ("Projekt:      {0}{1}" -f $name, $(if ($rev) { "   Revision " + $rev } else { "" }))
    Write-Host ("Paket:        {0}" -f $pkg)
    Write-Host ""
    if (-not (Test-Path -LiteralPath $pcb)) { throw "Leiterplatte nicht gefunden: $pcb" }

    # Teilschritte in eigenem PowerShell-Prozess (die Skripte beenden sich bei Fehlern mit exit)
    $hostScript = Join-Path $PSScriptRoot "KED_Host.ps1"
    function Invoke-Step([string]$Script, [string]$ArgText) {
        $cmd = ". '" + $hostScript.Replace("'", "''") + "'; & '" + (Join-Path $PSScriptRoot $Script).Replace("'", "''") + "' " + $ArgText + "; exit `$LASTEXITCODE"
        & powershell.exe -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command $cmd | ForEach-Object { [Console]::Out.WriteLine("   " + $_) }
        return $LASTEXITCODE
    }
    function Q([string]$s) { "'" + $s.Replace("'", "''") + "'" }
    $libArg = if ($LibraryRoot) { " -LibraryRoot " + (Q $LibraryRoot) } else { "" }
    $fails = @()

    Write-Host "1. Gerber- und Bohrdaten ..." -ForegroundColor Cyan
    $code = Invoke-Step "Manufacturing.ps1" ("-Aktion Gerber -Pfad " + (Q $Pfad) + " -Format " + $Format + $libArg + " -KeinZip -KeinOrdner" + $(if ($KeinDRC) { " -KeinDRC" } else { "" }))
    $gdir = Join-Path $camDir ("gerber_" + $(if ($Format -eq "JLCPCB") { "jlcpcb" } else { "standard" }))
    if ($code -ne 0 -or -not (Test-Path $gdir)) { throw "Gerber-Daten konnten nicht erzeugt werden (siehe oben)." }
    Copy-Item -Recurse -Force -LiteralPath $gdir -Destination (Join-Path $pkg "gerber")

    Write-Host "2. Bestückungsdaten ..." -ForegroundColor Cyan
    $code = Invoke-Step "Manufacturing.ps1" ("-Aktion Bestueckung -Pfad " + (Q $Pfad) + " -Format " + $(if ($Format -eq "JLCPCB") { "JLCPCB" } else { "Allgemein" }) + $libArg + " -KeinOrdner")
    $bdir = Join-Path $prodDir "bestueckung"
    if ($code -eq 0 -and (Test-Path $bdir)) { Copy-Item -Recurse -Force -LiteralPath $bdir -Destination (Join-Path $pkg "bestueckung") } else { $fails += "Bestückungsdaten" }

    Write-Host "3. Stückliste ..." -ForegroundColor Cyan
    $code = Invoke-Step "Export_BOM.ps1" ("-Pfad " + (Q $sch) + " -Platinen " + $Platinen + $libArg + " -Dateien " + $(if ($MouserListe) { "LCSC,BOM,Mouser" } else { "LCSC,BOM" }) + " -KeinOrdner")
    $bomDir = Join-Path $prodDir "bom"
    if (-not (Test-Path -LiteralPath $bomDir)) { $bomDir = Join-Path $projDir "bom" }   # alte Projektstruktur
    New-Item -ItemType Directory -Force -Path (Join-Path $pkg "bom") | Out-Null
    $copied = 0
    foreach ($f in @("_LCSC.csv", "_BOM.csv", "_Mouser.csv")) {
        $src = Join-Path $bomDir ($name + $f)
        if (Test-Path -LiteralPath $src) { Copy-Item -Force -LiteralPath $src -Destination (Join-Path $pkg "bom"); $copied++ }
    }
    if ($code -ne 0 -or $copied -eq 0) { $fails += "Stückliste" }

    Write-Host "4. Schaltplan als PDF ..." -ForegroundColor Cyan
    $pdf = Join-Path $pkg ($name + "_Schaltplan.pdf")
    if ((Invoke-KiCadCli @("sch", "export", "pdf", "--output", $pdf, $sch) -AllowFail) -eq 0 -and (Test-Path $pdf)) { Write-Host "   OK" -ForegroundColor Green } else { $fails += "Schaltplan-PDF"; Write-Host "   fehlgeschlagen" -ForegroundColor Yellow }

    if (-not $KeinStep) {
        Write-Host "5. 3D-Modell (STEP) ..." -ForegroundColor Cyan
        $step = Join-Path $pkg ($name + ".step")
        if ((Invoke-KiCadCli @("pcb", "export", "step", "--output", $step, "--subst-models", $pcb) -AllowFail) -eq 0 -and (Test-Path $step)) { Write-Host "   OK" -ForegroundColor Green } else { $fails += "STEP"; Write-Host "   fehlgeschlagen" -ForegroundColor Yellow }
    }

    # Bauteilstatus: Hinweis direkt im Paket (und damit im ZIP)
    $stScript = Join-Path $PSScriptRoot "KED_Status.ps1"
    if (Test-Path -LiteralPath $stScript) {
        . $stScript
        Write-PartStatusNote @(Get-PartStatusIssues $LibraryRoot $sch) $pkg ("Fertigungspaket " + $pkgName)
    }

    Write-Host "6. ZIP ..." -ForegroundColor Cyan
    $zip = $pkg + ".zip"
    if (Test-Path $zip) { Remove-Item -Force $zip }
    Compress-Archive -Path (Join-Path $pkg "*") -DestinationPath $zip
    Write-Host ""
    Write-Host ("Paket:  {0}" -f $pkg) -ForegroundColor Green
    Write-Host ("ZIP:    {0}" -f $zip) -ForegroundColor Green
    if ($fails.Count) { Write-Host ("Nicht enthalten: {0}" -f ($fails -join ", ")) -ForegroundColor Yellow }
    if (-not $KeinOrdner) { Start-Process explorer.exe -ArgumentList ('"' + $pkg + '"') }
} catch {
    Write-Host ("FEHLER: {0}" -f $_.Exception.Message) -ForegroundColor Red
    exit 1
}
