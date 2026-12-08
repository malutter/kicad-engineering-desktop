<#
  Preise und Lagerbestand aller Bauelemente der Bibliothek mit LCSC abgleichen

  - liest bei jedem Start alle Symbole aus <LIBRARY>\symbols\*.kicad_sym, die ein Feld "LCSC" haben;
    neue oder geloeschte Bauteile und Bibliotheken werden dadurch automatisch erfasst
    (keine Liste im Skript zu pflegen; *.bak-Dateien werden ignoriert)
  - dokumentiert den in der Bibliothek hinterlegten Preis (Feld "Price (EUR, <Menge> pcs)")
  - holt live von LCSC den aktuellen Preis (gleiche Regel wie in der Bibliothek:
    Preisstaffel, die 500 Stueck abdeckt, USD / 1.0963) und den Lagerbestand
  - zeigt Preisunterschiede an; Lagerbestand unter 1000 Stueck wird rot markiert
  - speichert den Bericht als HTML in <LIBRARY>\.misc\app-tauri\log\
  - traegt danach die neuen Werte in die Symbole ein: Feld "Price (EUR, <Menge> pcs)" und
    Feld "Stock (LCSC)" (Lagerbestand mit Datum, wird bei Bedarf angelegt).
  - optional (-Mouser): zusaetzlich Preis und Lager bei Mouser ueber die offizielle Mouser Search API
    (Suche ueber die Herstellernummer MPN). Der API-Key kommt aus der Umgebungsvariablen
    KED_MOUSER_KEY (setzt KiCad Engineering Desktop) oder aus -MouserKey. Eingetragen werden die
    Felder "Mouser" (Mouser-Bestellnummer), "Price Mouser (EUR, <Menge> pcs)" und "Stock (Mouser)".
  - Die Preisfelder tragen die Preisstaffel im Namen. Wird mit einer anderen Menge geprueft, werden
    die Felder umbenannt (z. B. "Price (EUR, 500 pcs)" -> "Price (EUR, 1000 pcs)").
  - Stand der Bibliothek (Zeitpunkt LCSC/Mouser, Preisstaffel) steht in <LIBRARY>\.misc\app-tauri\log\letzte_Abfrage.txt
    Laeuft KiCad, wird vorher nachgefragt. Nur pruefen ohne Eintragen: -NichtEintragen

  Aufruf:  KiCad Engineering Desktop -> Werkzeuge -> Preise pruefen
           Optionen: -Menge 1000  -LagerMin 2000  -KeinBrowser  -NichtEintragen  -Ja  -Mouser
