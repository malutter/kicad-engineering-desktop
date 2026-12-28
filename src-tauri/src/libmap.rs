// Beliebig aufgebautes KiCad-Repository in den Aufbau dieser Library bringen (Laden von GitHub, siehe libsync.rs).
//   arrange: Dateien am Inhalt und an der Endung erkennen, egal in welchem Ordner sie liegen, und nach symbols,
//            footprints, 3dmodels, datasheets und drawing_sheets sortieren. Die Namen der Bibliotheken kommen aus
//            sym-lib-table und fp-lib-table, sonst aus Datei- oder Ordnernamen. Alte KiCad-Bibliotheken (.lib, .mod),
//            Eagle (.lbr) und Altium (.SchLib, .PcbLib) wandelt kicad-cli um.
//   database: Datenbank-Bibliotheken (.kicad_dbl mit SQLite) nennen zu jedem Bauteil Symbol, Footprint und Felder. Jede
//            Zeile wird ein vom Symbol abgeleitetes Symbol (extends) in derselben Bibliothek.
//   link:    Verweise reparieren, die nach dem Umsortieren ins Leere gehen (Footprint, Datenblatt, 3D-Modell), und
//            Herstellernummer, LCSC-Nummer usw. auch in Feldern mit anderem Namen erkennen.
use crate::library::{self, Part};
use crate::libsync::{check_cancel, junk, read_lf, say, sound, stem, write_file, Report};
use crate::extra;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

// Datei des Repositories: Pfad ohne den obersten Ordner, abgelegt unter einem neutralen Namen
pub struct Raw {
    pub path: String,
    pub file: PathBuf,
}

#[derive(Default, Debug)]
pub struct Found {
    pub linked: usize,         // zugeordnete Footprints, Datenblätter und 3D-Modelle
    pub database: usize,       // Bauteile aus einer Datenbank-Bibliothek
    pub converted: usize,      // umgewandelte Bibliotheken anderer Formate
    pub skipped: Vec<String>,  // was nicht übernommen wurde
}

pub type Cli<'a> = &'a dyn Fn(&[&str]) -> Result<(), String>;

const MODELS: [&str; 5] = ["step", "stp", "wrl", "stpz", "wrz"];
const VAR: &str = "${KICAD_LIBRARY}/";

fn ext(p: &str) -> String {
    let n = name_of(p);
    n.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default()
}

fn name_of(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

fn dir_of(p: &str) -> &str {
    p.rsplit_once('/').map(|x| x.0).unwrap_or("")
}

// Ordnername ohne Endung wie .pretty; None, wenn der Pfad nicht in so einem Ordner liegt
fn typed_dir(p: &str, end: &str) -> Option<String> {
    dir_of(p).split('/').rev().find(|d| d.to_lowercase().ends_with(end) && d.len() > end.len()).map(|d| d[..d.len() - end.len()].to_string())
}

// Wird die Datei zum Laden gebraucht? Entscheidet nur nach dem Namen, der Inhalt wird später geprüft
pub fn wanted(p: &str) -> bool {
    let parts: Vec<&str> = p.split('/').collect();
    if parts.iter().any(|c| junk(c)) {
        return false;
    }
    let n = name_of(p).to_lowercase();
    ["sym-lib-table", "fp-lib-table"].contains(&n.as_str())
        || license(p)
        || MODELS.contains(&ext(p).as_str())
        || ["kicad_sym", "kicad_mod", "lib", "dcm", "mod", "lbr", "schlib", "pcblib", "pdf", "kicad_wks", "kicad_dbl", "sqlite", "sqlite3", "db", "db3"].contains(&ext(p).as_str())
}

fn license(p: &str) -> bool {
    !p.contains('/') && ["license", "licence", "copying"].contains(&stem(p).to_lowercase().as_str()) && ["", "txt", "md"].contains(&ext(p).as_str())
}

// Aufbau dieser Library: die Symbolbibliotheken liegen direkt in „symbols“
pub fn own_layout<'a>(mut paths: impl Iterator<Item = &'a str>) -> bool {
    paths.any(|p| p.strip_prefix("symbols/").is_some_and(|x| !x.contains('/') && !junk(x) && ext(x) == "kicad_sym"))
}

// Name, der unter Windows und als Bibliotheksname in KiCad geht
pub fn clean(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_control() || "\\/:<>\"|?*".contains(c) { '_' } else { c }).collect();
    let t = t.trim().trim_end_matches(['.', ' ']).trim_start_matches('.').to_string();
    let first = t.split('.').next().unwrap_or("").to_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&first.as_str()) || first.len() == 4 && (first.starts_with("COM") || first.starts_with("LPT")) && first.ends_with(|x: char| x.is_ascii_digit());
    if t.is_empty() || device { format!("_{}", t) } else { t }
}

fn quote(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace(['\n', '\r', '\t'], " ")
}

fn plain(s: &str) -> String {
    s.replace("\\\"", "\"").replace("\\\\", "\\")
}

fn mkdir(d: &Path) -> Result<(), String> {
    fs::create_dir_all(d).map_err(|e| format!("{}: {}", d.display(), e))
}

