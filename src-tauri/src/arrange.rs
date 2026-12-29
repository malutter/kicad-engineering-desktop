// Ordnung in den Symbolen der Library, bei jedem Einlesen hergestellt (und damit nach jeder Änderung durch das Programm):
//   - Merkmale in fester Reihenfolge, gleichartige Felder der Quellen untereinander, Preise und Lager ganz unten
//   - sichtbare Felder haben „do_not_autoplace“: sonst ordnet KiCad sie in der Symbolauswahl und beim Platzieren neben dem
//     Symbol an (Einstellung „Felder automatisch platzieren“, ab Werk an), und es sieht anders aus als in der Vorschau
//   - Preisfelder heißen „Price LCSC (EUR, <N> pcs)“ bzw. „Price LCSC 2 (EUR, <N> pcs)“ (bis 0.3.8 ohne „LCSC“)
//   - Bauteile mit 2. oder 3. Quelle: „Datasheet URL“, „Datasheet URL 2“ und „Datasheet URL 3“ enthalten die Links ins Netz
//   - Bauteile mit 2. oder 3. Quelle: „Datasheet“ zeigt auf den Ordner datasheets\<Bibliothek>\<Symbol> mit den Datenblättern
//     aller Quellen, damit KiCad mit „Datenblatt anzeigen“ diesen Ordner öffnet. Es ist das einzige Feld mit einem Pfad:
//     „Datasheet 1“, „Datasheet 2“ und „Datasheet 3“ stehen nicht im Symbol (bis 0.3.9 schon). Welche Datei zu welcher Quelle
//     gehört, steht in datasheets\sources.json. Die Dateien im Ordner sind Kopien, die Originale bleiben liegen, weil sich
//     mehrere Bauteile eines teilen können.
// library::scan liefert unter „Datasheet“, „Datasheet 2“ und „Datasheet 3“ weiterhin die einzelnen Datenblätter (resolve).
// Schreibt das Programm eines dieser Felder in das Symbol, übernimmt run den Wert und entfernt das Feld wieder.
use crate::extra::{remove_prop, set_prop, top_symbols};
use crate::{ai, aipart, dates, libedit};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const MAIN_SHEET: &str = "Datasheet 1"; // nur bis 0.3.9 im Symbol
const SHEET_URL: &str = "Datasheet URL";
const SHEETS: &str = "${KICAD_LIBRARY}/datasheets/";

type Props = HashMap<String, String>;
type Folder = (String, String); // Bibliothek, Ordner des Symbols
type Origins = BTreeMap<String, BTreeMap<String, String>>; // „<Bibliothek>/<Ordner>“ -> Quelle -> Datei oder Webadresse

// ================================================================== Reihenfolge der Merkmale
// (Gruppe, Quelle); innerhalb gleicher Werte bleibt die bisherige Reihenfolge
fn rank(field: &str) -> (u32, u32) {
    const HEAD: [&str; 5] = ["Reference", "Value", "Footprint", "Datasheet", "Description"];
    const SOURCE: [&str; 6] = ["Datasheet", "Manufacturer", "MPN", "LCSC", "Mouser", "Lifecycle"];
    if let Some(i) = HEAD.iter().position(|x| *x == field) {
        return (i as u32, 1);
    }
    if let Some(n) = field.strip_prefix(SHEET_URL) {
        return (5, n.trim().parse().unwrap_or(1));
    }
    let words: Vec<&str> = field.split(' ').collect();
    let number = |i: usize| words.get(i).and_then(|w| w.parse::<u32>().ok());
    if field.starts_with("ki_") {
        return (60, 1);
    }
    if dates::is_date(field) {
        return (35, if field == dates::CREATED { 1 } else { 2 });
    }
    if words[0] == "Price" {
        return (if words.get(1) == Some(&"Mouser") { 41 } else { 40 }, number(2).unwrap_or(1));
    }
    if words[0] == "Stock" {
        return (if field.ends_with("(Mouser)") { 51 } else { 50 }, number(1).unwrap_or(1));
    }
    match SOURCE.iter().position(|x| *x == words[0]) {
        Some(i) if words.len() == 1 || (words.len() == 2 && number(1).is_some()) => (10 + i as u32, number(1).unwrap_or(1)),
        _ => (30, 1),
    }
}

// LCSC-Preisfelder bis 0.3.8: „Price (EUR, …“ -> „Price LCSC (EUR, …“, „Price 2 (EUR, …“ -> „Price LCSC 2 (EUR, …“
pub fn new_price_name(field: &str) -> Option<String> {
    let rest = field.strip_prefix("Price ")?;
    let tier = rest.strip_prefix("2 ").or_else(|| rest.strip_prefix("3 ")).unwrap_or(rest);
    tier.starts_with("(EUR, ").then(|| format!("Price LCSC {}", rest))
}

fn rename_prices(block: &mut String) {
    let names: Vec<String> = aipart::children(block).into_iter().filter(|(h, _)| *h == "property").map(|(_, x)| name_of(x)).collect();
    for old in &names {
        let Some(new) = new_price_name(old) else { continue };
        if names.contains(&new) {
            while remove_prop(block, old) {}
        } else {
            *block = block.replacen(&format!("(property \"{}\" ", old), &format!("(property \"{}\" ", new), 1);
        }
    }
}

