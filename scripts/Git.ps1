<#
  Git / GitHub fuer den Bibliotheksordner

  Aktionen (-Aktion):
    Status      Zweig, Abstand zu GitHub und geaenderte Dateien
    Verlauf     die letzten 20 Commits
    Pull        Aenderungen von GitHub holen (nur Vorspulen, nichts wird ueberschrieben)
    Hochladen   alle Aenderungen committen (-Nachricht), mit GitHub abgleichen und pushen;
                bei neuer Programmversion (Cargo.toml) zusaetzlich ein GitHub-Release v<Version>
                (abschaltbar mit KED_GIT_RELEASE=0)

  Aufruf:  KiCad Engineering Desktop -> Werkzeuge -> Entwicklungswerkzeuge -> GitHub
  Braucht Git fuer Windows (git.exe). Die Anmeldung bei GitHub uebernimmt der
  Git Credential Manager (beim ersten Push oeffnet sich ggf. ein Anmeldefenster).
#>
param(
    [string]$LibraryRoot = "",
    [ValidateSet("Status", "Verlauf", "Pull", "Hochladen")][string]$Aktion = "Status",
    [string]$Nachricht = ""
)
$ErrorActionPreference = "Continue"      # git schreibt Hinweise nach stderr, das ist kein Fehler
$KED = [bool]$env:KED_HOST
$env:GIT_TERMINAL_PROMPT = "0"          # nie auf Eingaben im (unsichtbaren) Terminal warten

function Find-LibraryRoot([string]$Start) {
    $d = $Start
    while ($d) {
        if ((Test-Path (Join-Path $d "symbols")) -and (Test-Path (Join-Path $d "footprints"))) { return $d }
        $p = Split-Path $d -Parent; if ($p -eq $d) { break }; $d = $p
    }
    throw "Bibliotheksordner nicht gefunden."
}
if (-not $LibraryRoot) { $LibraryRoot = Find-LibraryRoot $PSScriptRoot }

# git.exe suchen
$git = (Get-Command git.exe -ErrorAction SilentlyContinue | Select-Object -First 1).Source
if (-not $git) {
    foreach ($c in @("$env:ProgramFiles\Git\cmd\git.exe", "${env:ProgramFiles(x86)}\Git\cmd\git.exe", "$env:LOCALAPPDATA\Programs\Git\cmd\git.exe")) {
        if ($c -and (Test-Path $c)) { $git = $c; break }
    }
}
if (-not $git) {
    Write-Host "Git wurde nicht gefunden. Bitte 'Git for Windows' installieren (git-scm.com)." -ForegroundColor Red
    exit 1
}
if (-not (Test-Path (Join-Path $LibraryRoot ".git"))) {
    Write-Host "Der Bibliotheksordner ist kein Git-Repository: $LibraryRoot" -ForegroundColor Red
    exit 1
}

# git ausfuehren, Ausgabe zeilenweise anzeigen, Exitcode zurueckgeben
# (einfache Funktionen ohne param-Block: alle Argumente, auch "-m", landen unveraendert in $args)
function G {
    $out = & $git -C $LibraryRoot -c core.quotepath=false -c color.ui=false @args 2>&1
    $code = $LASTEXITCODE
    foreach ($l in $out) { Write-Host ("   " + [string]$l) -ForegroundColor Gray }
    return $code
}
# nur Ausgabe holen (ohne Anzeige)
function GQ {
    $out = & $git -C $LibraryRoot -c core.quotepath=false @args 2>$null
    return (@($out) -join "`n").Trim()
}

$branch = GQ rev-parse --abbrev-ref HEAD
$remote = GQ remote get-url origin
Write-Host ("Repository: {0}" -f $LibraryRoot)
Write-Host ("Zweig:      {0}" -f $branch)
if ($remote) { Write-Host ("GitHub:     {0}" -f $remote) }
Write-Host ""

function Show-Ahead {
    [void](G fetch --quiet origin)
    $ab = GQ rev-list --left-right --count "HEAD...@{u}"
    if ($ab -match '^(\d+)\s+(\d+)$') {
        $ahead = [int]$Matches[1]; $behind = [int]$Matches[2]
        if ($ahead -eq 0 -and $behind -eq 0) { Write-Host "Auf dem Stand von GitHub." -ForegroundColor Green }
        if ($ahead -gt 0) { Write-Host ("{0} lokale Commit(s) noch nicht auf GitHub -> 'Hochladen'" -f $ahead) -ForegroundColor Yellow }
        if ($behind -gt 0) { Write-Host ("{0} neue Commit(s) auf GitHub -> 'Herunterladen'" -f $behind) -ForegroundColor Yellow }
    }
}