// ================================================================== Tabellen von KiCad
// Pfad der Bibliothek im Repository -> Name aus sym-lib-table oder fp-lib-table
fn table_names(raw: &[Raw], table: &str) -> Vec<(String, String)> {
    let mut v = Vec::new();
    for r in raw.iter().filter(|r| name_of(&r.path).eq_ignore_ascii_case(table)) {
        let Ok(t) = read_lf(&r.file) else { continue };
        let val = |s: &str, k: &str| -> Option<String> {
            let i = s.find(&format!("({} ", k))? + k.len() + 2;
            let s = s[i..].trim_start();
            Some(match s.strip_prefix('"') {
                Some(x) => x[..x.find('"')?].to_string(),
                None => s[..s.find(')')?].trim().to_string(),
            })
        };
        for l in t.split("(lib ").skip(1) {
            if let (Some(n), Some(u)) = (val(l, "name"), val(l, "uri")) {
                let u = u.replace('\\', "/");
                let u = u.rsplit_once('}').map(|x| x.1).unwrap_or(&u).trim_matches('/').to_string();
                if !n.is_empty() && !u.is_empty() {
                    v.push((u.to_lowercase(), n));
                }
            }
        }
    }
    v
}

fn table_name(t: &[(String, String)], path: &str) -> Option<String> {
    let p = path.to_lowercase();
    t.iter().find(|(u, _)| p == *u || p.ends_with(&format!("/{}", u))).map(|x| x.1.clone())
}

// ================================================================== Symbole
fn format_version(t: &str) -> u64 {
    let head: String = t.chars().take(400).collect();
    head.split("(version ").nth(1).and_then(|x| x.split(')').next()).and_then(|x| x.trim().parse().ok()).unwrap_or(0)
}

// So schreibt KiCad seit Version 8; darauf verlassen sich alle Funktionen, die Symbole ändern
fn current_format(t: &str) -> bool {
    format_version(t) >= 20231120 && (t.contains("\n\t(symbol \"") || !t.contains("(symbol "))
}

pub(crate) fn upgrade_symbols(file: &Path, cli: Cli) -> Result<bool, String> {
    if current_format(&read_lf(file)?) {
        return Ok(false);
    }
    let out = file.with_extension("neu.kicad_sym");
    let r = cli(&["sym", "upgrade", "--force", "--output", &out.to_string_lossy(), &file.to_string_lossy()]);
    let good = r.is_ok() && out.is_file() && read_lf(&out).is_ok_and(|t| sound(&t));
    if good {
        let t = read_lf(&out)?;
        write_file(file, "x.kicad_sym", t.as_bytes())?;
    }
    let _ = fs::remove_file(&out);
    Ok(good)
}

// Bibliothek fremden Formats umwandeln; Ergebnis ist der Text der neuen Bibliothek
fn convert_symbols(r: &Raw, raw: &[Raw], work: &Path, cli: Cli) -> Result<String, String> {
    let d = work.join("sym");
    let _ = fs::remove_dir_all(&d);
    mkdir(&d)?;
    let e = ext(&r.path);
    let (src, out) = (d.join(format!("in.{}", e)), d.join("out.kicad_sym"));
    fs::copy(&r.file, &src).map_err(|e| e.to_string())?;
    // Beschreibungen und Datenblätter alter Bibliotheken stehen in einer zweiten Datei
    let dcm = format!("{}.dcm", r.path.rsplit_once('.').map(|x| x.0).unwrap_or(&r.path)).to_lowercase();
    if let Some(x) = raw.iter().find(|x| x.path.to_lowercase() == dcm).filter(|_| e == "lib") {
        fs::copy(&x.file, d.join("in.dcm")).map_err(|e| e.to_string())?;
    }
    cli(&["sym", "upgrade", "--force", "--output", &out.to_string_lossy(), &src.to_string_lossy()])?;
    let t = read_lf(&out)?;
    if sound(&t) && t.contains("(symbol \"") { Ok(t) } else { Err("leer".into()) }
}

fn begins(f: &Path, what: &[&str]) -> bool {
    use std::io::Read;
    let mut b = vec![0u8; 2000];
    let n = fs::File::open(f).and_then(|mut f| f.read(&mut b)).unwrap_or(0);
    let t = String::from_utf8_lossy(&b[..n]).to_string();
    what.iter().any(|w| t.contains(w))
}

// Zwischenstände und Kopien aus Projekten sind keine eigenen Bibliotheken
fn cache(p: &str) -> bool {
    let n = stem(p).to_lowercase();
    n.ends_with("-cache") || n.ends_with(".cache") || n.contains("-rescue")
}

struct SymLib {
    nick: String,
    path: String,
    text: String,
}

