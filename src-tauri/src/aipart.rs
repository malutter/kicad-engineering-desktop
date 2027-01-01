// Bauteil mit KI anlegen, Teil 2: Bauteil aus den Angaben der KI zusammensetzen, prüfen, in einem
// Zwischenordner ablegen (Vorschau) und nach der Bestätigung in die Library übernehmen.
// Die KI schreibt nie selbst in die Library. Alles läuft über die Prüfungen in dieser Datei.
use crate::aidraw::{self, PinSpec};
use crate::{aisource, aitemplate};
use crate::env;
use crate::extra;
use crate::libedit;
use crate::library;
use crate::lifecycle;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

// ================================================================== S-Ausdrücke
// Ende (Index der schließenden Klammer) der Liste, die bei start mit „(“ beginnt
pub(crate) fn list_end(t: &str, start: usize) -> Option<usize> {
    let b = t.as_bytes();
    if b.get(start) != Some(&b'(') {
        return None;
    }
    let (mut depth, mut in_str, mut k) = (0i32, false, start);
    while k < b.len() {
        match (in_str, b[k]) {
            (true, b'\\') => k += 1,
            (true, b'"') => in_str = false,
            (true, _) => {}
            (false, b'"') => in_str = true,
            (false, b'(') => depth += 1,
            (false, b')') => {
                depth -= 1;
                if depth == 0 {
                    return Some(k);
                }
            }
            _ => {}
        }
        k += 1;
    }
    None
}

// genau eine vollständige Liste, davor und danach nur Leerraum
pub(crate) fn single_list(t: &str) -> Result<&str, String> {
    let t = t.trim();
    match list_end(t, 0) {
        Some(e) if e + 1 == t.len() => Ok(t),
        Some(_) => Err("Nach der letzten schließenden Klammer steht noch Text.".into()),
        None => Err("Die Klammern sind nicht vollständig.".into()),
    }
}

// Unterlisten der Liste t (t beginnt mit „(“): (Kopf, Text)
pub(crate) fn children(t: &str) -> Vec<(&str, &str)> {
    let b = t.as_bytes();
    let (mut out, mut in_str, mut k) = (Vec::new(), false, 1usize);
    while k < b.len() {
        match (in_str, b[k]) {
            (true, b'\\') => k += 1,
            (true, b'"') => in_str = false,
            (true, _) => {}
            (false, b'"') => in_str = true,
            (false, b'(') => {
                let Some(e) = list_end(t, k) else { break };
                let x = &t[k..=e];
                out.push((head(x), x));
                k = e;
            }
            _ => {}
        }
        k += 1;
    }
    out
}

pub(crate) fn head(t: &str) -> &str {
    let r = t.trim_start_matches('(').trim_start();
    r.split(|c: char| c.is_whitespace() || c == '(' || c == ')').next().unwrap_or("")
}

// erstes Atom bzw. erste Zeichenkette nach dem Kopf
pub(crate) fn arg(t: &str) -> String {
    let r = t.trim_start_matches('(').trim_start();
    let r = r[head(t).len()..].trim_start();
    if let Some(q) = r.strip_prefix('"') {
        let mut out = String::new();
        let mut it = q.chars();
        while let Some(c) = it.next() {
            match c {
                '\\' => match it.next() {
                    Some('n') => out.push('\n'),
                    Some(d) => out.push(d),
                    None => {}
                },
                '"' => break,
                _ => out.push(c),
            }
        }
        return out;
    }
    r.split(|c: char| c.is_whitespace() || c == '(' || c == ')').next().unwrap_or("").to_string()
}

// mehrere Listen hintereinander (z. B. nur Pins)
pub(crate) fn lists(t: &str) -> Result<Vec<String>, String> {
    let wrapped = format!("(x {}\n)", t.trim());
    let w = single_list(&wrapped)?;
    Ok(children(w).into_iter().map(|(_, x)| x.to_string()).collect())
}

pub(crate) fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\r', "").replace('\n', "\\n")
}

// gestapelte Pinnummern von KiCad 10, z. B. „[1,3-5]“
pub(crate) fn expand_number(n: &str) -> Vec<String> {
    let Some(inner) = n.strip_prefix('[').and_then(|x| x.strip_suffix(']')) else { return vec![n.to_string()] };
    let mut out = Vec::new();
    for p in inner.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        match p.split_once('-').and_then(|(a, b)| Some((a.trim().parse::<u32>().ok()?, b.trim().parse::<u32>().ok()?))) {
            Some((a, b)) if a <= b && b - a < 2000 => out.extend((a..=b).map(|x| x.to_string())),
            _ => out.push(p.to_string()),
        }
    }
    out
}

// Pins eines Symbolblocks: (Nummer, Name)
pub(crate) fn pins_of(block: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (h, sub) in children(block) {
        if h != "symbol" {
            continue;
        }
        for (h, pin) in children(sub) {
            if h != "pin" {
                continue;
            }
            let (mut number, mut name) = (String::new(), String::new());
            for (h, x) in children(pin) {
                match h {
                    "number" => number = arg(x),
                    "name" => name = arg(x),
                    _ => {}
                }
            }
            out.extend(expand_number(&number).into_iter().map(|n| (n, name.clone())));
        }
    }
    out
}

// Pads eines Footprints mit Nummer (ohne Nummer: mechanisch oder nur Lotpaste)
pub(crate) fn pads_of(fp: &str) -> BTreeSet<String> {
    children(fp).into_iter().filter(|(h, _)| *h == "pad").map(|(_, x)| arg(x)).filter(|n| !n.is_empty()).collect()
}

fn list_text<'a, I: IntoIterator<Item = &'a String>>(it: I) -> String {
    it.into_iter().cloned().collect::<Vec<_>>().join(", ")
}

// ================================================================== Namen und Dateien
pub fn valid_lcsc(code: &str) -> Option<String> {
    let c = code.trim().to_uppercase();
    let ok = c.len() >= 2 && c.len() <= 12 && c.starts_with('C') && c[1..].chars().all(|x| x.is_ascii_digit());
    ok.then_some(c)
}

// Datei- und Bibliotheksnamen der KI dürfen nie aus dem Ordner herausführen
pub fn safe_name(n: &str, what: &str) -> Result<String, String> {
    let n = n.trim();
    let bad = n.is_empty()
        || n.len() > 120
        || n.starts_with('.')
        || n.ends_with(['.', ' '])
        || n.contains("..")
        || n.chars().any(|c| c.is_control() || "<>:\"/\\|?*".contains(c));
    if bad {
        return Err(format!("{}: „{}“ ist kein gültiger Name.", what, n));
    }
    Ok(n.to_string())
}

pub(crate) fn sym_path(lib: &Path, library: &str) -> PathBuf {
    lib.join("symbols").join(format!("{}.kicad_sym", library))
}

pub(crate) fn fp_path(lib: &Path, library: &str, name: &str) -> PathBuf {
    lib.join("footprints").join(format!("{}.pretty", library)).join(format!("{}.kicad_mod", name))
}

fn model_path(lib: &Path, library: &str, file: &str) -> PathBuf {
    lib.join("3dmodels").join(format!("{}.3dshapes", library)).join(file)
}

fn sheet_path(lib: &Path, library: &str, file: &str) -> PathBuf {
    lib.join("datasheets").join(library).join(file)
}

pub(crate) fn read(p: &Path) -> Result<String, String> {
    let b = fs::read(p).map_err(|e| format!("{}: {}", p.display(), e))?;
    Ok(String::from_utf8_lossy(&b).to_string())
}

pub(crate) fn lf(t: &str) -> String {
    t.replace("\r\n", "\n")
}

pub(crate) fn write_new(p: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(|e| format!("{}: {}", d.display(), e))?;
    }
    fs::write(p, data).map_err(|e| format!("{}: {}", p.display(), e))
}

fn file_names(dir: &Path, exts: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().map(|x| exts.iter().any(|e| x.eq_ignore_ascii_case(e))).unwrap_or(false))
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
        .collect();
    v.sort();
    v
}

pub fn libraries(lib: &Path) -> Vec<String> {
    file_names(&lib.join("symbols"), &["kicad_sym"]).into_iter().filter_map(|n| n.strip_suffix(".kicad_sym").map(String::from)).collect()
}

fn known_library(lib: &Path, name: &str) -> Result<String, String> {
    let n = safe_name(name, "Bibliothek")?;
    if libraries(lib).contains(&n) {
        Ok(n)
    } else {
        Err(format!("Die Bibliothek „{}“ gibt es nicht. Vorhanden sind: {}.", n, libraries(lib).join(", ")))
    }
}

pub const TEMPLATE: &str = "Vorlage";

pub(crate) fn symbol_block(lib: &Path, library: &str, symbol: &str) -> Result<String, String> {
    // Symbolvorlage aus einer Kategoriedatei, auch wenn die KI statt „Vorlage“ die noch fehlende Bibliothek nennt
    if library == TEMPLATE || !libraries(lib).iter().any(|l| l == library.trim()) {
        match aitemplate::find(library, symbol) {
            Some(t) => return Ok(t.block),
            None if library == TEMPLATE => return Err(format!("Die Vorlage „{}“ gibt es nicht.", symbol)),
            None => {}
        }
    }
    let library = known_library(lib, library)?;
    let t = lf(&read(&sym_path(lib, &library))?);
    extra::top_symbols(&t)
        .into_iter()
        .find(|x| x.0 == symbol)
        .map(|(_, s, e)| t[s..=e].to_string())
        .ok_or_else(|| format!("Das Symbol „{}“ gibt es in {} nicht.", symbol, library))
}

pub(crate) fn property(block: &str, name: &str) -> Option<String> {
    children(block).into_iter().find(|(h, x)| *h == "property" && arg(x) == name).map(|(_, x)| second_arg(x))
}

// Referenzpräfixe aller Symbole einer Bibliothek; leer, wenn es sie noch nicht gibt
pub(crate) fn references(lib: &Path, library: &str) -> Vec<String> {
    let Ok(t) = read(&sym_path(lib, library)) else { return Vec::new() };
    let t = lf(&t);
    extra::top_symbols(&t).into_iter().filter_map(|(_, s, e)| property(&t[s..=e], "Reference")).collect()
}

// ================================================================== Lesen für die KI
fn clip(mut t: String, max: usize) -> String {
    if t.len() > max {
        let mut k = max;
        while !t.is_char_boundary(k) {
            k -= 1;
        }
        t.truncate(k);
        t.push_str("\n… (gekürzt)");
    }
    t
}

pub fn overview(lib: &Path) -> String {
    let r = library::scan(lib);
    let mut out = String::new();
    for l in r.libs.iter().filter(|l| l.sym_file) {
        out.push_str(&format!("- {}: {} Symbole, {} Footprints, {} 3D-Modelle\n", l.name, l.symbols, l.footprints, l.models));
    }
    out
}

pub fn read_library(lib: &Path, library: &str, filter: &str) -> Result<String, String> {
    let library = known_library(lib, library)?;
    let parts = library::parse_symbols(&read(&sym_path(lib, &library))?, &library);
    let mut out = format!("Bibliothek {}\n\nSymbole (Symbol | Value | MPN | Manufacturer | Package | Footprint | LCSC):\n", library);
    let words: Vec<String> = filter.to_lowercase().split_whitespace().map(String::from).collect();
    let hit = |t: &str| words.iter().all(|w| t.to_lowercase().contains(w.as_str()));
    for p in &parts {
        let g = |k: &str| p.props.get(k).map(String::as_str).unwrap_or("");
        if !hit(&format!("{} {}", p.symbol, ["Value", "MPN", "Manufacturer", "Package", "Footprint", "Description"].map(g).join(" "))) {
            continue;
        }
        out.push_str(&format!("{} | {} | {} | {} | {} | {} | {}\n", p.symbol, g("Value"), g("MPN"), g("Manufacturer"), g("Package"), g("Footprint"), g("LCSC")));
    }
    let sect = |t: &str, v: Vec<String>| format!("\n{}: {}\n", t, if v.is_empty() { "keine".into() } else { v.join(", ") });
    out.push_str(&sect("Footprints", file_names(&lib.join("footprints").join(format!("{}.pretty", library)), &["kicad_mod"])));
    out.push_str(&sect("3D-Modelle", file_names(&lib.join("3dmodels").join(format!("{}.3dshapes", library)), &["step", "stp", "wrl"])));
    out.push_str(&sect("Datenblätter", file_names(&lib.join("datasheets").join(&library), &["pdf"])));
    Ok(clip(out, 90_000))
}

