// Library Desktop: Symbole löschen, wiederherstellen, umbenennen, kopieren/verschieben, neue Bibliothek,
// Bauteilstatus einzeln abfragen (LCSC und Mouser)
use crate::dates;
use crate::extra::{remove_prop, set_prop, top_symbols};
use crate::{aipart, env, lifecycle};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn sym_file(lib: &Path, library: &str) -> PathBuf {
    lib.join("symbols").join(format!("{}.kicad_sym", library))
}

fn read(file: &Path) -> Result<String, String> {
    fs::read_to_string(file).map_err(|e| format!("{}: {}", file.to_string_lossy(), e))
}

// über eine temporäre Datei schreiben und dann ersetzen (wie set_symbol_props)
pub(crate) fn write_atomic(file: &Path, text: &str) -> Result<(), String> {
    let tmp = file.with_extension("kicad_sym.ked-neu");
    fs::write(&tmp, text).map_err(|e| e.to_string())?;
    fs::rename(&tmp, file).map_err(|e| e.to_string())
}

fn check_name(name: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() || n.chars().any(|c| "\":/\\".contains(c)) {
        return Err("Ungültiger Name (keine \" : / \\ verwenden).".into());
    }
    Ok(n.to_string())
}

// Bereich eines Blocks samt Einrückung davor und Zeilenende danach
fn line_range(t: &str, s: usize, e: usize) -> (usize, usize) {
    let b = t.as_bytes();
    let mut a = s;
    while a > 0 && (b[a - 1] == b'\t' || b[a - 1] == b' ') {
        a -= 1;
    }
    let mut z = e + 1;
    if z < b.len() && b[z] == b'\r' {
        z += 1;
    }
    if z < b.len() && b[z] == b'\n' {
        z += 1;
    }
    (a, z)
}

// Block am Ende der Datei (vor der letzten schließenden Klammer) einfügen
pub(crate) fn append_block(t: &str, block: &str) -> Result<String, String> {
    let end = t.rfind(')').ok_or("Die Symbolbibliothek ist beschädigt (keine schließende Klammer).")?;
    let mut head = t[..end].to_string();
    while head.ends_with(|c: char| c.is_whitespace()) {
        head.pop();
    }
    Ok(format!("{}\n\t{}\n{}", head, block.trim(), &t[end..]))
}

// Kopf (symbol "ALT" …) und Untersymbole (symbol "ALT_0_1" …) umbenennen
fn rename_block(block: &str, old: &str, new: &str) -> String {
    let head_old = format!("(symbol \"{}\"", old);
    let Some(rest) = block.strip_prefix(&head_old) else { return block.to_string() };
    format!("(symbol \"{}\"{}", new, rest.replace(&format!("(symbol \"{}_", old), &format!("(symbol \"{}_", new)))
}

fn extends_of(block: &str) -> Option<String> {
    let i = block.find("(extends \"")?;
    let rest = &block[i + 10..];
    rest.find('"').map(|j| rest[..j].to_string())
}

#[derive(Serialize)]
pub struct Removed {
    pub library: String,
    pub symbol: String,
    pub block: String,
}