fn symbols(raw: &[Raw], new: &Path, work: &Path, repo: &str, cli: Cli, out: &mut Found, r: Report) -> Result<(), String> {
    let table = table_names(raw, "sym-lib-table");
    let mut libs: Vec<SymLib> = Vec::new();
    // KiCad 10 legt große Bibliotheken als Ordner mit einer Datei je Symbol ab
    let mut folders: BTreeMap<String, Vec<&Raw>> = BTreeMap::new();
    for x in raw.iter().filter(|x| ext(&x.path) == "kicad_sym" && !cache(&x.path)) {
        if dir_of(&x.path).to_lowercase().ends_with(".kicad_symdir") {
            folders.entry(dir_of(&x.path).to_string()).or_default().push(x);
            continue;
        }
        let text = read_lf(&x.file).unwrap_or_default();
        if !sound(&text) {
            out.skipped.push(format!("beschädigt: {}", x.path));
            continue;
        }
        libs.push(SymLib { nick: table_name(&table, &x.path).unwrap_or_else(|| stem(&x.path).to_string()), path: x.path.clone(), text });
    }
    for (d, files) in folders {
        let mut head = String::new();
        let mut body = String::new();
        let mut max = 0;
        for x in files {
            let t = read_lf(&x.file).unwrap_or_default();
            let v = extra::top_symbols(&t);
            if !sound(&t) || v.is_empty() {
                out.skipped.push(format!("beschädigt: {}", x.path));
                continue;
            }
            if format_version(&t) > max {
                max = format_version(&t);
                head = t[..v[0].1].trim_end().to_string();
            }
            for (_, a, z) in v {
                body.push_str("\n\t");
                body.push_str(&t[a..=z]);
            }
        }
        if !body.is_empty() {
            let nick = table_name(&table, &d).unwrap_or_else(|| stem(&d).to_string());
            libs.push(SymLib { nick, path: d, text: format!("{}{}\n)\n", head, body) });
        }
    }
    // andere Formate nur, wenn es die Bibliothek nicht auch im heutigen gibt
    let have: BTreeSet<String> = libs.iter().map(|l| l.nick.to_lowercase()).collect();
    let old: Vec<&Raw> = raw.iter().filter(|x| !cache(&x.path) && match ext(&x.path).as_str() {
        "lib" => begins(&x.file, &["EESchema-LIBRARY"]),
        "lbr" => begins(&x.file, &["<eagle"]),
        "schlib" => true,
        _ => false,
    }).collect();
    for (n, x) in old.iter().enumerate() {
        check_cancel()?;
        say(r, "Bibliotheken werden umgewandelt", n as u64, old.len() as u64);
        let nick = table_name(&table, &x.path).unwrap_or_else(|| stem(&x.path).to_string());
        if have.contains(&nick.to_lowercase()) {
            continue;
        }
        match convert_symbols(x, raw, work, cli) {
            Ok(text) => {
                out.converted += 1;
                libs.push(SymLib { nick, path: x.path.clone(), text });
            }
            // Eagle-Bibliotheken können auch nur Footprints enthalten
            Err(e) if e == "leer" && ext(&x.path) == "lbr" => {}
            Err(_) => out.skipped.push(format!("nicht umwandelbar: {}", x.path)),
        }
    }

    // gleiche Namen: dieselbe Bibliothek für mehrere KiCad-Versionen gibt es einmal, verschiedene bekommen eigene Namen
    libs.sort_by(|a, b| format_version(&b.text).cmp(&format_version(&a.text)).then(a.path.len().cmp(&b.path.len())).then(a.path.cmp(&b.path)));
    let mut done: Vec<(String, BTreeSet<String>)> = Vec::new();
    mkdir(&new.join("symbols"))?;
    let total = libs.len() as u64;
    for (n, l) in libs.into_iter().enumerate() {
        check_cancel()?;
        say(r, "Bauelemente werden zugeordnet", n as u64, total);
        let names: BTreeSet<String> = extra::top_symbols(&l.text).into_iter().map(|x| x.0).collect();
        if names.is_empty() {
            continue;
        }
        let mut nick = clean(&l.nick);
        if let Some((_, other)) = done.iter().find(|d| d.0 == nick.to_lowercase()) {
            let both = names.intersection(other).count();
            if both * 2 >= names.len().min(other.len()) {
                if !names.is_subset(other) {
                    out.skipped.push(format!("ältere oder doppelte Fassung: {}", l.path));
                }
                continue;
            }
            let parent = dir_of(&l.path).rsplit('/').next().filter(|x| !x.is_empty()).unwrap_or(repo);
            nick = clean(&format!("{}_{}", parent, l.nick));
            let base = nick.clone();
            let mut k = 2;
            while done.iter().any(|d| d.0 == nick.to_lowercase()) {
                nick = format!("{}_{}", base, k);
                k += 1;
            }
        }
        let file = new.join("symbols").join(format!("{}.kicad_sym", nick));
        write_file(&file, "x.kicad_sym", l.text.as_bytes())?;
        // gelingt das Umschreiben nicht, bleibt die Datei, wie sie ist: KiCad liest auch ältere Formate
        let _ = upgrade_symbols(&file, cli)?;
        done.push((nick.to_lowercase(), names));
    }
    Ok(())
}

// ================================================================== Footprints
const PLAIN_DIRS: [&str; 16] = ["", "footprints", "footprint", "pcblib", "kicad_mod", "modules", "kicad", "library", "libraries", "lib", "libs", "3d", "3dmodels", "models", "step", "wrl"];

