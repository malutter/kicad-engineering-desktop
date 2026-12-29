// Unterschiede zwischen der Library auf diesem PC und dem Repository, je Bauteil: neu, fehlt, geändert (welches Merkmal,
// Zeichnung, zugehörige Dateien). Verglichen wird, was beim Hochladen übertragen würde, also ohne Preise und Lagerbestände.
use crate::libsync::{check_cancel, compare, say, Compared, Plan, Report};
use crate::{dates, extra, library, lifecycle};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::Path;

const SHARED: usize = 3; // von mehr Bauteilen benutzte Dateien stehen in der Liste der Dateien statt bei jedem Bauteil

#[derive(Serialize, Debug, PartialEq)]
pub struct Field {
    pub name: String,
    pub old: String, // auf GitHub
    pub new: String, // auf diesem PC
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct File {
    pub kind: &'static str, // new | missing | changed
    pub what: &'static str, // symbols | footprint | model | datasheet | other
    pub path: String,
    pub used: Vec<String>, // Bauteile, die sie verwenden
}

#[derive(Serialize, Default, Debug)]
pub struct Row {
    pub kind: &'static str, // new | missing | changed
    pub library: String,
    pub symbol: String,
    pub from: String, // bisheriger Name „Bibliothek:Symbol“ auf GitHub, wenn umbenannt oder verschoben
    pub value: String,
    pub mpn: String,
    pub lcsc: String,
    pub fields: Vec<Field>,
    pub drawing: bool,
    pub files: Vec<File>,
}

#[derive(Serialize)]
pub struct Diff {
    pub plan: Plan,
    pub rows: Vec<Row>,
    pub files: Vec<File>,
    pub dates_only: usize, // Bauteile, bei denen sich nur „Created“ und „Modified“ unterscheiden
}

struct Sym {
    part: library::Part,
    drawing: String,
}

type Syms = BTreeMap<(String, String), Sym>; // (Bibliothek, Symbol)

fn read(text: &str, lib: &str, out: &mut Syms) {
    let t = text.trim_start_matches('\u{feff}');
    let mut parts: HashMap<String, library::Part> = library::parse_symbols(t, lib).into_iter().map(|p| (p.symbol.clone(), p)).collect();
    let list = extra::top_symbols(t);
    let drawings = dates::spread(&list, |(name, a, z)| dates::drawing(&t[*a..=*z], name));
    for ((name, _, _), drawing) in list.into_iter().zip(drawings) {
        if let Some(part) = parts.remove(&name) {
            out.insert((lib.into(), name), Sym { part, drawing });
        }
    }
}

fn get(p: &library::Part, k: &str) -> String {
    p.props.get(k).map(|v| v.trim()).filter(|v| *v != "~").unwrap_or("").to_string()
}

fn row(kind: &'static str, p: &library::Part) -> Row {
    Row { kind, library: p.library.clone(), symbol: p.symbol.clone(), value: get(p, "Value"), mpn: get(p, "MPN"), lcsc: get(p, "LCSC"), ..Default::default() }
}

// Merkmale, die sich unterscheiden; bool: auch die Zeiten zählen als Unterschied
fn fields(old: &library::Part, new: &library::Part) -> (Vec<Field>, bool) {
    let names: BTreeSet<&String> = old.props.keys().chain(new.props.keys()).collect();
    let (mut out, mut dated) = (Vec::new(), false);
    for k in names {
        let (a, b) = (get(old, k), get(new, k));
        if a == b || dates::is_supplier(k) || lifecycle::is_private(k) {
            continue;
        }
        if dates::is_date(k) {
            dated = true;
        } else {
            out.push(Field { name: k.clone(), old: a, new: b });
        }
    }
    (out, dated)
}

fn what(path: &str) -> &'static str {
    match path.split('/').next().unwrap_or("") {
        "symbols" => "symbols",
        "footprints" => "footprint",
        "3dmodels" => "model",
        "datasheets" => "datasheet",
        _ => "other",
    }
}