// sichtbare Felder an ihrer Position festhalten; Versorgungssymbole bleiben, wie sie sind
fn fix_positions(block: &mut String) {
    let top = aipart::children(block);
    if top.iter().any(|(h, _)| *h == "power") {
        return;
    }
    let mut out = String::with_capacity(block.len() + 128);
    let mut last = 0;
    let at = |x: &str| x.as_ptr() as usize - block.as_ptr() as usize;
    for (_, p) in top.iter().filter(|(h, _)| *h == "property") {
        let parts = aipart::children(p);
        let hidden = parts.iter().any(|(h, x)| match *h {
            "hide" => !x.contains("no"),
            "effects" => aipart::children(x).iter().any(|(h, y)| *h == "hide" && !y.contains("no")) || x.trim_end_matches(')').trim_end().ends_with(" hide"),
            _ => false,
        });
        if hidden || name_of(p).starts_with("ki_") {
            continue;
        }
        const FIXED: &str = "(do_not_autoplace yes)";
        if let Some((_, x)) = parts.iter().find(|(h, _)| *h == "do_not_autoplace") {
            out.push_str(&block[last..at(x)]);
            out.push_str(FIXED);
            last = at(x) + x.len();
        } else if let Some((_, x)) = parts.iter().find(|(h, _)| *h == "at") {
            let end = at(x) + x.len();
            out.push_str(&block[last..end]);
            out.push_str(if block.contains("\r\n") { "\r\n\t\t\t" } else { "\n\t\t\t" });
            out.push_str(FIXED);
            last = end;
        }
    }
    out.push_str(&block[last..]);
    *block = out;
}

// Felder eines Symbolblocks ordnen; alles andere bleibt Zeichen für Zeichen gleich
pub fn sort_fields(block: &str) -> String {
    let fields: Vec<&str> = aipart::children(block).into_iter().filter(|(h, _)| *h == "property").map(|(_, x)| x).collect();
    let mut sorted: Vec<(&str, (u32, u32))> = fields.iter().map(|x| (*x, rank(&name_of(x)))).collect();
    sorted.sort_by_key(|x| x.1);
    let mut out = String::with_capacity(block.len());
    let mut last = 0;
    for (old, (new, _)) in fields.iter().zip(&sorted) {
        let at = old.as_ptr() as usize - block.as_ptr() as usize;
        out.push_str(&block[last..at]);
        out.push_str(new);
        last = at + old.len();
    }
    out.push_str(&block[last..]);
    out
}

// Feldname; „(property private "Name" …)“ kennzeichnet in KiCad private Felder
fn name_of(prop: &str) -> String {
    let n = aipart::arg(prop);
    if n == "private" && prop.starts_with("(property private") {
        return aipart::arg(&prop.replacen(" private", "", 1));
    }
    n
}

// ================================================================== Ordner mit den Datenblättern aller Quellen
// „%“ und „$“ löst KiCad unter Windows als Umgebungsvariable auf, sie dürfen im Pfad nicht vorkommen
fn folder_name(symbol: &str) -> String {
    let t: String = symbol.replace('%', "pct").chars().map(|c| if "\\/:*?\"<>|${}".contains(c) || c.is_control() { '_' } else { c }).collect();
    t.trim().trim_end_matches(['.', ' ']).to_string()
}

fn file_part(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_alphanumeric() || "-_.+".contains(c) { c } else { '-' }).collect();
    t.trim_matches('-').to_string()
}

fn folder_value(library: &str, symbol: &str) -> String {
    format!("{}{}/{}", SHEETS, library, folder_name(symbol))
}

// (Bibliothek, Ordner), wenn der Wert auf einen Ordner mit Datenblättern zeigt
fn folder_of(value: &str) -> Option<(String, String)> {
    let v = value.trim().replace('\\', "/");
    let (l, d) = v.strip_prefix(SHEETS)?.trim_end_matches('/').split_once('/')?;
    (!d.is_empty() && !d.contains('/') && !d.to_lowercase().ends_with(".pdf")).then(|| (l.to_string(), d.to_string()))
}

fn text(p: &Props, k: &str) -> String {
    p.get(k).map(|v| v.trim()).filter(|v| *v != "~").unwrap_or("").to_string()
}

// ------------------------------------------------------------------ welche Datei gehört zu welcher Quelle
fn origins_file(lib: &Path) -> PathBuf {
    lib.join("datasheets").join("sources.json")
}