fn footprints(raw: &[Raw], new: &Path, work: &Path, repo: &str, cli: Cli, out: &mut Found, r: Report) -> Result<(), String> {
    let table = table_names(raw, "fp-lib-table");
    let mut dirs: BTreeMap<String, (String, Vec<&Raw>)> = BTreeMap::new(); // Ordner -> (Name, Dateien)
    for x in raw.iter().filter(|x| ext(&x.path) == "kicad_mod") {
        let d = dir_of(&x.path);
        let e = dirs.entry(d.to_string()).or_insert_with(|| {
            let last = d.rsplit('/').next().unwrap_or("");
            let nick = table_name(&table, d).or_else(|| typed_dir(&x.path, ".pretty")).unwrap_or_else(|| if PLAIN_DIRS.contains(&last.to_lowercase().as_str()) { repo.to_string() } else { last.to_string() });
            (nick, Vec::new())
        });
        e.1.push(x);
    }
    let have: BTreeSet<String> = dirs.values().map(|d| d.0.to_lowercase()).collect();
    // bei gleichem Namen zuerst die Fassung im neuesten Format
    let mut v: Vec<(u64, String, String, Vec<&Raw>)> = dirs.into_iter().map(|(d, (n, f))| {
        let ver = f.first().and_then(|x| fs::read(&x.file).ok()).map(|b| format_version(&String::from_utf8_lossy(&b[..b.len().min(600)]))).unwrap_or(0);
        (ver, d, n, f)
    }).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.len().cmp(&b.1.len())).then(a.1.cmp(&b.1)));
    let mut seen = BTreeSet::new();
    let total: u64 = v.iter().map(|x| x.3.len() as u64).sum();
    let mut n = 0;
    for (_, _, nick, files) in v {
        let to = format!("{}.pretty", clean(&nick));
        for x in files {
            if n % 50 == 0 {
                check_cancel()?;
                say(r, "Footprints werden zugeordnet", n, total);
            }
            n += 1;
            let f = clean(name_of(&x.path));
            if !seen.insert(format!("{}/{}", to, f).to_lowercase()) {
                continue;
            }
            let b = fs::read(&x.file).map_err(|e| e.to_string())?;
            write_file(&new.join("footprints").join(&to).join(&f), &f, &b)?;
        }
    }
    let old: Vec<&Raw> = raw.iter().filter(|x| match ext(&x.path).as_str() {
        "mod" => begins(&x.file, &["PCBNEW-LibModule"]),
        "lbr" => begins(&x.file, &["<eagle"]),
        "pcblib" => true,
        _ => false,
    }).collect();
    for (n, x) in old.iter().enumerate() {
        check_cancel()?;
        say(r, "Bibliotheken werden umgewandelt", n as u64, old.len() as u64);
        let nick = clean(&table_name(&table, &x.path).unwrap_or_else(|| stem(&x.path).to_string()));
        if have.contains(&nick.to_lowercase()) {
            continue;
        }
        let d = work.join("fp");
        let _ = fs::remove_dir_all(&d);
        mkdir(&d)?;
        let (src, res) = (d.join(format!("{}.{}", nick, ext(&x.path))), d.join("out.pretty"));
        fs::copy(&x.file, &src).map_err(|e| e.to_string())?;
        let ok = cli(&["fp", "upgrade", "--force", "--output", &res.to_string_lossy(), &src.to_string_lossy()]).is_ok();
        let files: Vec<PathBuf> = fs::read_dir(&res).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "kicad_mod")).collect()).unwrap_or_default();
        if !ok || files.is_empty() {
            if ext(&x.path) != "lbr" {
                out.skipped.push(format!("nicht umwandelbar: {}", x.path));
            }
            continue;
        }
        out.converted += 1;
        for f in files {
            let name = f.file_name().unwrap_or_default().to_string_lossy().to_string();
            if seen.insert(format!("{}.pretty/{}", nick, name).to_lowercase()) {
                let b = fs::read(&f).map_err(|e| e.to_string())?;
                write_file(&new.join("footprints").join(format!("{}.pretty", nick)).join(&name), &name, &b)?;
            }
        }
    }
    Ok(())
}

// ================================================================== 3D-Modelle, Datenblätter, Zeichnungsblätter
fn model_spans(t: &str) -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    let mut at = 0;
    while let Some(i) = t[at..].find("(model ") {
        let mut a = at + i + 7;
        a += t[a..].len() - t[a..].trim_start().len();
        let quoted = t[a..].starts_with('"');
        if quoted {
            a += 1;
        }
        let z = a + t[a..].find(|c: char| if quoted { c == '"' } else { c.is_whitespace() || c == ')' }).unwrap_or(0);
        v.push((a, z));
        at = z.max(a);
    }
    v
}

fn base_lower(p: &str) -> String {
    p.replace('\\', "/").rsplit('/').next().unwrap_or("").split(['#', '?']).next().unwrap_or("").to_lowercase()
}

fn each_file(dir: &Path, f: &mut dyn FnMut(&Path) -> Result<(), String>) -> Result<(), String> {
    let Ok(rd) = fs::read_dir(dir) else { return Ok(()) };
    let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    v.sort();
    for p in v {
        if p.is_dir() { each_file(&p, f)? } else { f(&p)? }
    }
    Ok(())
}