pub fn read_symbol(lib: &Path, library: &str, symbol: &str) -> Result<String, String> {
    symbol_block(lib, library, symbol).map(|t| clip(t, 150_000))
}

pub fn read_footprint(lib: &Path, library: &str, name: &str) -> Result<String, String> {
    let (l, n) = (safe_name(library, "Bibliothek")?, safe_name(name, "Footprint")?);
    read(&fp_path(lib, &l, &n)).map(|t| clip(lf(&t), 150_000)).map_err(|_| format!("Den Footprint {}:{} gibt es nicht.", l, n))
}

// alle Footprints der Library: (Bibliothek, Name)
pub(crate) fn own_footprints(lib: &Path) -> Vec<(String, String)> {
    footprints_in(&lib.join("footprints"))
}

pub(crate) fn kicad_footprints() -> Vec<(String, String)> {
    kicad_share().map(|s| footprints_in(&s.join("footprints"))).unwrap_or_default()
}

fn footprints_in(base: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for d in fs::read_dir(base).into_iter().flatten().flatten().map(|e| e.path()) {
        let Some(l) = d.file_name().and_then(|n| n.to_string_lossy().strip_suffix(".pretty").map(String::from)) else { continue };
        out.extend(file_names(&d, &["kicad_mod"]).into_iter().map(|f| (l.clone(), f.trim_end_matches(".kicad_mod").to_string())));
    }
    out
}

pub(crate) fn sheets(lib: &Path, library: &str) -> Vec<String> {
    file_names(&lib.join("datasheets").join(library), &["pdf"])
}

// KiCad-Symbole, deren Name mit derselben Typreihe beginnt (mpn: nur Großbuchstaben und Ziffern), die ähnlichsten zuerst
pub(crate) fn kicad_symbols_like(mpn: &str) -> Vec<String> {
    let Ok(share) = kicad_share() else { return Vec::new() };
    if mpn.len() < 5 {
        return Vec::new();
    }
    let mut hits: Vec<(usize, String)> = Vec::new();
    for f in file_names(&share.join("symbols"), &["kicad_sym"]) {
        let Ok(t) = read(&share.join("symbols").join(&f)) else { continue };
        // Symbole der obersten Ebene stehen in den KiCad-Dateien mit einem Tabulator eingerückt
        for l in t.lines() {
            let Some(n) = l.strip_prefix("\t(symbol \"").and_then(|r| r.split('"').next()) else { continue };
            let k: String = n.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_uppercase();
            let same = k.chars().zip(mpn.chars()).take_while(|(a, b)| a == b || (*a == 'X' && b.is_alphanumeric())).count();
            // höchstens die Endung (Gehäuse, Verpackung) darf abweichen
            if same >= 5 && same + 2 >= k.len().min(mpn.len()) {
                hits.push((same, format!("{}:{}", f.trim_end_matches(".kicad_sym"), n)));
            }
        }
    }
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    hits.truncate(6);
    hits.into_iter().map(|x| x.1).collect()
}

// Ordner share\kicad der neuesten KiCad-Installation
pub(crate) fn kicad_share() -> Result<PathBuf, String> {
    env::find_kicad()
        .into_iter()
        .map(|k| PathBuf::from(k.dir).join("share").join("kicad"))
        .find(|d| d.join("footprints").is_dir())
        .ok_or_else(|| "Die mitgelieferten KiCad-Bibliotheken wurden nicht gefunden.".into())
}

pub fn search_kicad(kind: &str, query: &str) -> Result<String, String> {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
    if words.is_empty() {
        return Err("Bitte einen Suchbegriff angeben.".into());
    }
    let share = kicad_share()?;
    let hit = |t: &str| {
        let t = t.to_lowercase();
        words.iter().all(|w| t.contains(w.as_str()))
    };
    let mut out: Vec<String> = Vec::new();
    if kind == "symbol" {
        for f in file_names(&share.join("symbols"), &["kicad_sym"]) {
            let Ok(t) = read(&share.join("symbols").join(&f)) else { continue };
            // schnelle Vorauswahl: Dateien ohne die Suchwörter nicht zerlegen
            if !hit(&format!("{} {}", f, t)) {
                continue;
            }
            let l = f.trim_end_matches(".kicad_sym");
            for (n, s, e) in extra::top_symbols(&t) {
                let props: BTreeMap<String, String> =
                    children(&t[s..=e]).into_iter().filter(|(h, _)| *h == "property").map(|(_, x)| (arg(x), second_arg(x))).collect();
                let g = |k: &str| props.get(k).cloned().unwrap_or_default();
                if hit(&format!("{} {} {} {}", l, n, g("Description"), g("ki_keywords"))) {
                    out.push(format!("{}:{} | {} | {}", l, n, g("Footprint"), g("Description")));
                }
            }
        }
    } else {
        let (base, ext): (&str, &[&str]) = if kind == "model" { ("3dmodels", &["step", "stp", "wrl"]) } else { ("footprints", &["kicad_mod"]) };
        let mut dirs: Vec<PathBuf> = fs::read_dir(share.join(base)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        dirs.sort();
        for d in dirs {
            let dn = d.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            for f in file_names(&d, ext) {
                if hit(&format!("{} {}", dn, f)) {
                    out.push(if kind == "model" { format!("{}/{}", dn, f) } else { format!("{}:{}", dn.trim_end_matches(".pretty"), f.trim_end_matches(".kicad_mod")) });
                }
            }
        }
    }
    let n = out.len();
    if n == 0 {
        return Ok("Keine Treffer.".into());
    }
    out.truncate(60);
    Ok(format!("{} Treffer{}:\n{}", n, if n > 60 { ", die ersten 60" } else { "" }, out.join("\n")))
}

// Wert eines Feldes: (property "Name" "Wert" …)
pub(crate) fn second_arg(prop: &str) -> String {
    let name = arg(prop);
    let pat = format!("\"{}\"", esc(&name));
    match prop.find(&pat) {
        Some(i) => arg(&format!("(x {}", &prop[i + pat.len()..])),
        None => String::new(),
    }
}

pub fn read_kicad_symbol(library: &str, symbol: &str) -> Result<String, String> {
    let (l, share) = (safe_name(library, "Bibliothek")?, kicad_share()?);
    let t = read(&share.join("symbols").join(format!("{}.kicad_sym", l))).map_err(|_| format!("KiCad hat keine Symbolbibliothek „{}“.", l))?;
    let t = lf(&t);
    let syms = extra::top_symbols(&t);
    let get = |n: &str| syms.iter().find(|x| x.0 == n).map(|(_, s, e)| t[*s..=*e].to_string());
    let mut block = get(symbol).ok_or_else(|| format!("Das KiCad-Symbol {}:{} gibt es nicht.", l, symbol))?;
    // abgeleitete Symbole: Grafik und Pins stehen im Basissymbol
    for _ in 0..4 {
        let Some(base) = children(&block).into_iter().find(|(h, _)| *h == "extends").map(|(_, x)| arg(x)) else { break };
        block = get(&base).ok_or_else(|| format!("Das Basissymbol {} fehlt.", base))?;
    }
    Ok(clip(block, 200_000))
}

pub fn read_kicad_footprint(library: &str, name: &str) -> Result<String, String> {
    let (l, n) = (safe_name(library, "Bibliothek")?, safe_name(name, "Footprint")?);
    // aus dem Netz geladene Footprints (aisource.rs) stehen neben den installierten zur Verfügung
    let installed = kicad_share().and_then(|s| read(&fp_path_kicad(&s, &l, &n)));
    installed.or_else(|_| read(&fp_path_kicad(&aisource::dir(), &l, &n))).map(|t| lf(&t)).map_err(|_| format!("Den KiCad-Footprint {}:{} gibt es nicht.", l, n))
}

// nicht installiert, sondern aus dem Netz geladen?
fn is_online(library: &str, name: &str) -> bool {
    !kicad_share().map(|s| fp_path_kicad(&s, library, name).is_file()).unwrap_or(false)
}

fn fp_path_kicad(share: &Path, library: &str, name: &str) -> PathBuf {
    share.join("footprints").join(format!("{}.pretty", library)).join(format!("{}.kicad_mod", name))
}

// ================================================================== Duplikate
#[derive(Serialize, Clone)]
pub struct Hit {
    pub library: String,
    pub symbol: String,
    pub field: String,
}

// LCSC-Nummer oder MPN schon vorhanden (auch als 2. oder 3. Quelle)? Standardtypen wie BSS123 gibt es unter derselben
// MPN von vielen Herstellern. Dieselbe MPN zählt deshalb nur beim selben Hersteller oder wenn einer der beiden fehlt.
pub fn find_part(lib: &Path, lcsc: &str, mpn: &str, maker: &str) -> Option<Hit> {
    find_source(lib, |p, n| same_text(source(p, "LCSC", n), lcsc))
        .or_else(|| find_source(lib, |p, n| {
            let m = source(p, "Manufacturer", n);
            same_text(source(p, "MPN", n), mpn) && (m.trim().is_empty() || maker.trim().is_empty() || same_maker(m, maker))
        }).map(|h| Hit { field: h.field.replace("LCSC", "MPN"), ..h }))
}

// Bauteil eines anderen Herstellers mit derselben MPN, dazu dessen Name
pub fn same_mpn(lib: &Path, mpn: &str, maker: &str) -> Option<(Hit, String)> {
    let mut found = String::new();
    let h = find_source(lib, |p, n| {
        let m = source(p, "Manufacturer", n);
        let hit = same_text(source(p, "MPN", n), mpn) && !m.trim().is_empty() && !same_maker(m, maker);
        if hit {
            found = m.trim().to_string();
        }
        hit
    })?;
    Some((Hit { field: h.field.replace("LCSC", "MPN"), ..h }, found))
}

fn same_text(a: &str, b: &str) -> bool {
    let norm = |x: &str| x.split_whitespace().collect::<String>().to_uppercase();
    !norm(b).is_empty() && norm(a) == norm(b)
}

fn source<'a>(p: &'a library::Part, key: &str, n: u8) -> &'a str {
    let k = if n == 1 { key.to_string() } else { format!("{} {}", key, n) };
    p.props.get(&k).map(|v| v.as_str()).unwrap_or("")
}

fn find_source(lib: &Path, mut hit: impl FnMut(&library::Part, u8) -> bool) -> Option<Hit> {
    library::scan(lib).parts.iter().find_map(|p| {
        let n = (1..=3).find(|n| hit(p, *n))?;
        let field = if n == 1 { "LCSC".to_string() } else { format!("LCSC {}", n) };
        Some(Hit { library: p.library.clone(), symbol: p.symbol.clone(), field })
    })
}

pub fn part_props(lib: &Path, library: &str, symbol: &str) -> Result<std::collections::HashMap<String, String>, String> {
    let library = known_library(lib, library)?;
    let mut parts = library::parse_symbols(&read(&sym_path(lib, &library))?, &library);
    parts.retain(|p| p.symbol == symbol);
    lifecycle::overlay(&mut parts);
    crate::arrange::resolve(lib, &mut parts);
    parts
        .into_iter()
        .next()
        .map(|p| p.props)
        .ok_or_else(|| format!("Das Symbol „{}“ gibt es in {} nicht.", symbol, library))
}

// ist die Quelle n (2 oder 3) am Symbol schon belegt?
pub fn source_used(props: &std::collections::HashMap<String, String>, n: u8) -> bool {
    ["Manufacturer", "MPN", "LCSC", "Mouser"].iter().any(|k| props.get(&format!("{} {}", k, n)).map(|v| !v.trim().is_empty()).unwrap_or(false))
}