fn origins(lib: &Path) -> Origins {
    fs::read_to_string(origins_file(lib)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn key(f: &Folder) -> String {
    format!("{}/{}", f.0, f.1)
}

// Datenblatt der Quelle n, wie es der Nutzer oder das Programm gewählt hat; leer: keines, es kommt aus dem Netz
fn sheet_value(lib: &Path, o: &Origins, own: &Folder, p: &Props, n: u8) -> String {
    let d = text(p, "Datasheet");
    let now = folder_of(&d);
    if n == 1 && now.is_none() && !d.is_empty() {
        return d;
    }
    let k = format!("Datasheet {}", n);
    if p.contains_key(&k) {
        return text(p, &k);
    }
    if n == 1 && now.is_none() {
        return String::new();
    }
    let f = now.unwrap_or_else(|| own.clone());
    if let Some(m) = o.get(&key(&f)) {
        return m.get(&n.to_string()).cloned().unwrap_or_default();
    }
    // ohne Eintrag (z. B. Symbole von einem anderen PC): Original zur Kopie im Ordner
    let sheets = lib.join("datasheets").join(&f.0);
    let mark = format!("{}_", n);
    fs::read_dir(sheets.join(&f.1))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_string_lossy().strip_prefix(&mark).map(String::from))
        .find(|x| x.to_lowercase().ends_with(".pdf") && sheets.join(x).is_file())
        .map(|x| format!("{}{}/{}", SHEETS, f.0, x))
        .unwrap_or_default()
}

fn resolve_with(lib: &Path, o: &Origins, library: &str, symbol: &str, p: &mut Props) {
    let several = several(p);
    if !several && folder_of(&text(p, "Datasheet")).is_none() {
        return;
    }
    let own = (library.to_string(), folder_name(symbol));
    let values: Vec<String> = (1..=3).map(|n| sheet_value(lib, o, &own, p, n)).collect();
    p.insert("Datasheet".into(), values[0].clone());
    p.remove(MAIN_SHEET);
    for n in 2..=3u8 {
        let k = format!("Datasheet {}", n);
        if aipart::source_used(p, n) && !values[n as usize - 1].is_empty() {
            p.insert(k, values[n as usize - 1].clone());
        } else {
            p.remove(&k);
        }
    }
}

// Felder so, wie sie das Programm verwendet: „Datasheet“ ist das Datenblatt der Hauptquelle, „Datasheet 2“ das der zweiten
pub fn resolve(lib: &Path, parts: &mut [crate::library::Part]) {
    let o = origins(lib);
    for p in parts {
        resolve_with(lib, &o, &p.library, &p.symbol, &mut p.props);
    }
}

// Datenblatt der Hauptquelle zu einem Symbolblock der Library
pub fn main_sheet(lib: &Path, library: &str, symbol: &str, block: &str) -> String {
    sheet_value(lib, &origins(lib), &(library.to_string(), folder_name(symbol)), &block_props(block), 1)
}

// Symbolblock mit den Feldnamen, Positionen und der Reihenfolge, die beim Einlesen entstehen
pub fn tidy_block(block: &str) -> String {
    let mut b = aipart::lf(block);
    rename_prices(&mut b);
    fix_positions(&mut b);
    sort_fields(&b)
}

// Zum Vergleichen: bei mehreren Quellen ohne die Datenblatt-Felder, die das Programm beim Einlesen selbst umstellt
pub fn same_symbol(a: &str, b: &str) -> bool {
    let plain = |x: &str| {
        let mut b = tidy_block(x);
        dates::forget(&mut b); // die Zeiten trägt das Programm erst beim Einlesen ein
        if several(&block_props(&b)) {
            set_prop(&mut b, "Datasheet", "");
            for k in [MAIN_SHEET, "Datasheet 2", "Datasheet 3", SHEET_URL, "Datasheet URL 2", "Datasheet URL 3"] {
                while remove_prop(&mut b, k) {}
            }
        }
        b
    };
    plain(a) == plain(b)
}

// Nach dem Austausch eines Symbols: ohne weitere Quelle wird sein Ordner nicht mehr gebraucht
pub fn drop_unused_folder(lib: &Path, library: &str, symbol: &str, before: &str, after: &str) {
    let own = (library.to_string(), folder_name(symbol));
    if folder_of(&text(&block_props(before), "Datasheet")).as_ref() == Some(&own) && !several(&block_props(after)) {
        clean(&lib.join("datasheets").join(&own.0).join(&own.1), &[]);
    }
}

fn several(p: &Props) -> bool {
    (2..=3).any(|n| aipart::source_used(p, n))
}

fn is_web(v: &str) -> bool {
    v.starts_with("https://") || v.starts_with("http://")
}

// „Datasheet URL“, „Datasheet URL 2“ und „Datasheet URL 3“ bei mehreren Quellen ergänzen: Webadresse der Quelle, sonst das
// Datenblatt der LCSC-Nummer. Mit der Quelle verschwindet der Link, vorhandene Links bleiben.
fn link_urls(block: &mut String, values: &[String]) {
    let p = block_props(block);
    let several = several(&p);
    for n in 1..=3usize {
        let sfx = if n == 1 { String::new() } else { format!(" {}", n) };
        let k = format!("{}{}", SHEET_URL, sfx);
        if n > 1 && !aipart::source_used(&p, n as u8) {
            while remove_prop(block, &k) {}
        } else if several && text(&p, &k).is_empty() {
            let v = &values[n - 1];
            let u = if is_web(v) { Some(v.clone()) } else { aipart::valid_lcsc(&text(&p, &format!("LCSC{}", sfx))).map(|c| format!("https://www.lcsc.com/datasheet/{}.pdf", c)) };
            if let Some(u) = u {
                put_hidden(block, &k, &u);
            }
        }
    }
}

struct Source {
    n: u8,
    value: String,
    name: String,
    urls: Vec<String>,
}

fn sources(p: &Props, values: &[String]) -> Vec<Source> {
    let mut out = Vec::new();
    for n in 1..=3u8 {
        if n > 1 && !aipart::source_used(p, n) {
            continue;
        }
        let g = |k: &str| if n == 1 { text(p, k) } else { text(p, &format!("{} {}", k, n)) };
        let value = values[n as usize - 1].clone();
        let lcsc = aipart::valid_lcsc(&g("LCSC"));
        let mut urls = vec![value.clone()];
        urls.push(g(SHEET_URL));
        urls.extend(lcsc.iter().map(|c| format!("https://www.lcsc.com/datasheet/{}.pdf", c)));
        urls.retain(|u| is_web(u));
        urls.dedup();
        let name = [g("Manufacturer"), g("MPN"), lcsc.unwrap_or_default()].iter().map(|x| file_part(x)).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("_");
        out.push(Source { n, value, name: if name.is_empty() { "Datasheet".into() } else { name }, urls });
    }
    out
}

// Datenblatt, das noch aus dem Netz geladen werden muss
#[derive(Clone)]
pub struct Missing {
    urls: Vec<String>,
    pdf: PathBuf,
}

// Dateien im Ordner beginnen mit der Nummer der Quelle, alles andere darin gehört dem Nutzer
fn is_own_file(name: &str) -> bool {
    let l = name.to_lowercase();
    ["1_", "2_", "3_"].iter().any(|x| l.starts_with(x)) && (l.ends_with(".pdf") || l.ends_with(".url"))
}

fn clean(dir: &Path, keep: &[String]) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if is_own_file(&n) && !keep.iter().any(|k| k.eq_ignore_ascii_case(&n)) {
            let _ = fs::remove_file(e.path());
        }
    }
    let _ = fs::remove_dir(dir); // nur, wenn er leer ist
}