#>
param(
    [string]$LibraryRoot = "",
    [double]$UsdEur = 0,           # nur Notfall: LCSC liefert Euro direkt; 0 = bei Bedarf EZB-Kurs holen
    [int]$Menge = 500,             # Preisstaffel, die diese Menge abdeckt
    [int]$LagerMin = 1000,         # darunter wird der Lagerbestand rot angezeigt
    [switch]$KeinBrowser,
    [switch]$NichtEintragen,       # nur Bericht, nichts in die Bibliothek schreiben
    [switch]$Ja,                   # ohne Rueckfrage eintragen, auch wenn KiCad geoeffnet ist
    [switch]$Mouser,               # zusaetzlich Mouser abfragen (braucht API-Key)
    [string]$MouserKey = ""        # sonst aus $env:KED_MOUSER_KEY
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

$logDir = Join-Path $LibraryRoot ".misc\app-tauri\log"
New-Item -ItemType Directory -Force -Path $logDir | Out-Null
# Im Programm schreibt die App das Protokoll selbst (mit allen Ausgaben)
if (-not $KED) { try { Start-Transcript -Path (Join-Path $logDir "Protokoll_letzter_Lauf.txt") -Force | Out-Null } catch {} }
try {
    # ---- 1. Bauelemente aus der Bibliothek lesen ---------------------------------
    $parts = New-Object System.Collections.Generic.List[object]
    $ohneLcsc = New-Object System.Collections.Generic.List[string]
    $symFiles = @(Get-ChildItem -Path (Join-Path $LibraryRoot "symbols") -Filter "*.kicad_sym" | Sort-Object Name)
    foreach ($f in $symFiles) {
        $txt = [IO.File]::ReadAllText($f.FullName, [Text.Encoding]::UTF8)
        $heads = [regex]::Matches($txt, '(?m)^\t\(symbol "([^"]+)"')
        for ($k = 0; $k -lt $heads.Count; $k++) {
            $start = $heads[$k].Index
            $end = if ($k + 1 -lt $heads.Count) { $heads[$k + 1].Index } else { $txt.Length }
            $blk = $txt.Substring($start, $end - $start)
            $p = @{}
            foreach ($m in [regex]::Matches($blk, '\(property "([^"]+)" "([^"]*)"')) {
                if (-not $p.ContainsKey($m.Groups[1].Value)) { $p[$m.Groups[1].Value] = $m.Groups[2].Value }
            }
            if ($p["LCSC"] -notmatch '^C\d+$') {
                # Symbole ohne LCSC-Nummer merken (Power-, Ground- und Flag-Symbole haben bewusst keine)
                if ($blk -notmatch '\(power') { $ohneLcsc.Add($f.BaseName + ":" + $heads[$k].Groups[1].Value) }
                continue
            }
            $lib = $null
            $priceKey = @($p.Keys | Where-Object { $_ -match '^Price \(EUR, \d+ pcs\)$' })[0]
            $pm = [regex]::Match([string]$(if ($priceKey) { $p[$priceKey] } else { "" }), '[\d]+[.,]?\d*')
            if ($pm.Success) { $lib = [double]::Parse($pm.Value.Replace(",", "."), $Inv) }
            $parts.Add([pscustomobject]@{
                Bibliothek = $f.BaseName; Symbol = $heads[$k].Groups[1].Value; MPN = [string]$p["MPN"]
                Hersteller = [string]$p["Manufacturer"]; LCSC = $p["LCSC"]; PreisBib = $lib
                PreisLive = $null; Diff = $null; DiffProz = $null; Lager = $null; Staffel = ""; Status = ""
                MouserNr = ""; MouserEur = $null; MouserLager = $null; MouserUrl = ""; MouserStatus = ""
                LcBib = [string]$p["Lifecycle"]; LcQuelle = [string]$p["Lifecycle Source"]; LcLcsc = ""; LcMouser = ""; LcNeu = ""; LcVon = ""
            })
        }
    }
    $codes = @($parts | ForEach-Object { $_.LCSC } | Select-Object -Unique)
    $nLibs = @($parts | ForEach-Object { $_.Bibliothek } | Select-Object -Unique).Count
    Write-Host ("{0} Bauelemente mit LCSC-Nummer in {1} Bibliotheken, {2} verschiedene LCSC-Nummern" -f $parts.Count, $nLibs, $codes.Count)
    foreach ($g in ($parts | Group-Object Bibliothek | Sort-Object Name)) { Write-Host ("   {0,-18} {1,4}" -f $g.Name, $g.Count) -ForegroundColor DarkGray }
    if ($ohneLcsc.Count -gt 0) {
        Write-Host ("{0} Symbole ohne LCSC-Nummer (werden nicht geprueft):" -f $ohneLcsc.Count) -ForegroundColor Yellow
        foreach ($s in $ohneLcsc) { Write-Host ("   " + $s) -ForegroundColor Yellow }
    }
    Write-Host ("Preisregel: Staffel fuer {0} Stueck, Euro-Preise direkt von LCSC; Lager rot unter {1} Stueck" -f $Menge, $LagerMin)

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
    # "Lifecycle Source" = Benutzer/Mouser/LCSC (Datum); von Hand gesetzte Werte werden nie ueberschrieben
    $LcRank = @{ "" = -1; "Mass Production" = 0; "NRND" = 1; "EOL" = 2; "Gesperrt" = 3 }
    function ConvertTo-Lifecycle([string]$s) {
        $t = $s.Trim().ToLowerInvariant()
        if (-not $t) { return "" }
        if ($t -match 'not recommended|nrnd|nicht empfohlen') { return "NRND" }
        if ($t -match 'obsolete|end of life|^eol|last time buy|discontinu|abgekuendigt|eingestellt') { return "EOL" }
        if ($t -match 'new product|new at mouser|active|mass production|production|aktiv') { return "Mass Production" }
        return ""
    }
    function Get-MouserLifecycle($pt) {
        if ([string]$pt.IsDiscontinued -eq "true") { return "EOL" }
        $lc = ConvertTo-Lifecycle ([string]$pt.LifecycleStatus)
        if ($lc) { return $lc }
        return "Mass Production"   # Mouser fuehrt das Teil ohne Einschraenkung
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
    # Erst die JSON-Schnittstelle der LCSC-Webseite, bei Problemen die Produktseite selbst auswerten
    function Get-Lcsc([string]$Code) {
        try {
            $url = "https://wmsc.lcsc.com/ftps/wm/product/detail?productCode=" + $Code
            # Cookie "currencyCode=EUR": LCSC rechnet die Preise selbst in Euro um (wie die Waehrungsauswahl auf der Webseite)
            $r = Invoke-RestMethod -Uri $url -UserAgent $UA -TimeoutSec 30 -Headers @{ Cookie = "currencyCode=EUR" }
            if ($r.result -and $r.result.productPriceList) { return $r.result }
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
    }
    $live = @{}
    $W = "$($codes.Count)".Length; $n = 0
    foreach ($c in $codes) {
        $n++
        $label = "[{0}/{1}] {2}" -f "$n".PadLeft($W), $codes.Count, $c
        try {
            $res = $null
            for ($try = 1; $try -le 2 -and -not $res; $try++) {
                try { $res = Get-Lcsc $c } catch { if ($try -eq 2) { throw }; Start-Sleep -Seconds 2 }
            }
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
            $live[$c] = [pscustomobject]@{ Eur = [math]::Round($eur, 4); Lager = [int64]$res.stockNumber; Staffel = "ab " + $tier.ladder; Fehler = ""; Lc = (Get-LcscLifecycle $res) }
            Write-Host ("{0}  {1}  Lager {2}" -f $label, $res.productModel, $res.stockNumber) -ForegroundColor DarkGray
        } catch {
            $live[$c] = [pscustomobject]@{ Eur = $null; Lager = $null; Staffel = ""; Fehler = $_.Exception.Message; Lc = "" }
            Write-Host ("{0}  FEHLER: {1}" -f $label, $_.Exception.Message) -ForegroundColor Red
        }
        Start-Sleep -Milliseconds 250
    }

    # ---- 2b. Mouser (optional, offizielle Search API) ---------------------------------
    if (-not $MouserKey) { $MouserKey = [string]$env:KED_MOUSER_KEY }
    $useMouser = $Mouser -and $MouserKey
    if ($Mouser -and -not $MouserKey) {
        Write-Host ""
        Write-Host "Mouser: kein API-Key eingetragen - Mouser wird uebersprungen." -ForegroundColor Yellow
    }
    function Norm([string]$s) { return ($s -replace '[\s]', '').ToUpperInvariant() }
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
    function Invoke-Mouser([string[]]$Mpns) {
        $body = @{ SearchByPartRequest = @{ mouserPartNumber = ($Mpns -join "|"); partSearchOptions = "Exact" } } | ConvertTo-Json -Depth 4
        $url = "https://api.mouser.com/api/v1/search/partnumber?apiKey=" + [Uri]::EscapeDataString($MouserKey)
        $r = Invoke-RestMethod -Method Post -Uri $url -Body ([Text.Encoding]::UTF8.GetBytes($body)) -ContentType "application/json; charset=utf-8" -Headers @{ Accept = "application/json" } -TimeoutSec 40
        if ($r.Errors -and @($r.Errors).Count -gt 0) {
            $msg = (@($r.Errors) | ForEach-Object { if ($_.Message) { $_.Message } else { [string]$_ } }) -join "; "
            throw "Mouser: $msg"
        }
        if ($r.SearchResults -and $r.SearchResults.Parts) { return @($r.SearchResults.Parts) }
        return @()
    }
    $mouserHits = @{}     # normierte MPN -> Liste der Mouser-Treffer
    $mouserCalls = 0
    if ($useMouser) {
        Write-Host ""
        Write-Host "Mouser abfragen (Search API, Suche ueber die Herstellernummer) ..."
        $mpns = @($parts | Where-Object { $_.MPN } | ForEach-Object { $_.MPN.Trim() } | Sort-Object -Unique)
        $batches = New-Object System.Collections.Generic.List[object]
        for ($i = 0; $i -lt $mpns.Count; $i += 10) { $batches.Add(@($mpns[$i..([math]::Min($i + 9, $mpns.Count - 1))])) }
        $bn = 0
        $mAbort = $false
        foreach ($b in $batches) {
            if ($mAbort) { break }
            $bn++
            $queue = New-Object System.Collections.Generic.List[object]
            $queue.Add($b)
            while ($queue.Count) {
                $q = $queue[0]; $queue.RemoveAt(0)
                if ($mouserCalls -gt 0) { Start-Sleep -Milliseconds 2100 }    # hoechstens 30 Abfragen pro Minute
                $mouserCalls++
                try {
                    $res = Invoke-Mouser $q
                    foreach ($pt in $res) {
                        $k = Norm $pt.ManufacturerPartNumber
                        if (-not $mouserHits.ContainsKey($k)) { $mouserHits[$k] = New-Object System.Collections.Generic.List[object] }
                        $mouserHits[$k].Add($pt)
                    }
                    # Sammelabfrage ohne jeden Treffer: zur Sicherheit einzeln nachfragen
                    if ($q.Count -gt 1 -and $res.Count -eq 0) { foreach ($x in $q) { $queue.Add(@($x)) } }
                } catch {
                    $em = ([string]$_.Exception.Message).Replace($MouserKey, "***")
                    if ($em -match 'Invalid|Unauthori|401|403|key|Schl') {
                        # Key falsch oder gesperrt: Mouser auslassen, LCSC normal weiter
                        Write-Host ("Mouser hat die Abfrage abgelehnt: {0}" -f $em) -ForegroundColor Red
                        Write-Host "   Bitte den API-Key unter Werkzeuge -> Preise pruefen -> Mouser-API-Key pruefen. Mouser wird fuer diesen Lauf ausgelassen." -ForegroundColor Red
                        $mAbort = $true; $queue.Clear(); break
                    }
                    if ($q.Count -gt 1) { foreach ($x in $q) { $queue.Add(@($x)) } }
                    else { Write-Host ("   {0}: FEHLER {1}" -f $q[0], $em) -ForegroundColor Red }
                }
            }
            Write-Host ("   [{0}/{1}] {2} Herstellernummern abgefragt" -f $bn, $batches.Count, [math]::Min($bn * 10, $mpns.Count)) -ForegroundColor DarkGray
        }
        if ($mAbort) { $useMouser = $false }
    }
    if ($useMouser) {
        # Treffer den Bauteilen zuordnen: gleiche Herstellernummer, moeglichst gleicher Hersteller, groesster Lagerbestand
        foreach ($p in $parts) {
            if (-not $p.MPN) { $p.MouserStatus = "keine MPN"; continue }
            $cands = $mouserHits[(Norm $p.MPN)]
            if (-not $cands -or $cands.Count -eq 0) { $p.MouserStatus = "nicht bei Mouser"; continue }
            $mf = (($p.Hersteller -split '[\s(/,]')[0]).ToUpperInvariant()
            $best = $null; $bestScore = -1
            foreach ($c in $cands) {
                $score = [double](Get-MouserStock $c)
                if ($mf.Length -ge 3 -and ([string]$c.Manufacturer).ToUpperInvariant().Contains($mf)) { $score += 1e12 }
                if (@($c.PriceBreaks).Count -gt 0) { $score += 1e6 }
                if ($score -gt $bestScore) { $best = $c; $bestScore = $score }
            }
            $p.MouserNr = [string]$best.MouserPartNumber
            $p.MouserUrl = [string]$best.ProductDetailUrl
            $p.MouserLager = Get-MouserStock $best
            $p.LcMouser = Get-MouserLifecycle $best
            $pb = @($best.PriceBreaks | Sort-Object { [int]$_.Quantity })
            if ($pb.Count) {
                $tier = $pb[0]
                foreach ($x in $pb) { if ([int]$x.Quantity -le $Menge) { $tier = $x } }
                $v = ParsePrice ([string]$tier.Price)
                $cur = [string]$tier.Currency
                if ($null -ne $v) {
                    if ($cur -eq "USD") { $v = $v / (Get-UsdEur) }
                    elseif ($cur -and $cur -ne "EUR") { $p.MouserStatus = "Waehrung $cur" }
                    $p.MouserEur = [math]::Round($v, 4)
                }
            }
            if (-not $p.MouserStatus) { $p.MouserStatus = if ($null -eq $p.MouserEur) { "kein Preis" } else { "ok" } }
        }
        $mOk = @($parts | Where-Object { $_.MouserStatus -eq "ok" }).Count
        Write-Host ("Mouser: {0} von {1} Bauelementen gefunden ({2} Abfragen)" -f $mOk, $parts.Count, $mouserCalls) -ForegroundColor $(if ($mOk) { "Green" } else { "Yellow" })
    }

    # ---- 3. Vergleichen ------------------------------------------------------------
    foreach ($p in $parts) {
        $l = $live[$p.LCSC]
        # Bauteilstatus: der schlechtere Wert von Mouser und LCSC
        $p.LcLcsc = [string]$l.Lc
        foreach ($src in @(@("Mouser", $p.LcMouser), @("LCSC", $p.LcLcsc))) {
            if ($src[1] -and $LcRank[$src[1]] -gt $LcRank[$p.LcNeu]) { $p.LcNeu = $src[1]; $p.LcVon = $src[0] }
        }
        $p.PreisLive = $l.Eur; $p.Lager = $l.Lager; $p.Staffel = $l.Staffel
        if ($l.Fehler) { $p.Status = "Fehler: " + $l.Fehler; continue }
        if ($null -eq $p.PreisBib) { $p.Status = "kein Bibliothekspreis"; continue }
        $p.Diff = [math]::Round($p.PreisLive - $p.PreisBib, 4)
        if ($p.PreisBib -gt 0) { $p.DiffProz = [math]::Round(100 * $p.Diff / $p.PreisBib, 1) }
        $p.Status = if ($p.Diff -gt 0) { "teurer" } elseif ($p.Diff -lt 0) { "billiger" } else { "gleich" }
    }

    function Fmt($v, [int]$dec) { if ($null -eq $v) { return "-" }; return ([double]$v).ToString("N$dec", $De) }
    function FmtDiff($v, [int]$dec) { if ($null -eq $v) { return "-" }; $s = ([double]$v).ToString("N$dec", $De); if ($v -gt 0) { "+" + $s } else { $s } }

    # ---- 4. Ausgabe in der Konsole ---------------------------------------------------
    Write-Host ""
    $hdr = "{0,-16} {1,-30} {2,-10} {3,10} {4,10} {5,10} {6,8} {7,12}" -f "Bibliothek", "Symbol", "LCSC", "Bib. EUR", "Live EUR", "Diff EUR", "Diff %", "Lager"
    if ($useMouser) { $hdr += " {0,11} {1,12}" -f "Mouser EUR", "Mouser Lager" }
    Write-Host $hdr; Write-Host ("-" * $hdr.Length)
    foreach ($p in $parts) {
        $sym = if ($p.Symbol.Length -gt 30) { $p.Symbol.Substring(0, 29) + "~" } else { $p.Symbol }
        $line = "{0,-16} {1,-30} {2,-10} {3,10} {4,10} {5,10} {6,8} {7,12}" -f $p.Bibliothek, $sym, $p.LCSC, (Fmt $p.PreisBib 4), (Fmt $p.PreisLive 4), (FmtDiff $p.Diff 4), (FmtDiff $p.DiffProz 1), (Fmt $p.Lager 0)
        if ($useMouser) { $line += " {0,11} {1,12}" -f (Fmt $p.MouserEur 4), $(if ($p.MouserStatus -eq "nicht bei Mouser") { "-" } else { Fmt $p.MouserLager 0 }) }
        $col = "Gray"
        if ($p.Status -eq "teurer") { $col = "Yellow" } elseif ($p.Status -eq "billiger") { $col = "Cyan" }
        if ($p.Status -like "Fehler*" -or ($null -ne $p.Lager -and $p.Lager -lt $LagerMin)) { $col = "Red" }
        Write-Host $line -ForegroundColor $col
    }
    $chg = @($parts | Where-Object { $_.Status -eq "teurer" -or $_.Status -eq "billiger" })
    $low = @($parts | Where-Object { $null -ne $_.Lager -and $_.Lager -lt $LagerMin })
    $err = @($parts | Where-Object { $_.Status -like "Fehler*" })
    Write-Host ""
    Write-Host ("Preisaenderungen: {0}   (gelb = teurer, tuerkis = billiger)" -f $chg.Count) -ForegroundColor $(if ($chg.Count) { "Yellow" } else { "Green" })
    Write-Host ("Lager unter {0} Stueck: {1}" -f $LagerMin, $low.Count) -ForegroundColor $(if ($low.Count) { "Red" } else { "Green" })
    foreach ($p in $low) { Write-Host ("   {0}\{1}  {2}  Lager {3}" -f $p.Bibliothek, $p.Symbol, $p.LCSC, (Fmt $p.Lager 0)) -ForegroundColor Red }
    if ($err.Count) { Write-Host ("Fehler beim Abruf: {0}" -f $err.Count) -ForegroundColor Red }
    $cheaperM = @(); $notM = @()
    if ($useMouser) {
        $cheaperM = @($parts | Where-Object { $null -ne $_.MouserEur -and $null -ne $_.PreisLive -and $_.MouserEur -lt $_.PreisLive })
        $notM = @($parts | Where-Object { $_.MouserStatus -eq "nicht bei Mouser" })
        Write-Host ("Bei Mouser guenstiger als bei LCSC: {0}" -f $cheaperM.Count) -ForegroundColor Cyan
        Write-Host ("Nicht bei Mouser gefunden: {0}" -f $notM.Count) -ForegroundColor DarkGray
    }

    # ---- 5. Bericht speichern (HTML) ---------------------------------------------------
    $outDir = Join-Path $LibraryRoot ".misc\app-tauri\log"
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    $stamp = Get-Date -Format "yyyy-MM-dd_HHmm"

    function ConvertTo-HtmlText([string]$s) { [Net.WebUtility]::HtmlEncode($s) }
    function IsLow($p) {
        if ($null -ne $p.Lager -and $p.Lager -lt $LagerMin) { return $true }
        if ($useMouser -and $p.MouserStatus -ne "nicht bei Mouser" -and $null -ne $p.MouserLager -and $p.MouserLager -lt $LagerMin) { return $true }
        return $false
    }
    $lowAny = @($parts | Where-Object { IsLow $_ })
    function MouserCells($p) {
        $best = ($null -ne $p.MouserEur -and $null -ne $p.PreisLive -and $p.MouserEur -lt $p.PreisLive)
        $price = Fmt $p.MouserEur 4
        $nr = if ($p.MouserNr -and $p.MouserUrl) { "<a href='" + (ConvertTo-HtmlText $p.MouserUrl) + "' target='_blank'>" + (ConvertTo-HtmlText $p.MouserNr) + "</a>" }
              elseif ($p.MouserNr) { "<a href='https://www.mouser.de/ProductDetail/" + [Uri]::EscapeDataString($p.MouserNr) + "' target='_blank'>" + (ConvertTo-HtmlText $p.MouserNr) + "</a>" }
              else { "-" }
        $stock = if ($p.MouserStatus -eq "nicht bei Mouser") { "<span class='na'>nicht gelistet</span>" } else { Fmt $p.MouserLager 0 }
        $lowM = ($null -ne $p.MouserLager -and $p.MouserLager -lt $LagerMin -and $p.MouserStatus -ne "nicht bei Mouser")
        return "<td class='m'>$nr</td><td class='n m$(if ($best) { ' best' })'>$price</td><td class='n m$(if ($lowM) { ' lowm' })'>$stock</td>"
    }
    $tr = foreach ($p in $parts) {
        $cls = @()
        # rot, wenn LCSC oder Mouser (falls dort gelistet) weniger als $LagerMin Stueck hat
        if (IsLow $p) { $cls += "low" }
        if ($p.Status -like "Fehler*") { $cls += "err" }
        $title = if ($p.Status -like "Fehler*") { " title='" + (ConvertTo-HtmlText $p.Status) + "'" } else { "" }
        "<tr class='$($cls -join ' ')'$title><td>$(ConvertTo-HtmlText $p.Bibliothek)</td><td>$(ConvertTo-HtmlText $p.Symbol)</td><td>$(ConvertTo-HtmlText $p.MPN)</td><td><a href='https://www.lcsc.com/product-detail/$($p.LCSC).html' target='_blank'>$($p.LCSC)</a></td>" +
        "<td class='n'>$(Fmt $p.PreisLive 4)</td><td class='n'>$(Fmt $p.Lager 0)</td>" + $(if ($useMouser) { MouserCells $p } else { "" }) + "</tr>"
    }
    $html = @"
<!DOCTYPE html><html lang="de"><head><meta charset="utf-8"><title>Preisbericht $stamp</title>
<style>
body{font-family:Segoe UI,Arial,sans-serif;font-size:13px;margin:20px;color:#222}
h1{font-size:18px;margin:0 0 4px} .sub{color:#666;margin-bottom:12px}
.sum span{display:inline-block;margin-right:18px;padding:4px 8px;border-radius:4px;background:#f2f2f2}
table{border-collapse:collapse;margin-top:12px} th,td{padding:3px 8px;border-bottom:1px solid #e4e4e4;white-space:nowrap}
th{background:#f5f5f5;position:sticky;top:0;cursor:pointer;text-align:left} td.n{text-align:right;font-variant-numeric:tabular-nums}
td.up{color:#b36b00;font-weight:600} td.down{color:#1a7f37;font-weight:600}
tr.low td{background:#fde2e2;color:#a40000} tr.err td{background:#fde2e2;color:#a40000;font-style:italic}
td.m{background:#f4f8ff} td.best{color:#1a7f37;font-weight:600} td.lowm{color:#a40000} .na{color:#999}
input{margin-top:10px;padding:4px 6px;width:260px} label{margin-left:14px}
</style></head><body>
<h1>Preis- und Lagerabgleich mit LCSC$(if ($useMouser) { " und Mouser" })</h1>
<div class="sub">$(Get-Date -Format "dd.MM.yyyy HH:mm") &middot; Preisstaffel f&uuml;r $Menge St&uuml;ck &middot; Preise in EUR direkt vom H&auml;ndler &middot; Lager rot unter $LagerMin St&uuml;ck</div>
<div class="sum"><span>$($parts.Count) Bauelemente</span><span style="color:#a40000">Lager &lt; ${LagerMin} (LCSC$(if ($useMouser) { " oder Mouser" })): $($lowAny.Count)</span><span>Fehler: $($err.Count)</span>$(if ($useMouser) { "<span style='color:#1a7f37'>bei Mouser g&uuml;nstiger: $($cheaperM.Count)</span><span>nicht bei Mouser: $($notM.Count)</span>" })</div>
<input id="q" placeholder="Filter (Bibliothek, Symbol, LCSC ...)" oninput="f()"><label><input type="checkbox" id="c" onchange="f()" style="width:auto"> nur niedriger Lagerbestand / Fehler</label>
<table id="t"><thead><tr><th>Bibliothek</th><th>Symbol</th><th>MPN</th><th>LCSC</th><th>LCSC EUR</th><th>LCSC Lager</th>$(if ($useMouser) { "<th>Mouser-Nr.</th><th>Mouser EUR</th><th>Mouser Lager</th>" })</tr></thead><tbody>
$($tr -join "`n")
</tbody></table>
<script>
function f(){var q=document.getElementById('q').value.toLowerCase(),c=document.getElementById('c').checked;
document.querySelectorAll('#t tbody tr').forEach(function(r){var s=r.textContent.toLowerCase();
var hit=!c||r.classList.contains('low')||r.classList.contains('err');r.style.display=(s.indexOf(q)>=0&&hit)?'':'none';});}
document.querySelectorAll('#t th').forEach(function(th,i){th.onclick=function(){var tb=document.querySelector('#t tbody'),rs=[].slice.call(tb.rows),d=th.dataset.d=th.dataset.d=='1'?'-1':'1';
var num=tb.rows.length&&tb.rows[0].cells[i].classList.contains('n');
function v(r){var c=r.cells[i],s=c.textContent.trim();if(!num)return s.toLowerCase();
var x=parseFloat(s.replace(/\./g,'').replace(',','.').replace('+',''));return isNaN(x)?null:x;}
rs.sort(function(a,b){var x=v(a),y=v(b);if(x===y)return 0;if(x===null||x==='-')return 1;if(y===null||y==='-')return -1;
if(num)return (x-y)*d;return x.localeCompare(y,'de',{numeric:true})*d;});rs.forEach(function(r){tb.appendChild(r);});};});
</script></body></html>
"@
    $htmlFile = Join-Path $outDir "Preise_$stamp.html"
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
            function Set-SymField([string]$Blk, [string]$Name, [string]$Value, [string[]]$After) {
                $rx = [regex]('(\(property "' + [regex]::Escape($Name) + '" ")[^"]*(")')
                if ($rx.IsMatch($Blk)) { return $rx.Replace($Blk, { param($m) $m.Groups[1].Value + $Value + $m.Groups[2].Value }, 1) }
                foreach ($a in $After) {
                    $m = [regex]::Match($Blk, '(?s)\t\t\(property "' + [regex]::Escape($a) + '" .*?\r?\n\t\t\)\r?\n')
                    if ($m.Success) {
                        $new = ([regex]'^\t\t\(property "[^"]*" "[^"]*"').Replace($m.Value, { param($x) "`t`t(property `"" + $Name + "`" `"" + $Value + "`"" }, 1)
                        return $Blk.Insert($m.Index + $m.Length, $new)
                    }
                }
                return $Blk
            }
            $byKey = @{}
            foreach ($q in $parts) { $byKey[$q.Bibliothek + "|" + $q.Symbol] = $q }
            $priceName = "Price (EUR, $Menge pcs)"
            $mPriceName = "Price Mouser (EUR, $Menge pcs)"
            # vorhandenes Preisfeld (beliebige Staffel) -> Name mit der aktuellen Staffel und neuer Wert
            $rxPrice = [regex]'\(property "Price \(EUR, \d+ pcs\)" "[^"]*"'
            $rxStock = [regex]'(\(property "Stock \(LCSC\)" ")[^"]*(")'
            $rxPriceBlk = [regex]'(?s)\t\t\(property "Price \(EUR, \d+ pcs\)" .*?\r?\n\t\t\)\r?\n'
            $rxLcscBlk = [regex]'(?s)\t\t\(property "LCSC" .*?\r?\n\t\t\)\r?\n'
            $nSym = 0; $nFiles = 0
            # erst alle neuen Inhalte berechnen, dann gemeinsam schreiben: bricht der Lauf vorher ab
            # (z. B. Fenster geschlossen), bleibt die Bibliothek unverändert
            $pending = New-Object System.Collections.Generic.List[object]
            $lcChanges = New-Object System.Collections.Generic.List[object]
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
                    $orig = $blk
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
                    if ($q -and $useMouser) {
                        $lcscAnchor = @("Stock (LCSC)", $priceName, "LCSC")
                        # Mouser-Preisfeld einer frueheren Staffel umbenennen
                        $blk = ([regex]'\(property "Price Mouser \(EUR, \d+ pcs\)"').Replace($blk, ('(property "' + $mPriceName + '"'), 1)
                        if ($q.MouserStatus -eq "nicht bei Mouser") {
                            # nur vorhandene Felder aktualisieren, keine neuen anlegen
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
                    # Bauteilstatus (von Hand gesetzte Werte bleiben)
                    if ($q -and $q.LcNeu -and $q.LcQuelle -notlike "Benutzer*") {
                        $lcAnchor = @("Stock (Mouser)", "Stock (LCSC)", $mPriceName, $priceName, "Mouser", "LCSC")
                        if ($q.LcBib -ne $q.LcNeu -or -not $q.LcQuelle) {
                            $blk = Set-SymField $blk "Lifecycle" $q.LcNeu $lcAnchor
                            $blk = Set-SymField $blk "Lifecycle Source" ("{0} ({1})" -f $q.LcVon, $today) (@("Lifecycle") + $lcAnchor)
                            if ($q.LcBib -ne $q.LcNeu) { $lcChanges.Add($q) }
                        }
                    }
                    if ($blk -ne $orig) { $changed++ }
                    [void]$sb.Append($blk)
                }
                if ($changed) {
                    $pending.Add([pscustomobject]@{ File = $f; Text = $sb.ToString(); Bom = $bom; Changed = $changed })
                }
            }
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
            $stateFile = Join-Path $LibraryRoot ".misc\app-tauri\log\letzte_Abfrage.txt"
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
