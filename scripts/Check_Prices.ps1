<#
  Preise und Lagerbestand aller Bauelemente der Bibliothek mit LCSC abgleichen

  - liest bei jedem Start alle Symbole aus <LIBRARY>\symbols\*.kicad_sym, die ein Feld "LCSC" haben;
    neue oder geloeschte Bauteile und Bibliotheken werden dadurch automatisch erfasst
    (keine Liste im Skript zu pflegen; *.bak-Dateien werden ignoriert)
  - dokumentiert den in der Bibliothek hinterlegten Preis (Feld "Price LCSC (EUR, <Menge> pcs)")
  - holt live von LCSC den aktuellen Preis (gleiche Regel wie in der Bibliothek:
    Preisstaffel, die 500 Stueck abdeckt, USD / 1.0963) und den Lagerbestand
  - zeigt Preisunterschiede an; rot markiert wird ein Bauteil nur, wenn weder ein Lieferant (LCSC bzw.
    Mouser) noch das eigene Lager (%APPDATA%\KiCadEngineeringDesktop\stock.json) mindestens -LagerMin
    Stueck hat. -LagerMin kommt aus den Einstellungen des Programms (Kritischer Lagerbestand)
  - speichert den Bericht als HTML in %APPDATA%\KiCadEngineeringDesktop\log\
  - traegt danach die neuen Werte in die Symbole ein: Feld "Price LCSC (EUR, <Menge> pcs)" und
    Feld "Stock (LCSC)" (Lagerbestand mit Datum, wird bei Bedarf angelegt).
  - optional (-Mouser): zusaetzlich Preis und Lager bei Mouser ueber die offizielle Mouser Search API
    (Suche ueber die Herstellernummer MPN). Der API-Key kommt aus der Umgebungsvariablen
    KED_MOUSER_KEY (setzt KiCad Engineering Desktop) oder aus -MouserKey. Eingetragen werden die
    Felder "Mouser" (Mouser-Bestellnummer), "Price Mouser (EUR, <Menge> pcs)" und "Stock (Mouser)".
  - weitere Bezugsquellen (2./3. Quelle, Felder "Manufacturer 2", "MPN 2", "LCSC 2", "Mouser 2" bzw. 3):
    werden ebenso abgefragt; eingetragen werden "Price LCSC 2 (EUR, <Menge> pcs)", "Stock 2 (LCSC)",
    "Mouser 2", "Price Mouser 2 (EUR, <Menge> pcs)" und "Stock 2 (Mouser)". Haben sie genug Lager,
    gilt das Bauteil nicht als knapp.
  - Die Preisfelder tragen die Preisstaffel im Namen. Wird mit einer anderen Menge geprueft, werden
    die Felder umbenannt (z. B. "Price LCSC (EUR, 500 pcs)" -> "Price LCSC (EUR, 1000 pcs)").
  - Stand der Bibliothek (Zeitpunkt LCSC/Mouser, Preisstaffel) steht in %APPDATA%\KiCadEngineeringDesktop\log\last_query.txt
    Laeuft KiCad, wird vorher nachgefragt. Nur pruefen ohne Eintragen: -NichtEintragen

  - nur ein Teil der Bibliothek: -Bibliotheken "R,C" (Bauteilgruppen) bzw. -Bauteile "R:Symbol1", "C:Symbol2"; das Programm
    uebergibt die Auswahl in den Umgebungsvariablen KED_PRICE_LIBS / KED_PRICE_PARTS (ein Eintrag je Zeile). Der Bericht heisst
    dann Prices_<Datum>_partial.html, last_query.txt (Stand der ganzen Bibliothek) bleibt unveraendert.

  Aufruf:  KiCad Engineering Desktop -> Werkzeuge -> Preise & Lager pruefen
           Optionen: -Menge 1000  -LagerMin 2000  -KeinBrowser  -NichtEintragen  -Ja  -Mouser
#>
param(
    [string]$LibraryRoot = "",
    [double]$UsdEur = 0,           # nur Notfall: LCSC liefert Euro direkt; 0 = bei Bedarf EZB-Kurs holen
    [int]$Menge = 500,             # Preisstaffel, die diese Menge abdeckt
    [int]$LagerMin = 1000,         # haben weder Lieferanten noch das eigene Lager so viele Stueck, wird das Bauteil rot angezeigt
    [switch]$KeinBrowser,
    [switch]$NichtEintragen,       # nur Bericht, nichts in die Bibliothek schreiben
    [switch]$Ja,                   # ohne Rueckfrage eintragen, auch wenn KiCad geoeffnet ist
    [switch]$Mouser,               # zusaetzlich Mouser abfragen (braucht API-Key)
    [string]$MouserKey = "",       # sonst aus $env:KED_MOUSER_KEY
    [string[]]$Bibliotheken = @(), # nur diese Bibliotheken abfragen (sonst aus $env:KED_PRICE_LIBS)
    [string[]]$Bauteile = @()      # nur diese Bauteile abfragen, "Bibliothek:Symbol" (sonst aus $env:KED_PRICE_PARTS)
)
$ErrorActionPreference = "Stop"
$KED = [bool]$env:KED_HOST   # true, wenn das Skript aus KiCad Engineering Desktop gestartet wird
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$ProgressPreference = "SilentlyContinue"
$UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36"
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
$LibraryRoot = (Resolve-Path $LibraryRoot).Path

. (Join-Path $PSScriptRoot "KED_Status.ps1")   # Herkunft des Bauteilstatus (part_status.txt)