// Ordner füllen. Was nur im Netz liegt, ist zunächst eine Verknüpfung (.url) und steht in der Liste. Liefert die Anzahl der Einträge.
fn fill(lib: &Path, dir: &Path, sources: &[Source]) -> Result<(usize, Vec<Missing>), String> {
    let err = |p: &Path, e: std::io::Error| format!("{}: {}", p.display(), e);
    let (mut keep, mut missing) = (Vec::new(), Vec::new());
    let mut ready = false;
    for s in sources {
        let local = PathBuf::from(s.value.replace("${KICAD_LIBRARY}", &lib.to_string_lossy()));
        let have = !s.value.is_empty() && local.is_file();
        if !have && s.urls.is_empty() {
            continue;
        }
        if !ready {
            fs::create_dir_all(dir).map_err(|e| err(dir, e))?;
            ready = true;
        }
        if have && local.parent() == Some(dir) {
            keep.extend(local.file_name().map(|x| x.to_string_lossy().to_string()));
            continue;
        }
        if have {
            let n = format!("{}_{}", s.n, local.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default());
            let to = dir.join(&n);
            let size = |p: &Path| fs::metadata(p).map(|m| m.len()).ok();
            if size(&to) != size(&local) {
                fs::copy(&local, &to).map_err(|e| err(&to, e))?;
            }
            keep.push(n);
            continue;
        }
        let (pdf, url) = (format!("{}_{}.pdf", s.n, s.name), format!("{}_{}.url", s.n, s.name));
        if dir.join(&pdf).is_file() {
            keep.push(pdf);
            continue;
        }
        let to = dir.join(&url);
        if !to.is_file() {
            fs::write(&to, format!("[InternetShortcut]\r\nURL={}\r\n", s.urls[0])).map_err(|e| err(&to, e))?;
        }
        keep.push(url);
        // die Datei kann inzwischen im Hintergrund geladen worden sein
        missing.push(Missing { urls: s.urls.clone(), pdf: dir.join(&pdf) });
        keep.push(pdf);
    }
    if dir.is_dir() {
        clean(dir, &keep);
    }
    Ok((fs::read_dir(dir).into_iter().flatten().count(), missing))
}

fn download(m: &Missing) -> bool {
    let part = m.pdf.with_extension("part");
    let ok = m.urls.iter().any(|u| ai::download_pdf(u, "", &part).is_ok()) && fs::rename(&part, &m.pdf).is_ok();
    let _ = fs::remove_file(if ok { m.pdf.with_extension("url") } else { part });
    ok
}

// fehlende Datenblätter im Hintergrund laden, jedes höchstens einmal je Programmstart
pub fn download_later(list: Vec<Missing>) {
    static TRIED: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);
    let mut tried = TRIED.lock().unwrap_or_else(|e| e.into_inner());
    let tried = tried.get_or_insert_with(HashSet::new);
    let list: Vec<Missing> = list.into_iter().filter(|m| tried.insert(m.pdf.clone())).collect();
    if !list.is_empty() {
        std::thread::spawn(move || {
            for m in &list {
                download(m);
            }
        });
    }
}

#[derive(Serialize)]
pub struct SheetFolder {
    pub folder: String,
    pub count: usize,
    pub errors: Vec<String>, // Datenblätter, die es nur als Verknüpfung gibt
}

// Ordner eines Bauteils zum Öffnen vorbereiten, fehlende Datenblätter gleich laden
pub fn open_folder(lib: &Path, library: &str, symbol: &str) -> Result<SheetFolder, String> {
    let props = block_props(&aipart::symbol_block(lib, library, symbol)?);
    let own = (library.to_string(), folder_name(symbol));
    let o = origins(lib);
    let values: Vec<String> = (1..=3).map(|n| sheet_value(lib, &o, &own, &props, n)).collect();
    let dir = lib.join("datasheets").join(library).join(&own.1);
    let (count, missing) = fill(lib, &dir, &sources(&props, &values))?;
    let errors = missing.iter().filter(|m| !download(m)).map(|m| m.urls[0].clone()).collect();
    Ok(SheetFolder { folder: dir.to_string_lossy().to_string(), count, errors })
}

fn block_props(block: &str) -> Props {
    aipart::children(block).into_iter().filter(|(h, _)| *h == "property").map(|(_, x)| (aipart::arg(x), aipart::second_arg(x))).collect()
}