fn lib_name(path: &str) -> Option<&str> {
    let l = path.strip_prefix("symbols/")?;
    l.to_lowercase().ends_with(".kicad_sym").then(|| &l[..l.len() - ".kicad_sym".len()])
}

// Pfade der Footprint-Datei und des Datenblatts eines Bauteils
fn uses(p: &library::Part) -> Vec<String> {
    let mut v = Vec::new();
    if let Some((l, n)) = get(p, "Footprint").split_once(':') {
        v.push(format!("footprints/{}.pretty/{}.kicad_mod", l, n).to_lowercase());
    }
    for k in ["Datasheet", "Datasheet 2", "Datasheet 3"] {
        if let Some(x) = get(p, k).replace('\\', "/").strip_prefix("${KICAD_LIBRARY}/") {
            v.push(x.trim_end_matches('/').to_lowercase());
        }
    }
    v
}

// 3D-Modell -> Footprints, die darauf verweisen
fn models(lib: &Path) -> HashMap<String, Vec<String>> {
    let mut m: HashMap<String, Vec<String>> = HashMap::new();
    for d in fs::read_dir(lib.join("footprints")).into_iter().flatten().flatten() {
        for f in fs::read_dir(d.path()).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().to_string();
            if !name.to_lowercase().ends_with(".kicad_mod") {
                continue;
            }
            let fp = format!("footprints/{}/{}", d.file_name().to_string_lossy(), name).to_lowercase();
            for x in fs::read_to_string(f.path()).unwrap_or_default().split("(model ").skip(1) {
                let p = x.trim_start().trim_start_matches('"').split(['"', '\n']).next().unwrap_or("").replace('\\', "/");
                if let Some(p) = p.strip_prefix("${KICAD_LIBRARY}/") {
                    m.entry(p.to_lowercase()).or_default().push(fp.clone());
                }
            }
        }
    }
    m
}

pub fn diff(lib: &Path, repo: &str, r: Report) -> Result<Diff, String> {
    compare(lib, repo, r, |c, get| build(lib, c, get, r))
}