$logDir = Join-Path $env:APPDATA "KiCadEngineeringDesktop\log"
New-Item -ItemType Directory -Force -Path $logDir | Out-Null
# Im Programm schreibt die App das Protokoll selbst (mit allen Ausgaben)
if (-not $KED) { try { Start-Transcript -Path (Join-Path $logDir "last_run_log.txt") -Force | Out-Null } catch {} }
try {
    # Auswahl: ohne Angabe alle Bauteile
    if (-not $Bibliotheken.Count -and $env:KED_PRICE_LIBS) { $Bibliotheken = $env:KED_PRICE_LIBS -split "`n" }
    if (-not $Bauteile.Count -and $env:KED_PRICE_PARTS) { $Bauteile = $env:KED_PRICE_PARTS -split "`n" }
    $selLibs = @{}; foreach ($x in $Bibliotheken) { foreach ($y in ($x -split ',')) { if ($y.Trim()) { $selLibs[$y.Trim()] = $true } } }
    $selParts = @{}; foreach ($x in $Bauteile) { if ($x.Trim()) { $selParts[$x.Trim()] = $true } }
    $Teil = ($selLibs.Count + $selParts.Count) -gt 0

    # ---- 1. Bauelemente aus der Bibliothek lesen ---------------------------------
    $parts = New-Object System.Collections.Generic.List[object]
    # Bauteile ohne LCSC-Nummer lassen sich nur mit Mouser abfragen
    $mitMouser = $Mouser -and ($MouserKey -or $env:KED_MOUSER_KEY)
    function Test-Mpn([string]$s) { $t = $s.Trim(); return $t -and $t -notmatch '^(~|-|\?|n/?a|none|see datasheet)$' }
    $ohneLcsc = New-Object System.Collections.Generic.List[string]
    $symFiles = @(Get-ChildItem -Path (Join-Path $LibraryRoot "symbols") -Filter "*.kicad_sym" | Sort-Object Name)
    $lcStore = Read-KedStatusStore
    foreach ($f in $symFiles) {
        $txt = [IO.File]::ReadAllText($f.FullName, [Text.Encoding]::UTF8)
        $heads = [regex]::Matches($txt, '(?m)^\t\(symbol "([^"]+)"')
        for ($k = 0; $k -lt $heads.Count; $k++) {
            if ($Teil -and -not $selLibs.ContainsKey($f.BaseName) -and -not $selParts.ContainsKey($f.BaseName + ":" + $heads[$k].Groups[1].Value)) { continue }
            $start = $heads[$k].Index
            $end = if ($k + 1 -lt $heads.Count) { $heads[$k + 1].Index } else { $txt.Length }
            $blk = $txt.Substring($start, $end - $start)
            $p = @{}
            foreach ($m in [regex]::Matches($blk, '\(property "([^"]+)" "([^"]*)"')) {
                if (-not $p.ContainsKey($m.Groups[1].Value)) { $p[$m.Groups[1].Value] = $m.Groups[2].Value }
            }
            # Herkunft des Bauteilstatus; steht ein Feld aus einer frueheren Version noch im Symbol, gilt es
            $lcEntry = $lcStore[$f.BaseName + ":" + $heads[$k].Groups[1].Value]
            if ($lcEntry) { foreach ($n in $lcEntry.Keys) { if (-not $p[$n]) { $p[$n] = $lcEntry[$n] } } }
            if (-not $p["Lifecycle Source"] -and $p["Lifecycle"] -eq "Gesperrt") { $p["Lifecycle Source"] = "Benutzer" }
            # Fiducials und Testpunkte sind keine Bauteile zum Bestuecken: keine Preis-, Lager- oder Statusabfrage
            if (([string]$p["Reference"]) -match '^(FID|TP)[\d?]*$' -or (($heads[$k].Groups[1].Value + " " + [string]$p["Value"] + " " + [string]$p["Footprint"]) -match 'fiducial|test[ _-]?point|testpunkt|passermarke|^prog_|[ :_]prog_|avr[ _-]?isp|arm[ _-]?swd|\bswd\b|\bisp\b|programmierport|programming[ _-]?port')) { continue }
            $mainL = ([string]$p["LCSC"]).Trim().ToUpperInvariant()
            if ($mainL -notmatch '^C\d+$') { $mainL = "" }
            # weitere Bezugsquellen (2nd/3rd Source): Felder "LCSC 2", "MPN 2", "Manufacturer 2" (bzw. 3)
            $alt = @()
            foreach ($an in 2, 3) {
                $aL = ([string]$p["LCSC $an"]).Trim().ToUpperInvariant()
                $aM = ([string]$p["MPN $an"]).Trim()
                if ($aL -notmatch '^C\d+$') { $aL = "" }
                if ($aL -or $aM) {
                    $alt += [pscustomobject]@{ N = $an; LCSC = $aL; MPN = $aM; Hersteller = [string]$p["Manufacturer $an"]
                        Eur = $null; Lager = $null; Fehler = ""; MouserNr = ""; MouserEur = $null; MouserLager = $null; MouserStatus = ""
                        MouserBib = ([string]$p["Mouser $an"]).Trim(); LcBibQuelle = [string]$p["Lifecycle $an Source"]
                        LcBib = [string]$p["Lifecycle $an"]; NichtLcsc = $false; LcLcsc = ""; LcMouser = ""; LcNeu = ""; LcVon = "" }
                }
            }
            # ohne LCSC-Nummer fragt das Skript bei Mouser ueber die MPN (auch bei der 2. und 3. Quelle), sonst bleibt das Symbol aussen vor
            $viaMouser = $mitMouser -and ((Test-Mpn $p["MPN"]) -or (Test-Mpn $p["Mouser"]) -or @($alt | Where-Object { (Test-Mpn $_.MPN) -or (Test-Mpn $_.MouserBib) }).Count)
            if (-not $mainL -and ($blk -match '\(power' -or -not ($viaMouser -or @($alt | Where-Object { $_.LCSC }).Count))) {
                # Symbole ohne Nummer merken (Power-, Ground- und Flag-Symbole haben bewusst keine)
                if ($blk -notmatch '\(power') { $ohneLcsc.Add($f.BaseName + ":" + $heads[$k].Groups[1].Value) }
                continue
            }
            $lib = $null
            $priceKey = @($p.Keys | Where-Object { $_ -match '^Price (?:LCSC )?\(EUR, \d+ pcs\)$' })[0]
            $pm = [regex]::Match([string]$(if ($priceKey) { $p[$priceKey] } else { "" }), '[\d]+[.,]?\d*')
            if ($pm.Success) { $lib = [double]::Parse($pm.Value.Replace(",", "."), $Inv) }
            $parts.Add([pscustomobject]@{
                Bibliothek = $f.BaseName; Symbol = $heads[$k].Groups[1].Value; MPN = [string]$p["MPN"]
                Hersteller = [string]$p["Manufacturer"]; LCSC = $mainL; PreisBib = $lib
                PreisLive = $null; Diff = $null; DiffProz = $null; Lager = $null; Staffel = ""; Status = ""
                MouserNr = ""; MouserEur = $null; MouserLager = $null; MouserUrl = ""; MouserStatus = ""; Eigen = $null
                MouserBib = ([string]$p["Mouser"]).Trim()
                LcBib = [string]$p["Lifecycle"]; LcQuelle = [string]$p["Lifecycle Source"]; LcAuto = [string]$p["Lifecycle Auto"]; LcAutoQuelle = [string]$p["Lifecycle Auto Source"]; NichtLcsc = $false; LcLcsc = ""; LcMouser = ""; LcNeu = ""; LcVon = ""
                Alt = $alt
            })
        }
    }
    if ($Teil -and $parts.Count -eq 0) { throw "Keines der ausgewaehlten Bauteile laesst sich abfragen. Noetig ist eine LCSC-Nummer oder, wenn Mouser abgefragt wird, eine MPN." }
    # leere Bibliothek: nichts abzufragen, also auch keinen leeren Preisbericht anlegen
    if ($parts.Count -eq 0) { throw "Die Bibliothek enthaelt keine Bauteile, die sich abfragen lassen (LCSC-Nummer oder, mit Mouser, MPN). Es wird kein Preisbericht angelegt." }
    # eigenes Lager (stock.json neben settings.txt, Schluessel = LCSC-Nummer bzw. "Bibliothek:Symbol")
    $ownFile = Join-Path $env:APPDATA "KiCadEngineeringDesktop\stock.json"
    if (Test-Path -LiteralPath $ownFile) {
        try {
            $own = Get-Content -LiteralPath $ownFile -Raw -Encoding UTF8 | ConvertFrom-Json
            foreach ($p in $parts) {
                $v = $null
                foreach ($k in @([string]$p.LCSC, ($p.Bibliothek + ":" + $p.Symbol))) {
                    if ($k -and $own.PSObject.Properties[$k]) { $v = $own.PSObject.Properties[$k].Value; break }
                }
                if ($null -ne $v -and "$v" -match '^\d+$') { $p.Eigen = [double]$v }
            }
        } catch { Write-Host ("Eigenes Lager konnte nicht gelesen werden: " + $_.Exception.Message) -ForegroundColor Yellow }
    }
    $alts = @($parts | ForEach-Object { $_.Alt })
    $codes = @(@($parts | Where-Object { $_.LCSC } | ForEach-Object { $_.LCSC }) + @($alts | Where-Object { $_.LCSC } | ForEach-Object { $_.LCSC }) | Select-Object -Unique)
    $nLibs = @($parts | ForEach-Object { $_.Bibliothek } | Select-Object -Unique).Count
    if ($Teil) { Write-Host "Nur ausgewaehlte Bauteile:" -ForegroundColor Cyan }
    Write-Host ("{0} Bauelemente in {1} Bibliotheken, {2} verschiedene LCSC-Nummern" -f $parts.Count, $nLibs, $codes.Count)
    $nurMouser = @($parts | Where-Object { -not $_.LCSC }).Count
    if ($nurMouser) { Write-Host ("{0} Bauelemente ohne LCSC-Nummer, Abfrage bei Mouser ueber die MPN" -f $nurMouser) }
    foreach ($g in ($parts | Group-Object Bibliothek | Sort-Object Name)) { Write-Host ("   {0,-18} {1,4}" -f $g.Name, $g.Count) -ForegroundColor DarkGray }
    if ($alts.Count) { Write-Host ("{0} weitere Bezugsquellen (2./3. Quelle) bei {1} Bauelementen" -f $alts.Count, @($parts | Where-Object { @($_.Alt).Count }).Count) }
    if ($ohneLcsc.Count -gt 0) {
        Write-Host ($(if ($mitMouser) { "{0} Symbole ohne LCSC-Nummer und MPN (werden nicht geprueft):" } else { "{0} Symbole ohne LCSC-Nummer (werden nicht geprueft):" }) -f $ohneLcsc.Count) -ForegroundColor Yellow
        foreach ($s in $ohneLcsc) { Write-Host ("   " + $s) -ForegroundColor Yellow }
    }
    Write-Host ("Preisregel: Staffel fuer {0} Stueck, Preise in EUR; rot, wenn kein Lieferant mindestens {1} Stueck auf Lager hat" -f $Menge, $LagerMin)

    # Nur noch Notfall: falls ein Haendler doch USD liefert, mit dem EZB-Referenzkurs umrechnen
    $script:usdEurCache = $UsdEur
    function Get-UsdEur {
        if ($script:usdEurCache -gt 0) { return $script:usdEurCache }
        try {
            $x = (Invoke-WebRequest -Uri "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml" -UseBasicParsing -TimeoutSec 20).Content
            $m = [regex]::Match($x, "currency=['""]USD['""]\s+rate=['""]([0-9.]+)")
            if ($m.Success) { $script:usdEurCache = [double]::Parse($m.Groups[1].Value, $Inv) }
        } catch {}
        if ($script:usdEurCache -le 0) { $script:usdEurCache = 1.08; Write-Host "   EZB-Kurs nicht erreichbar, rechne mit 1 EUR = 1,08 USD" -ForegroundColor Yellow }
        else { Write-Host ("   Umrechnung USD -> EUR mit EZB-Kurs 1 EUR = {0} USD" -f $script:usdEurCache.ToString($Inv)) -ForegroundColor DarkGray }
        return $script:usdEurCache
    }
    Write-Host ""

    # ---- Bauteilstatus (Lifecycle) aus den Haendlerdaten ------------------------------
    # Werte im Symbolfeld "Lifecycle": Mass Production | NRND | EOL | Gesperrt (Gesperrt nur von Hand)
    # "Lifecycle Source" = Benutzer/Mouser/LCSC (Datum), steht in part_status.txt; von Hand gesetzte Werte werden nie ueberschrieben
    $LcRank = @{ "" = -1; "Mass Production" = 0; "NRND" = 1; "EOL" = 2; "Gesperrt" = 3 }
    function ConvertTo-Lifecycle([string]$s) {
        # Mouser antwortet je nach Konto auf Deutsch ("End-of-Life-Produkt", "abgekuendigt" mit Umlaut) oder Englisch
        $t = ($s -replace '[\s_-]+', ' ').Trim().ToLowerInvariant()
        if (-not $t) { return "" }
        if ($t -match 'obsolet|end of life|^eol|last time buy|discontinu|abgek.{1,2}ndigt|eingestellt|veraltet|auslauf|lebensende|ende der lebensdauer') { return "EOL" }
        if ($t -match 'not recommended|nrnd|nicht (mehr )?empfohlen|nicht (mehr )?f.{1,2}r neu') { return "NRND" }
        if ($t -match 'new product|new at mouser|neues produkt|neu bei|active|production|aktiv') { return "Mass Production" }
        return ""   # unbekannter Text: kein Urteil
    }
    $script:lcUnknown = @{}   # Statustexte von Mouser, die das Programm nicht kennt
    function Get-MouserLifecycle($pt) {
        if ([string]$pt.IsDiscontinued -eq "true") { return "EOL" }
        $raw = ([string]$pt.LifecycleStatus).Trim()
        if (-not $raw) { return "Mass Production" }   # leer heisst bei Mouser: keine Einschraenkung gemeldet
        $lc = ConvertTo-Lifecycle $raw
        if (-not $lc) { $script:lcUnknown[$raw] = [string]$pt.ManufacturerPartNumber }
        return $lc
    }
    function Get-LcscLifecycle($res) {
        # die LCSC-Schnittstelle ist nicht dokumentiert: alle Felder pruefen, die nach Abkuendigung klingen
        foreach ($pr in @($res.PSObject.Properties)) {
            if ($pr.Name -notmatch 'discontinu|lifecycle|eol|nrnd|productStatus') { continue }
            $v = $pr.Value
            if ($null -eq $v) { continue }
            if ($v -is [bool]) { if ($v -and $pr.Name -match 'discontinu|eol') { return "EOL" }; if ($v -and $pr.Name -match 'nrnd') { return "NRND" }; continue }
            $sv = [string]$v
            if ($pr.Name -match 'discontinu|eol' -and $sv -match '^(true|1)$') { return "EOL" }
            $lc = ConvertTo-Lifecycle $sv
            if ($lc -and $lc -ne "Mass Production") { return $lc }
        }
        return "Mass Production"
    }

    # ---- 2. Live-Daten von LCSC holen ----------------------------------------------
    # Mehrere Abfragen laufen gleichzeitig (Runspaces). Start-Task startet eine, Receive-Task liefert die naechste fertige.
    [Net.ServicePointManager]::DefaultConnectionLimit = 16     # Windows PowerShell: sonst nur 2 Verbindungen je Server
    [Net.ServicePointManager]::Expect100Continue = $false
    function New-TaskPool([int]$Size, [string]$Script) {
        $pool = [RunspaceFactory]::CreateRunspacePool(1, $Size); $pool.Open()
        return [pscustomobject]@{ Pool = $pool; Script = $Script; Open = (New-Object System.Collections.Generic.List[object]) }
    }
    function Start-Task($Tasks, $Item, [object[]]$Arguments) {
        $ps = [PowerShell]::Create(); $ps.RunspacePool = $Tasks.Pool
        [void]$ps.AddScript($Tasks.Script)
        foreach ($x in $Arguments) { [void]$ps.AddArgument($x) }
        $Tasks.Open.Add([pscustomobject]@{ Item = $Item; Ps = $ps; Handle = $ps.BeginInvoke() })
    }
    function Receive-Task($Tasks) {
        while ($true) {
            foreach ($o in $Tasks.Open) {
                if (-not $o.Handle.IsCompleted) { continue }
                [void]$Tasks.Open.Remove($o)
                $res = $null; $err = ""
                try { $res = $o.Ps.EndInvoke($o.Handle)[0] } catch { $err = $_.Exception.GetBaseException().Message }
                $o.Ps.Dispose()
                return [pscustomobject]@{ Item = $o.Item; Result = $res; Error = $err }
            }
            Start-Sleep -Milliseconds 15
        }
    }
    # Erst die JSON-Schnittstelle der LCSC-Webseite, bei Problemen die Produktseite selbst auswerten
    $lcscScript = {
        param([string]$Code, [string]$UA)
        $ErrorActionPreference = "Stop"; $ProgressPreference = "SilentlyContinue"
        $Inv = [Globalization.CultureInfo]::InvariantCulture
        try {
            $url = "https://wmsc.lcsc.com/ftps/wm/product/detail?productCode=" + $Code
            # Cookie "currencyCode=EUR": LCSC rechnet die Preise selbst in Euro um (wie die Waehrungsauswahl auf der Webseite)
            # (in der Sitzung statt in -Headers: Windows PowerShell 5.1 schickt das Cookie sonst nicht mit)
            $ses = New-Object Microsoft.PowerShell.Commands.WebRequestSession
            $ses.Cookies.Add((New-Object Net.Cookie("currencyCode", "EUR", "/", "wmsc.lcsc.com")))
            $r = Invoke-RestMethod -Uri $url -UserAgent $UA -TimeoutSec 30 -WebSession $ses
            if ($r.result -and $r.result.productPriceList) { return $r.result }
            # gueltige Antwort ohne Ergebnis: LCSC fuehrt die Nummer nicht (z. B. Teile, die es nur bei der Bestueckung gibt)
            if ([string]$r.code -eq "200" -and -not $r.result) { return [pscustomobject]@{ NichtGelistet = $true } }
        } catch {}
        $tmp = [IO.Path]::GetTempFileName()
        try {
            Invoke-WebRequest -Uri ("https://www.lcsc.com/product-detail/" + $Code + ".html") -OutFile $tmp -UserAgent $UA -UseBasicParsing -TimeoutSec 30
            $t = [IO.File]::ReadAllText($tmp, [Text.Encoding]::UTF8)
        } finally { Remove-Item -ErrorAction SilentlyContinue $tmp }
        $i = $t.IndexOf('"productCode":"' + $Code + '"')
        if ($i -lt 0) { throw "bei LCSC nicht gefunden" }
        $s = $t.Substring($i, [math]::Min(8000, $t.Length - $i))
        $model = [regex]::Match($s, '"productModel":"([^"]*)"').Groups[1].Value
        $stock = [regex]::Match($s, '"stockNumber":(\d+)').Groups[1].Value
        $j = $s.IndexOf('"productPriceList":['); if ($j -lt 0) { throw "keine Preisstaffel" }
        $pl = $s.Substring($j, $s.IndexOf(']', $j) - $j)
        $list = foreach ($m in [regex]::Matches($pl, '"ladder":(\d+)[^}]*?"usdPrice":([\d.]+)')) {
            [pscustomobject]@{ ladder = [int]$m.Groups[1].Value; usdPrice = [double]::Parse($m.Groups[2].Value, $Inv); discountPrice = $null }
        }
        return [pscustomobject]@{ productModel = $model; stockNumber = [int64]$stock; productPriceList = @($list) }
    }.ToString()
    function ConvertFrom-Lcsc($res) {
        if ($res.NichtGelistet) { return [pscustomobject]@{ Eur = $null; Lager = $null; Staffel = ""; Fehler = ""; Lc = ""; NichtGelistet = $true } }
        $ladders = @($res.productPriceList | Sort-Object { [int]$_.ladder })
        if ($ladders.Count -eq 0) { throw "keine Preisstaffel" }
        $tier = $ladders[0]
        foreach ($t in $ladders) { if ([int]$t.ladder -le $Menge) { $tier = $t } }
        # LCSC liefert mit dem Cookie "currencyCode=EUR" den Euro-Preis direkt (currencyPrice)
        if ([string]$res.currencyType -eq "EUR" -and $null -ne $tier.currencyPrice) {
            $eur = [double]$tier.currencyPrice
        } else {
            $usd = if ($tier.discountPrice) { [double]::Parse([string]$tier.discountPrice, $Inv) } else { [double]$tier.usdPrice }
            $eur = $usd / (Get-UsdEur)
        }
        return [pscustomobject]@{ Eur = [math]::Round($eur, 4); Lager = [int64]$res.stockNumber; Staffel = "ab " + $tier.ladder; Fehler = ""; Lc = (Get-LcscLifecycle $res) }
    }
    $live = @{}
    $W = "$($codes.Count)".Length; $n = 0
    $watch = [Diagnostics.Stopwatch]::StartNew()
    # 1. Durchgang mit 6 gleichzeitigen Abfragen; was dabei scheitert, wird danach einzeln und mit Pause wiederholt
    $again = New-Object System.Collections.Generic.List[string]
    foreach ($round in @(@{ Size = 6; Pause = 0 }, @{ Size = 1; Pause = 1500 }, @{ Size = 1; Pause = 3000 })) {
        $list = @(if ($round.Pause) { $again } else { $codes })
        if (-not $list.Count) { break }
        $last = $round.Pause -eq 3000
        if ($round.Pause -eq 1500) { Write-Host ("   {0} Nummern ohne Antwort, neuer Versuch ..." -f $list.Count) -ForegroundColor DarkGray }
        $again = New-Object System.Collections.Generic.List[string]
        $tasks = New-TaskPool $round.Size $lcscScript
        $next = 0
        while ($next -lt $list.Count -or $tasks.Open.Count) {
            while ($next -lt $list.Count -and $tasks.Open.Count -lt $round.Size) {
                if ($round.Pause) { Start-Sleep -Milliseconds $round.Pause }
                Start-Task $tasks $list[$next] @($list[$next], $UA); $next++
            }
            $d = Receive-Task $tasks
            $c = $d.Item; $em = $d.Error
            if (-not $em) {
                try { $live[$c] = ConvertFrom-Lcsc $d.Result } catch { $em = $_.Exception.Message }
            }
            if ($em -and -not $last) { $again.Add($c); continue }
            $n++
            $label = "[{0}/{1}] {2}" -f "$n".PadLeft($W), $codes.Count, $c
            if ($em) {
                $live[$c] = [pscustomobject]@{ Eur = $null; Lager = $null; Staffel = ""; Fehler = $em; Lc = "" }
                Write-Host ("{0}  FEHLER: {1}" -f $label, $em) -ForegroundColor Red
            } elseif ($live[$c].NichtGelistet) { Write-Host ("{0}  nicht bei LCSC" -f $label) -ForegroundColor DarkGray }
            else { Write-Host ("{0}  {1}  Lager {2}" -f $label, $d.Result.productModel, $d.Result.stockNumber) -ForegroundColor DarkGray }
        }
        $tasks.Pool.Close()
    }
    if ($codes.Count) { Write-Host ("LCSC: {0} Nummern in {1} s abgefragt" -f $codes.Count, [math]::Round($watch.Elapsed.TotalSeconds)) -ForegroundColor DarkGray }

    # ---- 2b. Mouser (optional, offizielle Search API) ---------------------------------
    if (-not $MouserKey) { $MouserKey = [string]$env:KED_MOUSER_KEY }
    $useMouser = $Mouser -and $MouserKey
    if ($Mouser -and -not $MouserKey) {
        Write-Host ""
        Write-Host "Mouser: kein API-Key eingetragen - Mouser wird uebersprungen." -ForegroundColor Yellow
    }
    # Vergleich ohne Leerzeichen und Bindestriche: LCSC schreibt EEHZC1V271P, Mouser EEH-ZC1V271P
    function Norm([string]$s) { return ($s -replace '[\s-]', '').ToUpperInvariant() }
    function Test-Maker($c, [string]$Maker) {
        # erstes Wort des Herstellers als ganzes Wort; allgemeine Woerter zaehlen nur mit dem naechsten zusammen
        # ("TECH PUBLIC" ist nicht "Comchip Technology")
        $w = @($Maker.ToUpperInvariant() -split '[^\p{L}\p{N}+]+' | Where-Object { $_ })
        if (-not $w.Count) { return $false }
        $key = [regex]::Escape($w[0])
        if ($w[0] -match '^(TECH|TECHNOLOGY|MICRO|SEMI|SEMICONDUCTOR|ELECTRONICS?|ADVANCED|GENERAL|KOREAN|HONG|SHENZHEN|HUBEI|THE)$') {
            if ($w.Count -lt 2) { return $false }
            $key += '[^\p{L}\p{N}]+' + [regex]::Escape($w[1])
        } elseif ($w[0].Length -lt 3) { return $false }
        return [regex]::IsMatch(([string]$c.Manufacturer).ToUpperInvariant(), '(?<![\p{L}\p{N}])' + $key + '(?![\p{L}\p{N}])')
    }
    function ParsePrice([string]$s) {
        # "0,126 €", "$0.126", "1.234,50 €" -> Zahl
        $x = ($s -replace '[^\d.,]', '')
        if (-not $x) { return $null }
        $lc = $x.LastIndexOf(','); $ld = $x.LastIndexOf('.')
        if ($lc -gt $ld) { $x = $x.Replace('.', '').Replace(',', '.') } else { $x = $x.Replace(',', '') }
        return [double]::Parse($x, $Inv)
    }
    function Get-MouserStock($pt) {
        $s = [string]$pt.AvailabilityInStock
        if (-not $s) { $m = [regex]::Match([string]$pt.Availability, '^[\d.,]+'); if ($m.Success) { $s = $m.Value } }
        $d = ($s -replace '[^\d]', '')
        if ($d) { return [int64]$d }
        return [int64]0
    }
    $mouserScript = {
        param([string[]]$Terms, [string]$Key)
        $ErrorActionPreference = "Stop"; $ProgressPreference = "SilentlyContinue"
        $body = @{ SearchByPartRequest = @{ mouserPartNumber = ($Terms -join "|"); partSearchOptions = "Exact" } } | ConvertTo-Json -Depth 4
        $url = "https://api.mouser.com/api/v1/search/partnumber?apiKey=" + [Uri]::EscapeDataString($Key)
        $r = Invoke-RestMethod -Method Post -Uri $url -Body ([Text.Encoding]::UTF8.GetBytes($body)) -ContentType "application/json; charset=utf-8" -Headers @{ Accept = "application/json" } -TimeoutSec 40
        if ($r.Errors -and @($r.Errors).Count -gt 0) {
            $msg = (@($r.Errors) | ForEach-Object { if ($_.Message) { $_.Message } else { [string]$_ } }) -join "; "
            throw "Mouser: $msg"
        }
        return [pscustomobject]@{ Parts = @(if ($r.SearchResults -and $r.SearchResults.Parts) { $r.SearchResults.Parts }) }
    }.ToString()
    # Warten mit Countdown: im Programm ersetzt jede Zeile, die mit Zeichen 3 beginnt, die vorige (ui/tools.js, onOutput)
    function Wait-Countdown([string]$Text, [int64]$Ms, [ConsoleColor]$Color) {
        $end = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() + $Ms
        if (-not $env:KED_HOST) { Write-Host ($Text -f [math]::Ceiling($Ms / 1000)) -ForegroundColor $Color; Start-Sleep -Milliseconds $Ms; return }
        while ($true) {
            $rest = [math]::Max(0, $end - [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())
            $sec = [math]::Ceiling($rest / 1000)
            Write-Host ([string][char]3 + ($Text -f $sec)) -ForegroundColor $Color
            if ($sec -le 0) { return }
            Start-Sleep -Milliseconds ([math]::Max(20, $rest - ($sec - 1) * 1000))
        }
    }
    # Mouser erlaubt hoechstens 30 Abfragen pro Minute (und 1000 pro Tag), Quelle: https://www.mouser.com/en/api-search/
    # Statt nach jeder Abfrage zu warten, gehen die Abfragen direkt nacheinander los; gewartet wird erst, wenn in den
    # letzten 61 s schon 28 liefen. Die Zeitpunkte (Unix-ms, eine Zeile je Abfrage) stehen in mouser_calls.txt, damit auch
    # mehrere Laeufe und die Einzelabfragen des Programms (src-tauri/src/libedit.rs, mouser_slot) gemeinsam zaehlen.
    function Wait-MouserSlot {
        $f = Join-Path $env:APPDATA "KiCadEngineeringDesktop\mouser_calls.txt"
        while ($true) {
            $now = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
            $calls = @()
            try {
                if (Test-Path -LiteralPath $f) {
                    $calls = @([IO.File]::ReadAllLines($f) | Where-Object { $_ -match '^\d{1,15}$' } | ForEach-Object { [int64]$_ } |
                        Where-Object { $_ -gt $now - 61000 -and $_ -le $now } | Sort-Object)
                }
            } catch {}
            if ($calls.Count -lt 28) { break }
            $wait = [int]([math]::Max(50, $calls[$calls.Count - 28] + 61000 - $now))
            # volle Minute statt der Restzeit: der Countdown beginnt immer bei 60, danach sind wieder 28 Abfragen frei
            if ($wait -ge 3000) { Wait-Countdown "   Mouser erlaubt 30 Abfragen pro Minute: {0} s Pause ..." 60000 DarkGray }
            else { Start-Sleep -Milliseconds $wait }
        }
        try { [IO.File]::WriteAllLines($f, [string[]]@(@($calls) + $now)) } catch { Start-Sleep -Milliseconds 2100 }
    }
    $mouserHits = @{}     # normierte MPN -> Liste der Mouser-Treffer
    $mouserNrs = @{}      # normierte Mouser-Nummer -> Treffer
    $mouserFailed = @{}   # Suchbegriffe, die Mouser nicht beantwortet hat (nicht dasselbe wie "nicht gefunden")
    $script:mouserCalls = 0; $script:mouserAbort = $false
    # Suchbegriffe (Hersteller- oder Mouser-Nummern) zu je 10 abfragen, bis zu 3 Abfragen gleichzeitig
    function Search-Mouser([string[]]$Terms) {
        $queue = New-Object System.Collections.Generic.List[object]
        # reihum auf die Abfragen verteilen: die bei Mouser gefuehrten Bauteile stehen vorn in $Terms, so ist in jeder Abfrage
        # mindestens eins davon. Sonst haette ein Block nur aus unbekannten Teilen keinen Treffer und wuerde einzeln wiederholt.
        $nq = [int][math]::Ceiling($Terms.Count / 10)
        for ($b = 0; $b -lt $nq; $b++) { $queue.Add([string[]]@(for ($i = $b; $i -lt $Terms.Count; $i += $nq) { $Terms[$i] })) }
        $tasks = New-TaskPool 3 $mouserScript
        $retry = 0; $pause = $false; $done = 0
        while (($queue.Count -and -not $script:mouserAbort) -or $tasks.Open.Count) {
            while ($queue.Count -and -not $script:mouserAbort -and -not $pause -and $tasks.Open.Count -lt 3) {
                $q = $queue[0]; $queue.RemoveAt(0)
                Wait-MouserSlot
                $script:mouserCalls++
                Start-Task $tasks $q @($q, $MouserKey)
            }
            $d = Receive-Task $tasks
            $q = [string[]]$d.Item
            if (-not $d.Error) {
                $res = @($d.Result.Parts)
                foreach ($pt in $res) {
                    $k = Norm $pt.ManufacturerPartNumber
                    if (-not $mouserHits.ContainsKey($k)) { $mouserHits[$k] = New-Object System.Collections.Generic.List[object] }
                    $mouserHits[$k].Add($pt)
                    $k = Norm $pt.MouserPartNumber
                    if ($k -and $k -ne "N/A") { $mouserNrs[$k] = $pt }
                }
                # Sammelabfrage ohne jeden Treffer: zur Sicherheit einzeln nachfragen
                if ($q.Count -gt 1 -and $res.Count -eq 0) { foreach ($x in $q) { $queue.Add([string[]]@($x)) } }
                else { $done += $q.Count; Write-Host ("   [{0}/{1}] Nummern abgefragt" -f $done, $Terms.Count) -ForegroundColor DarkGray }
            } else {
                $em = $d.Error.Replace($MouserKey, "***")
                if ($em -match 'per day|daily') {
                    if (-not $script:mouserAbort) { Write-Host ("Mouser: Tageslimit erreicht ({0}). Mouser wird fuer diesen Lauf ausgelassen." -f $em) -ForegroundColor Red }
                    $script:mouserAbort = $true
                } elseif ($em -match '429|too ?many|per minute') {
                    if ($retry -ge 6) {
                        if (-not $script:mouserAbort) { Write-Host ("Mouser nimmt keine Abfragen mehr an ({0}). Mouser wird fuer diesen Lauf ausgelassen." -f $em) -ForegroundColor Red }
                        $script:mouserAbort = $true
                        continue
                    }
                    # Limit pro Minute erreicht (z. B. derselbe Key auf einem zweiten PC): eine Minute warten, dann dieselbe Abfrage noch einmal
                    $retry++; $pause = $true
                    $queue.Insert(0, $q)
                } elseif ($em -match 'Invalid|Unauthori|401|403|key|Schl') {
                    # Key falsch oder gesperrt: Mouser auslassen, LCSC normal weiter
                    if (-not $script:mouserAbort) {
                        Write-Host ("Mouser hat die Abfrage abgelehnt: {0}" -f $em) -ForegroundColor Red
                        Write-Host "   Bitte den API-Key unter Werkzeuge -> Preise & Lager pruefen -> Mouser-API-Key pruefen. Mouser wird fuer diesen Lauf ausgelassen." -ForegroundColor Red
                    }
                    $script:mouserAbort = $true
                } elseif ($q.Count -gt 1) { foreach ($x in $q) { $queue.Add([string[]]@($x)) } }
                else { $done++; $mouserFailed[(Norm $q[0])] = $true; Write-Host ("   {0}: FEHLER {1}" -f $q[0], $em) -ForegroundColor Red }
            }
            if ($pause -and -not $tasks.Open.Count) {
                Wait-Countdown "   Mouser: Limit pro Minute erreicht, {0} s Pause ..." 60000 Yellow
                $pause = $false
            }
        }
        $tasks.Pool.Close()
    }
    # Treffer eines Bauteils (oder einer weiteren Quelle): erst ueber die Herstellernummer, sonst ueber die eingetragene Mouser-Nummer
    function Find-MouserHits($o) {
        $hits = @()
        if ($o.MPN) {
            $k = Norm $o.MPN
            if ($mouserHits.ContainsKey($k)) {
                # weicht die Schreibweise ab (Bindestriche), muss der Hersteller passen
                $exact = ($o.MPN -replace '\s', '')
                $hits = @($mouserHits[$k] | Where-Object { (([string]$_.ManufacturerPartNumber) -replace '\s', '') -eq $exact -or (Test-Maker $_ $o.Hersteller) })
            }
        }
        if (-not $hits.Count -and $o.MouserBib) {
            $k = Norm $o.MouserBib
            if ($mouserNrs.ContainsKey($k)) { $hits = @($mouserNrs[$k]) }
        }
        return $hits
    }
    $useful = { $_.MouserBib -and $_.MouserBib -ne "N/A" }
    if ($useMouser) {
        Write-Host ""
        Write-Host "Mouser abfragen (Search API, Suche ueber die Herstellernummer) ..."
        $watch = [Diagnostics.Stopwatch]::StartNew()
        $sources = @(foreach ($x in $parts) { $x; $x.Alt })
        $known = @($sources | Where-Object $useful | Where-Object { $_.MPN } | ForEach-Object { $_.MPN.Trim() } | Sort-Object -Unique)
        $terms = @($known) + @($sources | Where-Object { $_.MPN } | ForEach-Object { $_.MPN.Trim() } | Sort-Object -Unique | Where-Object { $known -notcontains $_ })
        if ($terms.Count) { Search-Mouser $terms }
        # nicht gefunden, aber mit eingetragener Mouser-Nummer: darueber suchen
        $terms = @($sources | Where-Object $useful | Where-Object { -not @(Find-MouserHits $_).Count } | ForEach-Object { $_.MouserBib } | Sort-Object -Unique)
        if ($terms.Count -and -not $script:mouserAbort) {
            Write-Host "Mouser: Suche ueber die eingetragene Mouser-Nummer ..."
            Search-Mouser $terms
        }
        Write-Host ("Mouser: {0} Abfragen in {1} s" -f $script:mouserCalls, [math]::Round($watch.Elapsed.TotalSeconds)) -ForegroundColor DarkGray
        if ($script:mouserAbort) { $useMouser = $false }
    }
    if ($useMouser) {
        # Treffer den Bauteilen und ihren weiteren Bezugsquellen zuordnen: moeglichst gleicher Hersteller, groesster Lagerbestand
        foreach ($o in $sources) {
            if (-not $o.MPN -and -not $o.MouserBib) { $o.MouserStatus = "keine MPN"; continue }
            $cands = @(Find-MouserHits $o)
            if (-not $cands.Count) {
                $noAnswer = ($o.MPN -and $mouserFailed.ContainsKey((Norm $o.MPN))) -or ($o.MouserBib -and $mouserFailed.ContainsKey((Norm $o.MouserBib)))
                $o.MouserStatus = if ($noAnswer) { "keine Antwort" } else { "nicht bei Mouser" }
                continue
            }
            $best = $null; $bestScore = -1
            foreach ($c in $cands) {
                $score = [double](Get-MouserStock $c)
                if (Test-Maker $c $o.Hersteller) { $score += 1e12 }
                if ($o.MouserBib -and (Norm $c.MouserPartNumber) -eq (Norm $o.MouserBib)) { $score += 1e10 }   # eingetragene Mouser-Nummer behalten
                if (@($c.PriceBreaks).Count -gt 0) { $score += 1e6 }
                if ($score -gt $bestScore) { $best = $c; $bestScore = $score }
            }
            $o.MouserNr = [string]$best.MouserPartNumber
            if ($o.PSObject.Properties["MouserUrl"]) { $o.MouserUrl = [string]$best.ProductDetailUrl }
            $o.MouserLager = Get-MouserStock $best
            # Status: der kritischste aller Eintraege dieses Herstellers (Mouser fuehrt manche Teile mehrfach)
            foreach ($c in $cands) {
                if ($c -ne $best -and [string]$c.Manufacturer -ne [string]$best.Manufacturer) { continue }
                $lc = Get-MouserLifecycle $c
                if ($LcRank[$lc] -gt $LcRank[$o.LcMouser]) { $o.LcMouser = $lc }
            }
            $pb = @($best.PriceBreaks | Sort-Object { [int]$_.Quantity })
            if ($pb.Count) {
                $tier = $pb[0]
                foreach ($x in $pb) { if ([int]$x.Quantity -le $Menge) { $tier = $x } }
                $v = ParsePrice ([string]$tier.Price)
                $cur = [string]$tier.Currency
                if ($null -ne $v) {
                    if ($cur -eq "USD") { $v = $v / (Get-UsdEur) }
                    elseif ($cur -and $cur -ne "EUR") { $o.MouserStatus = "Waehrung $cur" }
                    $o.MouserEur = [math]::Round($v, 4)
                }
            }
            if (-not $o.MouserStatus) { $o.MouserStatus = if ($null -eq $o.MouserEur) { "kein Preis" } else { "ok" } }
        }
        foreach ($x in $script:lcUnknown.Keys) { Write-Host ("Mouser: unbekannter Bauteilstatus '{0}' (z. B. {1}), der bisherige Status bleibt." -f $x, $script:lcUnknown[$x]) -ForegroundColor Yellow }
        $mOk = @($parts | Where-Object { $_.MouserStatus -eq "ok" }).Count
        Write-Host ("Mouser: {0} von {1} Bauelementen gefunden ({2} Abfragen)" -f $mOk, $parts.Count, $script:mouserCalls) -ForegroundColor $(if ($mOk) { "Green" } else { "Yellow" })
    }

    # ---- 3. Vergleichen ------------------------------------------------------------
    # Bauteilstatus: immer der kritischste Wert von Mouser und LCSC. Hat ein Lieferant diesmal keinen Status geliefert
    # (nicht abgefragt, keine Antwort, nicht mehr gelistet), gilt sein zuletzt eingetragener Wert weiter: der andere
    # Lieferant darf ein abgekuendigtes Bauteil nicht wieder auf "Mass Production" setzen.
    function Set-Lifecycle($o, [string]$Old, [string]$OldSource) {
        foreach ($src in @(@("Mouser", $o.LcMouser), @("LCSC", $o.LcLcsc))) {
            if ($src[1] -and $LcRank[$src[1]] -gt $LcRank[$o.LcNeu]) { $o.LcNeu = $src[1]; $o.LcVon = $src[0] }
        }
        if (-not $LcRank.ContainsKey($Old) -or $LcRank[$Old] -le $LcRank[$o.LcNeu]) { return }
        if ((-not $o.LcMouser -and $OldSource -match 'Mouser') -or (-not $o.LcLcsc -and $OldSource -match 'LCSC')) {
            $o.LcNeu = $Old; $o.LcVon = $OldSource -replace '\s*\(.*$', ''
        }
    }
    foreach ($a in $alts) {
        if ($a.LCSC) {
            $l = $live[$a.LCSC]
            $a.Eur = $l.Eur; $a.Lager = $l.Lager; $a.Fehler = [string]$l.Fehler
            if (-not $l.Fehler) { $a.LcLcsc = [string]$l.Lc }
            $a.NichtLcsc = [bool]$l.NichtGelistet
        }
        Set-Lifecycle $a $a.LcBib $a.LcBibQuelle
    }
    foreach ($p in $parts) {
        $l = if ($p.LCSC) { $live[$p.LCSC] } else { $null }
        $p.NichtLcsc = [bool]($l -and $l.NichtGelistet)
        $p.LcLcsc = [string]$l.Lc
        if ($p.LcAuto) { Set-Lifecycle $p $p.LcAuto $p.LcAutoQuelle }
        elseif ($p.LcQuelle -like "Benutzer*") { Set-Lifecycle $p "" "" }
        else { Set-Lifecycle $p $p.LcBib $p.LcQuelle }
        $p.PreisLive = $l.Eur; $p.Lager = $l.Lager; $p.Staffel = $l.Staffel
        if (-not $p.LCSC) { $p.Status = "ohne LCSC"; continue }
        if ($p.NichtLcsc) { $p.Status = "nicht bei LCSC"; continue }
        if ($l.Fehler) { $p.Status = "Fehler: " + $l.Fehler; continue }
        if ($null -eq $p.PreisBib) { $p.Status = "kein Bibliothekspreis"; continue }
        $p.Diff = [math]::Round($p.PreisLive - $p.PreisBib, 4)
        if ($p.PreisBib -gt 0) { $p.DiffProz = [math]::Round(100 * $p.Diff / $p.PreisBib, 1) }
        $p.Status = if ($p.Diff -gt 0) { "teurer" } elseif ($p.Diff -lt 0) { "billiger" } else { "gleich" }
    }

    function Fmt($v, [int]$dec) { if ($null -eq $v) { return "-" }; return ([double]$v).ToString("N$dec", $De) }
    function FmtDiff($v, [int]$dec) { if ($null -eq $v) { return "-" }; $s = ([double]$v).ToString("N$dec", $De); if ($v -gt 0) { "+" + $s } else { $s } }

    # ---- 4. Ausgabe in der Konsole ---------------------------------------------------
    # knapp ist ein Bauteil nur, wenn weder ein Lieferant noch das eigene Lager mindestens $LagerMin Stueck hat
    # (gleiche Regel wie in der Uebersicht des Programms; ohne Lieferantendaten gilt es nicht als knapp)
    # groesster Lagerbestand der weiteren Bezugsquellen ($null = keine bzw. ohne Daten)
    function AltStock($p) {
        $b = $null
        foreach ($a in @($p.Alt)) {
            if ($null -ne $a.Lager -and -not $a.Fehler) { $b = [math]::Max([double]$(if ($null -eq $b) { -1 } else { $b }), [double]$a.Lager) }
            if ($useMouser -and $a.MouserStatus -ne "nicht bei Mouser" -and $null -ne $a.MouserLager) { $b = [math]::Max([double]$(if ($null -eq $b) { -1 } else { $b }), [double]$a.MouserLager) }
        }
        return $b
    }
    function BestStock($p) {
        $best = -1
        if ($null -ne $p.Lager) { $best = [math]::Max($best, [double]$p.Lager) }
        if ($useMouser -and $p.MouserStatus -ne "nicht bei Mouser" -and $null -ne $p.MouserLager) { $best = [math]::Max($best, [double]$p.MouserLager) }
        # weitere Bezugsquellen zaehlen mit: hat eine davon genug, ist das Bauteil nicht knapp
        $ab = AltStock $p
        if ($null -ne $ab) { $best = [math]::Max($best, $ab) }
        if ($best -ge 0 -and $null -ne $p.Eigen) { $best = [math]::Max($best, [double]$p.Eigen) }
        return $best
    }
    function IsLow($p) { $b = BestStock $p; return ($b -ge 0 -and $b -lt $LagerMin) }
    Write-Host ""
    $hdr = "{0,-16} {1,-30} {2,-10} {3,10} {4,10} {5,10} {6,8} {7,12}" -f "Bibliothek", "Symbol", "LCSC", "Bib. EUR", "Live EUR", "Diff EUR", "Diff %", "Lager"
    if ($useMouser) { $hdr += " {0,11} {1,12}" -f "Mouser EUR", "Mouser Lager" }
    Write-Host $hdr; Write-Host ("-" * $hdr.Length)
    foreach ($p in $parts) {
        $sym = if ($p.Symbol.Length -gt 30) { $p.Symbol.Substring(0, 29) + "~" } else { $p.Symbol }
        $line = "{0,-16} {1,-30} {2,-10} {3,10} {4,10} {5,10} {6,8} {7,12}" -f $p.Bibliothek, $sym, $(if ($p.LCSC) { $p.LCSC } else { "-" }), (Fmt $p.PreisBib 4), (Fmt $p.PreisLive 4), (FmtDiff $p.Diff 4), (FmtDiff $p.DiffProz 1), (Fmt $p.Lager 0)
        if ($useMouser) { $line += " {0,11} {1,12}" -f (Fmt $p.MouserEur 4), $(if ($p.MouserStatus -eq "nicht bei Mouser") { "-" } else { Fmt $p.MouserLager 0 }) }
        $col = "Gray"
        if ($p.Status -eq "teurer") { $col = "Yellow" } elseif ($p.Status -eq "billiger") { $col = "Cyan" }
        if ($p.Status -like "Fehler*" -or (IsLow $p)) { $col = "Red" }
        Write-Host $line -ForegroundColor $col
    }
    $chg = @($parts | Where-Object { $_.Status -eq "teurer" -or $_.Status -eq "billiger" })
    $low = @($parts | Where-Object { IsLow $_ })
    $err = @($parts | Where-Object { $_.Status -like "Fehler*" })
    Write-Host ""
    Write-Host ("Preisaenderungen: {0}   (gelb = teurer, tuerkis = billiger)" -f $chg.Count) -ForegroundColor $(if ($chg.Count) { "Yellow" } else { "Green" })
    Write-Host ("Weder bei einem Lieferanten noch im eigenen Lager mindestens {0} Stueck: {1}" -f $LagerMin, $low.Count) -ForegroundColor $(if ($low.Count) { "Red" } else { "Green" })
    foreach ($p in $low) {
        $ml = if ($useMouser) { if ($p.MouserStatus -eq "nicht bei Mouser") { "  Mouser -" } else { "  Mouser " + (Fmt $p.MouserLager 0) } } else { "" }
        $ol = if ($null -ne $p.Eigen) { "  eigenes Lager " + (Fmt $p.Eigen 0) } else { "" }
        Write-Host ("   {0}\{1}  {2}  LCSC {3}{4}{5}" -f $p.Bibliothek, $p.Symbol, $p.LCSC, (Fmt $p.Lager 0), $ml, $ol) -ForegroundColor Red
    }
    if ($err.Count) { Write-Host ("Fehler beim Abruf: {0}" -f $err.Count) -ForegroundColor Red }
    if ($alts.Count) {
        Write-Host ""
        Write-Host ("Weitere Bezugsquellen: {0}" -f $alts.Count)
        foreach ($p in ($parts | Where-Object { @($_.Alt).Count })) {
            foreach ($a in @($p.Alt)) {
                $t = "   {0}\{1}  {2}. Quelle  {3} {4}" -f $p.Bibliothek, $p.Symbol, $a.N, $a.Hersteller, $a.MPN
                if ($a.LCSC) { $t += $(if ($a.Fehler) { "  LCSC {0} FEHLER: {1}" -f $a.LCSC, $a.Fehler } elseif ($a.NichtLcsc) { "  LCSC -"  } else { "  LCSC {0} {1} EUR, Lager {2}" -f $a.LCSC, (Fmt $a.Eur 4), (Fmt $a.Lager 0) }) }
                if ($useMouser -and $a.MPN) { $t += $(if ($a.MouserStatus -eq "nicht bei Mouser") { "  Mouser -" } else { "  Mouser {0} EUR, Lager {1}" -f (Fmt $a.MouserEur 4), (Fmt $a.MouserLager 0) }) }
                Write-Host $t -ForegroundColor $(if ($a.Fehler) { "Red" } else { "DarkGray" })
            }
        }
    }

    # ---- 5. Bericht speichern (HTML) ---------------------------------------------------
    $outDir = $logDir
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    $stamp = Get-Date -Format "yyyy-MM-dd_HHmm"

    function ConvertTo-HtmlText([string]$s) { [Net.WebUtility]::HtmlEncode($s) }
    function MouserCells($p) {
        $best = ($null -ne $p.MouserEur -and $null -ne $p.PreisLive -and $p.MouserEur -lt $p.PreisLive)
        $price = Fmt $p.MouserEur 4
        $nr = if ($p.MouserNr -and $p.MouserUrl) { "<a href='" + (ConvertTo-HtmlText $p.MouserUrl) + "' target='_blank'>" + (ConvertTo-HtmlText $p.MouserNr) + "</a>" }
              elseif ($p.MouserNr) { "<a href='https://www.mouser.de/ProductDetail/" + [Uri]::EscapeDataString($p.MouserNr) + "' target='_blank'>" + (ConvertTo-HtmlText $p.MouserNr) + "</a>" }
              else { "-" }
        $stock = if ($p.MouserStatus -eq "nicht bei Mouser") { "<span class='na'>nicht gelistet</span>" } else { Fmt $p.MouserLager 0 }
        $lowM = ($null -ne $p.MouserLager -and $p.MouserLager -lt $LagerMin -and $p.MouserStatus -ne "nicht bei Mouser")
        return "<td class='m'>$nr</td><td class='n m$(if ($best) { ' best' })'>$price</td><td class='n m$(if ($lowM) { ' lowc' })'>$stock</td>"
    }
    $tr = foreach ($p in $parts) {
        $cls = @()
        # Zeile rot nur, wenn weder ein Lieferant noch das eigene Lager mindestens $LagerMin Stueck hat;
        # einzelne knappe Lagerzahlen der Lieferanten nur roter Text
        if (IsLow $p) { $cls += "low" }
        if ($p.Status -like "Fehler*") { $cls += "err" }
        $title = if ($p.Status -like "Fehler*") { " title='" + (ConvertTo-HtmlText $p.Status) + "'" } else { "" }
        # Lager der weiteren Bezugsquellen je Distributor (fuer den Lagerverlauf im Programm, nicht als Spalte)
        $ds = $(if (@($p.Alt).Count) { " data-alt='1'" } else { "" })
        foreach ($a in @($p.Alt)) {
            if ($null -ne $a.Lager -and -not $a.Fehler) { $ds += " data-l$($a.N)='$([int64]$a.Lager)'" }
            if ($useMouser -and $a.MouserStatus -ne "nicht bei Mouser" -and $null -ne $a.MouserLager) { $ds += " data-m$($a.N)='$([int64]$a.MouserLager)'" }
        }
        "<tr class='$($cls -join ' ')'$title$ds><td>$(ConvertTo-HtmlText $p.Bibliothek)</td><td>$(ConvertTo-HtmlText $p.Symbol)</td><td>$(ConvertTo-HtmlText $p.MPN)</td><td>$(if (-not $p.LCSC) { '-' } elseif ($p.NichtLcsc) { $p.LCSC } else { "<a href='https://www.lcsc.com/product-detail/$($p.LCSC).html' target='_blank'>$($p.LCSC)</a>" })</td>" +
        "<td class='n'>$(Fmt $p.PreisLive 4)</td><td class='n$(if ($null -ne $p.Lager -and $p.Lager -lt $LagerMin) { ' lowc' })'>$(if ($p.NichtLcsc) { "<span class='na'>nicht gelistet</span>" } else { Fmt $p.Lager 0 })</td>" + $(if ($useMouser) { MouserCells $p } else { "" }) + $(if ($alts.Count) { "<td class='n'>$(Fmt (AltStock $p) 0)</td>" } else { "" }) + "<td class='n'>$(Fmt $p.Eigen 0)</td></tr>"
    }
    $html = @"
<!DOCTYPE html><html lang="de"><head><meta charset="utf-8"><title>Preisbericht $stamp</title>
<style>
body{font-family:Segoe UI,Arial,sans-serif;font-size:13px;margin:20px;color:#222}
h1{font-size:18px;margin:0 0 4px} .sub{color:#666;margin-bottom:12px}
.sum span{display:inline-block;margin-right:18px;padding:4px 8px;border-radius:4px;background:#f2f2f2}
.bar{display:flex;align-items:center;gap:14px;margin-top:10px}
table{border-collapse:collapse;margin-top:12px} th,td{padding:3px 8px;border-bottom:1px solid #e4e4e4;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;box-sizing:border-box}
th{background:#f5f5f5;position:sticky;top:0;cursor:pointer;text-align:left;z-index:1} td.n{text-align:right;font-variant-numeric:tabular-nums}
td.up{color:#b36b00;font-weight:600} td.down{color:#1a7f37;font-weight:600}
tr.low td{background:#fde2e2;color:#a40000} tr.err td{background:#fde2e2;color:#a40000;font-style:italic}
td.m{background:#f4f8ff} td.best{color:#1a7f37;font-weight:600} td.lowc{color:#a40000} .na{color:#999}
.rz{position:absolute;top:0;right:0;width:8px;height:100%;cursor:col-resize}
.rz:after{content:"";position:absolute;top:25%;bottom:25%;right:0;width:2px;border-radius:2px}
th:hover .rz:after{background:#c8c8c8} .rz:hover:after,.rz.on:after{background:#2f6fd0;top:0;bottom:0}
body.rzing,body.rzing *{cursor:col-resize!important;user-select:none}
#q{padding:4px 6px;width:260px} button{font:inherit;padding:3px 10px;border:1px solid #ccc;border-radius:4px;background:#fafafa;cursor:pointer} button:hover{background:#eee}
.cm{position:fixed;z-index:10;background:#fff;border:1px solid #ccc;border-radius:6px;box-shadow:0 4px 16px rgba(0,0,0,.15);padding:6px;min-width:180px}
.cm .h{color:#666;font-size:12px;padding:2px 8px 6px} .cm label{display:block;padding:4px 8px;border-radius:4px;cursor:pointer;white-space:nowrap}
.cm label:hover{background:#eef3fb} .cm hr{border:0;border-top:1px solid #e4e4e4;margin:5px 2px} .cm button{width:100%;text-align:left;border:0;background:none} .cm button:hover{background:#eef3fb}
</style></head><body>
<h1>Preis- und Lagerabgleich mit LCSC$(if ($useMouser) { " und Mouser" })</h1>
<div class="sub">$(Get-Date -Format "dd.MM.yyyy HH:mm") &middot; Preisstaffel f&uuml;r $Menge St&uuml;ck &middot; Preise in EUR &middot; rot: weder bei einem Lieferanten noch im eigenen Lager mindestens $LagerMin St&uuml;ck</div>
$(if ($Teil) { "<div class='sub'>Teilbericht: nur ausgew&auml;hlte Bauteile" + $(if ($selLibs.Count) { " (" + (ConvertTo-HtmlText ((@($selLibs.Keys) | Sort-Object) -join ", ")) + ")" } else { "" }) + "</div>" })
<div class="sum"><span>$($parts.Count) Bauelemente</span><span style="color:#a40000">Lager knapp (weder Lieferant noch eigenes Lager &ge; ${LagerMin}): $($low.Count)</span><span>Fehler: $($err.Count)</span></div>
<div class="bar"><input id="q" placeholder="Filter (Bibliothek, Symbol, LCSC ...)" oninput="f()"><label><input type="checkbox" id="c" onchange="f()"> nur niedriger Lagerbestand / Fehler</label><button id="cols" title="Spalten ein- und ausblenden (auch per Rechtsklick auf die Spaltenk&ouml;pfe)">Spalten</button></div>
<table id="t"><thead><tr><th>Bibliothek</th><th>Symbol</th><th>MPN</th><th>LCSC</th><th>LCSC EUR</th><th>LCSC Lager</th>$(if ($useMouser) { "<th>Mouser-Nr.</th><th>Mouser EUR</th><th>Mouser Lager</th>" })$(if ($alts.Count) { "<th>Weitere Quellen Lager</th>" })<th>Eigenes Lager</th></tr></thead><tbody>
$($tr -join "`n")
</tbody></table>
<script>
function f(){var q=document.getElementById('q').value.toLowerCase(),c=document.getElementById('c').checked;
document.querySelectorAll('#t tbody tr').forEach(function(r){var s=r.textContent.toLowerCase();
var hit=!c||r.classList.contains('low')||r.classList.contains('err');r.style.display=(s.indexOf(q)>=0&&hit)?'':'none';});}
var T=document.getElementById('t'),ths=[].slice.call(T.tHead.rows[0].cells),KEY='ked-preisbericht-spalten',justRz=false;
var names=ths.map(function(th){return th.textContent.trim();});
var st={w:{},h:[]};try{var o=JSON.parse(localStorage.getItem(KEY)||'null');if(o){st.w=o.w||{};st.h=o.h||[];}}catch(e){}
function save(){try{localStorage.setItem(KEY,JSON.stringify(st));}catch(e){}}
var nat=ths.map(function(th){return Math.ceil(th.getBoundingClientRect().width);});
var css=document.createElement('style');document.head.appendChild(css);
function hid(i){return names[i]!=='Symbol'&&st.h.indexOf(names[i])>=0;}
function wid(i){return st.w[names[i]]||nat[i];}
function layout(){var sum=0,r=[];ths.forEach(function(th,i){th.style.width=wid(i)+'px';
if(hid(i))r.push('#t th:nth-child('+(i+1)+'),#t td:nth-child('+(i+1)+'){display:none}');else sum+=wid(i);});
css.textContent=r.join('\n');T.style.tableLayout='fixed';T.style.width=sum+'px';}
layout();
ths.forEach(function(th,i){var g=document.createElement('span');g.className='rz';g.title='Breite ändern (ziehen, Doppelklick = an Inhalt anpassen)';th.appendChild(g);
g.onclick=function(e){e.stopPropagation();};
g.ondblclick=function(e){e.stopPropagation();var b=0,m=document.createElement('span');
m.style.cssText='position:absolute;visibility:hidden;white-space:nowrap;left:-9999px;top:0';document.body.appendChild(m);
[th].concat([].slice.call(T.tBodies[0].rows,0,3000).map(function(r){return r.cells[i];})).forEach(function(c){if(!c)return;var cs=getComputedStyle(c);
m.style.font=cs.font;m.style.fontWeight=cs.fontWeight;m.textContent=c.textContent;b=Math.max(b,m.getBoundingClientRect().width+parseFloat(cs.paddingLeft)+parseFloat(cs.paddingRight)+(c===th?14:4));});
m.remove();st.w[names[i]]=Math.max(36,Math.min(900,Math.ceil(b)));layout();save();};
g.onmousedown=function(e){if(e.button!==0)return;e.preventDefault();e.stopPropagation();var x0=e.clientX,w0=wid(i);
document.body.classList.add('rzing');g.classList.add('on');
function mv(ev){st.w[names[i]]=Math.max(36,Math.round(w0+ev.clientX-x0));layout();}
function up(){document.removeEventListener('mousemove',mv);document.removeEventListener('mouseup',up);
document.body.classList.remove('rzing');g.classList.remove('on');justRz=true;setTimeout(function(){justRz=false;},0);save();}
document.addEventListener('mousemove',mv);document.addEventListener('mouseup',up);};});
var cm=null;function closeCm(){if(cm){cm.remove();cm=null;}}
function colMenu(x,y){closeCm();cm=document.createElement('div');cm.className='cm';
var h=document.createElement('div');h.className='h';h.textContent='Spalten anzeigen';cm.appendChild(h);
names.forEach(function(n,i){if(n==='Symbol')return;var l=document.createElement('label'),cb=document.createElement('input');cb.type='checkbox';cb.checked=!hid(i);
cb.onchange=function(){var k=st.h.indexOf(n);if(cb.checked){if(k>=0)st.h.splice(k,1);}else if(k<0)st.h.push(n);layout();save();};
l.appendChild(cb);l.appendChild(document.createTextNode(' '+n));cm.appendChild(l);});
cm.appendChild(document.createElement('hr'));
var a=document.createElement('button');a.textContent='Alle Spalten anzeigen';a.onclick=function(){st.h=[];layout();save();closeCm();};cm.appendChild(a);
var b=document.createElement('button');b.textContent='Spaltenbreiten zurücksetzen';b.onclick=function(){st.w={};layout();save();closeCm();};cm.appendChild(b);
cm.onmousedown=function(e){e.stopPropagation();};document.body.appendChild(cm);
var r=cm.getBoundingClientRect();cm.style.left=Math.max(4,Math.min(x,innerWidth-r.width-4))+'px';cm.style.top=Math.max(4,Math.min(y,innerHeight-r.height-4))+'px';}
document.addEventListener('mousedown',closeCm);document.addEventListener('keydown',function(e){if(e.key==='Escape')closeCm();});
document.getElementById('cols').onclick=function(e){var r=this.getBoundingClientRect();e.stopPropagation();colMenu(r.left,r.bottom+4);};
document.getElementById('cols').onmousedown=function(e){if(cm){e.stopPropagation();closeCm();}};
T.tHead.oncontextmenu=function(e){e.preventDefault();colMenu(e.clientX,e.clientY);};
ths.forEach(function(th,i){th.onclick=function(){if(justRz)return;var tb=document.querySelector('#t tbody'),rs=[].slice.call(tb.rows),d=th.dataset.d=th.dataset.d=='1'?'-1':'1';
var num=tb.rows.length&&tb.rows[0].cells[i].classList.contains('n');
function v(r){var c=r.cells[i],s=c.textContent.trim();if(!num)return s.toLowerCase();
var x=parseFloat(s.replace(/\./g,'').replace(',','.').replace('+',''));return isNaN(x)?null:x;}
rs.sort(function(a,b){var x=v(a),y=v(b);if(x===y)return 0;if(x===null||x==='-')return 1;if(y===null||y==='-')return -1;
if(num)return (x-y)*d;return x.localeCompare(y,'de',{numeric:true})*d;});rs.forEach(function(r){tb.appendChild(r);});};});
</script></body></html>
"@
    $htmlFile = Join-Path $outDir "Prices_$stamp.html"
    if ($Teil) {
        # mehrere Teilabfragen in derselben Minute: _partial, _partial-2, _partial-3 ...
        $htmlFile = Join-Path $outDir "Prices_${stamp}_partial.html"
        for ($i = 2; Test-Path -LiteralPath $htmlFile; $i++) { $htmlFile = Join-Path $outDir "Prices_${stamp}_partial-$i.html" }
        # eigener Titel je Teilbericht: daran erkennt das Programm den offenen Browser-Tab (report.rs)
        $html = $html.Replace("<title>Preisbericht $stamp</title>", "<title>Preisbericht $stamp (Teil $($i - 1))</title>")
    }
    [IO.File]::WriteAllText($htmlFile, $html, (New-Object Text.UTF8Encoding $true))
    Write-Host ""
    Write-Host "Bericht gespeichert:"
    Write-Host "   $htmlFile"
    if (-not $KeinBrowser) { Start-Process $htmlFile }
    # ---- 6. Neue Preise und Lagerbestaende in die Bibliothek eintragen ---------------
    if (-not $NichtEintragen) {
        Write-Host ""
        Write-Host "Neue Preise und Lagerbestaende in die Bibliothek eintragen ..."
        $doIt = $true
        $kicad = @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -match '^(kicad|eeschema|pcbnew)$' })
        if ($kicad.Count -and -not $Ja) {
            Write-Host "   KiCad ist geoeffnet. Ungespeicherte Aenderungen im Symbol-Editor koennten die neuen Werte spaeter ueberschreiben." -ForegroundColor Yellow
            $a = Read-Host "   Trotzdem eintragen? (j/n)"
            $doIt = $a -match '^[jJyY]'
        }
        if ($doIt) {
            $today = Get-Date -Format "dd.MM.yyyy"
            # Feld setzen; fehlt es, wird es als Kopie eines vorhandenen (versteckten) Feldes hinter $After angelegt
            # Bauteile ohne LCSC haben die ueblichen Felder nicht immer: dann hinter MPN, Hersteller oder Footprint, nur nach versteckten Feldern
            function Set-SymField([string]$Blk, [string]$Name, [string]$Value, [string[]]$After) {
                $rx = [regex]('(\(property "' + [regex]::Escape($Name) + '" ")[^"]*(")')
                if ($rx.IsMatch($Blk)) { return $rx.Replace($Blk, { param($m) $m.Groups[1].Value + $Value + $m.Groups[2].Value }, 1) }
                foreach ($a in @($After) + $(if ($After.Count) { @("MPN", "Manufacturer", "Datasheet", "Footprint") } else { @() })) {
                    $m = [regex]::Match($Blk, '(?s)\t\t\(property "' + [regex]::Escape($a) + '" .*?\r?\n\t\t\)\r?\n')
                    if ($m.Success -and ($After -contains $a -or $m.Value -match '\(hide yes\)|\shide[\s)]')) {
                        $new = ([regex]'^\t\t\(property "[^"]*" "[^"]*"').Replace($m.Value, { param($x) "`t`t(property `"" + $Name + "`" `"" + $Value + "`"" }, 1)
                        return $Blk.Insert($m.Index + $m.Length, $new)
                    }
                }
                return $Blk
            }
            $byKey = @{}
            foreach ($q in $parts) { $byKey[$q.Bibliothek + "|" + $q.Symbol] = $q }
            $priceName = "Price LCSC (EUR, $Menge pcs)"
            $mPriceName = "Price Mouser (EUR, $Menge pcs)"
            # vorhandenes Preisfeld (beliebige Staffel) -> Name mit der aktuellen Staffel und neuer Wert
            $rxPrice = [regex]'\(property "Price (?:LCSC )?\(EUR, \d+ pcs\)" "[^"]*"'
            $rxStock = [regex]'(\(property "Stock \(LCSC\)" ")[^"]*(")'
            $rxPriceBlk = [regex]'(?s)\t\t\(property "Price (?:LCSC )?\(EUR, \d+ pcs\)" .*?\r?\n\t\t\)\r?\n'
            $rxLcscBlk = [regex]'(?s)\t\t\(property "LCSC" .*?\r?\n\t\t\)\r?\n'
            $nSym = 0; $nFiles = 0
            # erst alle neuen Inhalte berechnen, dann gemeinsam schreiben: bricht der Lauf vorher ab
            # (z. B. Fenster geschlossen), bleibt die Bibliothek unverändert
            $pending = New-Object System.Collections.Generic.List[object]
            $lcChanges = New-Object System.Collections.Generic.List[object]
            $lcNew = New-Object System.Collections.Hashtable ([StringComparer]::Ordinal)
            function Set-LcEntry([string]$Key, [string]$Name, [string]$Value) {
                if (-not $lcNew.ContainsKey($Key)) { $lcNew[$Key] = @{} }
                $lcNew[$Key][$Name] = $Value
            }
            foreach ($f in $symFiles) {
                $bytes = [IO.File]::ReadAllBytes($f.FullName)
                $bom = $bytes.Length -ge 3 -and $bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF
                $txt = [IO.File]::ReadAllText($f.FullName, [Text.Encoding]::UTF8)
                $heads = [regex]::Matches($txt, '(?m)^\t\(symbol "([^"]+)"')
                if ($heads.Count -eq 0) { continue }
                $sb = New-Object Text.StringBuilder
                [void]$sb.Append($txt.Substring(0, $heads[0].Index))
                $changed = 0
                for ($k = 0; $k -lt $heads.Count; $k++) {
                    $start = $heads[$k].Index
                    $end = if ($k + 1 -lt $heads.Count) { $heads[$k + 1].Index } else { $txt.Length }
                    $blk = $txt.Substring($start, $end - $start)
                    $q = $byKey[$f.BaseName + "|" + $heads[$k].Groups[1].Value]
                    $lcKey = $f.BaseName + ":" + $heads[$k].Groups[1].Value
                    $orig = $blk
                    # Felder aus frueheren Versionen gehoeren in part_status.txt, nicht ins Symbol
                    if ($blk.Contains('(property "Lifecycle ')) {
                        foreach ($n in $script:KedStatusFields) {
                            $m = [regex]::Match($blk, '(?s)\t\t\(property "' + $n + '" "([^"]*)"\r?\n.*?\r?\n\t\t\)\r?\n')
                            if (-not $m.Success) { continue }
                            if ($m.Groups[1].Value) { Set-LcEntry $lcKey $n $m.Groups[1].Value }
                            $blk = $blk.Remove($m.Index, $m.Length)
                        }
                    }
                    if ($q -and $null -ne $q.PreisLive -and $null -ne $q.Lager -and -not ($q.Status -like "Fehler*")) {
                        $val = $q.PreisLive.ToString("0.0000", $Inv) + " " + [char]0x20AC
                        $blk = $rxPrice.Replace($blk, { param($m) '(property "' + $priceName + '" "' + $val + '"' }, 1)
                        $stock = "{0} ({1})" -f $q.Lager, $today
                        if ($rxStock.IsMatch($blk)) {
                            $blk = $rxStock.Replace($blk, { param($m) $m.Groups[1].Value + $stock + $m.Groups[2].Value }, 1)
                        } else {
                            # Feld neu anlegen: Kopie des (versteckten) Preisfeldes bzw. LCSC-Feldes direkt dahinter
                            $m = $rxPriceBlk.Match($blk)
                            if (-not $m.Success) { $m = $rxLcscBlk.Match($blk) }
                            if ($m.Success) {
                                $new = [regex]'^\t\t\(property "[^"]*" "[^"]*"'
                                $new = $new.Replace($m.Value, { param($x) "`t`t(property `"Stock (LCSC)`" `"" + $stock + "`"" }, 1)
                                $blk = $blk.Insert($m.Index + $m.Length, $new)
                            }
                        }
                    }
                    if ($q -and $q.NichtLcsc) { $blk = Set-SymField $blk "Stock (LCSC)" ("nicht gelistet ({0})" -f $today) @("LCSC") }
                    if ($q -and $useMouser) {
                        $lcscAnchor = @("Stock (LCSC)", $priceName, "LCSC")
                        # Mouser-Preisfeld einer frueheren Staffel umbenennen
                        $blk = ([regex]'\(property "Price Mouser \(EUR, \d+ pcs\)"').Replace($blk, ('(property "' + $mPriceName + '"'), 1)
                        if ($q.MouserStatus -eq "nicht bei Mouser") {
                            # nur vorhandene Felder aktualisieren; ohne LCSC soll im Programm stehen, dass es keinen Lieferanten gibt
                            if (-not $q.LCSC -or $q.NichtLcsc) { $blk = Set-SymField $blk "Stock (Mouser)" ("nicht gelistet ({0})" -f $today) $lcscAnchor }
                            if ($blk.Contains('(property "Stock (Mouser)"')) {
                                $blk = Set-SymField $blk "Stock (Mouser)" ("nicht gelistet ({0})" -f $today) @()
                                $blk = Set-SymField $blk $mPriceName "" @()
                            }
                        } elseif ($q.MouserNr) {
                            $blk = Set-SymField $blk "Mouser" $q.MouserNr $lcscAnchor
                            if ($null -ne $q.MouserEur) {
                                $blk = Set-SymField $blk $mPriceName ($q.MouserEur.ToString("0.0000", $Inv) + " " + [char]0x20AC) (@("Mouser") + $lcscAnchor)
                            }
                            if ($null -ne $q.MouserLager) {
                                $blk = Set-SymField $blk "Stock (Mouser)" ("{0} ({1})" -f $q.MouserLager, $today) (@($mPriceName, "Mouser") + $lcscAnchor)
                            }
                        }
                    }
                    # weitere Bezugsquellen: Preis und Lager je Quelle ("Price LCSC 2 (EUR, ...)", "Stock 2 (LCSC)", ...)
                    if ($q) {
                        foreach ($a in @($q.Alt)) {
                            $an = $a.N
                            $aPrice = "Price LCSC $an (EUR, $Menge pcs)"
                            $aMPrice = "Price Mouser $an (EUR, $Menge pcs)"
                            $blk = ([regex]('\(property "Price (?:LCSC )?' + $an + ' \(EUR, \d+ pcs\)"')).Replace($blk, ('(property "' + $aPrice + '"'), 1)
                            $blk = ([regex]('\(property "Price Mouser ' + $an + ' \(EUR, \d+ pcs\)"')).Replace($blk, ('(property "' + $aMPrice + '"'), 1)
                            $aAnchor = @("Mouser $an", "LCSC $an", "MPN $an", "Manufacturer $an")
                            if ($a.LCSC -and $null -ne $a.Eur -and $null -ne $a.Lager -and -not $a.Fehler) {
                                $blk = Set-SymField $blk $aPrice ($a.Eur.ToString("0.0000", $Inv) + " " + [char]0x20AC) $aAnchor
                                $blk = Set-SymField $blk "Stock $an (LCSC)" ("{0} ({1})" -f $a.Lager, $today) (@($aPrice) + $aAnchor)
                            }
                            if ($a.NichtLcsc) { $blk = Set-SymField $blk "Stock $an (LCSC)" ("nicht gelistet ({0})" -f $today) $aAnchor }
                            if ($useMouser) {
                                if ($a.MouserStatus -eq "nicht bei Mouser") {
                                    if ($blk.Contains('(property "Stock ' + $an + ' (Mouser)"')) {
                                        $blk = Set-SymField $blk "Stock $an (Mouser)" ("nicht gelistet ({0})" -f $today) @()
                                        $blk = Set-SymField $blk $aMPrice "" @()
                                    }
                                } elseif ($a.MouserNr) {
                                    $blk = Set-SymField $blk "Mouser $an" $a.MouserNr $aAnchor
                                    if ($null -ne $a.MouserEur) {
                                        $blk = Set-SymField $blk $aMPrice ($a.MouserEur.ToString("0.0000", $Inv) + " " + [char]0x20AC) (@("Mouser $an") + $aAnchor)
                                    }
                                    if ($null -ne $a.MouserLager) {
                                        $blk = Set-SymField $blk "Stock $an (Mouser)" ("{0} ({1})" -f $a.MouserLager, $today) (@($aMPrice, "Mouser $an") + $aAnchor)
                                    }
                                }
                            }
                        }
                    }
                    # Bauteilstatus (von Hand gesetzte Werte bleiben)
                    $lcAnchor = @("Stock (Mouser)", "Stock (LCSC)", $mPriceName, $priceName, "Mouser", "LCSC")
                    if ($q -and $q.LcNeu -and $q.LcQuelle -notlike "Benutzer*") {
                        if ($q.LcBib -ne $q.LcNeu -or -not $q.LcQuelle) {
                            $blk = Set-SymField $blk "Lifecycle" $q.LcNeu $lcAnchor
                            Set-LcEntry $lcKey "Lifecycle Source" ("{0} ({1})" -f $q.LcVon, $today)
                            if ($q.LcBib -ne $q.LcNeu) { $lcChanges.Add($q) }
                        }
                    }
                    # zuletzt automatisch ermittelter Status (auch bei von Hand gesetztem Status), fuer "Zurueck auf automatisch"
                    if ($q -and $q.LcNeu -and ($q.LcAuto -ne $q.LcNeu -or -not $q.LcAutoQuelle)) {
                        Set-LcEntry $lcKey "Lifecycle Auto" $q.LcNeu
                        Set-LcEntry $lcKey "Lifecycle Auto Source" ("{0} ({1})" -f $q.LcVon, $today)
                    }
                    # Status der weiteren Quellen ("Lifecycle 2", ...)
                    if ($q) {
                        foreach ($a in @($q.Alt)) {
                            if (-not $a.LcNeu) { continue }
                            $an = $a.N
                            if ($a.LcBib -eq $a.LcNeu -and $a.LcBibQuelle) { continue }
                            $aAnchor = @("Stock $an (Mouser)", "Stock $an (LCSC)", "Mouser $an", "LCSC $an", "MPN $an", "Manufacturer $an")
                            $blk = Set-SymField $blk "Lifecycle $an" $a.LcNeu $aAnchor
                            Set-LcEntry $lcKey "Lifecycle $an Source" ("{0} ({1})" -f $a.LcVon, $today)
                        }
                    }
                    if ($blk -ne $orig) { $changed++ }
                    [void]$sb.Append($blk)
                }
                if ($changed) {
                    $pending.Add([pscustomobject]@{ File = $f; Text = $sb.ToString(); Bom = $bom; Changed = $changed })
                }
            }
            Update-KedStatusStore $lcNew
            # schreiben: zuerst alle als temporäre Dateien, dann in einem Zug austauschen
            foreach ($p in $pending) {
                [IO.File]::WriteAllText($p.File.FullName + ".ked-neu", $p.Text, (New-Object Text.UTF8Encoding $p.Bom))
            }
            foreach ($p in $pending) {
                Move-Item -LiteralPath ($p.File.FullName + ".ked-neu") -Destination $p.File.FullName -Force
                Write-Host ("   {0,-18} {1,4} Symbole aktualisiert" -f $p.File.BaseName, $p.Changed) -ForegroundColor Green
                $nSym += $p.Changed; $nFiles++
            }
            if ($lcChanges.Count) {
                Write-Host ("Bauteilstatus geaendert bei {0} Bauteilen:" -f $lcChanges.Count) -ForegroundColor Yellow
                foreach ($q in $lcChanges) {
                    $col = if ($q.LcNeu -eq "Mass Production") { "Green" } else { "Red" }
                    Write-Host ("   {0}:{1}  {2} -> {3}  ({4})" -f $q.Bibliothek, $q.Symbol, $(if ($q.LcBib) { $q.LcBib } else { "unbekannt" }), $q.LcNeu, $q.LcVon) -ForegroundColor $col
                }
            }
            Write-Host ("Eingetragen: {0} Symbole in {1} Bibliotheken (Felder '{3}' und 'Stock (LCSC)'{2})" -f $nSym, $nFiles, $(if ($useMouser) { ", 'Mouser', '$mPriceName', 'Stock (Mouser)'" } else { "" }), $priceName) -ForegroundColor Green
            # Stand der Bibliothek merken (fuer KiCad Engineering Desktop: Zeitpunkt und Preisstaffel)
            # (nicht nach einer Teilabfrage: der Rest der Bibliothek hat noch den alten Stand)
            if (-not $Teil) {
                $stateFile = Join-Path $logDir "last_query.txt"
                $state = [ordered]@{}
                if (Test-Path $stateFile) {
                    foreach ($ln in [IO.File]::ReadAllLines($stateFile, [Text.Encoding]::UTF8)) {
                        $i = $ln.IndexOf('='); if ($i -gt 0) { $state[$ln.Substring(0, $i).Trim()] = $ln.Substring($i + 1).Trim() }
                    }
                }
                $now = Get-Date -Format "yyyy-MM-ddTHH:mm"
                $state["Menge"] = "$Menge"
                if (@($parts | Where-Object { $null -ne $_.PreisLive }).Count) { $state["LCSC"] = $now }
                if ($useMouser -and @($parts | Where-Object { $_.MouserNr }).Count) { $state["Mouser"] = $now }
                $out = foreach ($k in $state.Keys) { "$k=$($state[$k])" }
                [IO.File]::WriteAllLines($stateFile, [string[]]$out, (New-Object Text.UTF8Encoding $false))
            }
            if ($kicad.Count) { Write-Host "   In KiCad die Bibliotheken neu laden (oder KiCad neu starten), damit die Werte sichtbar werden." -ForegroundColor DarkGray }
        } else { Write-Host "   Nichts eingetragen." -ForegroundColor Yellow }
    }
} catch {
    Write-Host ""
    Write-Host ("FEHLER in Zeile {0}: {1}" -f $_.InvocationInfo.ScriptLineNumber, $_.Exception.Message) -ForegroundColor Red
    Write-Host ("   " + $_.InvocationInfo.Line.Trim()) -ForegroundColor DarkGray
} finally {
    if (-not $KED) {
        try { Stop-Transcript | Out-Null } catch {}
        Write-Host ""
        Write-Host "Fertig. Das Fenster bleibt offen und kann mit 'exit' oder ueber das X geschlossen werden." -ForegroundColor DarkGray
    }
}