// Symbole löschen; liefert die entfernten Blöcke (das Programm legt sie in seinen Papierkorb)
pub fn delete_symbols(lib: &Path, items: &[(String, String)]) -> Result<Vec<Removed>, String> {
    let mut by_lib: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (l, s) in items {
        by_lib.entry(l.clone()).or_default().push(s.clone());
    }
    // abgeleitete Symbole (extends) dürfen ihre Basis nicht verlieren
    for (library, names) in &by_lib {
        let t = read(&sym_file(lib, library))?;
        for (n, s, e) in top_symbols(&t) {
            if names.contains(&n) {
                continue;
            }
            if let Some(base) = extends_of(&t[s..=e]) {
                if names.contains(&base) {
                    return Err(format!("„{}“ kann nicht gelöscht werden: Das Symbol „{}“ in {} ist davon abgeleitet. Bitte beide zusammen löschen.", base, n, library));
                }
            }
        }
    }
    let mut out = Vec::new();
    for (library, names) in by_lib {
        let file = sym_file(lib, &library);
        let t = read(&file)?;
        let mut res = String::with_capacity(t.len());
        let mut last = 0usize;
        for (n, s, e) in top_symbols(&t) {
            if !names.contains(&n) {
                continue;
            }
            let (a, z) = line_range(&t, s, e);
            res.push_str(&t[last..a]);
            last = z;
            out.push(Removed { library: library.clone(), symbol: n.clone(), block: t[s..=e].to_string() });
        }
        res.push_str(&t[last..]);
        if res != t {
            write_atomic(&file, &res)?;
        }
    }
    // Herkunft des Bauteilstatus in den Papierkorb mitgeben
    for r in &mut out {
        r.block = lifecycle::with_entry(&r.block, &lifecycle::get(&r.library, &r.symbol));
        lifecycle::put(&r.library, &r.symbol, Default::default())?;
    }
    Ok(out)
}

// gelöschtes Symbol zurückholen (Name darf in der Bibliothek nicht vergeben sein)
pub fn restore_symbol(lib: &Path, library: &str, block: &str) -> Result<String, String> {
    let file = sym_file(lib, library);
    if !file.is_file() {
        return Err(format!("Die Bibliothek {} gibt es nicht mehr.", library));
    }
    let t = read(&file)?;
    let name = top_symbols(&format!("(x\n{}\n)", block)).first().map(|x| x.0.clone()).ok_or("Ungültiger Symbolblock.")?;
    if top_symbols(&t).iter().any(|x| x.0 == name) {
        return Err(format!("In {} gibt es schon ein Symbol „{}“.", library, name));
    }
    if let Some(base) = extends_of(block) {
        if !top_symbols(&t).iter().any(|x| x.0 == base) {
            return Err(format!("Das Symbol ist von „{}“ abgeleitet, das in {} fehlt. Bitte zuerst dieses wiederherstellen.", base, library));
        }
    }
    let mut block = block.to_string();
    let status = lifecycle::take(&mut block);
    write_atomic(&file, &append_block(&t, &block)?)?;
    lifecycle::put(library, &name, status)?;
    Ok(name)
}

// Symbol umbenennen (abgeleitete Symbole derselben Datei werden mitgezogen)
pub fn rename_symbol(lib: &Path, library: &str, old: &str, new: &str) -> Result<(), String> {
    let new = check_name(new)?;
    if new == old {
        return Ok(());
    }
    let file = sym_file(lib, library);
    let t = read(&file)?;
    let syms = top_symbols(&t);
    if syms.iter().any(|x| x.0 == new) {
        return Err(format!("Das Symbol „{}“ gibt es in {} schon.", new, library));
    }
    let (_, s, e) = syms.iter().find(|x| x.0 == old).cloned().ok_or_else(|| format!("Symbol „{}“ nicht gefunden.", old))?;
    let mut res = String::with_capacity(t.len() + 64);
    res.push_str(&t[..s]);
    res.push_str(&rename_block(&t[s..=e], old, &new));
    res.push_str(&t[e + 1..]);
    let res = res.replace(&format!("(extends \"{}\")", old), &format!("(extends \"{}\")", new));
    write_atomic(&file, &res)?;
    lifecycle::rename(library, old, &new)
}