// load: Inhalt einer Datei im Repository zu ihrer Nummer
pub(crate) fn build(lib: &Path, c: Compared, load: &dyn Fn(&str) -> Result<Vec<u8>, String>, r: Report) -> Result<Diff, String> {
    let (mut old, mut new) = (Syms::new(), Syms::new());
    let touched: Vec<&String> = c.plan.added.iter().chain(&c.plan.changed).chain(&c.plan.deleted).filter(|p| lib_name(p).is_some()).collect();
    for (n, path) in touched.iter().enumerate() {
        check_cancel()?;
        say(r, "Bauteile werden verglichen", n as u64, touched.len() as u64);
        let name = lib_name(path).unwrap_or("");
        if let Some(e) = c.tree.get(*path) {
            read(&String::from_utf8_lossy(&load(&e.sha)?), name, &mut old);
        }
        if let Ok(t) = fs::read_to_string(lib.join(path)) {
            read(&t, name, &mut new);
        }
    }

    let mut rows = Vec::new();
    let mut dates_only = 0;
    let mut quiet: BTreeSet<String> = touched.iter().map(|p| lib_name(p).unwrap_or("").to_string()).collect(); // Bibliotheken ohne Unterschied an einem Bauteil
    let gone: Vec<&(String, String)> = old.keys().filter(|k| !new.contains_key(*k)).collect();
    let mut paired: BTreeSet<&(String, String)> = BTreeSet::new();
    let number = |p: &library::Part| [get(p, "LCSC"), get(p, "MPN")].into_iter().find(|x| x.len() > 1);
    let (mut by_name, mut by_number): (HashMap<&str, Vec<_>>, HashMap<String, Vec<_>>) = (HashMap::new(), HashMap::new());
    for g in &gone {
        by_name.entry(&g.1).or_default().push(*g);
        if let Some(n) = number(&old[*g].part) {
            by_number.entry(n.to_string()).or_default().push(*g);
        }
    }
    for (k, s) in &new {
        let mut from = String::new();
        let o = old.get(k).or_else(|| {
            // umbenannt oder in eine andere Bibliothek verschoben: derselbe Name oder dieselbe Bestellnummer
            let same = [by_name.get(k.1.as_str()), number(&s.part).and_then(|n| by_number.get(&n))];
            let hit = same.into_iter().flatten().flatten().find(|g| !paired.contains(**g)).copied()?;
            from = format!("{}:{}", hit.0, hit.1);
            paired.insert(hit);
            Some(&old[hit])
        });
        let Some(o) = o else {
            quiet.remove(&k.0);
            rows.push(row("new", &s.part));
            continue;
        };
        let (f, dated) = fields(&o.part, &s.part);
        let drawing = o.drawing != s.drawing;
        if !f.is_empty() || drawing || !from.is_empty() {
            quiet.remove(&k.0);
            rows.push(Row { from, fields: f, drawing, ..row("changed", &s.part) });
        } else if dated {
            quiet.remove(&k.0);
            dates_only += 1;
        }
    }
    for k in gone.iter().filter(|k| !paired.contains(**k)) {
        quiet.remove(&k.0);
        rows.push(row("missing", &old[*k].part));
    }

    // Dateien den Bauteilen zuordnen, die sie verwenden
    let all: Vec<(&'static str, &String)> = c.plan.added.iter().map(|p| ("new", p)).chain(c.plan.changed.iter().map(|p| ("changed", p))).chain(c.plan.deleted.iter().map(|p| ("missing", p))).collect();
    let mut parts = library::scan(lib).parts;
    parts.extend(old.iter().filter(|(k, _)| !new.contains_key(*k)).map(|(_, s)| s.part.clone()));
    let mut by: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, p) in parts.iter().enumerate() {
        for u in uses(p) {
            by.entry(u).or_default().push(i);
        }
    }
    let shapes = if all.iter().any(|x| what(x.1) == "model") { models(lib) } else { HashMap::new() };
    let mut files = Vec::new();
    let mut place: HashMap<(String, String), usize> = rows.iter().enumerate().map(|(i, r)| ((r.library.clone(), r.symbol.clone()), i)).collect();
    for (kind, path) in all {
        let w = what(path);
        if w == "symbols" {
            // geändert, ohne dass sich ein Bauteil unterscheidet, zum Beispiel nur das Dateiformat
            if lib_name(path).is_none_or(|l| quiet.contains(l)) {
                files.push(File { kind, what: w, path: path.clone(), used: Vec::new() });
            }
            continue;
        }
        let low = path.to_lowercase();
        let mut hit: BTreeSet<usize> = BTreeSet::new();
        let keys: Vec<String> = if w == "model" { shapes.get(&low).cloned().unwrap_or_default() } else { vec![low.clone()] };
        for k in &keys {
            hit.extend(by.get(k).into_iter().flatten());
        }
        // bei mehreren Quellen zeigt „Datasheet“ auf einen Ordner
        if let Some((d, _)) = low.rsplit_once('/').filter(|_| w == "datasheet") {
            hit.extend(by.get(d).into_iter().flatten());
        }
        let f = File { kind, what: w, path: path.clone(), used: hit.iter().map(|i| format!("{}:{}", parts[*i].library, parts[*i].symbol)).collect() };
        if hit.is_empty() || hit.len() > SHARED {
            files.push(f);
            continue;
        }
        for i in hit {
            let p = &parts[i];
            let at = *place.entry((p.library.clone(), p.symbol.clone())).or_insert_with(|| {
                rows.push(row("changed", p));
                rows.len() - 1
            });
            rows[at].files.push(f.clone());
        }
    }
    let order = |k: &str| ["new", "missing", "changed"].iter().position(|x| *x == k);
    rows.sort_by(|a, b| (order(a.kind), a.library.to_lowercase(), a.symbol.to_lowercase()).cmp(&(order(b.kind), b.library.to_lowercase(), b.symbol.to_lowercase())));
    Ok(Diff { plan: c.plan, rows, files, dates_only })
}