// „Datasheet“ eines Bauteils auf den Ordner bzw. ohne weitere Quelle zurück auf die Datei stellen.
// known: Ordnernamen aller Symbole je Bibliothek
fn link_sheets(lib: &Path, library: &str, symbol: &str, block: &mut String, known: &HashSet<Folder>, old: &Origins, new: &mut Origins, missing: &mut Vec<Missing>) -> Result<(), String> {
    let p = block_props(block);
    let own = (library.to_string(), folder_name(symbol));
    let values: Vec<String> = (1..=3).map(|n| sheet_value(lib, old, &own, &p, n)).collect();
    link_urls(block, &values);
    let drop_fields = |block: &mut String| {
        for k in [MAIN_SHEET, "Datasheet 2", "Datasheet 3"] {
            while remove_prop(block, k) {}
        }
    };
    let now = folder_of(&text(&p, "Datasheet"));
    let path = |f: &Folder| lib.join("datasheets").join(&f.0).join(&f.1);
    let dir = path(&own);
    if !several(&p) {
        new.remove(&key(&own));
        drop_fields(block);
        if now.is_some() {
            if now.as_ref() == Some(&own) {
                clean(&dir, &[]);
            }
            // ohne eigene Datei bleibt der Link ins Netz
            let v = if values[0].is_empty() { text(&p, SHEET_URL) } else { values[0].clone() };
            set_prop(block, "Datasheet", &v);
        }
        return Ok(());
    }
    // umbenanntes oder verschobenes Bauteil: seinen Ordner mitnehmen, solange kein anderes Symbol dazu gehört
    if let Some(o) = now.as_ref().filter(|o| **o != own && !known.contains(o) && !dir.exists() && path(o).is_dir()) {
        if let Some(d) = dir.parent() {
            let _ = fs::create_dir_all(d);
        }
        let _ = fs::rename(path(o), &dir);
    }
    let p = block_props(block); // mit den ergänzten Links
    let (count, m) = fill(lib, &dir, &sources(&p, &values))?;
    missing.extend(m);
    if count == 0 {
        // kein Datenblatt zu finden: Felder lassen, wie sie sind, nur kein Verweis auf einen leeren Ordner
        if now.is_some() {
            set_prop(block, "Datasheet", &values[0]);
        }
        return Ok(());
    }
    new.insert(key(&own), (1..=3).filter(|n| !values[n - 1].is_empty()).map(|n| (n.to_string(), values[n - 1].clone())).collect());
    drop_fields(block);
    set_prop(block, "Datasheet", &folder_value(library, symbol));
    Ok(())
}

// Feld setzen; ein neues bekommt die Darstellung eines vorhandenen, verborgenen Feldes
pub(crate) fn put_hidden(block: &mut String, name: &str, value: &str) {
    if block_props(block).contains_key(name) {
        return set_prop(block, name, value);
    }
    let at = |k: &str| aipart::children(block).into_iter().find(|(h, x)| *h == "property" && aipart::arg(x) == k).map(|(_, x)| (x.as_ptr() as usize - block.as_ptr() as usize + x.len(), aipart::prop_from(x, name, value)));
    match at("MPN").filter(|x| x.1.contains("(hide yes)")).or_else(|| at("Datasheet")) {
        Some((end, new)) => block.insert_str(end, &format!("{}\t\t{}", if block.contains("\r\n") { "\r\n" } else { "\n" }, new)),
        None => set_prop(block, name, value),
    }
}