// ================================================================== Daten von LCSC und Mouser
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Facts {
    pub lcsc: String,
    pub model: String,
    pub maker: String,
    pub price: String,          // „0.0801 €“ oder leer
    pub stock: String,          // „7570 (22.12.2026)“ oder leer
    pub lcsc_status: String,    // Mass Production, NRND, EOL
    pub mouser_number: String,  // leer: nicht gefunden oder kein Schlüssel
    pub mouser_model: String,
    pub mouser_maker: String,
    pub mouser_price: String,
    pub mouser_stock: String,
    pub mouser_status: String,
    pub mouser_note: String,    // Grund, wenn es keine Mouser-Daten gibt
    pub date: String,           // TT.MM.JJJJ
    pub qty: u32,
    pub web: bool,              // LCSC führt das Bauteil nicht: Angaben aus dem Web, vom Nutzer bestätigt
}

// Preis der höchsten Staffel, die qty nicht überschreitet (wie Check_Prices.ps1), nur in Euro
pub fn lcsc_price(j: &serde_json::Value, qty: u32) -> String {
    if j["currencyType"].as_str() != Some("EUR") {
        return String::new();
    }
    let num = |v: &serde_json::Value| v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()));
    let mut l: Vec<(f64, f64)> =
        j["productPriceList"].as_array().into_iter().flatten().filter_map(|x| Some((num(&x["ladder"])?, num(&x["currencyPrice"])?))).collect();
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    let best = l.iter().filter(|x| x.0 <= qty as f64).next_back().or_else(|| l.first());
    best.map(|x| format!("{:.4} €", x.1)).unwrap_or_default()
}

// Preis von Mouser („0,126 €“, „1.234,50 €“), nur in Euro
pub fn mouser_price(j: &serde_json::Value, qty: u32) -> String {
    let parse = |s: &str| -> Option<f64> {
        let x: String = s.chars().filter(|c| c.is_ascii_digit() || ",.".contains(*c)).collect();
        let comma = x.rfind(',').map(|i| i as i64).unwrap_or(-1) > x.rfind('.').map(|i| i as i64).unwrap_or(-1);
        if comma { x.replace('.', "").replace(',', ".") } else { x.replace(',', "") }.parse().ok()
    };
    let mut l: Vec<(u64, f64)> = j["breaks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| x["currency"].as_str() == Some("EUR"))
        .filter_map(|x| Some((x["qty"].as_u64()?, parse(x["price"].as_str()?)?)))
        .collect();
    l.sort_by_key(|x| x.0);
    let best = l.iter().filter(|x| x.0 <= qty as u64).next_back().or_else(|| l.first());
    best.map(|x| format!("{:.4} €", x.1)).unwrap_or_default()
}

fn worse<'a>(a: &'a str, b: &'a str) -> bool {
    let r = |s: &str| match s {
        "EOL" => 2,
        "NRND" => 1,
        _ => 0,
    };
    r(b) > r(a)
}

// ähnlich genug für denselben Hersteller: „YAGEO“ und „Yageo Group“, „onsemi“ und „ON Semiconductor“
fn same_maker(a: &str, b: &str) -> bool {
    let w = |s: &str| {
        let first = s.split(|c: char| !c.is_alphanumeric()).find(|x| !x.is_empty()).unwrap_or("").to_lowercase();
        match first.as_str() {
            "on" => "onsemi".to_string(),
            "stmicroelectronics" => "st".to_string(),
            "texas" => "ti".to_string(),
            "alpha" => "aos".to_string(),
            _ => first,
        }
    };
    !w(a).is_empty() && w(a) == w(b)
}

impl Facts {
    // Treffer bei Mouser ist sicher dasselbe Teil: Herstellernummer und Hersteller stimmen überein
    pub fn mouser_same(&self) -> bool {
        let n = |s: &str| s.chars().filter(|c| !c.is_whitespace() && *c != '-').collect::<String>().to_uppercase();
        !self.mouser_number.is_empty() && !self.model.is_empty() && n(&self.model) == n(&self.mouser_model) && same_maker(&self.maker, &self.mouser_maker)
    }

    // Bezeichnung in Texten: LCSC-Nummer, sonst Hersteller und Herstellernummer
    pub fn label(&self) -> String {
        if self.lcsc.is_empty() { format!("{} {}", self.maker, self.model).trim().to_string() } else { self.lcsc.clone() }
    }

    fn lifecycle(&self, mouser: bool) -> (String, String) {
        // Ohne LCSC kennt nur Mouser den Status
        if self.web {
            return if mouser && !self.mouser_status.is_empty() { (self.mouser_status.clone(), format!("Mouser ({})", self.date)) } else { Default::default() };
        }
        let l = if self.lcsc_status.is_empty() { "Mass Production" } else { &self.lcsc_status };
        if mouser && worse(l, &self.mouser_status) {
            (self.mouser_status.clone(), format!("Mouser ({})", self.date))
        } else {
            (l.to_string(), format!("LCSC ({})", self.date))
        }
    }
}