fn others(raw: &[Raw], new: &Path, repo: &str) -> Result<(), String> {
    // Gehäuse und Platinen aus Beispielprojekten gehören nicht dazu: Modelle nur aus passenden Ordnern oder wenn ein
    // Footprint sie nennt
    let mut models = BTreeSet::new();
    each_file(&new.join("footprints"), &mut |p| {
        let t = String::from_utf8_lossy(&fs::read(p).map_err(|e| e.to_string())?).to_string();
        models.extend(model_spans(&t).into_iter().map(|(a, z)| no_ext(&base_lower(&t[a..z]))));
        Ok(())
    })?;
    let mut sheets = BTreeSet::new();
    each_file(&new.join("symbols"), &mut |p| {
        let t = read_lf(p)?;
        for x in t.split("(property \"Datasheet").skip(1) {
            sheets.insert(base_lower(x.split('"').nth(2).unwrap_or("")));
        }
        Ok(())
    })?;
    let in_dir = |p: &str, k: &[&str]| dir_of(p).to_lowercase().split('/').any(|d| k.iter().any(|x| d.contains(x)));
    let mut seen = BTreeSet::new();
    for x in raw {
        let (e, name) = (ext(&x.path), clean(name_of(&x.path)));
        let last = dir_of(&x.path).rsplit('/').next().unwrap_or("");
        let group = |end: &str| clean(&typed_dir(&x.path, end).unwrap_or_else(|| if PLAIN_DIRS.contains(&last.to_lowercase().as_str()) || last.to_lowercase().contains("datasheet") { repo.to_string() } else { last.to_string() }));
        let to = if MODELS.contains(&e.as_str()) && (in_dir(&x.path, &["3d", "model", ".3dshapes", "packages"]) || models.contains(&no_ext(&base_lower(&x.path)))) {
            let g = typed_dir(&x.path, ".3dshapes").or_else(|| typed_dir(&x.path, ".pretty"));
            format!("3dmodels/{}.3dshapes/{}", g.map(|g| clean(&g)).unwrap_or_else(|| group(".3dshapes")), name)
        } else if e == "pdf" && (in_dir(&x.path, &["datasheet", "datenbl"]) || sheets.contains(&base_lower(&x.path))) {
            format!("datasheets/{}/{}", group(".pretty"), name)
        } else if e == "kicad_wks" {
            format!("drawing_sheets/{}", name)
        } else {
            continue;
        };
        if seen.insert(to.to_lowercase()) {
            let f = new.join(&to);
            mkdir(f.parent().unwrap_or(new))?;
            fs::copy(&x.file, &f).map_err(|e| format!("{}: {}", f.display(), e))?;
        }
    }
    Ok(())
}

fn no_ext(n: &str) -> String {
    n.rsplit_once('.').map(|x| x.0).unwrap_or(n).to_string()
}

// ================================================================== Einsortieren
pub fn arrange(raw: &[Raw], repo: &str, new: &Path, work: &Path, cli: Cli, out: &mut Found, r: Report) -> Result<(), String> {
    let repo = clean(repo);
    symbols(raw, new, work, &repo, cli, out, r)?;
    footprints(raw, new, work, &repo, cli, out, r)?;
    database(raw, new, out, r)?;
    others(raw, new, &repo)?;
    if let Some(x) = raw.iter().find(|x| license(&x.path)) {
        fs::copy(&x.file, new.join("LICENSE")).map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ================================================================== Datenbank-Bibliotheken
// Felder anderer Libraries, die hier einen festen Namen haben
const ALIAS: [(&str, &[&str]); 4] = [
    ("MPN", &["manufacturerpartnumber", "mfrpartnumber", "mfrpartno", "mfrpart", "mfgpartnumber", "mfgpart", "mfgpn", "manfpartnumber", "partnumbermfr", "manufacturerpart", "manufacturerpn", "mfpn", "mfrpn", "mfrnum", "manfnum", "manf#", "mfr#", "mpn"]),
    ("Manufacturer", &["manufacturer", "mfr", "mfg", "mf", "manf", "manufacturername", "mfrname", "mfgname"]),
    ("LCSC", &["lcsc", "lcscpart", "lcscpart#", "lcsc#", "lcscpartnumber", "lcscpn", "jlcpcbpart#", "jlcpcbpart", "jlcpcb", "jlcpart", "jlcpn"]),
    ("Mouser", &["mouser", "mouserpart", "mouserpartnumber", "mouserpn", "mouser#", "mouserpart#"]),
];

fn field_name(n: &str) -> Option<&'static str> {
    let k: String = n.to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == '#').collect();
    ALIAS.iter().find(|(_, v)| v.contains(&k.as_str())).map(|x| x.0)
}

fn fits(field: &str, v: &str) -> bool {
    let v = v.trim();
    !v.is_empty() && !["~", "-", "n/a", "none", "?"].contains(&v.to_lowercase().as_str()) && (field != "LCSC" || v.len() > 1 && v[1..].chars().all(|c| c.is_ascii_digit()) && v.starts_with(['C', 'c']))
}