# ---------------------------------------------------------------- GitHub-Release zur Programmversion
# Nach einem erfolgreichen Push: gibt es zur Version in .misc\app-tauri\src-tauri\Cargo.toml noch kein
# Release (Tag v<Version>), wird eins angelegt – mit den Commits seit dem letzten Release und der .exe.
# Anmeldung: GitHub CLI (gh auth token), sonst der Zugang aus dem Git Credential Manager.
function Get-GitHubToken {
    $gh = Get-Command gh.exe -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($gh) {
        $t = (& $gh.Source auth token 2>$null | Out-String).Trim()
        if ($t) { return $t }
    }
    $env:GIT_TERMINAL_PROMPT = "0"
    $out = "protocol=https`nhost=github.com`n`n" | & $git credential fill 2>$null
    foreach ($l in @($out)) { if ([string]$l -like "password=*") { return ([string]$l).Substring(9) } }
    return $null
}

function New-AppRelease {
    $cargo = Join-Path $LibraryRoot ".misc\app-tauri\src-tauri\Cargo.toml"
    if (-not (Test-Path -LiteralPath $cargo)) { return }
    $m = [regex]::Match([IO.File]::ReadAllText($cargo), '(?m)^version\s*=\s*"([^"]+)"')
    if (-not $m.Success) { return }
    $ver = $m.Groups[1].Value
    $tag = "v" + $ver
    Write-Host ""
    Write-Host ("5. GitHub-Release fuer Version {0} ..." -f $ver) -ForegroundColor Cyan
    $exists = GQ ls-remote --tags origin ("refs/tags/" + $tag)
    if ($exists) { Write-Host ("   Release {0} gibt es schon (keine neue Programmversion)." -f $tag) -ForegroundColor DarkGray; return }
    if ($remote -notmatch 'github\.com[:/]+([^/]+)/([^/]+?)(\.git)?/?$') { Write-Host "   Hinweis: kein GitHub-Remote – kein Release." -ForegroundColor Yellow; return }
    $owner = $Matches[1]; $repo = $Matches[2]
    $token = Get-GitHubToken
    if (-not $token) { Write-Host "   Hinweis: keine GitHub-Anmeldung gefunden (gh oder Git Credential Manager) – Release nicht erzeugt." -ForegroundColor Yellow; return }

    # Beschreibung: Commits seit dem letzten Release-Tag
    $prev = GQ describe --tags --abbrev=0 --match "v*" HEAD
    $log = if ($prev) { GQ log ($prev + "..HEAD") "--format=- %s" } else { GQ log -n 30 "--format=- %s" }
    $notes = "KiCad Engineering Desktop $ver`n`n" + $(if ($prev) { "Aenderungen seit $prev`:`n" } else { "Letzte Aenderungen:`n" }) + $log
    $sha = GQ rev-parse HEAD

    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $hdr = @{ Authorization = "Bearer $token"; Accept = "application/vnd.github+json"; "User-Agent" = "KiCad-Engineering-Desktop"; "X-GitHub-Api-Version" = "2022-11-28" }
    $body = @{ tag_name = $tag; target_commitish = $sha; name = "KiCad Engineering Desktop $ver"; body = $notes; draft = $false; prerelease = $false } | ConvertTo-Json
    try {
        $rel = Invoke-RestMethod -Method Post -Uri "https://api.github.com/repos/$owner/$repo/releases" -Headers $hdr -Body ([Text.Encoding]::UTF8.GetBytes($body)) -ContentType "application/json; charset=utf-8"
    } catch {
        Write-Host ("   Hinweis: Release konnte nicht erzeugt werden: {0}" -f $_.Exception.Message) -ForegroundColor Yellow
        return
    }
    Write-Host ("   Release {0} angelegt: {1}" -f $tag, $rel.html_url) -ForegroundColor Green

    # .exe anhaengen, wenn sie zu dieser Version gebaut wurde (build-hash.txt: <hash>|<Version>)
    $exe = Join-Path $LibraryRoot ".misc\app-tauri\KiCad Engineering Desktop.exe"
    $bh = Join-Path $LibraryRoot ".misc\app-tauri\src-tauri\build-hash.txt"
    $built = if (Test-Path -LiteralPath $bh) { ([IO.File]::ReadAllText($bh).Trim() -split '\|')[-1] } else { "" }
    if ((Test-Path -LiteralPath $exe) -and $built -eq $ver) {
        try {
            $up = ($rel.upload_url -replace '\{.*\}$', '') + "?name=" + [uri]::EscapeDataString("KiCad-Engineering-Desktop-$ver.exe")
            [void](Invoke-RestMethod -Method Post -Uri $up -Headers $hdr -InFile $exe -ContentType "application/octet-stream")
            Write-Host ("   Programmdatei angehaengt: KiCad-Engineering-Desktop-{0}.exe" -f $ver) -ForegroundColor Green
        } catch {
            Write-Host ("   Hinweis: .exe konnte nicht angehaengt werden: {0}" -f $_.Exception.Message) -ForegroundColor Yellow
        }
    } else {
        Write-Host ("   Hinweis: die .exe ist nicht mit Version {0} gebaut – ohne Programmdatei." -f $ver) -ForegroundColor Yellow
    }
    [void](G fetch --tags --quiet origin)
}