// Symbol als neues Bauteil kopieren (Vorlage aus beliebiger Bibliothek) oder verschieben (move = true).
// props werden im neuen Symbol gesetzt, remove entfernt (z. B. Preise und Lager der Vorlage).
pub fn copy_symbol(
    lib: &Path,
    from_library: &str,
    symbol: &str,
    to_library: &str,
    new_name: &str,
    props: &[(String, String)],
    remove: &[String],
    mv: bool,
) -> Result<(), String> {
    let new_name = check_name(new_name)?;
    let src_file = sym_file(lib, from_library);
    let dst_file = sym_file(lib, to_library);
    if !dst_file.is_file() {
        return Err(format!("Die Bibliothek {} gibt es nicht.", to_library));
    }
    let src = read(&src_file)?;
    let (_, s, e) = top_symbols(&src).into_iter().find(|x| x.0 == symbol).ok_or_else(|| format!("Symbol „{}“ nicht gefunden.", symbol))?;
    let orig = src[s..=e].to_string();
    if from_library != to_library {
        if let Some(base) = extends_of(&orig) {
            return Err(format!("„{}“ ist von „{}“ abgeleitet und kann deshalb nicht in eine andere Bibliothek kopiert oder verschoben werden. In KiCad lässt es sich im Symbol-Editor ableiten lösen (Rechtsklick → Flatten / Ableitung lösen).", symbol, base));
        }
        if mv && top_symbols(&src).iter().any(|(_, a, b)| extends_of(&src[*a..=*b]).as_deref() == Some(symbol)) {
            return Err(format!("Von „{}“ sind andere Symbole abgeleitet; es kann nicht verschoben werden.", symbol));
        }
    }
    let mut block = rename_block(&orig, symbol, &new_name);
    for k in remove {
        while remove_prop(&mut block, k) {}
    }
    if !mv {
        dates::forget(&mut block); // eine Kopie ist ein neues Bauteil
    }
    let (props, private) = lifecycle::split(props);
    for (k, v) in &props {
        set_prop(&mut block, k, v);
    }
    let status = lifecycle::copied(from_library, symbol, &private, remove);
    let done = || -> Result<(), String> {
        if mv {
            lifecycle::put(from_library, symbol, Default::default())?;
        }
        lifecycle::put(to_library, &new_name, status)
    };
    if from_library == to_library {
        let syms = top_symbols(&src);
        if mv {
            // Verschieben in dieselbe Bibliothek = Umbenennen und Felder setzen
            if new_name != symbol && syms.iter().any(|x| x.0 == new_name) {
                return Err(format!("Das Symbol „{}“ gibt es in {} schon.", new_name, to_library));
            }
            let res = format!("{}{}{}", &src[..s], block, &src[e + 1..]);
            write_atomic(&src_file, &res)?;
            return done();
        }
        if syms.iter().any(|x| x.0 == new_name) {
            return Err(format!("Das Symbol „{}“ gibt es in {} schon.", new_name, to_library));
        }
        // direkt hinter der Vorlage einfügen
        let res = format!("{}\n\t{}{}", &src[..=e], block, &src[e + 1..]);
        write_atomic(&src_file, &res)?;
        return done();
    }
    let dst = read(&dst_file)?;
    if top_symbols(&dst).iter().any(|x| x.0 == new_name) {
        return Err(format!("Das Symbol „{}“ gibt es in {} schon.", new_name, to_library));
    }
    write_atomic(&dst_file, &append_block(&dst, &block)?)?;
    if mv {
        let (a, z) = line_range(&src, s, e);
        let res = format!("{}{}", &src[..a], &src[z..]);
        write_atomic(&src_file, &res)?;
    }
    done()
}

const HEAD: &str = "(kicad_symbol_lib\n\t(version 20241209)\n\t(generator \"kicad_symbol_editor\")\n\t(generator_version \"9.0\")";

// Kopf einer Symboldatei: alles vor dem ersten Symbol, bei einer leeren Bibliothek alles vor der schließenden Klammer
pub(crate) fn file_head(t: &str) -> Option<String> {
    let t = t.trim_start_matches('\u{feff}');
    if !t.starts_with("(kicad_symbol_lib") {
        return None;
    }
    let end = top_symbols(t).first().map(|x| x.1).or_else(|| aipart::list_end(t, 0))?;
    Some(t[..end].trim_end().to_string())
}

// Kopf für eine neue Bibliothek: Version und Generator wie in den vorhandenen
pub(crate) fn new_head(lib: &Path) -> String {
    let text = |n: String| fs::read_to_string(sym_file(lib, &n)).ok().map(|t| aipart::lf(&t));
    aipart::libraries(lib).into_iter().filter_map(text).find_map(|t| file_head(&t)).unwrap_or_else(|| HEAD.to_string())
}