fn sql_name(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

fn cell(v: rusqlite::types::ValueRef) -> String {
    use rusqlite::types::ValueRef::*;
    match v {
        Integer(i) => i.to_string(),
        Real(f) => f.to_string(),
        Text(t) => String::from_utf8_lossy(t).trim().to_string(),
        _ => String::new(),
    }
}

struct Row {
    key: String,
    footprint: String,
    fields: Vec<(String, String)>,
}

// Symbol („Bibliothek:Name“) -> Bauteile, die es verwenden
type Rows = BTreeMap<(String, String), Vec<Row>>;

fn read_database(cfg: &Value, db: &Path, rows: &mut Rows) -> Result<(), String> {
    let c = rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e| e.to_string())?;
    for l in cfg["libraries"].as_array().into_iter().flatten() {
        let s = |k: &str| l[k].as_str().unwrap_or("").to_string();
        let (table, key, sym, fp) = (s("table"), s("key"), s("symbols"), s("footprints"));
        if table.is_empty() || key.is_empty() || sym.is_empty() {
            continue;
        }
        let Ok(mut q) = c.prepare(&format!("SELECT * FROM {}", sql_name(&table))) else { continue };
        let cols: Vec<String> = q.column_names().map(|x| x.to_string()).collect();
        let col = |n: &str| cols.iter().position(|x| x.eq_ignore_ascii_case(n));
        let (Some(k), Some(y)) = (col(&key), col(&sym)) else { continue };
        let f = col(&fp);
        // Verwaltungsspalten der Datenbank sind keine Eigenschaften des Bauteils
        let noise = |n: &str| {
            let n = n.to_lowercase();
            ["author", "date", "revision", "database", "library", "table", "nocolon", "example", "component kind", "component type"].iter().any(|x| n.contains(x))
        };
        let mut wanted: Vec<(usize, String)> = Vec::new();
        for x in l["fields"].as_array().into_iter().flatten() {
            let (a, n) = (x["column"].as_str().unwrap_or(""), x["name"].as_str().unwrap_or(""));
            if let Some(i) = col(a).filter(|i| *i != y && Some(*i) != f && !n.is_empty() && !noise(n)) {
                wanted.push((i, field_name(n).unwrap_or(n).to_string()));
            }
        }
        for (p, n) in [("description", "Description"), ("keywords", "ki_keywords")] {
            if let Some(i) = l["properties"][p].as_str().and_then(col) {
                wanted.push((i, n.into()));
            }
        }
        let Ok(mut it) = q.query([]) else { continue };
        while let Ok(Some(r)) = it.next() {
            let get = |i: usize| r.get_ref(i).map(cell).unwrap_or_default();
            // mehrere Symbole oder Footprints stehen mit Strichpunkt getrennt, das erste ist die Vorgabe
            let first = |t: String| t.split(';').next().unwrap_or("").trim().to_string();
            let (name, symbol) = (get(k), first(get(y)));
            let Some((a, b)) = symbol.split_once(':') else { continue };
            if name.is_empty() {
                continue;
            }
            let mut fields: Vec<(String, String)> = Vec::new();
            for (i, n) in &wanted {
                let v = get(*i);
                if !v.is_empty() && !["none", "no", "yes", "null"].contains(&v.to_lowercase().as_str()) && !fields.iter().any(|x| x.0.eq_ignore_ascii_case(n)) {
                    fields.push((n.clone(), v));
                }
            }
            rows.entry((a.to_lowercase(), b.to_string())).or_default().push(Row { key: name.replace([':', '\n', '\r'], "_"), footprint: f.map(|i| first(get(i))).unwrap_or_default(), fields });
        }
    }
    Ok(())
}

// Unterausdruck ab „(“ mit seiner schließenden Klammer
fn span(t: &str, a: usize) -> usize {
    let (mut depth, mut text, mut skip) = (0, false, false);
    for (i, c) in t.as_bytes()[a..].iter().enumerate() {
        match c {
            _ if skip => skip = false,
            b'\\' if text => skip = true,
            b'"' => text = !text,
            b'(' if !text => depth += 1,
            b')' if !text => {
                depth -= 1;
                if depth == 0 {
                    return a + i;
                }
            }
            _ => {}
        }
    }
    t.len() - 1
}