// ================================================================== ganze Library
// Liefert Fehler je Bibliothek und die Datenblätter, die noch fehlen. Geschrieben wird nur, was sich ändert; vorher Sicherung.
pub fn run(lib: &Path, backup_dir: &Path) -> (Vec<String>, Vec<Missing>) {
    let (mut errors, mut missing) = (Vec::new(), Vec::new());
    let files: Vec<(String, String)> = aipart::libraries(lib).into_iter().filter_map(|n| fs::read_to_string(aipart::sym_path(lib, &n)).ok().map(|t| (n, t))).collect();
    let known: HashSet<(String, String)> = files.iter().flat_map(|(l, t)| top_symbols(t).into_iter().map(move |s| (l.clone(), folder_name(&s.0)))).collect();
    let old = origins(lib);
    let mut new = old.clone();
    let mut texts = Vec::new();
    for (name, t) in &files {
        let mut out = String::with_capacity(t.len() + 1024);
        let mut last = 0;
        for (sym, a, z) in top_symbols(t) {
            let mut b = t[a..=z].to_string();
            rename_prices(&mut b);
            fix_positions(&mut b);
            let before = b.clone();
            if let Err(e) = link_sheets(lib, name, &sym, &mut b, &known, &old, &mut new, &mut missing) {
                errors.push(format!("{}:{}: {}", name, sym, e));
                b = before;
            }
            out.push_str(&t[last..a]);
            out.push_str(&sort_fields(&b));
            last = z + 1;
        }
        out.push_str(&t[last..]);
        if out != *t {
            texts.push((name, out));
        }
    }
    // zuerst die Zuordnung der Dateien: ohne sie dürfen die Felder nicht aus den Symbolen verschwinden
    new.retain(|k, _| lib.join("datasheets").join(k).is_dir());
    if new != old {
        let r = serde_json::to_string_pretty(&new).map_err(|e| e.to_string()).and_then(|t| libedit::write_atomic(&origins_file(lib), &(t + "\n")));
        if let Err(e) = r {
            errors.push(format!("sources.json: {}", e));
            return (errors, missing);
        }
    }
    for (name, out) in texts {
        let f = aipart::sym_path(lib, name);
        if let Err(e) = aipart::copy_backup(&f, backup_dir, 60).and_then(|_| libedit::write_atomic(&f, &out)) {
            errors.push(format!("{}: {}", name, e));
        }
    }
    (errors, missing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{extra, library};

    fn prop(k: &str, v: &str) -> String {
        format!("\t\t(property \"{}\" \"{}\"\r\n\t\t\t(at 0 0 0)\r\n\t\t\t(hide yes)\r\n\t\t)\r\n", k, v)
    }

    fn symbol(name: &str, fields: &[(&str, &str)]) -> String {
        let f: String = fields.iter().map(|(k, v)| prop(k, v)).collect();
        format!("\t(symbol \"{0}\"\r\n\t\t(in_bom yes)\r\n{1}\t\t(symbol \"{0}_1_1\"\r\n\t\t)\r\n\t)\r\n", name, f)
    }

    fn setup(name: &str, symbols: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("ked_arrange_{}_{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("symbols")).unwrap();
        fs::create_dir_all(base.join("datasheets/Lib")).unwrap();
        fs::write(base.join("datasheets/Lib/a.pdf"), b"%PDF a").unwrap();
        fs::write(base.join("datasheets/Lib/b.pdf"), b"%PDF bb").unwrap();
        write(&base, symbols);
        let b = base.join("sicherung");
        (base, b)
    }

    fn write(base: &Path, symbols: &str) {
        fs::write(aipart::sym_path(base, "Lib"), format!("(kicad_symbol_lib\r\n\t(version 20251024)\r\n{})\r\n", symbols)).unwrap();
    }

    fn names(base: &Path, dir: &str) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(base.join("datasheets/Lib").join(dir)).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        v.sort();
        v
    }

    fn raw(base: &Path, symbol: &str) -> Props {
        block_props(&aipart::symbol_block(base, "Lib", symbol).unwrap())
    }

    const TWO: [(&str, &str); 7] = [
        ("Reference", "R"), ("Value", "1K"), ("Datasheet", "${KICAD_LIBRARY}/datasheets/Lib/a.pdf"), ("MPN", "A"), ("LCSC", "C1"),
        ("MPN 2", "B"), ("Datasheet 2", "${KICAD_LIBRARY}/datasheets/Lib/b.pdf"),
    ];

    #[test]
    fn fields_are_grouped_and_supplier_data_comes_last() {
        let given = [
            "Reference", "Value", "Footprint", "Datasheet", "Datasheet URL", "Description", "MPN", "Manufacturer", "LCSC", "Price LCSC (EUR, 100 pcs)", "Stock (LCSC)", "Mouser",
            "Price Mouser (EUR, 100 pcs)", "Stock (Mouser)", "Lifecycle", "Package", "Tolerance", "ki_keywords", "ki_fp_filters", "LCSC 3", "Stock 3 (Mouser)", "Price Mouser 3 (EUR, 100 pcs)",
            "Price LCSC 3 (EUR, 100 pcs)", "Mouser 2", "Price LCSC 2 (EUR, 100 pcs)", "Stock 2 (LCSC)", "Lifecycle 2", "MPN 2", "LCSC 2", "Datasheet 2", "Datasheet 1", "Height", "Datasheet URL 3", "Datasheet URL 2",
        ];
        let b = symbol("A", &given.map(|k| (k, "x")));
        let s = sort_fields(b.trim());
        let order: Vec<String> = aipart::children(&s).into_iter().filter(|c| c.0 == "property").map(|c| aipart::arg(c.1)).collect();
        assert_eq!(order, [
            "Reference", "Value", "Footprint", "Datasheet", "Description", "Datasheet URL", "Datasheet URL 2", "Datasheet URL 3", "Datasheet 1", "Datasheet 2", "Manufacturer", "MPN", "MPN 2", "LCSC", "LCSC 2", "LCSC 3", "Mouser", "Mouser 2",
            "Lifecycle", "Lifecycle 2", "Package", "Tolerance", "Height", "Price LCSC (EUR, 100 pcs)", "Price LCSC 2 (EUR, 100 pcs)", "Price LCSC 3 (EUR, 100 pcs)", "Price Mouser (EUR, 100 pcs)",
            "Price Mouser 3 (EUR, 100 pcs)", "Stock (LCSC)", "Stock 2 (LCSC)", "Stock (Mouser)", "Stock 3 (Mouser)", "ki_keywords", "ki_fp_filters",
        ]);
        assert_eq!(sort_fields(&s), s);
        assert_eq!(s.len(), b.trim().len());
        assert!(!s.replace("\r\n", "").contains('\n'));
    }

    #[test]
    fn visible_fields_keep_their_position() {
        let shown = |k: &str, extra: &str| format!("\t\t(property \"{}\" \"x\"\r\n\t\t\t(at 1 2 90)\r\n{}\t\t\t(effects\r\n\t\t\t\t(font\r\n\t\t\t\t\t(size 1 1)\r\n\t\t\t\t)\r\n\t\t\t)\r\n\t\t)\r\n", k, extra);
        let old_hidden = "\t\t(property \"MPN\" \"y\"\r\n\t\t\t(at 0 0 0)\r\n\t\t\t(effects\r\n\t\t\t\t(font\r\n\t\t\t\t\t(size 1 1)\r\n\t\t\t\t)\r\n\t\t\t\t(hide yes)\r\n\t\t\t)\r\n\t\t)\r\n";
        let body = shown("Reference", "") + &shown("Value", "\t\t\t(show_name no)\r\n\t\t\t(do_not_autoplace no)\r\n") + old_hidden + &prop("LCSC", "C1");
        let part = format!("(symbol \"A\"\r\n{}\t)", body);
        let mut b = part.clone();
        fix_positions(&mut b);
        assert_eq!(b.matches("(do_not_autoplace yes)").count(), 2);
        assert!(!b.contains("(do_not_autoplace no)") && !b.replace("\r\n", "").contains('\n'));
        assert!(b.contains("(at 1 2 90)\r\n\t\t\t(do_not_autoplace yes)\r\n\t\t\t(effects"));
        assert!(!aipart::children(&b).iter().any(|(_, x)| x.contains("\"MPN\"") && x.contains("autoplace")));
        let once = b.clone();
        fix_positions(&mut b);
        assert_eq!(b, once);
        let mut power = part.replacen("\r\n", "\r\n\t\t(power)\r\n", 1);
        let before = power.clone();
        fix_positions(&mut power);
        assert_eq!(power, before);
    }

    #[test]
    fn old_price_names_and_missing_urls() {
        let mut f = TWO.to_vec();
        f.extend([("Price (EUR, 100 pcs)", "0.1 €"), ("LCSC 2", "C22"), ("Price 2 (EUR, 100 pcs)", "0.2 €"), ("Price Mouser 2 (EUR, 100 pcs)", "0.3 €"), ("MPN 3", "C"), ("Datasheet 3", "https://x.y/c.pdf")]);
        let (p, bak) = setup("preis", &symbol("A", &f));
        assert!(run(&p, &bak).0.is_empty());
        let r = raw(&p, "A");
        assert_eq!((r["Price LCSC (EUR, 100 pcs)"].as_str(), r["Price LCSC 2 (EUR, 100 pcs)"].as_str(), r["Price Mouser 2 (EUR, 100 pcs)"].as_str()), ("0.1 €", "0.2 €", "0.3 €"));
        assert!(!r.keys().any(|k| new_price_name(k).is_some()));
        assert_eq!((r["Datasheet URL 2"].as_str(), r["Datasheet URL 3"].as_str()), ("https://www.lcsc.com/datasheet/C22.pdf", "https://x.y/c.pdf"));
        let t = fs::read_to_string(aipart::sym_path(&p, "Lib")).unwrap();
        run(&p, &bak);
        assert_eq!(fs::read_to_string(aipart::sym_path(&p, "Lib")).unwrap(), t);
        // mit der Quelle verschwindet auch ihr Link
        extra::set_symbol_props(&p, &[("Lib".to_string(), "A".to_string())], &[], &["MPN 3".into(), "Datasheet 3".into()]).unwrap();
        run(&p, &bak);
        let r = raw(&p, "A");
        assert!(r.contains_key("Datasheet URL 2") && !r.contains_key("Datasheet URL 3"));
        let _ = fs::remove_dir_all(p);
    }

    #[test]
    fn second_source_links_the_folder_and_back() {
        let (p, bak) = setup("hin", &format!("{}{}", symbol("R_0.5%", &TWO), symbol("One", &TWO[..5])));
        assert!(run(&p, &bak).0.is_empty());
        let r = raw(&p, "R_0.5%");
        assert_eq!(r["Datasheet"], "${KICAD_LIBRARY}/datasheets/Lib/R_0.5pct");
        assert!(![MAIN_SHEET, "Datasheet 2"].iter().any(|k| r.contains_key(*k)), "im Symbol steht nur der Ordner");
        assert_eq!(names(&p, "R_0.5pct"), ["1_a.pdf", "2_b.pdf"]);
        assert_eq!(raw(&p, "One")["Datasheet"], TWO[2].1);
        assert!(p.join("datasheets/Lib/a.pdf").is_file(), "Original bleibt");
        // das Programm sieht weiter das Datenblatt der Hauptquelle
        let parts = library::scan(&p).parts;
        assert_eq!(parts[0].props["Datasheet"], TWO[2].1);
        assert_eq!(parts[0].props["Datasheet 2"], TWO[6].1);
        // zweiter Lauf ändert nichts
        let t = fs::read_to_string(aipart::sym_path(&p, "Lib")).unwrap();
        assert!(!t.replace("\r\n", "").contains('\n'));
        run(&p, &bak);
        assert_eq!(fs::read_to_string(aipart::sym_path(&p, "Lib")).unwrap(), t);
        assert_eq!(fs::read_dir(&bak).unwrap().count(), 1);
        // anderes Datenblatt der Hauptquelle
        let item = [("Lib".to_string(), "R_0.5%".to_string())];
        extra::set_symbol_props(&p, &item, &[("Datasheet".into(), TWO[6].1.into())], &[]).unwrap();
        run(&p, &bak);
        assert_eq!(names(&p, "R_0.5pct"), ["1_b.pdf", "2_b.pdf"]);
        // zweite Quelle entfernt: wieder die Datei
        extra::set_symbol_props(&p, &item, &[], &["MPN 2".into(), "Datasheet 2".into()]).unwrap();
        run(&p, &bak);
        let r = raw(&p, "R_0.5%");
        assert_eq!(r["Datasheet"], TWO[6].1);
        assert!(!r.contains_key(MAIN_SHEET) && !p.join("datasheets/Lib/R_0.5pct").exists());
        let _ = fs::remove_dir_all(p);
    }

    #[test]
    fn three_sources_from_0_3_9_keep_one_folder_and_three_links() {
        let l = "${KICAD_LIBRARY}/datasheets/Lib/";
        let (folder, a, b) = (format!("{}D", l), format!("{}a.pdf", l), format!("{}b.pdf", l));
        let f = [
            ("Reference", "D"), ("Datasheet", folder.as_str()), ("Datasheet 1", a.as_str()), ("Datasheet 3", b.as_str()), ("MPN", "A"), ("LCSC", "C1"), ("MPN 2", "B"), ("LCSC 2", "C2"), ("MPN 3", "C"),
            ("LCSC 3", "C3"),
        ];
        let (p, bak) = setup("drei", &symbol("D", &f));
        let dir = p.join("datasheets/Lib/D");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("2_B_C2.pdf"), "%PDF").unwrap();
        assert!(run(&p, &bak).0.is_empty());
        let r = raw(&p, "D");
        let sheets: Vec<&String> = r.keys().filter(|k| k.starts_with("Datasheet") && !k.starts_with(SHEET_URL)).collect();
        assert_eq!((sheets, r["Datasheet"].as_str()), (vec![&"Datasheet".to_string()], folder.as_str()));
        for (k, c) in [("Datasheet URL", "C1"), ("Datasheet URL 2", "C2"), ("Datasheet URL 3", "C3")] {
            assert_eq!(r[k], format!("https://www.lcsc.com/datasheet/{}.pdf", c));
        }
        assert_eq!(names(&p, "D"), ["1_a.pdf", "2_B_C2.pdf", "3_b.pdf"]);
        let shown = |p: &Path| library::scan(p).parts[0].props.clone();
        let s = shown(&p);
        assert_eq!((s["Datasheet"].as_str(), s.get("Datasheet 2"), s["Datasheet 3"].as_str()), (a.as_str(), None, b.as_str()));
        // ohne sources.json: Zuordnung über die Dateien
        fs::remove_file(origins_file(&p)).unwrap();
        assert_eq!(shown(&p)["Datasheet 3"], b);
        let t = fs::read_to_string(aipart::sym_path(&p, "Lib")).unwrap();
        run(&p, &bak);
        assert_eq!(fs::read_to_string(aipart::sym_path(&p, "Lib")).unwrap(), t);
        assert_eq!(shown(&p)["Datasheet 3"], b);
        let _ = fs::remove_dir_all(p);
    }

    #[test]
    fn sheet_of_a_source_can_be_changed_and_cleared() {
        let mut f = TWO.to_vec();
        f.push(("LCSC 2", "C22"));
        let (p, bak) = setup("leer", &symbol("A", &f));
        run(&p, &bak);
        // Datei außerhalb der Library
        let ext = p.join("extern.pdf");
        fs::write(&ext, "%PDF extern").unwrap();
        let ext = ext.to_string_lossy().replace('\\', "/");
        let set = |v: &str| {
            extra::set_symbol_props(&p, &[("Lib".to_string(), "A".to_string())], &[("Datasheet 2".into(), v.into())], &[]).unwrap();
            run(&p, &bak);
            run(&p, &bak);
            library::scan(&p).parts[0].props.get("Datasheet 2").cloned()
        };
        assert_eq!(set(&ext), Some(ext.clone()));
        assert_eq!(names(&p, "A"), ["1_a.pdf", "2_extern.pdf"]);
        assert_eq!(set(""), None);
        assert_eq!(names(&p, "A"), ["1_a.pdf", "2_B_C22.url"]);
        assert!(!raw(&p, "A").contains_key("Datasheet 2"));
        let _ = fs::remove_dir_all(p);
    }

    #[test]
    fn missing_sheet_becomes_a_link_and_own_files_stay() {
        let mut f = TWO.to_vec();
        f[6] = ("LCSC 2", "C22");
        let (p, bak) = setup("netz", &symbol("A", &f));
        fs::create_dir_all(p.join("datasheets/Lib/A")).unwrap();
        fs::write(p.join("datasheets/Lib/A/Notiz.pdf"), "x").unwrap();
        fs::write(p.join("datasheets/Lib/A/3_alt.pdf"), "x").unwrap();
        let (e, m) = run(&p, &bak);
        assert!(e.is_empty() && m.len() == 1 && m[0].urls == ["https://www.lcsc.com/datasheet/C22.pdf"]);
        assert_eq!(names(&p, "A"), ["1_a.pdf", "2_B_C22.url", "Notiz.pdf"]);
        // im Hintergrund geladen
        fs::write(&m[0].pdf, "%PDF").unwrap();
        assert!(run(&p, &bak).1.is_empty());
        assert_eq!(names(&p, "A"), ["1_a.pdf", "2_B_C22.pdf", "Notiz.pdf"]);
        let _ = fs::remove_dir_all(p);
    }

    #[test]
    fn folder_follows_a_renamed_part_but_not_a_copy() {
        let (p, bak) = setup("name", &symbol("A", &TWO));
        run(&p, &bak);
        libedit::copy_symbol(&p, "Lib", "A", "Lib", "K", &[], &[], false).unwrap();
        run(&p, &bak);
        assert_eq!(raw(&p, "K")["Datasheet"], "${KICAD_LIBRARY}/datasheets/Lib/K");
        assert_eq!((names(&p, "A").len(), names(&p, "K").len()), (2, 2));
        libedit::rename_symbol(&p, "Lib", "A", "B").unwrap();
        run(&p, &bak);
        assert_eq!(raw(&p, "B")["Datasheet"], "${KICAD_LIBRARY}/datasheets/Lib/B");
        assert!(names(&p, "B").len() == 2 && !p.join("datasheets/Lib/A").exists());
        // Kopie ohne weitere Quellen: Datei der Hauptquelle, der Ordner der Vorlage bleibt
        libedit::copy_symbol(&p, "Lib", "B", "Lib", "N", &[], &["MPN 2".into(), "Datasheet 2".into()], false).unwrap();
        run(&p, &bak);
        assert_eq!(raw(&p, "N")["Datasheet"], TWO[2].1);
        assert_eq!(names(&p, "B").len(), 2);
        let _ = fs::remove_dir_all(p);
    }

    #[test]
    fn added_source_can_be_undone_after_arranging() {
        let one = symbol("A", &TWO[..5]);
        let (p, bak) = setup("undo", &one);
        let two = symbol("A", &TWO);
        let mut s = aipart::Swap { library: "Lib".into(), symbol: "A".into(), from: one.trim().into(), to: two.trim().into(), footprint: None };
        run(&p, &bak);
        aipart::swap(&p, &s).unwrap();
        run(&p, &bak);
        assert_eq!(names(&p, "A"), ["1_a.pdf", "2_b.pdf"]);
        std::mem::swap(&mut s.from, &mut s.to);
        aipart::swap(&p, &s).unwrap();
        run(&p, &bak);
        assert_eq!(raw(&p, "A")["Datasheet"], TWO[2].1);
        assert!(!p.join("datasheets/Lib/A").exists());
        let _ = fs::remove_dir_all(p);
    }

    // Probelauf auf einer Kopie der echten Library: KED_ARRANGE_LIB=<Ordner> cargo test arrange_library -- --ignored
    #[test]
    #[ignore]
    fn arrange_library() {
        let lib = PathBuf::from(std::env::var("KED_ARRANGE_LIB").unwrap());
        let (e, m) = run(&lib, &lib.with_file_name("sicherung"));
        assert!(e.is_empty(), "{:?}", e);
        for x in m {
            println!("fehlt: {} <- {:?}", x.pdf.display(), x.urls);
        }
    }
}