// Bis 0.3.6 bekam eine neue Bibliothek eine schließende Klammer zu viel, wenn die vorhandenen leer waren. Danach eingefügte
// Symbole stehen dadurch außerhalb der Bibliothek. Liefert den berichtigten Text; None: nichts zu berichtigen
fn repaired(t: &str) -> Option<String> {
    let head = file_head(t)?;
    let t = t.trim_start_matches('\u{feff}');
    let end = aipart::list_end(t, 0)?;
    let mut rest = t[end + 1..].trim_start_matches(|c: char| c.is_whitespace() || c == ')');
    if rest.is_empty() && t[end + 1..].trim().is_empty() {
        return None;
    }
    let mut blocks: Vec<&str> = top_symbols(t).into_iter().filter(|x| x.2 < end).map(|x| &t[x.1..=x.2]).collect();
    while !rest.is_empty() {
        if !rest.starts_with("(symbol \"") {
            return None;
        }
        let z = aipart::list_end(rest, 0)?;
        blocks.push(&rest[..=z]);
        rest = rest[z + 1..].trim_start_matches(|c: char| c.is_whitespace() || c == ')');
    }
    let blocks: String = blocks.iter().map(|b| format!("\t{}\n", b)).collect();
    Some(format!("{}\n{})\n", head, blocks))
}

pub fn repair(lib: &Path, backup_dir: &Path) -> Vec<String> {
    let mut errors = Vec::new();
    for name in aipart::libraries(lib) {
        let file = sym_file(lib, &name);
        let Some(new) = fs::read_to_string(&file).ok().and_then(|t| repaired(&t)) else { continue };
        if let Err(e) = aipart::copy_backup(&file, backup_dir, 100).and_then(|_| write_atomic(&file, &new)) {
            errors.push(format!("{}: {}", name, e));
        }
    }
    errors
}

// neue, leere Symbolbibliothek (dazu ein leerer Footprint-Ordner); Kopf wie die vorhandenen Bibliotheken
pub fn create_library(lib: &Path, name: &str) -> Result<String, String> {
    let name = check_name(name)?;
    if name.contains(' ') {
        return Err("Bitte keine Leerzeichen im Bibliotheksnamen verwenden.".into());
    }
    let dir = lib.join("symbols");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = sym_file(lib, &name);
    if file.exists() {
        return Err(format!("Die Bibliothek {} gibt es schon.", name));
    }
    fs::write(&file, format!("{}\n)\n", new_head(lib))).map_err(|e| e.to_string())?;
    let _ = fs::create_dir_all(lib.join("footprints").join(format!("{}.pretty", name)));
    Ok(file.to_string_lossy().to_string())
}

// Mouser erlaubt höchstens 30 Abfragen pro Minute: warten, bis in den letzten 61 s weniger als 28 liefen, und diese
// Abfrage eintragen. Die Datei teilen sich die Einzelabfragen mit Check_Prices.ps1 (Wait-MouserSlot).
// Abbrechen (cancel_part_status) erhöht CANCELS; wartet eine Abfrage hier, hört sie damit auf (Ergebnis false).
// start: Stand von CANCELS beim Beginn der Abfrage, None = nicht abbrechbar
static CANCELS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn cancel_part_status() {
    CANCELS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}

fn mouser_slot(start: Option<u64>) -> bool {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let f = env::app_data_dir().join("mouser_calls.txt");
    loop {
        if start.is_some_and(|s| CANCELS.load(std::sync::atomic::Ordering::SeqCst) != s) {
            return false;
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
        let mut calls: Vec<i64> = fs::read_to_string(&f)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.trim().parse().ok())
            .filter(|t| *t > now - 61_000 && *t <= now)
            .collect();
        calls.sort_unstable();
        if calls.len() < 28 {
            calls.push(now);
            let text: String = calls.iter().map(|t| format!("{}\r\n", t)).collect();
            if fs::write(&f, text).is_err() {
                std::thread::sleep(std::time::Duration::from_millis(2100));
            }
            return true;
        }
        let wait = (calls[calls.len() - 28] + 61_000 - now).max(50) as u64;
        std::thread::sleep(std::time::Duration::from_millis(wait.min(200)));
    }
}