fn database(raw: &[Raw], new: &Path, out: &mut Found, r: Report) -> Result<(), String> {
    let mut rows = Rows::new();
    let mut read = BTreeSet::new();
    for x in raw.iter().filter(|x| ext(&x.path) == "kicad_dbl") {
        let Ok(cfg) = serde_json::from_slice::<Value>(&fs::read(&x.file).map_err(|e| e.to_string())?) else { continue };
        let con = cfg["source"]["connection_string"].as_str().unwrap_or("").to_string();
        let file = con.split(';').find_map(|p| p.split_once('=').filter(|(k, _)| k.trim().eq_ignore_ascii_case("database"))).map(|p| base_lower(p.1)).unwrap_or_default();
        let near = |y: &&Raw| dir_of(&y.path) == dir_of(&x.path);
        let mut found: Vec<&Raw> = raw.iter().filter(|y| ext(&y.path).starts_with("sqlite") || ext(&y.path).starts_with("db")).filter(|y| if file.is_empty() { near(y) } else { base_lower(&y.path) == file }).collect();
        found.sort_by_key(|y| !near(y));
        let Some(db) = found.first() else {
            out.skipped.push(format!("Datenbank nicht im Repository: {}", x.path));
            continue;
        };
        // dieselbe Datenbank wird oft für Windows und Linux getrennt beschrieben
        if read.insert(db.path.clone()) {
            say(r, "Datenbank wird gelesen", 0, 0);
            if read_database(&cfg, &db.file, &mut rows).is_err() {
                out.skipped.push(format!("Datenbank nicht lesbar: {}", db.path));
            }
        }
    }
    if rows.is_empty() {
        return Ok(());
    }
    let mut lost = rows.values().map(|v| v.len()).sum::<usize>();
    let total = lost as u64;
    let mut files = Vec::new();
    each_file(&new.join("symbols"), &mut |p| {
        files.push(p.to_path_buf());
        Ok(())
    })?;
    for f in files {
        check_cancel()?;
        say(r, "Bauelemente werden zugeordnet", total - lost as u64, total);
        let nick = f.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
        if !rows.keys().any(|k| k.0 == nick) {
            continue;
        }
        let text = read_lf(&f)?;
        let spots = extra::top_symbols(&text);
        let mut names: BTreeSet<String> = spots.iter().map(|x| plain(&x.0)).collect();
        let (mut done, mut more, mut at) = (String::with_capacity(text.len() * 5 / 4), String::new(), 0);
        for (name, a, z) in spots {
            let mut b = text[a..=z].to_string();
            let plain_name = plain(&name);
            let list = rows.remove(&(nick.clone(), plain_name.clone())).unwrap_or_default();
            lost -= list.len();
            // ein abgeleitetes Symbol braucht ein vollständiges als Vorlage
            let root = b.find("(extends \"").map(|i| b[i + 10..].split('"').next().unwrap_or("").to_string()).unwrap_or(name.clone());
            let shown = |k: &str, v: &str| -> String {
                let Some(i) = b.find(&format!("(property \"{}\" \"", k)) else { return hidden(k, v) };
                let mut p = b[i..=span(&b, i)].to_string();
                extra::set_prop(&mut p, k, v);
                format!("\t\t{}\n", p)
            };
            let reference = b.split("(property \"Reference\" \"").nth(1).and_then(|x| x.split('"').next()).unwrap_or("U").to_string();
            let mut own = None;
            for row in list {
                out.database += 1;
                if row.key == plain_name {
                    own = Some(row);
                    continue;
                }
                if !names.insert(row.key.clone()) {
                    out.database -= 1;
                    lost += 1;
                    continue;
                }
                let value = row.fields.iter().find(|x| x.0 == "Value").map(|x| x.1.clone()).unwrap_or_else(|| row.key.clone());
                more.push_str(&format!("\t(symbol \"{}\"\n\t\t(extends \"{}\")\n{}{}{}", quote(&row.key), root, shown("Reference", &plain(&reference)), shown("Value", &value), hidden("Footprint", &row.footprint)));
                for need in ["Datasheet", "Description"] {
                    if !row.fields.iter().any(|x| x.0 == need) {
                        more.push_str(&hidden(need, ""));
                    }
                }
                for (k, v) in row.fields.iter().filter(|x| !["Value", "Reference", "Footprint"].contains(&x.0.as_str())) {
                    more.push_str(&hidden(k, v));
                }
                more.push_str("\t)\n");
            }
            if let Some(row) = own {
                if !row.footprint.is_empty() {
                    extra::set_prop(&mut b, "Footprint", &row.footprint);
                }
                for (k, v) in &row.fields {
                    extra::set_prop(&mut b, k, v);
                }
            }
            done.push_str(&text[at..a]);
            done.push_str(&b);
            at = z + 1;
        }
        let end = text.rfind(')').unwrap_or(text.len());
        done.push_str(text[at..end].trim_end());
        done.push('\n');
        done.push_str(&more);
        done.push_str(")\n");
        if !sound(&done) {
            return Err(format!("Die Symbolbibliothek {} ließ sich nicht zusammenführen. Es wurde nichts geändert.", nick));
        }
        write_file(&f, "x.kicad_sym", done.as_bytes())?;
    }
    if lost > 0 {
        out.skipped.push(format!("{} Einträge der Datenbank ohne passendes Symbol", lost));
    }
    Ok(())
}

fn hidden(k: &str, v: &str) -> String {
    format!("\t\t(property \"{}\" \"{}\"\n\t\t\t(at 0 0 0)\n\t\t\t(effects\n\t\t\t\t(font\n\t\t\t\t\t(size 1.27 1.27)\n\t\t\t\t)\n\t\t\t\t(hide yes)\n\t\t\t)\n\t\t)\n", quote(k), quote(v))
}

// ================================================================== Verweise
// Dateien unter dir: Name klein -> Pfade relativ zur Library
fn index(new: &Path, dir: &str) -> Result<HashMap<String, Vec<String>>, String> {
    let mut m: HashMap<String, Vec<String>> = HashMap::new();
    each_file(&new.join(dir), &mut |p| {
        let rel = p.strip_prefix(new).map(|x| x.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        m.entry(base_lower(&rel)).or_default().push(rel);
        Ok(())
    })?;
    Ok(m)
}

// Von mehreren gleichnamigen Dateien die, deren Pfad am längsten mit dem Verweis übereinstimmt
fn nearest<'a>(v: &'a [String], wish: &str) -> Option<&'a String> {
    let tail = |p: &str| -> Vec<String> { p.to_lowercase().replace('\\', "/").split('/').rev().map(String::from).collect() };
    let w = tail(wish);
    v.iter().max_by_key(|p| tail(p).iter().zip(&w).take_while(|(a, b)| a == b).count())
}