switch ($Aktion) {
    "Status" {
        Show-Ahead
        $st = GQ status --porcelain
        if (-not $st) { Write-Host "Keine lokalen Aenderungen." -ForegroundColor Green }
        else {
            $n = @($st -split "`n").Count
            Write-Host ("{0} geaenderte Datei(en):" -f $n) -ForegroundColor Cyan
            [void](G status --short)
        }
    }
    "Verlauf" {
        [void](G log -n 20 "--date=format:%d.%m.%Y %H:%M" "--format=%h  %ad  %an  %s")
    }
    "Pull" {
        Write-Host "Aenderungen von GitHub holen ..." -ForegroundColor Cyan
        $code = G pull --ff-only
        if ($code -ne 0) {
            Write-Host "Herunterladen nicht moeglich (lokale und GitHub-Aenderungen laufen auseinander oder ungespeicherte Aenderungen stehen im Weg)." -ForegroundColor Red
            Write-Host "Tipp: zuerst 'Hochladen' ausfuehren, das gleicht beide Seiten ab." -ForegroundColor Yellow
            exit 1
        }
        Write-Host "Fertig." -ForegroundColor Green
    }
    "Hochladen" {
        if (-not $Nachricht.Trim()) { $Nachricht = "Bibliothek aktualisiert (" + (Get-Date -Format "dd.MM.yyyy HH:mm") + ")" }
        # Auswahl aus der App (eine Datei pro Zeile in $env:KED_GIT_FILES), sonst alles
        $sel = @(([string]$env:KED_GIT_FILES) -split "`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ })
        if ($sel.Count) {
            Write-Host ("1. {0} ausgewaehlte Datei(en) vormerken ..." -f $sel.Count) -ForegroundColor Cyan
            [void](G reset -q)
            foreach ($f in $sel) { [void](G add -A -- $f) }
        } else {
            Write-Host "1. Aenderungen vormerken (git add -A) ..." -ForegroundColor Cyan
            [void](G add -A)
        }
        $staged = GQ diff --cached --name-only
        if ($staged) {
            Write-Host ("2. Commit: {0}" -f $Nachricht) -ForegroundColor Cyan
            $code = G commit -m $Nachricht
            if ($code -ne 0) { Write-Host "Commit fehlgeschlagen." -ForegroundColor Red; exit 1 }
        } else {
            Write-Host "2. Keine neuen Aenderungen zum Committen." -ForegroundColor DarkGray
        }
        Write-Host "3. Mit GitHub abgleichen (git pull --rebase) ..." -ForegroundColor Cyan
        $code = G pull --rebase
        if ($code -ne 0) {
            Write-Host "Abgleich nicht moeglich: Es gibt Konflikte mit Aenderungen auf GitHub." -ForegroundColor Red
            Write-Host "Der Abgleich wird abgebrochen, deine Commits bleiben erhalten. Bitte die Konflikte in Git GUI / Git Bash loesen." -ForegroundColor Yellow
            [void](G rebase --abort)
            exit 1
        }
        Write-Host "4. Hochladen (git push) ..." -ForegroundColor Cyan
        $code = G push
        if ($code -ne 0) {
            Write-Host "Push fehlgeschlagen. Ist die Anmeldung bei GitHub eingerichtet (Git Credential Manager)?" -ForegroundColor Red
            exit 1
        }
        Write-Host "Alles auf GitHub." -ForegroundColor Green
        if ([string]$env:KED_GIT_RELEASE -ne "0") { New-AppRelease }
    }
}
exit 0