// ================================================================== Angaben der KI
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Field {
    pub name: String,
    pub value: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Position {
    pub field: String,
    pub x: f64,
    pub y: f64,
    pub rotation: f64,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Graphics {
    pub source: String,  // style | template | library | kicad | pins | custom
    pub library: String,
    pub symbol: String,
    pub pins: Vec<PinSpec>, // bei pins: Das Programm zeichnet Rechteck und Pins
    pub graphic_items: String,
    pub pin_items: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Source {
    pub source: String,
    pub library: String,
    pub name: String,
    pub content: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Pin {
    pub number: String,
    pub name: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct PartSpec {
    pub library: String,
    pub symbol_name: String,
    pub style_library: String,
    pub style_symbol: String,
    pub graphics: Graphics,
    pub fields: Vec<Field>,
    pub omitted_fields: Vec<String>,
    pub positions: Vec<Position>,
    pub footprint: Source,
    pub model: Source,
    pub datasheet_file: String,
    pub datasheet_existing: String,
    pub mouser_confirmed: bool,
    pub datasheet_pins: Vec<Pin>,
    pub unconnected_pads: Vec<String>,
    pub uncertain: Vec<String>,
    pub report: String,
    #[serde(skip)]
    pub from_template: bool, // Symbol unverändert von einem vorhandenen Bauteil derselben Art
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct SourceSpec {
    pub manufacturer: String,
    pub mpn: String,
    pub datasheet_file: String,
    pub mouser_confirmed: bool,
    pub package_check: String,
    pub pinout_check: String,
    pub differences: Vec<String>,
    pub uncertain: Vec<String>,
    pub report: String,
}

// Rahmen des Auftrags
#[derive(Clone)]
pub struct Order {
    pub lib: PathBuf,
    pub facts: Facts,
    pub slot: u8,                   // 1 = Neuanlage, 2 oder 3 = weitere Quelle
    pub target: (String, String),   // vorhandenes Bauteil bei slot > 1
    pub new_library: Option<String>, // vom Nutzer genehmigte neue Bibliothek
    pub sheet: Option<PathBuf>,     // geladenes Datenblatt
    pub sheet_url: String,
    pub stage: PathBuf,
    pub own: Vec<crate::aiown::OwnFile>, // eigene Dateien des Nutzers für die KI, kommen nicht in die Library
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Check {
    pub state: String, // ok | warn
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Row {
    pub name: String,
    pub value: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct PinRow {
    pub number: String,
    pub symbol: String,
    pub datasheet: String,
}

// geprüftes Ergebnis für die Vorschau; gespeichert wird erst mit commit()
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Draft {
    pub slot: u8,
    pub library: String,
    pub new_library: bool,
    pub symbol: String,
    pub fields: Vec<Row>,
    pub footprint: String,
    pub pins: Vec<PinRow>,
    pub origin: Vec<Row>,
    pub checks: Vec<Check>,
    pub uncertain: Vec<String>,
    pub report: String,
    pub symbol_svg: String,
    pub footprint_svg: String,
    #[serde(skip)]
    pub block: String,
    #[serde(skip)]
    pub files: Vec<(PathBuf, PathBuf)>, // Zwischenordner -> Library
    #[serde(skip)]
    pub stage: PathBuf, // Zwischenordner mit Symbol und Footprint
    pub existing: bool, // vorhandenes Bauteil der Library, das geändert wird
    pub fp_library: String, // Bibliothek des Footprints, leer: die des Symbols
    #[serde(skip)]
    pub original: String, // Symbolblock beim Öffnen (nur vorhandenes Bauteil)
    #[serde(skip)]
    pub overwrite: Option<(PathBuf, String)>, // Footprint, der nur zu diesem Bauteil gehört, mit seinem Inhalt beim Öffnen
    pub changes: Vec<Row>, // Änderungswünsche des Nutzers und was die KI daraus gemacht hat
}

// Felder, die das Programm selbst einträgt
pub(crate) fn is_program_field(k: &str) -> bool {
    matches!(k, "Footprint" | "Datasheet" | "Datasheet 1" | "Datasheet URL" | "LCSC" | "Mouser" | "Part Status" | crate::dates::CREATED | crate::dates::MODIFIED)
        || k.starts_with("Lifecycle")
        || k.starts_with("Price")
        || k.starts_with("Stock")
}

pub(crate) fn is_other_source(k: &str) -> bool {
    // bis 0.3.9 stand das Datenblatt der Hauptquelle bei mehreren Quellen in einem eigenen Feld (arrange.rs)
    k == crate::arrange::MAIN_SHEET
        || [" 2", " 3"].iter().any(|n| k.ends_with(n) || k.contains(&format!("{} ", n)))
        && ["Manufacturer", "MPN", "LCSC", "Mouser", "Datasheet", "Price", "Stock", "Lifecycle"].iter().any(|p| k.starts_with(p))
}

const ORDER_HEAD: [&str; 8] = ["Reference", "Value", "Footprint", "Datasheet", "Description", "Datasheet URL", "MPN", "Manufacturer"];

const DEFAULT_PROP: &str = "(property \"X\" \"\"\n\t\t\t(at 0 0 0)\n\t\t\t(show_name no)\n\t\t\t(do_not_autoplace no)\n\t\t\t(hide yes)\n\t\t\t(effects\n\t\t\t\t(font\n\t\t\t\t\t(size 1.016 1.016)\n\t\t\t\t)\n\t\t\t)\n\t\t)";

// Feld aus dem Muster eines vorhandenen Feldes: Name und Wert ersetzen, Darstellung behalten
pub(crate) fn prop_from(pattern: &str, name: &str, value: &str) -> String {
    let after = {
        let n = format!("\"{}\"", esc(&arg(pattern)));
        let i = pattern.find(&n).map(|i| i + n.len()).unwrap_or(0);
        let v = format!("\"{}\"", esc(&second_arg(pattern)));
        pattern[i..].find(&v).map(|j| i + j + v.len()).unwrap_or(i)
    };
    format!("(property \"{}\" \"{}\"{}", esc(name), esc(value), &pattern[after..])
}

fn set_position(prop: &str, p: &Position) -> String {
    match children(prop).into_iter().find(|(h, _)| *h == "at") {
        Some((_, at)) => prop.replacen(at, &format!("(at {} {} {})", p.x, p.y, p.rotation), 1),
        None => prop.to_string(),
    }
}

// Referenz und Wert eines gezeichneten Symbols: sichtbar, mittig, schwarz und größer als die Pinnamen
fn in_frame(prop: &str) -> String {
    let mut p = prop.to_string();
    for (h, x) in children(prop) {
        if h == "effects" {
            p = p.replacen(x, &format!("(effects\n\t\t\t\t(font\n\t\t\t\t\t(size {0} {0})\n\t\t\t\t\t(color 0 0 0 1)\n\t\t\t\t)\n\t\t\t)", aidraw::TEXT), 1);
        } else if h == "hide" {
            p = p.replacen(x, "(hide no)", 1);
        }
    }
    p
}

// ================================================================== Symbol zusammensetzen
struct Built {
    block: String,
    fields: Vec<Row>,
    origin: String,
}

// pads: Pads des Footprints, für die Pinnummern fester Schaltzeichen
fn build_symbol(o: &Order, s: &PartSpec, program: &[(String, String)], pads: &BTreeSet<String>) -> Result<Built, String> {
    let name = s.symbol_name.trim();
    let style_lib = if s.style_library.trim().is_empty() { &s.library } else { &s.style_library };
    let style = symbol_block(&o.lib, style_lib, s.style_symbol.trim()).map_err(|e| format!("style_symbol: {}", e))?;
    let sc = children(&style);
    if sc.iter().any(|(h, _)| *h == "extends") {
        return Err("Das Vorlagensymbol ist von einem anderen abgeleitet. Bitte ein eigenständiges Symbol als Vorlage nehmen.".into());
    }

    // Grafik und Pins
    let g = &s.graphics;
    // mitgelieferte Vorlage: Nummern aus dem Datenblatt, Lage und Schrift der sichtbaren Felder wie in der Vorlage
    let from_library = libraries(&o.lib).iter().any(|l| l == style_lib.trim());
    let template = match g.source.as_str() {
        "template" => {
            let kind = if g.library.trim().is_empty() { &s.library } else { &g.library };
            Some(aitemplate::find(kind, &g.symbol).ok_or_else(|| format!("graphics.symbol: Die Vorlage „{}“ gibt es nicht.", g.symbol))?)
        }
        "" | "style" if !from_library => aitemplate::find(style_lib, &s.style_symbol),
        _ => None,
    };
    let template = template.map(|t| aitemplate::numbered(&t, &s.datasheet_pins, pads).map(|b| (t.label(), b))).transpose()?;
    let from_block = |block: &str| -> Vec<String> {
        children(block)
            .into_iter()
            .filter(|(h, _)| *h == "symbol")
            .map(|(_, x)| {
                let n = arg(x);
                // „<Name>_0_1“: die beiden Nummern am Ende bleiben
                let mut it = n.rsplitn(3, '_');
                let (b, a) = (it.next().unwrap_or("1"), it.next().unwrap_or("1"));
                x.replacen(&format!("\"{}\"", esc(&n)), &format!("\"{}_{}_{}\"", esc(name), a, b), 1)
            })
            .collect()
    };
    let flags = |block: &str| -> Vec<String> { children(block).into_iter().filter(|(h, _)| matches!(*h, "pin_numbers" | "pin_names")).map(|(_, x)| x.to_string()).collect() };
    let mut positions = s.positions.clone();
    let mut framed = false; // Referenz und Wert stehen groß im Rahmen
    let (subs, pin_flags, origin) = match g.source.as_str() {
        _ if template.is_some() => {
            positions.clear();
            let (label, b) = template.as_ref().unwrap();
            (from_block(b), flags(b), format!("mitgelieferte Vorlage, {}", label))
        }
        "pins" => {
            let text = |k: &str| s.fields.iter().find(|f| f.name.trim() == k).map(|f| f.value.trim()).unwrap_or_default();
            let d = aidraw::symbol(&g.pins, s.library == "Microcontroller", text("Reference"), text("Value"))?;
            framed = true;
            positions.retain(|p| !d.positions.iter().any(|x| x.field == p.field.trim()));
            positions.extend(d.positions);
            let subs = vec![format!("(symbol \"{0}_0_1\"\n\t\t\t{1}\n\t\t)", esc(name), d.graphics), format!("(symbol \"{0}_1_1\"\n\t\t\t{1}\n\t\t)", esc(name), d.pins.trim_end())];
            (subs, Vec::new(), "vom Programm aus der Pinliste gezeichnet".to_string())
        }
        "" | "style" => (from_block(&style), flags(&style), format!("Library, von {}:{}", style_lib, s.style_symbol)),
        "library" => {
            let b = symbol_block(&o.lib, &g.library, g.symbol.trim())?;
            (from_block(&b), flags(&b), format!("Library, von {}:{}", g.library, g.symbol))
        }
        "kicad" => {
            let b = read_kicad_symbol(&g.library, g.symbol.trim())?;
            (from_block(&b), flags(&b), format!("KiCad, von {}:{}", g.library, g.symbol))
        }
        "custom" => {
            let items = |t: &str, what: &str, allowed: &[&str]| -> Result<String, String> {
                let v = lists(t).map_err(|e| format!("graphics.{}: {}", what, e))?;
                if let Some(x) = v.iter().find(|x| !allowed.contains(&head(x))) {
                    return Err(format!("graphics.{}: „({} …“ ist hier nicht erlaubt.", what, head(x)));
                }
                Ok(v.iter().map(|x| format!("\n\t\t\t{}", x)).collect())
            };
            let gi = items(&g.graphic_items, "graphic_items", &["rectangle", "polyline", "circle", "arc", "bezier", "text"])?;
            let pi = items(&g.pin_items, "pin_items", &["pin"])?;
            if pi.is_empty() {
                return Err("graphics.pin_items ist leer. Das Symbol braucht Pins.".into());
            }
            let subs = vec![format!("(symbol \"{0}_0_1\"{1}\n\t\t)", esc(name), gi), format!("(symbol \"{0}_1_1\"{1}\n\t\t)", esc(name), pi)];
            (subs, flags(&style), "nach Datenblatt erstellt".to_string())
        }
        x => return Err(format!("graphics.source „{}“ ist unbekannt (style, template, library, kicad, pins oder custom).", x)),
    };
    if subs.is_empty() {
        return Err("Die gewählte Grafik enthält keine Untersymbole.".into());
    }

    // Werte: Programmfelder und Felder der KI
    let mut values: Vec<(String, String)> = Vec::new();
    for f in &s.fields {
        let k = f.name.trim().to_string();
        if k.is_empty() || is_program_field(&k) || is_other_source(&k) {
            continue;
        }
        if values.iter().any(|v| v.0 == k) {
            return Err(format!("Das Feld „{}“ kommt doppelt vor.", k));
        }
        values.push((k, f.value.trim().to_string()));
    }
    let ai_order: Vec<String> = values.iter().map(|v| v.0.clone()).collect();
    values.extend(program.iter().cloned());

    // Felder der Vorlage in ihrer Reihenfolge; Preisfelder heißen je nach Staffel anders
    let price = format!("Price LCSC (EUR, {} pcs)", o.facts.qty);
    let mprice = format!("Price Mouser (EUR, {} pcs)", o.facts.qty);
    let canon = |k: &str| {
        if k.starts_with("Price Mouser (") {
            mprice.clone()
        } else if k.starts_with("Price LCSC (") || k.starts_with("Price (") {
            price.clone()
        } else {
            k.to_string()
        }
    };
    let style_props: Vec<(String, String, String)> =
        sc.iter().filter(|(h, _)| *h == "property").map(|(_, x)| (canon(&arg(x)), second_arg(x), x.to_string())).filter(|x| !is_other_source(&x.0)).collect();
    let mut missing: Vec<String> = Vec::new();
    for k in ["Reference", "Value", "Description", "MPN", "Manufacturer", "Package", "ki_keywords", "ki_fp_filters"] {
        if !values.iter().any(|v| v.0 == k && !v.1.is_empty()) {
            missing.push(k.to_string());
        }
    }
    for (k, _, _) in &style_props {
        if !is_program_field(k) && !values.iter().any(|v| &v.0 == k) && !s.omitted_fields.iter().any(|x| x.trim() == k) && !missing.contains(k) {
            missing.push(k.clone());
        }
    }
    if !missing.is_empty() {
        return Err(format!(
            "Es fehlen Felder: {}. Unbekannte Werte als „see datasheet“ oder „n/a“ eintragen. Passt ein Feld der Vorlage nicht zu diesem Bauteil, seinen Namen unter omitted_fields angeben.",
            missing.join(", ")
        ));
    }
    // Platzhalter der mitgelieferten Vorlagen („<Reference>“) dürfen nicht im Symbol landen
    if let Some((k, v)) = values.iter().find(|(k, v)| *v == format!("<{}>", k)) {
        return Err(format!("Das Feld „{}“ enthält noch den Platzhalter {} der Vorlage.", k, v));
    }
    let reference = values.iter().find(|v| v.0 == "Reference").map(|v| v.1.as_str()).unwrap_or_default();
    if crate::airef::clean(reference).as_deref() != Some(reference) {
        return Err(format!("„{}“ ist kein gültiger Referenzpräfix. Im Feld Reference nur die Buchstaben angeben, z. B. Q, R oder U.", reference));
    }
    // Reste der Vorlage
    let style_val = |k: &str| style_props.iter().find(|x| x.0 == k).map(|x| x.1.clone()).unwrap_or_default();
    let val = |k: &str| values.iter().find(|x| x.0 == k).map(|x| x.1.clone()).unwrap_or_default();
    for k in ["MPN", "Description", "ki_keywords"] {
        if !val(k).is_empty() && val(k) == style_val(k) {
            return Err(format!("Das Feld „{}“ hat noch den Wert der Vorlage.", k));
        }
    }
    let old = style_val("MPN");
    if old.len() >= 5 && !val("MPN").contains(&old) {
        if let Some((k, _)) = values.iter().find(|(k, v)| k != "Footprint" && k != "ki_fp_filters" && v.contains(&old)) {
            return Err(format!("Im Feld „{}“ steht noch die Herstellernummer der Vorlage ({}).", k, old));
        }
    }

    // Reihenfolge: Vorlage, übliche Kopffelder, dann die Reihenfolge der KI
    let mut order: Vec<String> = Vec::new();
    for (k, _, _) in &style_props {
        if values.iter().any(|v| &v.0 == k) && !order.contains(k) {
            order.push(k.clone());
        }
    }
    let mut usual: Vec<String> = ORDER_HEAD.iter().map(|x| x.to_string()).collect();
    usual.extend(["LCSC", &price, "Stock (LCSC)", "Mouser", &mprice, "Stock (Mouser)", "Lifecycle", "Lifecycle Source", "Package"].iter().map(|x| x.to_string()));
    let insert = |order: &mut Vec<String>, list: &[String]| {
        for (i, k) in list.iter().enumerate() {
            if order.contains(k) || !values.iter().any(|v| &v.0 == k) {
                continue;
            }
            let at = list[..i].iter().rev().find_map(|p| order.iter().position(|x| x == p)).map(|p| p + 1).unwrap_or(0);
            order.insert(at, k.clone());
        }
    };
    insert(&mut order, &usual);
    insert(&mut order, &ai_order);

    // unsichtbares Musterfeld für alles, was die Vorlage nicht hat
    let hidden = style_props.iter().find(|x| x.0 == "MPN" && x.2.contains("(hide yes)")).or_else(|| style_props.iter().find(|x| x.0 == "Manufacturer" && x.2.contains("(hide yes)")));
    let hidden = hidden.map(|x| x.2.clone()).unwrap_or_else(|| DEFAULT_PROP.to_string());
    let mut out = format!("(symbol \"{}\"", esc(name));
    for f in &pin_flags {
        out.push_str(&format!("\n\t\t{}", f));
    }
    for (h, x) in &sc {
        if !matches!(*h, "property" | "symbol" | "pin_numbers" | "pin_names" | "embedded_fonts" | "embedded_files") {
            out.push_str(&format!("\n\t\t{}", x));
        }
    }
    let shown: Vec<(String, String)> = template.iter().flat_map(|(_, b)| children(b)).filter(|(h, _)| *h == "property").map(|(_, x)| (arg(x), x.to_string())).collect();
    let mut rows = Vec::new();
    for k in &order {
        let v = val(k);
        let pat = shown.iter().find(|x| &x.0 == k).map(|x| x.1.as_str()).or_else(|| style_props.iter().find(|x| &x.0 == k).map(|x| x.2.as_str())).unwrap_or(&hidden);
        let mut p = prop_from(pat, k, &v);
        if let Some(pos) = positions.iter().find(|x| x.field.trim() == k) {
            p = set_position(&p, pos);
            if framed && matches!(k.as_str(), "Reference" | "Value") {
                p = in_frame(&p);
            }
        }
        // die Herkunft des Status steht nicht im Symbol, sondern in den Daten des Programms
        if !lifecycle::is_private(k) {
            out.push_str(&format!("\n\t\t{}", p));
        }
        rows.push(Row { name: k.clone(), value: v });
    }
    if let Some(p) = positions.iter().find(|p| !order.iter().any(|k| k == p.field.trim())) {
        return Err(format!("positions: Das Feld „{}“ gibt es nicht.", p.field));
    }
    for x in subs {
        out.push_str(&format!("\n\t\t{}", x));
    }
    if sc.iter().any(|(h, _)| *h == "embedded_fonts") {
        out.push_str("\n\t\t(embedded_fonts no)");
    }
    out.push_str("\n\t)");
    let out = crate::arrange::sort_fields(&out);
    single_list(&out).map_err(|e| format!("Symbol: {}", e))?;
    Ok(Built { block: out, fields: rows, origin })
}

// ================================================================== Footprint und 3D-Modell
pub(crate) struct Fp {
    pub name: String,
    pub text: String,
    pub origin: String,
    pub model: String,
}

fn model_node(path: &str) -> String {
    format!("(model \"{}\"\n\t\t(offset\n\t\t\t(xyz 0 0 0)\n\t\t)\n\t\t(scale\n\t\t\t(xyz 1 1 1)\n\t\t)\n\t\t(rotate\n\t\t\t(xyz 0 0 0)\n\t\t)\n\t)", esc(path))
}

fn put_file(o: &Order, files: &mut Vec<(PathBuf, PathBuf)>, dest: PathBuf, data: Vec<u8>, what: &str) -> Result<(), String> {
    if dest.is_file() {
        let same = fs::read(&dest).map(|x| x == data || String::from_utf8_lossy(&x).replace("\r\n", "\n") == String::from_utf8_lossy(&data).replace("\r\n", "\n")).unwrap_or(false);
        if !same {
            return Err(format!(
                "{}: Die Datei {} gibt es schon mit anderem Inhalt. Sie wird nicht überschrieben. Bitte die vorhandene verwenden oder einen anderen Namen wählen.",
                what,
                dest.strip_prefix(&o.lib).unwrap_or(&dest).display()
            ));
        }
    }
    let st = o.stage.join(dest.strip_prefix(&o.lib).map_err(|_| "Ungültiger Zielordner.")?);
    write_new(&st, &data)?;
    if !dest.is_file() {
        files.push((st, dest));
    }
    Ok(())
}

pub(crate) fn build_footprint(o: &Order, s: &PartSpec, files: &mut Vec<(PathBuf, PathBuf)>, checks: &mut Vec<Check>) -> Result<Fp, String> {
    let f = &s.footprint;
    let mut warn = |t: String| checks.push(Check { state: "warn".into(), text: t });
    let mut name = safe_name(f.name.trim().trim_end_matches(".kicad_mod"), "footprint.name")?;
    let from_own = |l: &str| read(&fp_path(&o.lib, l, &name)).map(|t| lf(&t)).map_err(|_| format!("footprint: {}:{} gibt es in der Library nicht.", l, name));
    let (mut text, origin) = match f.source.as_str() {
        "library" => {
            let l = if f.library.trim().is_empty() { s.library.clone() } else { safe_name(&f.library, "footprint.library")? };
            (from_own(&l)?, if l == s.library { "Library".to_string() } else { format!("Library, aus {}", l) })
        }
        "kicad" => {
            let t = read_kicad_footprint(&f.library, &name)?;
            if f.library == aisource::EASYEDA {
                warn("Der Footprint stammt von EasyEDA/LCSC und ist nicht garantiert richtig. Bitte mit dem Datenblatt vergleichen.".into());
                (t, "EasyEDA/LCSC, umgewandelt".to_string())
            } else {
                (t, format!("{}, aus {}", if is_online(&f.library, &name) { "KiCad online" } else { "KiCad" }, f.library))
            }
        }
        "custom" => {
            let t = lf(single_list(&f.content).map_err(|e| format!("footprint.content: {}", e))?);
            if head(&t) != "footprint" {
                return Err("footprint.content muss mit (footprint \"<Name>\" beginnen.".into());
            }
            name = safe_name(&arg(&t), "footprint")?;
            if fp_path(&o.lib, &s.library, &name).is_file() {
                return Err(format!("footprint: „{}“ gibt es in {} schon. Bitte mit source „library“ verwenden oder anders benennen.", name, s.library));
            }
            (t, "nach Datenblatt erstellt".to_string())
        }
        x => return Err(format!("footprint.source „{}“ ist unbekannt (library, kicad oder custom).", x)),
    };
    if pads_of(&text).is_empty() {
        return Err("Der Footprint hat keine nummerierten Pads.".into());
    }
    let dest = fp_path(&o.lib, &s.library, &name);
    let m = &s.model;
    let own_ref = |file: &str| format!("${{KICAD_LIBRARY}}/3dmodels/{}.3dshapes/{}", s.library, file);
    let mut model;
    if dest.is_file() {
        // vorhandener Footprint: unverändert, auch sein 3D-Modell
        let own = lf(&read(&dest)?);
        if f.source != "library" && pads_of(&own) != pads_of(&text) {
            return Err(format!("footprint: „{}“ gibt es in {} schon, aber mit anderen Pads. Bitte einen anderen Footprint oder Namen wählen.", name, s.library));
        }
        text = own;
        let refs: Vec<String> = children(&text).into_iter().filter(|(h, _)| *h == "model").map(|(_, x)| arg(x)).collect();
        model = "Library (aus dem vorhandenen Footprint)".to_string();
        match refs.first() {
            None => {
                model = "keines".into();
                warn("Der vorhandene Footprint hat kein 3D-Modell.".into());
            }
            Some(r) => {
                let p = r.replace("${KICAD_LIBRARY}", &o.lib.to_string_lossy());
                if !Path::new(&p).is_file() {
                    warn(format!("Das 3D-Modell des vorhandenen Footprints fehlt: {}", r));
                } else if let Ok(rel) = Path::new(&p).strip_prefix(&o.lib) {
                    let _ = write_new(&o.stage.join(rel), &fs::read(&p).unwrap_or_default());
                }
            }
        }
        write_new(&o.stage.join(dest.strip_prefix(&o.lib).map_err(|e| e.to_string())?), text.as_bytes())?;
        return Ok(Fp { name, text, origin: "Library".into(), model });
    }

    // neuer Footprint in dieser Bibliothek: 3D-Modell bestimmen, dann den Pfad eintragen
    let refs: Vec<(String, String)> = children(&text).into_iter().filter(|(h, _)| *h == "model").map(|(_, x)| (arg(x), x.to_string())).collect();
    let from_kicad = |rel: &str| -> Result<(String, Vec<u8>), String> {
        let rel = rel.replace('\\', "/");
        let (d, file) = rel.split_once('/').ok_or("model.name: bitte als „Ordner.3dshapes/Datei.step“ angeben.")?;
        let (d, file) = (safe_name(d, "model.name")?, safe_name(file, "model.name")?);
        let at = |base: PathBuf| fs::read(base.join("3dmodels").join(&d).join(&file)).ok();
        kicad_share().ok().and_then(at).or_else(|| at(aisource::dir())).ok_or(()).map(|b| (file.clone(), b)).map_err(|_| format!("model: Das KiCad-Modell {}/{} ist nicht installiert.", d, file))
    };
    let place = |file: &str, data: Vec<u8>, files: &mut Vec<(PathBuf, PathBuf)>| -> Result<String, String> {
        put_file(o, files, model_path(&o.lib, &s.library, file), data, "model")?;
        Ok(own_ref(file))
    };
    let mut node: Option<String> = None;
    match m.source.as_str() {
        "" | "footprint" => match refs.first() {
            None => return Err("model: Der Footprint nennt kein 3D-Modell. Bitte library, kicad, custom oder none wählen.".into()),
            Some((r, x)) => {
                let (file, data) = match r.split_once("3DMODEL_DIR}/") {
                    Some((_, rel)) => from_kicad(rel)?,
                    None => {
                        let p = r.replace("${KICAD_LIBRARY}", &o.lib.to_string_lossy());
                        let n = Path::new(&p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        (safe_name(&n, "model")?, fs::read(&p).map_err(|_| format!("model: Das 3D-Modell {} fehlt.", r))?)
                    }
                };
                let path = place(&file, data, files)?;
                node = Some(x.replacen(&format!("\"{}\"", esc(r)), &format!("\"{}\"", esc(&path)), 1));
                model = if f.source == "kicad" { format!("KiCad, {}", file) } else { format!("Library, {}", file) };
            }
        },
        "library" => {
            let l = if m.library.trim().is_empty() { s.library.clone() } else { safe_name(&m.library, "model.library")? };
            let file = safe_name(&m.name, "model.name")?;
            let data = fs::read(model_path(&o.lib, &l, &file)).map_err(|_| format!("model: {} gibt es in {} nicht.", file, l))?;
            node = Some(model_node(&place(&file, data, files)?));
            model = format!("Library, {}", file);
        }
        "kicad" => {
            let (file, data) = from_kicad(&m.name)?;
            node = Some(model_node(&place(&file, data, files)?));
            model = format!("KiCad, {}", file);
        }
        "custom" => {
            let file = format!("{}.wrl", safe_name(m.name.trim().trim_end_matches(".wrl"), "model.name")?);
            let t = lf(m.content.trim());
            let bal = |a: char, b: char| t.matches(a).count() == t.matches(b).count();
            if !t.starts_with("#VRML V2.0 utf8") || !t.contains("Shape") || !bal('{', '}') || !bal('[', ']') {
                return Err("model.content ist keine gültige VRML-Datei (erste Zeile „#VRML V2.0 utf8“, Klammern vollständig).".into());
            }
            node = Some(model_node(&place(&file, format!("{}\n", t).into_bytes(), files)?));
            model = format!("nach Datenblatt erstellt, {}", file);
        }
        "none" => {
            model = "keines".into();
            warn("Das Bauteil bekommt kein 3D-Modell.".into());
        }
        x => return Err(format!("model.source „{}“ ist unbekannt (footprint, library, kicad, custom oder none).", x)),
    }
    for (_, x) in &refs {
        text = text.replacen(x.as_str(), "", 1);
    }
    let end = text.rfind(')').unwrap_or(text.len());
    let body = text[..end].trim_end().to_string();
    text = match node {
        Some(n) => format!("{}\n\t{}\n)\n", body, n),
        None => format!("{}\n)\n", body),
    };
    single_list(&text).map_err(|e| format!("Footprint: {}", e))?;
    put_file(o, files, dest, text.clone().into_bytes(), "footprint")?;
    Ok(Fp { name, text, origin, model })
}

// ================================================================== Datenblatt
fn stage_sheet(o: &Order, library: &str, file: &str, files: &mut Vec<(PathBuf, PathBuf)>, checks: &mut Vec<Check>) -> Result<Option<String>, String> {
    let Some(src) = &o.sheet else {
        checks.push(Check { state: "warn".into(), text: "Es gibt kein lokales Datenblatt. Bitte später von Hand ergänzen.".into() });
        return Ok(None);
    };
    let n = safe_name(file, "datasheet_file")?;
    if !n.to_lowercase().ends_with(".pdf") || !n.contains(&o.facts.lcsc) {
        return Err(if o.facts.lcsc.is_empty() { "datasheet_file: bitte <Hersteller>_<Teil>.pdf verwenden.".into() } else { format!("datasheet_file: bitte <Hersteller>_<Teil>_{}.pdf verwenden.", o.facts.lcsc) });
    }
    put_file(o, files, sheet_path(&o.lib, library, &n), fs::read(src).map_err(|e| e.to_string())?, "datasheet_file")?;
    checks.push(Check { state: "ok".into(), text: format!("Datenblatt geladen: {}", n) });
    Ok(Some(format!("${{KICAD_LIBRARY}}/datasheets/{}/{}", library, n)))
}

fn status_checks(o: &Order, mouser: bool, checks: &mut Vec<Check>) {
    let (lc, src) = o.facts.lifecycle(mouser);
    if lc != "Mass Production" && !lc.is_empty() {
        checks.push(Check { state: "warn".into(), text: format!("Status {} laut {}", lc, src) });
    }
    if o.facts.web {
        let t = if mouser { "LCSC führt das Bauteil nicht, Preis und Lager kommen von Mouser." } else { "Kein Preis und kein Lager: LCSC führt das Bauteil nicht, bei Mouser wurde es nicht gefunden." };
        checks.push(Check { state: "warn".into(), text: t.into() });
    } else if o.facts.price.is_empty() {
        checks.push(Check { state: "warn".into(), text: "LCSC nennt keinen Preis. „Preise & Lager prüfen“ trägt ihn später ein.".into() });
    }
    if !mouser {
        let why = if !o.facts.mouser_note.is_empty() { o.facts.mouser_note.clone() } else { "Hersteller oder Herstellernummer stimmen nicht überein.".into() };
        checks.push(Check { state: "warn".into(), text: format!("Ohne Mouser-Nummer: {}", why) });
    }
}

fn clear_stage(o: &Order) -> Result<(), String> {
    let _ = fs::remove_dir_all(&o.stage);
    fs::create_dir_all(&o.stage).map_err(|e| format!("{}: {}", o.stage.display(), e))
}

// ================================================================== Neuanlage prüfen
pub fn prepare_part(o: &Order, s: &PartSpec) -> Result<Draft, String> {
    clear_stage(o)?;
    let mut s = s.clone();
    s.library = safe_name(&s.library, "library")?;
    let new_library = o.new_library.as_deref() == Some(s.library.as_str()) && !libraries(&o.lib).contains(&s.library);
    if !new_library {
        known_library(&o.lib, &s.library).map_err(|e| format!("{} Für eine neue Bibliothek vorher mit ask_library fragen.", e))?;
    } else if s.library.contains(' ') {
        return Err("Der Bibliotheksname darf keine Leerzeichen enthalten.".into());
    }
    let name = s.symbol_name.trim().to_string();
    check_symbol_name(&o.lib, &name)?;
    let mpn = s.fields.iter().find(|f| f.name.trim() == "MPN").map(|f| f.value.trim().to_string()).unwrap_or_default();
    let maker = s.fields.iter().find(|f| f.name.trim() == "Manufacturer").map(|f| f.value.trim().to_string()).unwrap_or_default();
    if let Some(h) = find_part(&o.lib, &o.facts.lcsc, &mpn, if maker.is_empty() { &o.facts.maker } else { &maker }) {
        return Err(format!("Das Bauteil gibt es schon: {}:{} (Feld {}).", h.library, h.symbol, h.field));
    }
    let mouser = s.mouser_confirmed && !o.facts.mouser_number.is_empty();
    let (mut files, mut checks) = (Vec::new(), Vec::new());
    let fp = build_footprint(o, &s, &mut files, &mut checks)?;

    // Datenblatt: vorhandenes Seriendatenblatt oder die geladene Datei
    let local = if !s.datasheet_existing.trim().is_empty() {
        let n = safe_name(&s.datasheet_existing, "datasheet_existing")?;
        if !sheet_path(&o.lib, &s.library, &n).is_file() {
            return Err(format!("datasheet_existing: {} gibt es in {} nicht.", n, s.library));
        }
        checks.push(Check { state: "ok".into(), text: format!("Vorhandenes Datenblatt verwendet: {}", n) });
        Some(format!("${{KICAD_LIBRARY}}/datasheets/{}/{}", s.library, n))
    } else {
        stage_sheet(o, &s.library, &s.datasheet_file, &mut files, &mut checks)?
    };
    let f = &o.facts;
    let (lc, lcs) = f.lifecycle(mouser);
    let mut program: Vec<(String, String)> = [
        ("Footprint", format!("{}:{}", s.library, fp.name)),
        ("Datasheet", local.unwrap_or_else(|| o.sheet_url.clone())),
        ("Datasheet URL", o.sheet_url.clone()),
        ("LCSC", f.lcsc.clone()),
        ("Stock (LCSC)", f.stock.clone()),
        ("Lifecycle", lc),
        ("Lifecycle Source", lcs),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    program.push((format!("Price LCSC (EUR, {} pcs)", f.qty), f.price.clone()));
    if mouser {
        program.push(("Mouser".into(), f.mouser_number.clone()));
        program.push((format!("Price Mouser (EUR, {} pcs)", f.qty), f.mouser_price.clone()));
        program.push(("Stock (Mouser)".into(), f.mouser_stock.clone()));
    } else if f.web && f.mouser_number.is_empty() && !f.mouser_stock.is_empty() {
        program.push(("Stock (Mouser)".into(), f.mouser_stock.clone())); // „nicht gelistet“
    }
    let pads = pads_of(&fp.text);
    let b = build_symbol(o, &s, &program, &pads)?;

    // Pins gegen Pads und gegen die zweite Ablesung aus dem Datenblatt
    let pins = pins_of(&b.block);
    let nums: BTreeSet<String> = pins.iter().map(|p| p.0.clone()).collect();
    let nc: BTreeSet<String> = s.unconnected_pads.iter().map(|x| x.trim().to_string()).collect();
    let no_pin = match_pads(&nums, &pads, &nc, &fp.name)?;
    let read_again: BTreeMap<String, String> = s.datasheet_pins.iter().flat_map(|p| expand_number(p.number.trim()).into_iter().map(move |n| (n, p.name.trim().to_string()))).collect();
    if s.from_template {
        checks.push(Check { state: "ok".into(), text: format!("Symbol von {} übernommen", s.style_symbol) });
        // Transistoren: Anschlüsse der Vorlage gegen das Datenblatt
        let wrong: Vec<String> = pins.iter().filter(|p| matches!(p.1.as_str(), "G" | "S" | "D")).filter(|p| read_again.get(&p.0).map(|d| !d.to_uppercase().starts_with(p.1.as_str())).unwrap_or(false)).map(|p| format!("{} ({}, laut Datenblatt {})", p.0, p.1, read_again[&p.0])).collect();
        if !wrong.is_empty() {
            return Err(format!("Die Pinbelegung der Vorlage passt nicht zum Datenblatt: Pin {}. Bitte template_mismatch aufrufen.", wrong.join(", ")));
        }
    }
    // vorhandenes Transistor- oder Diodensymbol mit anderer Belegung: sonst sähe man den Fehler erst auf der Platine
    let wrong = aitemplate::contradictions(&pins, &read_again);
    if !wrong.is_empty() {
        return Err(format!("Die Pinbelegung des gewählten Symbols passt nicht zum Datenblatt: Pin {}. Nimm die mitgelieferte Vorlage (graphics.source „template“), das Programm setzt die Nummern aus datasheet_pins dort ein.", wrong.join(", ")));
    }
    let two = s.from_template && nums.len() <= 2;
    let lost: Vec<&String> = nums.iter().filter(|n| !read_again.contains_key(*n)).collect();
    if !lost.is_empty() && !two {
        return Err(format!("datasheet_pins: Es fehlen die Pins {}. Bitte die Pinbelegung noch einmal vollständig aus dem Datenblatt ablesen.", list_text(lost)));
    }
    checks.push(Check { state: "ok".into(), text: format!("{} Pins im Symbol passen zu {} Pads im Footprint", nums.len(), pads.len()) });
    if !no_pin.is_empty() {
        checks.push(Check { state: "warn".into(), text: format!("Pads ohne Pin: {}", no_pin.join(", ")) });
    }

    // Symbol allein in eine Bibliothek im Zwischenordner schreiben und wieder einlesen
    let head = library_head(&o.lib, if new_library { &s.style_library } else { &s.library })?;
    stage_symbol(&o.stage, &s.library, &head, &name, &b.block, &b.fields)?;
    let (symbol_svg, footprint_svg) = render(o, &s.library, &name, &format!("{}:{}", s.library, fp.name), &mut checks)?;
    if f.model.split_whitespace().collect::<String>().to_uppercase() != mpn.split_whitespace().collect::<String>().to_uppercase() && !f.model.is_empty() {
        checks.push(Check { state: "warn".into(), text: format!("{} nennt eine andere Herstellernummer: {}", if f.web { "Die Websuche" } else { "LCSC" }, f.model) });
    }
    status_checks(o, mouser, &mut checks);
    if new_library {
        checks.push(Check { state: "warn".into(), text: format!("Die Bibliothek {} wird neu angelegt und danach von selbst in KiCad eingebunden.", s.library) });
    }
    let mut rows: Vec<PinRow> = pins.iter().map(|(n, x)| PinRow { number: n.clone(), symbol: if x == "~" { String::new() } else { x.clone() }, datasheet: read_again.get(n).cloned().unwrap_or_default() }).collect();
    rows.sort_by(|a, b| pin_key(&a.number).cmp(&pin_key(&b.number)));
    rows.dedup_by(|a, b| a.number == b.number);
    if two {
        rows.clear(); // zwei Anschlüsse wie bei der Vorlage, keine Belegung zu vergleichen
    }
    Ok(Draft {
        slot: 1,
        library: s.library.clone(),
        new_library,
        symbol: name,
        fields: b.fields,
        footprint: fp.name.clone(),
        pins: rows,
        origin: vec![
            Row { name: "Symbol".into(), value: b.origin },
            Row { name: "Footprint".into(), value: format!("{} ({})", fp.name, fp.origin) },
            Row { name: "3D-Modell".into(), value: fp.model },
        ],
        checks,
        uncertain: s.uncertain.clone(),
        report: s.report.clone(),
        symbol_svg,
        footprint_svg,
        block: b.block,
        files,
        stage: o.stage.clone(),
        ..Default::default()
    })
}

// jeder Pin braucht ein Pad; Pads ohne Pin müssen genannt sein und kommen zurück
pub(crate) fn match_pads(nums: &BTreeSet<String>, pads: &BTreeSet<String>, nc: &BTreeSet<String>, footprint: &str) -> Result<Vec<String>, String> {
    let no_pad: Vec<&String> = nums.difference(pads).collect();
    if !no_pad.is_empty() {
        return Err(format!("Diese Pins haben kein Pad im Footprint {}: {}.", footprint, list_text(no_pad)));
    }
    let no_pin: Vec<String> = pads.difference(nums).cloned().collect();
    let open: Vec<&String> = no_pin.iter().filter(|x| !nc.contains(*x)).collect();
    if !open.is_empty() {
        return Err(format!("Diese Pads haben keinen Pin im Symbol: {}. Unbelegte Pads (NC) unter unconnected_pads angeben.", list_text(open)));
    }
    Ok(no_pin)
}

// Symbol allein in eine Bibliothek im Zwischenordner schreiben und zur Kontrolle wieder einlesen
pub(crate) fn stage_symbol(stage: &Path, library: &str, head: &str, name: &str, block: &str, fields: &[Row]) -> Result<(), String> {
    let p = sym_path(stage, library);
    write_new(&p, format!("{}\n\t{}\n)\n", head, block).as_bytes())?;
    let back = library::parse_symbols(&read(&p)?, library);
    if back.len() != 1 || back[0].symbol != name || fields.iter().filter(|r| !lifecycle::is_private(&r.name)).any(|r| back[0].props.get(&r.name) != Some(&r.value)) {
        return Err("Das Symbol lässt sich nicht fehlerfrei zurücklesen. Bitte Sonderzeichen in den Feldern prüfen.".into());
    }
    Ok(())
}

// Footprint aus KiCad: fehlt er in der Installation, online laden
pub(crate) fn fetch_footprint(f: &mut Source) -> Result<(), String> {
    if !matches!(f.source.as_str(), "library" | "kicad") {
        return Ok(());
    }
    split_name(&mut f.library, &mut f.name);
    if f.source != "kicad" || f.library == aisource::EASYEDA {
        return Ok(());
    }
    if f.library.is_empty() {
        f.library = library_of(&f.name)?;
    }
    if read_kicad_footprint(&f.library, &f.name).is_err() {
        aisource::kicad_get(&f.library, &f.name).map_err(|e| {
            format!("footprint: In der KiCad-Bibliothek „{}“ gibt es keinen Footprint „{}“ ({}). footprint.library enthält nur die Bibliothek, footprint.name nur den Namen, beide genau wie in der Trefferliste vor und nach dem Doppelpunkt. Mit search_kicad lässt sich der Name suchen.", f.library, f.name, e)
        })?;
    }
    Ok(())
}

// „Package_SO:HTSSOP-56“ steht in Listen und bei KiCad in einem Stück, die KI trägt es oft so in eines der Felder ein
pub(crate) fn split_name(library: &mut String, name: &mut String) {
    let clean = |t: &str, end: &str| t.trim().trim_matches(':').trim().trim_end_matches(end).to_string();
    let (mut l, mut n) = (clean(library, ".pretty"), clean(name, ".kicad_mod"));
    // der Name einer mitgelieferten Vorlage enthält selbst einen Doppelpunkt: „Transistor: N-Kanal“
    if l == TEMPLATE || n.starts_with(&format!("{}:", TEMPLATE)) {
        n = n.strip_prefix(&format!("{}:", TEMPLATE)).unwrap_or(&n).trim().to_string();
        *library = TEMPLATE.into();
        *name = n;
        return;
    }
    if let Some((a, b)) = n.clone().rsplit_once(':') {
        l = clean(a, ".pretty");
        n = clean(b, ".kicad_mod");
    } else if let Some((a, b)) = l.clone().rsplit_once(':') {
        l = clean(a, ".pretty");
        if n.is_empty() {
            n = clean(b, ".kicad_mod");
        }
    }
    *library = l;
    *name = n;
}

// Bibliothek zu einem Footprint aus KiCad, wenn die KI sie weggelassen hat
fn library_of(name: &str) -> Result<String, String> {
    let find = |v: Vec<(String, String)>| -> Vec<String> { v.into_iter().filter(|x| x.1 == name).map(|x| x.0).collect() };
    let mut v = find(kicad_footprints());
    if v.is_empty() {
        v = find(aisource::kicad_list(None, name, "").unwrap_or_default());
    }
    match &v[..] {
        [l] => Ok(l.clone()),
        [] => Err(format!("footprint.library ist leer, und den Footprint „{}“ findet das Programm in KiCad nicht. Trage in footprint.library die Bibliothek ein, zum Beispiel Package_SO, und in footprint.name den genauen Namen aus der Trefferliste.", name)),
        _ => Err(format!("footprint.library ist leer. Den Footprint „{}“ gibt es in mehreren Bibliotheken: {}. Trage eine davon in footprint.library ein.", name, v.join(", "))),
    }
}

pub(crate) fn check_symbol_name(lib: &Path, name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 120 || name.chars().any(|c| c.is_control() || "\":/\\".contains(c)) {
        return Err("symbol_name darf kein \" : / \\ enthalten.".into());
    }
    if let Some(p) = library::scan(lib).parts.iter().find(|p| p.symbol.eq_ignore_ascii_case(name)) {
        return Err(format!("Den Symbolnamen „{}“ gibt es schon in {}.", name, p.library));
    }
    Ok(())
}

pub(crate) fn pin_key(n: &str) -> (u32, String) {
    (n.parse().unwrap_or(u32::MAX), n.to_string())
}

// Kopf einer Symboldatei bis vor das erste Symbol
fn library_head(lib: &Path, library: &str) -> Result<String, String> {
    if !libraries(lib).iter().any(|l| l == library) {
        return Ok(libedit::new_head(lib));
    }
    head_of(&sym_path(lib, library))
}

pub(crate) fn head_of(file: &Path) -> Result<String, String> {
    let t = lf(&read(file)?);
    libedit::file_head(&t).ok_or_else(|| format!("{}: Die Symbolbibliothek ist beschädigt.", file.display()))
}

pub(crate) fn render(o: &Order, library: &str, symbol: &str, fp: &str, checks: &mut Vec<Check>) -> Result<(String, String), String> {
    if env::find_kicad().iter().all(|k| k.cli_exe.is_none()) {
        checks.push(Check { state: "warn".into(), text: "kicad-cli wurde nicht gefunden. Symbol und Footprint sind nicht mit KiCad geprüft.".into() });
        return Ok((String::new(), String::new()));
    }
    let a = extra::render_symbol(&o.stage, library, symbol).map_err(|e| format!("KiCad kann das Symbol nicht lesen: {}", e))?;
    let b = if fp.is_empty() { String::new() } else { extra::render_footprint(&o.stage, fp).map_err(|e| format!("KiCad kann den Footprint nicht lesen: {}", e))? };
    checks.push(Check { state: "ok".into(), text: "KiCad liest Symbol und Footprint ohne Fehler".into() });
    Ok((a, b))
}

// ================================================================== weitere Quelle prüfen
pub fn prepare_source(o: &Order, s: &SourceSpec) -> Result<Draft, String> {
    clear_stage(o)?;
    let (library, symbol) = &o.target;
    let props = part_props(&o.lib, library, symbol)?;
    if source_used(&props, o.slot) {
        return Err(format!("Die {}. Quelle von „{}“ ist schon belegt.", o.slot, symbol));
    }
    let (mpn, maker) = (s.mpn.trim(), s.manufacturer.trim());
    if mpn.is_empty() || maker.is_empty() {
        return Err("manufacturer und mpn dürfen nicht leer sein.".into());
    }
    if s.package_check.trim().is_empty() || s.pinout_check.trim().is_empty() {
        return Err("package_check und pinout_check müssen den Vergleich mit dem vorhandenen Bauteil nennen.".into());
    }
    if let Some(h) = find_part(&o.lib, &o.facts.lcsc, mpn, maker) {
        return Err(format!("Das Bauteil gibt es schon: {}:{} (Feld {}).", h.library, h.symbol, h.field));
    }
    let (n, f) = (o.slot, &o.facts);
    let mouser = s.mouser_confirmed && !f.mouser_number.is_empty();
    let (mut files, mut checks) = (Vec::new(), Vec::new());
    checks.push(Check { state: "ok".into(), text: format!("Gehäuse: {}", s.package_check.trim()) });
    checks.push(Check { state: "ok".into(), text: format!("Pinbelegung: {}", s.pinout_check.trim()) });
    let sheet = stage_sheet(o, library, &s.datasheet_file, &mut files, &mut checks)?;
    let (lc, lcs) = f.lifecycle(mouser);
    let mut rows = vec![(format!("Manufacturer {}", n), maker.to_string()), (format!("MPN {}", n), mpn.to_string())];
    if !f.lcsc.is_empty() {
        rows.push((format!("LCSC {}", n), f.lcsc.clone()));
    }
    if mouser {
        rows.push((format!("Mouser {}", n), f.mouser_number.clone()));
    }
    if let Some(d) = sheet {
        rows.push((format!("Datasheet {}", n), d));
    }
    if o.sheet_url.starts_with("http") {
        rows.push((format!("Datasheet URL {}", n), o.sheet_url.clone()));
    }
    if !f.price.is_empty() {
        rows.push((format!("Price LCSC {} (EUR, {} pcs)", n, f.qty), f.price.clone()));
    }
    if !f.stock.is_empty() {
        rows.push((format!("Stock {} (LCSC)", n), f.stock.clone()));
    }
    if mouser && !f.mouser_price.is_empty() {
        rows.push((format!("Price Mouser {} (EUR, {} pcs)", n, f.qty), f.mouser_price.clone()));
    }
    if mouser && !f.mouser_stock.is_empty() {
        rows.push((format!("Stock {} (Mouser)", n), f.mouser_stock.clone()));
    }
    if !lc.is_empty() {
        rows.push((format!("Lifecycle {}", n), lc));
        rows.push((format!("Lifecycle {} Source", n), lcs));
    }
    checks.extend(s.differences.iter().filter(|d| !d.trim().is_empty()).map(|d| Check { state: "warn".into(), text: format!("Abweichung: {}", d.trim()) }));
    status_checks(o, mouser, &mut checks);
    Ok(Draft {
        slot: n,
        library: library.clone(),
        symbol: symbol.clone(),
        fields: rows.into_iter().map(|(name, value)| Row { name, value }).collect(),
        footprint: props.get("Footprint").cloned().unwrap_or_default(),
        checks,
        uncertain: s.uncertain.clone(),
        report: s.report.clone(),
        files,
        ..Default::default()
    })
}

// ================================================================== Speichern
#[derive(Serialize)]
pub struct Saved {
    pub library: String,
    pub symbol: String,
    pub block: String,       // nur bei Neuanlage (für „Rückgängig“)
    pub files: Vec<String>,  // neu angelegte Dateien, relativ zur Library
    pub backup: String,
    pub kicad_running: bool,
    pub change: Option<Swap>, // nur bei Änderung eines vorhandenen Bauteils (für „Rückgängig“)
}

// Austausch von Symbol und Footprint eines vorhandenen Bauteils, in beide Richtungen verwendbar
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Swap {
    pub library: String,
    pub symbol: String,
    pub from: String, // Symbolblock vorher
    pub to: String,
    pub footprint: Option<FpSwap>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct FpSwap {
    pub library: String,
    pub name: String,
    pub from: String,
    pub to: String,
}

// Symbol und Footprint austauschen, aber nur, wenn sie noch dem erwarteten Stand entsprechen
pub fn swap(lib: &Path, s: &Swap) -> Result<(), String> {
    let file = sym_path(lib, &known_library(lib, &s.library)?);
    let before = fs::read_to_string(&file).map_err(|e| format!("{}: {}", file.display(), e))?;
    let (_, a, z) = extra::top_symbols(&before).into_iter().find(|x| x.0 == s.symbol).ok_or_else(|| format!("Das Symbol „{}“ gibt es in {} nicht mehr.", s.symbol, s.library))?;
    let changed = |what: &str| format!("{} wurde inzwischen an anderer Stelle geändert. In der Library bleibt alles, wie es ist.", what);
    // was das Programm beim Einlesen selbst ordnet, zählt nicht als Änderung
    if !crate::arrange::same_symbol(&before[a..=z], &s.from) {
        return Err(changed(&format!("Das Symbol „{}“", s.symbol)));
    }
    let new = crate::arrange::tidy_block(&s.to);
    if extra::top_symbols(&format!("(x\n{}\n)", new)).first().map(|x| x.0.as_str()) != Some(s.symbol.as_str()) {
        return Err("Ungültiger Symbolblock.".into());
    }
    let fp = match &s.footprint {
        Some(f) => {
            let p = fp_path(lib, &safe_name(&f.library, "Bibliothek")?, &safe_name(&f.name, "Footprint")?);
            let now = fs::read(&p).map_err(|e| format!("{}: {}", p.display(), e))?;
            if lf(&String::from_utf8_lossy(&now)) != lf(&f.from) {
                return Err(changed(&format!("Der Footprint „{}“", f.name)));
            }
            Some((p, now, f.to.as_str()))
        }
        None => None,
    };
    let eol = |old: &str, t: &str| if old.contains("\r\n") { lf(t).replace('\n', "\r\n") } else { lf(t) };
    let r = (|| -> Result<(), String> {
        if let Some((p, now, to)) = &fp {
            libedit::write_atomic(p, &eol(&String::from_utf8_lossy(now), to))?;
        }
        libedit::write_atomic(&file, &format!("{}{}{}", &before[..a], eol(&before, &new), &before[z + 1..]))?;
        // Kontrolle: alle anderen Symbole unverändert, das geänderte steht wie erwartet da
        let after = fs::read_to_string(&file).map_err(|e| e.to_string())?;
        let split = |t: &str| -> (Vec<String>, Vec<String>) {
            let (own, others): (Vec<_>, Vec<_>) = extra::top_symbols(t).into_iter().partition(|x| x.0 == s.symbol);
            let text = |v: Vec<(String, usize, usize)>| v.into_iter().map(|(_, a, b)| lf(&t[a..=b])).collect();
            (text(own), text(others))
        };
        let (own, others) = split(&after);
        if own != [new.clone()] || others != split(&before).1 {
            return Err("Die Kontrolle nach dem Schreiben ist fehlgeschlagen.".into());
        }
        Ok(())
    })();
    if r.is_err() {
        let _ = fs::write(&file, &before);
        if let Some((p, now, _)) = &fp {
            let _ = fs::write(p, now);
        }
    } else {
        crate::arrange::drop_unused_folder(lib, &s.library, &s.symbol, &before[a..=z], &new);
    }
    r
}

// Änderung an einem vorhandenen Bauteil speichern
pub fn commit_change(lib: &Path, d: &Draft, backup_dir: &Path) -> Result<Saved, String> {
    let old = d.overwrite.as_ref();
    let mut s = Swap { library: d.library.clone(), symbol: d.symbol.clone(), from: d.original.clone(), to: d.block.clone(), footprint: None };
    let mut new_files = Vec::new();
    for (from, to) in &d.files {
        let data = fs::read(from).map_err(|e| format!("{}: {}", from.display(), e))?;
        match old.filter(|o| &o.0 == to) {
            Some(o) => s.footprint = Some(FpSwap { library: d.library.clone(), name: d.footprint.clone(), from: o.1.clone(), to: String::from_utf8_lossy(&data).to_string() }),
            None if to.is_file() => return Err(format!("Die Datei {} gibt es inzwischen.", to.display())),
            None => new_files.push((to, data)),
        }
    }
    if s.from == s.to && s.footprint.is_none() {
        return Err("Es gibt noch keine Änderung zum Speichern.".into());
    }
    let saved = backup(&sym_path(lib, &d.library), backup_dir)?;
    if let Some(f) = &s.footprint {
        write_new(&saved.with_file_name(format!("{}.{}.kicad_mod", saved.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(), f.name)), f.from.as_bytes())?;
    }
    let mut made: Vec<&PathBuf> = Vec::new();
    let r = new_files
        .iter()
        .try_for_each(|(to, data)| {
            made.push(to);
            write_new(to, data)
        })
        .and_then(|_| swap(lib, &s));
    if let Err(e) = r {
        for f in &made {
            let _ = fs::remove_file(f);
        }
        return Err(e);
    }
    let rel = |p: &Path| p.strip_prefix(lib).unwrap_or(p).to_string_lossy().replace('\\', "/");
    Ok(Saved {
        library: d.library.clone(),
        symbol: d.symbol.clone(),
        block: String::new(),
        files: made.iter().map(|p| rel(p)).collect(),
        backup: saved.to_string_lossy().to_string(),
        kicad_running: !env::running_kicad().is_empty(),
        change: Some(s),
    })
}

// Sicherung der Symboldatei; die letzten 20 bleiben erhalten
fn backup(file: &Path, dir: &Path) -> Result<PathBuf, String> {
    copy_backup(file, dir, 20)
}

pub(crate) fn copy_backup(file: &Path, dir: &Path, keep: usize) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let stem = file.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
    let to = dir.join(format!("{}_{}.kicad_sym", ms, stem));
    fs::copy(file, &to).map_err(|e| format!("Die Sicherung ist fehlgeschlagen: {}", e))?;
    let mut old = file_names(dir, &["kicad_sym"]);
    while old.len() > keep {
        let _ = fs::remove_file(dir.join(old.remove(0)));
    }
    Ok(to)
}

pub fn commit(lib: &Path, d: &Draft, backup_dir: &Path) -> Result<Saved, String> {
    let file = sym_path(lib, &d.library);
    // seit der Prüfung kann sich die Library geändert haben
    let get = |k: &str| d.fields.iter().find(|r| if d.slot > 1 { r.name == format!("{} {}", k, d.slot) } else { r.name == k }).map(|r| r.value.clone()).unwrap_or_default();
    let lcsc = get("LCSC");
    let (mpn, maker) = if lcsc.is_empty() { (get("MPN"), get("Manufacturer")) } else { Default::default() };
    if let Some(h) = find_part(lib, &lcsc, &mpn, &maker) {
        return Err(format!("Das Bauteil gibt es inzwischen: {}:{}.", h.library, h.symbol));
    }
    let mut made: Vec<PathBuf> = Vec::new();
    let mut saved_copy: Option<PathBuf> = None;
    let status = lifecycle::get(&d.library, &d.symbol);
    let r = (|| -> Result<(), String> {
        // ein aufgehobener Entwurf kann älter sein als die Library
        if !file.is_file() && (d.new_library || d.slot == 1) {
            libedit::create_library(lib, &d.library)?;
            made.push(file.clone());
        } else {
            saved_copy = Some(backup(&file, backup_dir)?);
        }
        for (from, to) in &d.files {
            let data = fs::read(from).map_err(|e| format!("{}: {}", from.display(), e))?;
            if to.is_file() {
                if fs::read(to).is_ok_and(|x| x == data) {
                    continue;
                }
                return Err(format!("Die Datei {} gibt es inzwischen.", to.display()));
            }
            made.push(to.clone());
            write_new(to, &data)?;
        }
        let before = fs::read_to_string(&file).map_err(|e| format!("{}: {}", file.display(), e))?;
        if d.slot > 1 {
            let props = part_props(lib, &d.library, &d.symbol)?;
            if source_used(&props, d.slot) {
                return Err(format!("Die {}. Quelle von „{}“ ist inzwischen belegt.", d.slot, d.symbol));
            }
            let set: Vec<(String, String)> = d.fields.iter().map(|r| (r.name.clone(), r.value.clone())).collect();
            extra::set_symbol_props(lib, &[(d.library.clone(), d.symbol.clone())], &set, &[])?;
        } else {
            let end = before.rfind(')').ok_or("Die Symbolbibliothek ist beschädigt (keine schließende Klammer).")?;
            if extra::top_symbols(&before).iter().any(|x| x.0 == d.symbol) {
                return Err(format!("Das Symbol „{}“ gibt es inzwischen.", d.symbol));
            }
            let eol = if before.contains("\r\n") { "\r\n" } else { "\n" };
            let block = d.block.replace('\n', eol);
            let out = format!("{}{eol}\t{}{eol}{}", before[..end].trim_end(), block, &before[end..]);
            libedit::write_atomic(&file, &out)?;
            let (_, private) = lifecycle::split(&d.fields.iter().map(|r| (r.name.clone(), r.value.clone())).collect::<Vec<_>>());
            lifecycle::put(&d.library, &d.symbol, private.into_iter().filter(|x| !x.1.is_empty()).collect())?;
        }
        // Kontrolle: alle anderen Symbole unverändert, das neue ist da
        let after = fs::read_to_string(&file).map_err(|e| e.to_string())?;
        let others = |t: &str| -> Vec<String> { extra::top_symbols(t).into_iter().filter(|x| x.0 != d.symbol).map(|(_, a, b)| t[a..=b].to_string()).collect() };
        let props = part_props(lib, &d.library, &d.symbol)?;
        if others(&before) != others(&after) || d.fields.iter().any(|r| props.get(&r.name).map(String::as_str).unwrap_or("") != r.value) {
            return Err("Die Kontrolle nach dem Schreiben ist fehlgeschlagen.".into());
        }
        Ok(())
    })();
    if let Err(e) = r {
        // alles zurücknehmen
        if let Some(b) = &saved_copy {
            let _ = fs::copy(b, &file);
        }
        for f in &made {
            let _ = fs::remove_file(f);
        }
        let _ = lifecycle::put(&d.library, &d.symbol, status);
        return Err(e);
    }
    Ok(Saved {
        library: d.library.clone(),
        symbol: d.symbol.clone(),
        block: lifecycle::with_entry(&d.block, &lifecycle::get(&d.library, &d.symbol)),
        files: made.iter().map(|p| p.strip_prefix(lib).unwrap_or(p).to_string_lossy().replace('\\', "/")).collect(),
        backup: saved_copy.map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
        kicad_running: !env::running_kicad().is_empty(),
        change: None,
    })
}

// ================================================================== PDF
pub fn pdf_pages(p: &Path) -> Option<usize> {
    lopdf::Document::load(p).ok().map(|d| d.get_pages().len()).filter(|n| *n > 0)
}

// die genannten Seiten (ab 1) als eigenes PDF
pub fn pdf_extract(p: &Path, pages: &[usize]) -> Result<Vec<u8>, String> {
    let mut d = lopdf::Document::load(p).map_err(|e| format!("Das PDF lässt sich nicht lesen: {}", e))?;
    let all: Vec<u32> = d.get_pages().keys().copied().filter(|n| !pages.contains(&(*n as usize))).collect();
    d.delete_pages(&all);
    d.prune_objects();
    d.compress();
    let mut out = Vec::new();
    d.save_to(&mut out).map_err(|e| format!("Das PDF lässt sich nicht teilen: {}", e))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_mpn_of_another_maker_is_a_new_part() {
        let lib = std::env::temp_dir().join(format!("ked_mpn_{}", std::process::id()));
        fs::create_dir_all(lib.join("symbols")).unwrap();
        fs::write(lib.join("symbols/Transistor.kicad_sym"), "(kicad_symbol_lib\n\t(symbol \"Q_NMOS_BSS123\"\n\t\t(property \"MPN\" \"BSS123\")\n\t\t(property \"Manufacturer\" \"ON Semiconductor\")\n\t\t(property \"LCSC\" \"C1\")\n\t\t(property \"MPN 2\" \"BSS123-7-F\")\n\t\t(property \"Manufacturer 2\" \"DIODES\")\n\t\t(property \"LCSC 2\" \"C2\")\n\t)\n\t(symbol \"X\"\n\t\t(property \"MPN\" \"OHNE\")\n\t)\n)\n").unwrap();
        let field = |l: &str, m: &str, who: &str| find_part(&lib, l, m, who).map(|h| h.field);
        assert_eq!(field("C9", "BSS123", "JSCJ"), None);
        assert_eq!(field("C9", "BSS123", "onsemi").as_deref(), Some("MPN"));
        assert_eq!(field("C1", "BSS123", "JSCJ").as_deref(), Some("LCSC"));
        assert_eq!(field("C2", "", "").as_deref(), Some("LCSC 2"));
        assert_eq!(field("C9", "bss123-7-f", "Diodes Incorporated").as_deref(), Some("MPN 2"));
        // ohne Hersteller bleibt es beim Vergleich der MPN
        assert_eq!(field("C9", "BSS123", "").as_deref(), Some("MPN"));
        assert_eq!(field("C9", "OHNE", "JSCJ").as_deref(), Some("MPN"));
        assert_eq!(field("", "", ""), None);
        let (h, who) = same_mpn(&lib, "BSS123", "JSCJ").unwrap();
        assert_eq!((h.symbol.as_str(), who.as_str()), ("Q_NMOS_BSS123", "ON Semiconductor"));
        assert!(same_mpn(&lib, "BSS123", "onsemi").is_none());
        let _ = fs::remove_dir_all(&lib);
    }

    #[test]
    fn library_and_name_in_one_field() {
        let split = |l: &str, n: &str| {
            let (mut l, mut n) = (l.to_string(), n.to_string());
            split_name(&mut l, &mut n);
            (l, n)
        };
        let want = ("Package_SO".to_string(), "HTSSOP-56".to_string());
        for (l, n) in [("Package_SO", "HTSSOP-56"), ("", "Package_SO:HTSSOP-56"), (":Package_SO", "HTSSOP-56"), ("Package_SO", "Package_SO:HTSSOP-56"), ("Package_SO:HTSSOP-56", ""), ("Package_SO.pretty", "HTSSOP-56.kicad_mod"), ("", ":Package_SO:HTSSOP-56")] {
            assert_eq!(split(l, n), want, "{} {}", l, n);
        }
        assert_eq!(split("", "HTSSOP-56"), (String::new(), "HTSSOP-56".into()));
        // mitgelieferte Vorlagen bleiben ganz, sonst sind sie nicht mehr zu finden
        let t = (TEMPLATE.to_string(), "Transistor: N-Kanal".to_string());
        assert_eq!(split(TEMPLATE, "Transistor: N-Kanal"), t);
        assert_eq!(split("", "Vorlage: Transistor: N-Kanal"), t);
    }

    #[test]
    fn frame_text_is_visible_and_large() {
        let p = in_frame(&prop_from(DEFAULT_PROP, "Value", "X"));
        assert!(p.contains("(size 1.778 1.778)") && p.contains("(hide no)") && !p.contains("1.016"));
        single_list(&p).unwrap();
    }
}