// foreign: das Repository hat einen anderen Aufbau; dann bekommen Symbole ohne Footprint den gleichnamigen
pub fn link(new: &Path, foreign: bool, out: &mut Found, r: Report) -> Result<(), String> {
    let models = index(new, "3dmodels")?;
    let sheets = index(new, "datasheets")?;
    let prints = index(new, "footprints")?;
    let mut all: HashMap<String, String> = HashMap::new(); // „bibliothek:name“ klein -> richtige Schreibweise
    let mut by_name: HashMap<String, Vec<String>> = HashMap::new();
    for p in prints.values().flatten().filter(|p| ext(p) == "kicad_mod") {
        let q: Vec<&str> = p.split('/').collect();
        if q.len() == 3 {
            let id = format!("{}:{}", q[1].strip_suffix(".pretty").unwrap_or(q[1]), &q[2][..q[2].len() - 10]);
            by_name.entry(id.split_once(':').map(|x| x.1.to_lowercase()).unwrap_or_default()).or_default().push(id.clone());
            all.insert(id.to_lowercase(), id);
        }
    }
    // ---- 3D-Modelle in den Footprints
    let total = prints.len() as u64;
    let mut n = 0;
    each_file(&new.join("footprints"), &mut |p| {
        if n % 100 == 0 {
            check_cancel()?;
            say(r, "Bauelemente werden zugeordnet", n, total);
        }
        n += 1;
        if models.is_empty() || p.extension().is_none_or(|x| x != "kicad_mod") {
            return Ok(());
        }
        let Ok(mut t) = String::from_utf8(fs::read(p).map_err(|e| e.to_string())?) else { return Ok(()) };
        let mut hit = false;
        for (a, z) in model_spans(&t).into_iter().rev() {
            let old = t[a..z].to_string();
            // Modelle, die KiCad selbst mitbringt, findet es über seine eigene Variable
            if old.contains("3DMODEL_DIR}") && old.starts_with("${KICAD") || old.contains("KISYS3DMOD") || old.strip_prefix(VAR).is_some_and(|x| new.join(x).is_file()) {
                continue;
            }
            let b = base_lower(&old);
            let v = models.get(&b).or_else(|| MODELS.iter().find_map(|e| models.get(&format!("{}.{}", no_ext(&b), e))));
            if let Some(m) = v.and_then(|v| nearest(v, &old)) {
                let quoted = t[..a].ends_with('"');
                let x = format!("{}{}", VAR, m);
                t.replace_range(a..z, &if quoted { x } else { format!("\"{}\"", x) });
                out.linked += 1;
                hit = true;
            }
        }
        if hit { fs::write(p, t).map_err(|e| format!("{}: {}", p.display(), e)) } else { Ok(()) }
    })?;
    // ---- Symbole
    let mut files = Vec::new();
    each_file(&new.join("symbols"), &mut |p| {
        if p.extension().is_some_and(|x| x == "kicad_sym") && p.parent() == Some(&new.join("symbols")) {
            files.push(p.to_path_buf());
        }
        Ok(())
    })?;
    for (n, f) in files.iter().enumerate() {
        check_cancel()?;
        say(r, "Bauelemente werden zugeordnet", n as u64, files.len() as u64);
        let text = read_lf(f)?;
        let nick = f.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let props: HashMap<String, Part> = library::parse_symbols(&text, &nick).into_iter().map(|p| (p.symbol.clone(), p)).collect();
        let (mut done, mut at) = (String::with_capacity(text.len()), 0);
        let mut hit = false;
        for (name, a, z) in extra::top_symbols(&text) {
            let Some(p) = props.get(&plain(&name)).or_else(|| props.get(&name)) else { continue };
            let set = changes(p, foreign, &nick, new, &all, &by_name, &sheets, out);
            if set.is_empty() {
                continue;
            }
            let mut b = text[a..=z].to_string();
            for (k, v) in set {
                extra::set_prop(&mut b, &k, &v);
            }
            done.push_str(&text[at..a]);
            done.push_str(&b);
            at = z + 1;
            hit = true;
        }
        if hit {
            done.push_str(&text[at..]);
            if !sound(&done) {
                return Err(format!("Die Symbolbibliothek {} ließ sich nicht zusammenführen. Es wurde nichts geändert.", nick));
            }
            write_file(f, "x.kicad_sym", done.as_bytes())?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn changes(p: &Part, foreign: bool, nick: &str, new: &Path, all: &HashMap<String, String>, by_name: &HashMap<String, Vec<String>>, sheets: &HashMap<String, Vec<String>>, out: &mut Found) -> Vec<(String, String)> {
    let mut set = Vec::new();
    if p.power {
        return set;
    }
    let get = |k: &str| p.props.get(k).map(|x| x.trim()).unwrap_or("");
    let fp = get("Footprint");
    // gleichnamige Footprints in mehreren Bibliotheken: nur der aus der Bibliothek des Symbols ist eindeutig
    let find = |name: &str| -> Option<String> {
        let v = by_name.get(&clean(name).to_lowercase())?;
        if v.len() == 1 { v.first().cloned() } else { v.iter().find(|x| x.split(':').next().is_some_and(|l| l.eq_ignore_ascii_case(nick))).cloned() }
    };
    let (lib, name) = fp.split_once(':').unwrap_or(("", fp));
    let target = if !fp.is_empty() {
        all.get(&format!("{}:{}", clean(lib), clean(name)).to_lowercase()).cloned().or_else(|| find(name))
    } else if foreign {
        find(&p.symbol)
    } else {
        None
    };
    if let Some(t) = target.filter(|t| t != fp) {
        set.push(("Footprint".to_string(), t));
        out.linked += 1;
    }
    for k in ["Datasheet", "Datasheet 2", "Datasheet 3"] {
        let v = get(k);
        if v.is_empty() || v.starts_with("http") || v.strip_prefix(VAR).is_some_and(|x| new.join(x).is_file()) {
            continue;
        }
        if let Some(s) = sheets.get(&base_lower(v)).and_then(|l| nearest(l, v)) {
            set.push((k.to_string(), format!("{}{}", VAR, s)));
            out.linked += 1;
        }
    }
    for (k, _) in ALIAS {
        if get(k).is_empty() {
            let mut v: Vec<(&String, &String)> = p.props.iter().filter(|(n, v)| n.as_str() != k && field_name(n) == Some(k) && fits(k, v)).collect();
            v.sort();
            if let Some((_, v)) = v.first() {
                set.push((k.to_string(), v.trim().to_string()));
            }
        }
    }
    set
}