// Statustexte der Händler -> Bauteilstatus und Herstellervergleich; steht genauso in Check_Prices.ps1. Ersetzt #LIFECYCLE# in den Skripten unten.
const LIFECYCLE_PS: &str = r#"function ConvertTo-Lifecycle([string]$s) {
    # Mouser antwortet je nach Konto auf Deutsch ("End-of-Life-Produkt", "abgekuendigt" mit Umlaut) oder Englisch
    $t = ($s -replace '[\s_-]+', ' ').Trim().ToLowerInvariant()
    if (-not $t) { return "" }
    if ($t -match 'obsolet|end of life|^eol|last time buy|discontinu|abgek.{1,2}ndigt|eingestellt|veraltet|auslauf|lebensende|ende der lebensdauer') { return "EOL" }
    if ($t -match 'not recommended|nrnd|nicht (mehr )?empfohlen|nicht (mehr )?f.{1,2}r neu') { return "NRND" }
    if ($t -match 'new product|new at mouser|neues produkt|neu bei|active|production|aktiv') { return "Mass Production" }
    return ""   # unbekannter Text: kein Urteil
}
# Status eines Mouser-Treffers; leer heißt bei Mouser: keine Einschränkung gemeldet
function Get-MouserLifecycle($pt) {
    if ([string]$pt.IsDiscontinued -eq "true") { return "EOL" }
    if (-not ([string]$pt.LifecycleStatus).Trim()) { return "Mass Production" }
    return ConvertTo-Lifecycle ([string]$pt.LifecycleStatus)
}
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
"#;

pub(crate) const NOT_AT_MOUSER: &str = "nicht bei Mouser gefunden"; // Fehlertext aus dem Skript unten

// Bauteilstatus einzeln abfragen: LCSC über die LCSC-Nummer, Mouser über die Herstellernummer (mit API-Key). Findet Mouser
// die Herstellernummer nicht, wird über die eingetragene Mouser-Nummer (mouser) gesucht.
// Rückgabe JSON: { lcsc: {status, raw, stock, model, error}, mouser: {..., breaks: [{qty, price, currency}]} }
pub fn query_part_status(lcsc: &str, mpn: &str, manufacturer: &str, mouser: &str) -> Result<String, String> {
    let start = CANCELS.load(std::sync::atomic::Ordering::SeqCst);
    let key = env::get_secret("MouserApiKey").unwrap_or_default();
    let script = r#"
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
[Console]::OutputEncoding = [Text.Encoding]::UTF8
#LIFECYCLE#
$out = [ordered]@{ lcsc = $null; mouser = $null }
if ($env:KED_LCSC) {
    $r = [ordered]@{ status = ""; raw = ""; stock = -1; model = ""; maker = ""; error = "" }
    try {
        $url = 'https://wmsc.lcsc.com/ftps/wm/product/detail?productCode=' + $env:KED_LCSC
        $res = (Invoke-RestMethod -Uri $url -UserAgent 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)' -TimeoutSec 30 -Headers @{ Cookie = 'currencyCode=EUR' }).result
        if (-not $res) { throw ('LCSC kennt die Nummer ' + $env:KED_LCSC + ' nicht.') }
        $r.stock = [int64]$res.stockNumber; $r.model = [string]$res.productModel; $r.maker = [string]$res.brandNameEn
        $st = "Mass Production"; $raw = @()
        foreach ($pr in @($res.PSObject.Properties)) {
            if ($pr.Name -notmatch 'discontinu|lifecycle|eol|nrnd|productStatus') { continue }
            $v = $pr.Value
            if ($null -eq $v -or [string]$v -eq '') { continue }
            $raw += ($pr.Name + '=' + [string]$v)
            if ($v -is [bool]) { if ($v -and $pr.Name -match 'discontinu|eol') { $st = "EOL" } elseif ($v -and $pr.Name -match 'nrnd') { $st = "NRND" }; continue }
            if ($pr.Name -match 'discontinu|eol' -and [string]$v -match '^(true|1)$') { $st = "EOL"; continue }
            $lc = ConvertTo-Lifecycle ([string]$v)
            if ($lc -and $lc -ne "Mass Production") { $st = $lc }
        }
        $r.status = $st; $r.raw = ($raw -join ', ')
    } catch { $r.error = $_.Exception.Message }
    $out.lcsc = $r
}
if (($env:KED_MPN -or $env:KED_MNR) -and $env:KED_KEY) {
    $r = [ordered]@{ status = ""; raw = ""; stock = -1; model = ""; maker = ""; number = ""; error = ""; breaks = @() }
    try {
        function Search-Mouser([string]$Nr) {
            $body = @{ SearchByPartRequest = @{ mouserPartNumber = $Nr; partSearchOptions = "Exact" } } | ConvertTo-Json -Depth 4
            $url = "https://api.mouser.com/api/v1/search/partnumber?apiKey=" + [Uri]::EscapeDataString($env:KED_KEY)
            $res = Invoke-RestMethod -Method Post -Uri $url -Body ([Text.Encoding]::UTF8.GetBytes($body)) -ContentType "application/json; charset=utf-8" -Headers @{ Accept = "application/json" } -TimeoutSec 40
            if ($res.Errors -and @($res.Errors).Count -gt 0) { throw ("Mouser: " + ((@($res.Errors) | ForEach-Object { $_.Message }) -join '; ')) }
            return @($res.SearchResults.Parts | Where-Object { $_ })
        }
        $norm = { param($s) ([string]$s -replace '[\s-]', '').ToUpperInvariant() }
        $cands = @()
        if ($env:KED_MPN) {
            # Bindestriche dürfen abweichen (EEHZC1V271P / EEH-ZC1V271P), wenn der Hersteller passt
            $cands = @(Search-Mouser $env:KED_MPN | Where-Object { (& $norm $_.ManufacturerPartNumber) -eq (& $norm $env:KED_MPN) } |
                Where-Object { ([string]$_.ManufacturerPartNumber -replace '\s', '') -eq ($env:KED_MPN -replace '\s', '') -or (Test-Maker $_ $env:KED_MAN) })
        } else {
            $cands = @(Search-Mouser $env:KED_MNR | Where-Object { (& $norm $_.MouserPartNumber) -eq (& $norm $env:KED_MNR) })
        }
        if (-not $cands.Count) { throw "nicht bei Mouser gefunden" }
        $best = $cands[0]
        # gleicher Hersteller zuerst, sonst der Eintrag mit der gespeicherten Mouser-Nummer
        $own = @($cands | Where-Object { $env:KED_OWN -and (& $norm $_.MouserPartNumber) -eq (& $norm $env:KED_OWN) })
        if ($own.Count) { $best = $own[0] }
        if (-not (Test-Maker $best $env:KED_MAN)) { foreach ($c in $cands) { if (Test-Maker $c $env:KED_MAN) { $best = $c; break } } }
        $s = [string]$best.AvailabilityInStock
        $d = ($s -replace '[^\d]', ''); $r.stock = if ($d) { [int64]$d } else { 0 }
        $r.model = [string]$best.ManufacturerPartNumber; $r.maker = [string]$best.Manufacturer; $r.number = [string]$best.MouserPartNumber
        $r.raw = (@([string]$best.LifecycleStatus, $(if ([string]$best.IsDiscontinued -eq 'true') { 'discontinued' })) | Where-Object { $_ }) -join ', '
        $r.breaks = @(@($best.PriceBreaks) | Where-Object { $_ } | ForEach-Object { [ordered]@{ qty = [int]$_.Quantity; price = [string]$_.Price; currency = [string]$_.Currency } })
        # der kritischste Status aller Einträge dieses Herstellers (Mouser führt manche Teile mehrfach)
        $rank = @{ "" = -1; "Mass Production" = 0; "NRND" = 1; "EOL" = 2 }
        foreach ($c in @($cands | Where-Object { [string]$_.Manufacturer -eq [string]$best.Manufacturer })) {
            $lc = Get-MouserLifecycle $c
            if ($rank[$lc] -gt $rank[$r.status]) { $r.status = $lc }
        }
    } catch { $r.error = ([string]$_.Exception.Message).Replace($env:KED_KEY, '***') }
    $out.mouser = $r
}
[Console]::Out.Write(($out | ConvertTo-Json -Depth 4 -Compress))
"#;
    let lc = lcsc.trim().to_uppercase();
    if !lc.is_empty() && !(lc.starts_with('C') && lc.len() > 1 && lc[1..].chars().all(|c| c.is_ascii_digit())) {
        return Err("Die LCSC-Nummer hat die Form C12345.".into());
    }
    let mouser = if mouser.trim().eq_ignore_ascii_case("N/A") { String::new() } else { mouser.trim().to_string() };
    if lc.is_empty() && mpn.trim().is_empty() && mouser.is_empty() {
        return Err("Für die Abfrage braucht das Bauteil eine LCSC-, Mouser- oder Herstellernummer (MPN).".into());
    }
    let script = script.replace("#LIFECYCLE#", LIFECYCLE_PS);
    let run = |lc: &str, mpn: &str, mnr: &str| -> Result<String, String> {
        if !(mpn.is_empty() && mnr.is_empty()) && !key.is_empty() && !mouser_slot(Some(start)) {
            return Err("Abfrage abgebrochen".into());
        }
        env::run_ps_capture(
            &script,
            &[
                ("KED_LCSC", lc.to_string()),
                ("KED_MPN", mpn.to_string()),
                ("KED_MNR", mnr.to_string()),
                ("KED_OWN", mouser.clone()),
                ("KED_MAN", manufacturer.trim().to_string()),
                ("KED_KEY", key.clone()),
            ],
        )
    };
    let mpn = mpn.trim();
    let first = run(&lc, mpn, if mpn.is_empty() { &mouser } else { "" })?;
    if mpn.is_empty() || mouser.is_empty() || key.is_empty() {
        return Ok(first);
    }
    // Herstellernummer unbekannt bei Mouser: zweite Suche über die eingetragene Mouser-Nummer
    let mut j: serde_json::Value = serde_json::from_str(&first).map_err(|e| e.to_string())?;
    if j["mouser"]["error"].as_str() != Some(NOT_AT_MOUSER) {
        return Ok(first);
    }
    let second: serde_json::Value = serde_json::from_str(&run("", "", &mouser)?).map_err(|e| e.to_string())?;
    j["mouser"] = second["mouser"].clone();
    Ok(j.to_string())
}

// Mouser-Nummer (oder Herstellernummer) bei Mouser nachschlagen, für den Mouser-Knopf im Editor.
// Rückgabe JSON: { number, maker, model, description, datasheet, status, raw, stock }
pub fn mouser_lookup(number: &str) -> Result<String, String> {
    let key = env::get_secret("MouserApiKey").unwrap_or_default();
    if key.trim().is_empty() {
        return Err("Kein Mouser-API-Key hinterlegt (Werkzeuge → Preise & Lager prüfen → API-Key …).".into());
    }
    let nr = number.trim();
    if nr.is_empty() {
        return Err("Bitte zuerst eine Mouser-Nummer eintragen.".into());
    }
    let script = r#"
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
[Console]::OutputEncoding = [Text.Encoding]::UTF8
#LIFECYCLE#
try {
    $body = @{ SearchByPartRequest = @{ mouserPartNumber = $env:KED_NR; partSearchOptions = "Exact" } } | ConvertTo-Json -Depth 4
    $url = "https://api.mouser.com/api/v1/search/partnumber?apiKey=" + [Uri]::EscapeDataString($env:KED_KEY)
    $res = Invoke-RestMethod -Method Post -Uri $url -Body ([Text.Encoding]::UTF8.GetBytes($body)) -ContentType "application/json; charset=utf-8" -Headers @{ Accept = "application/json" } -TimeoutSec 40
    if ($res.Errors -and @($res.Errors).Count -gt 0) { throw ("Mouser: " + ((@($res.Errors) | ForEach-Object { $_.Message }) -join '; ')) }
    $norm = { param($s) ([string]$s -replace '[\s-]', '').ToUpperInvariant() }
    $parts = @($res.SearchResults.Parts)
    if (-not $parts.Count) { throw ("Mouser kennt die Nummer " + $env:KED_NR + " nicht.") }
    $best = @($parts | Where-Object { (& $norm $_.MouserPartNumber) -eq (& $norm $env:KED_NR) })[0]
    if (-not $best) { $best = @($parts | Where-Object { (& $norm $_.ManufacturerPartNumber) -eq (& $norm $env:KED_NR) })[0] }
    if (-not $best) { $best = $parts[0] }
    $s = [string]$best.AvailabilityInStock
    $d = ($s -replace '[^\d]', '')
    $st = Get-MouserLifecycle $best
    $out = [ordered]@{
        number = [string]$best.MouserPartNumber; maker = [string]$best.Manufacturer; model = [string]$best.ManufacturerPartNumber
        description = [string]$best.Description; datasheet = [string]$best.DataSheetUrl; status = $st
        raw = (@([string]$best.LifecycleStatus, $(if ([string]$best.IsDiscontinued -eq 'true') { 'discontinued' })) | Where-Object { $_ }) -join ', '
        stock = $(if ($d) { [int64]$d } else { 0 })
    }
    [Console]::Out.Write(($out | ConvertTo-Json -Compress))
} catch { [Console]::Error.Write(([string]$_.Exception.Message).Replace($env:KED_KEY, '***')); exit 1 }
"#;
    mouser_slot(None);
    env::run_ps_capture(&script.replace("#LIFECYCLE#", LIFECYCLE_PS), &[("KED_NR", nr.to_string()), ("KED_KEY", key)])
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYM: &str = "(symbol \"R\"\n\t\t(property \"Value\" \"R)\"\n\t\t\t(at 0 0 0)\n\t\t)\n\t)";

    fn lib(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("ked_libedit_{}_{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&p);
        p
    }

    fn names(p: &Path, l: &str) -> Vec<String> {
        crate::library::parse_symbols(&read(&sym_file(p, l)).unwrap(), l).into_iter().map(|x| x.symbol).collect()
    }

    #[test]
    fn libraries_created_beside_empty_ones_take_symbols() {
        let p = lib("leer");
        for l in ["Diode", "Kondensator", "Widerstand"] {
            create_library(&p, l).unwrap();
            assert_eq!(read(&sym_file(&p, l)).unwrap(), format!("{}\n)\n", HEAD));
        }
        restore_symbol(&p, "Widerstand", SYM).unwrap();
        assert_eq!(names(&p, "Widerstand"), ["R"]);
        create_library(&p, "Zuletzt").unwrap();
        assert_eq!(read(&sym_file(&p, "Zuletzt")).unwrap(), format!("{}\n)\n", HEAD));
        let _ = fs::remove_dir_all(p);
    }

    #[test]
    fn surplus_bracket_is_repaired() {
        let p = lib("klammer");
        create_library(&p, "Gut").unwrap();
        let good = read(&sym_file(&p, "Gut")).unwrap();
        fs::write(sym_file(&p, "Leer"), format!("{})\n", good)).unwrap();
        fs::write(sym_file(&p, "Voll"), format!("{}\n\t{}\n)\n", good.trim_end(), SYM)).unwrap();
        assert!(names(&p, "Voll").is_empty());
        assert!(repair(&p, &p.join("sicherung")).is_empty());
        assert_eq!(read(&sym_file(&p, "Leer")).unwrap(), good);
        assert_eq!(names(&p, "Voll"), ["R"]);
        assert_eq!(read(&sym_file(&p, "Gut")).unwrap(), good);
        assert_eq!(fs::read_dir(p.join("sicherung")).unwrap().count(), 2);
        let _ = fs::remove_dir_all(p);
    }
}
