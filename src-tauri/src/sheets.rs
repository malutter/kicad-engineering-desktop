// PCB-Design, Teil 4: ein Projekt als Datenmodell lesen, Änderungen der KI anwenden und prüfen, den neuen Stand in einen eigenen
// Ordner zeichnen und mit der Netzliste von kicad-cli vergleichen. Im Projekt selbst ändert sich erst etwas mit adopt().
// Seiten, die von Hand gezeichnet oder nachbearbeitet sind, zeichnet das Programm nie neu: Dort ändert es nur Werte und Footprints
// und ergänzt Labels an vorhandenen Pins.
use crate::board::{self, Job, Netlist};
use crate::schdraw::{self, num_or, split_pin, Ctx, Design, Edit, Net, Page, Part, Sym, Syms};
use crate::sexp::{parse, Node};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

// Zugang zu Bibliotheken und KiCad; in den Tests ersetzbar
pub trait Kit: Sync {
    fn symbol(&self, lib_id: &str) -> Result<Node, String>;
    fn footprint(&self, id: &str) -> Result<String, String>;
    fn cli(&self, args: &[&str]) -> Result<(), String>;
    fn empty_board(&self, sch: &Path, job: &Job) -> Result<String, String>;
    fn fill_old(&self, pcb: &Path) -> Result<(), String>; // Flächen füllen mit KiCad 9
}

pub const WORK: &str = "ked"; // Unterordner eines Stands für Netzliste, Prüfungen und Bilder

pub fn hash(data: &[u8]) -> String {
    let mut h = DefaultHasher::new();
    data.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn read(p: &Path) -> Result<String, String> {
    fs::read(p).map(|b| String::from_utf8_lossy(&b).replace("\r\n", "\n")).map_err(|e| format!("{}: {}", p.display(), e))
}

fn write(p: &Path, t: &str) -> Result<(), String> {
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(|e| format!("{}: {}", d.display(), e))?;
    }
    fs::write(p, t).map_err(|e| format!("{}: {}", p.display(), e))
}

fn cut(t: &str) -> String {
    t.chars().take(300).collect()
}

// ================================================================== Projekt lesen
#[derive(Clone)]
pub struct Sheet {
    pub page: Page,
    pub node: Node,
    pub number: String,
    pub parent: Option<usize>,
}

fn sheet_prop<'a>(n: &'a Node, a: &str, b: &str) -> &'a str {
    n.prop(a).or_else(|| n.prop(b)).unwrap_or("")
}

pub fn read_sheets(dir: &Path, stem: &str) -> Result<Vec<Sheet>, String> {
    let file = format!("{}.kicad_sch", stem);
    let root = parse(&read(&dir.join(&file))?).map_err(|e| format!("{}: {}", file, e))?;
    let id = root.val("uuid").to_string();
    if id.is_empty() {
        return Err(format!("{}: Die Kennung des Schaltplans fehlt. Bitte ihn einmal in KiCad speichern.", file));
    }
    let mut out = vec![Sheet { page: Page { name: stem.into(), file, path: format!("/{}", id), ..Default::default() }, node: root, number: "1".into(), parent: None }];
    let mut i = 0;
    while i < out.len() {
        if out.len() > 200 {
            return Err("Der Schaltplan hat zu viele Seiten.".into());
        }
        let (path, base) = (out[i].page.path.clone(), Path::new(&out[i].page.file).parent().map(PathBuf::from).unwrap_or_default());
        let subs: Vec<(String, String, String, String)> = out[i].node.all("sheet").map(|s| {
            let no = s.get("instances").into_iter().flat_map(|x| x.all("project")).flat_map(|p| p.all("path")).find(|p| p.arg(0) == path).map(|p| p.val("page").to_string()).unwrap_or_default();
            (sheet_prop(s, "Sheetname", "Sheet name").into(), sheet_prop(s, "Sheetfile", "Sheet file").into(), s.val("uuid").into(), no)
        }).collect();
        for (name, file, uuid, number) in subs {
            let p = Path::new(&file);
            let safe = !file.is_empty() && p.is_relative() && !p.components().any(|c| matches!(c, std::path::Component::ParentDir)) && !file.contains("${");
            if !safe {
                return Err(format!("Die Seite „{}“ liegt außerhalb des Projektordners. Solche Projekte kann das Programm nicht bearbeiten.", name));
            }
            let file = base.join(p).to_string_lossy().replace('\\', "/");
            let node = parse(&read(&dir.join(&file))?).map_err(|e| format!("{}: {}", file, e))?;
            out.push(Sheet { page: Page { name, file, path: format!("{}/{}", path, uuid), ..Default::default() }, node, number, parent: Some(i) });
        }
        i += 1;
    }
    // Reihenfolge wie in KiCad: nach Seitenzahl
    let key = |s: &Sheet| (num_or(&s.number, 9999.0) * 100.0) as i64;
    let mut order: Vec<usize> = (1..out.len()).collect();
    order.sort_by_key(|k| (key(&out[*k]), *k));
    order.insert(0, 0);
    let back: HashMap<usize, usize> = order.iter().enumerate().map(|(n, o)| (*o, n)).collect();
    Ok(order.iter().map(|o| { let mut s = out[*o].clone(); s.parent = s.parent.map(|p| back[&p]); s }).collect())
}

const DRAWN: [&str; 10] = ["symbol", "wire", "bus", "bus_entry", "label", "global_label", "hierarchical_label", "junction", "no_connect", "netclass_flag"];

fn blank(s: &Sheet) -> bool {
    !s.node.list().iter().any(|n| DRAWN.contains(&n.head()) || n.is("sheet") && n.get("pin").is_some())
}

// Bauteile auf Seiten, die von Hand gezeichnet sind
#[derive(Clone, Default, Debug)]
pub struct Hand {
    pub page: String,
    pub lib_id: String,
    pub value: String,
    pub footprint: String,
    pub pins: BTreeMap<String, String>, // Nummer -> Name
}

pub fn hand_parts(sheets: &[Sheet], d: &Design) -> BTreeMap<String, Hand> {
    let mut out: BTreeMap<String, Hand> = BTreeMap::new();
    for s in sheets {
        let Some(p) = d.pages.iter().find(|p| p.path == s.page.path && !p.own) else { continue };
        let names: HashMap<&str, HashMap<String, String>> = s.node.get("lib_symbols").into_iter().flat_map(|l| l.all("symbol")).map(|x| (x.arg(0), Sym::new(x.clone()).pins.into_iter().map(|p| (p.num, p.name)).collect())).collect();
        for x in schdraw::placed(&s.node, &p.path).into_iter().filter(|x| !x.refdes.starts_with('#') && !x.refdes.is_empty()) {
            let id = x.node.val("lib_id").to_string();
            let key = if x.node.val("lib_name").is_empty() { id.as_str() } else { x.node.val("lib_name") };
            let get = |k: &str| x.node.prop(k).unwrap_or("").to_string();
            let h = out.entry(x.refdes.clone()).or_insert_with(|| Hand { page: p.id.clone(), value: get("Value"), footprint: get("Footprint"), ..Default::default() });
            h.pins.extend(x.pins.iter().map(|q| (q.0.clone(), names.get(key).and_then(|n| n.get(&q.0)).cloned().unwrap_or_default())));
            h.lib_id = id;
        }
    }
    out
}

pub fn netlist(dir: &Path, stem: &str, kit: &dyn Kit) -> Result<Netlist, String> {
    let w = dir.join(WORK);
    fs::create_dir_all(&w).map_err(|e| e.to_string())?;
    let (out, sch) = (w.join("net.net"), dir.join(format!("{}.kicad_sch", stem)));
    let _ = fs::remove_file(&out);
    kit.cli(&["sch", "export", "netlist", "--format", "kicadsexpr", "-o", &out.to_string_lossy(), &sch.to_string_lossy()])?;
    board::read_netlist(&read(&out)?)
}

// Name gilt im ganzen Projekt (Versorgung oder globales Label)
fn is_global(full: &str) -> bool {
    !full.starts_with('/') && !full.starts_with("Net-(") && !full.starts_with("unconnected-(")
}

// Datenmodell zum Projekt im Ordner. old: Modell des letzten Stands, drawn: Prüfsummen der vom Programm gezeichneten Dateien
pub fn import(dir: &Path, stem: &str, old: &Design, drawn: &BTreeMap<String, String>, kit: &dyn Kit) -> Result<Design, String> {
    let sheets = read_sheets(dir, stem)?;
    let mut d = Design::default();
    let mut next = old.pages.iter().chain(&old.removed).filter_map(|p| p.id.trim_start_matches('p').parse::<usize>().ok()).max().unwrap_or(0);
    let count = |f: &str| sheets.iter().filter(|s| s.page.file == f).count();
    for s in &sheets {
        let mut p = s.page.clone();
        let was = old.pages.iter().find(|o| o.path == p.path);
        p.id = was.map(|o| o.id.clone()).unwrap_or_else(|| { next += 1; format!("p{}", next) });
        let same = || fs::read(dir.join(&p.file)).is_ok_and(|b| drawn.get(&p.file) == Some(&hash(&b)));
        p.own = count(&p.file) == 1 && (blank(s) || was.is_some_and(|o| o.own) && same());
        if s.parent.is_none() {
            p.name = was.map(|o| o.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Hauptseite".into());
        }
        d.pages.push(p);
    }
    let own = |id: &str| d.pages.iter().any(|p| p.id == id && p.own && !sheets.iter().any(|s| s.page.path == p.path && blank(s)));
    d.parts = old.parts.iter().filter(|p| own(&p.page)).cloned().collect();
    if d.pages.iter().all(|p| p.own) {
        let have: HashSet<&str> = d.parts.iter().map(|p| p.refdes.as_str()).collect();
        let keep = |p: &String| have.contains(split_pin(p).0);
        d.nc = old.nc.iter().filter(|p| keep(p)).cloned().collect();
        d.nets = old.nets.iter().map(|n| Net { pins: n.pins.iter().filter(|p| keep(p)).cloned().collect(), ..n.clone() }).filter(|n| !n.pins.is_empty()).collect();
        return Ok(d);
    }
    let nl = netlist(dir, stem, kit)?;
    let have: HashSet<&str> = d.parts.iter().map(|p| p.refdes.as_str()).collect();
    let mut names = HashSet::new();
    let mut nets = Vec::new();
    for (full, pins) in &nl.nets {
        let pins: Vec<String> = pins.iter().map(|(r, p)| format!("{}.{}", r, p)).collect();
        if pins.len() < 2 {
            d.nc.extend(pins.into_iter().filter(|p| have.contains(split_pin(p).0)));
            continue;
        }
        let was = old.nets.iter().find(|n| n.pins.iter().any(|p| pins.contains(p)) && n.name == board::short(full));
        let base = board::short(full).replace([' ', '"', '{', '}'], "_");
        let mut name = base.clone();
        let mut k = 2;
        while !names.insert(name.clone()) {
            name = format!("{}_{}", base, k);
            k += 1;
        }
        nets.push(Net { kind: was.map(|n| n.kind.clone()).unwrap_or_else(|| if is_global(full) { board::kind_of(full).into() } else { "signal".into() }), amps: was.map(|n| n.amps).unwrap_or(0.0), name, pins });
    }
    d.nets = nets;
    Ok(d)
}

// ================================================================== Änderungen der KI
#[derive(Deserialize, Serialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Said {
    pub page: String,
    pub text: String,
    pub quote: String, // Stelle im Auftrag, die eine andere als die angezeigte Seite nennt
}

#[derive(Deserialize, Serialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Point {
    pub point: String,
    pub text: String,
    pub formula: String,
    pub unit: String,
    pub min: Option<f64>,
    pub max: Option<f64>,
    #[serde(rename = "ref")]
    pub refdes: String,
    // rechnet das Programm aus
    pub result: String,
    pub state: String, // ok | hint | self
}

#[derive(Deserialize, Serialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Missing {
    #[serde(rename = "ref")]
    pub refdes: String,
    pub search: String, // Herstellernummer oder Beschreibung für „Mit KI anlegen“
    pub reason: String,
}

#[derive(Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct PartIn {
    #[serde(rename = "ref")]
    pub refdes: String,
    pub symbol: String,
    pub value: String,
    pub footprint: String,
    pub role: String,
    pub page: String,
    pub stage: Option<i32>,
}

#[derive(Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Submit {
    pub new_pages: Vec<String>,
    pub parts: Vec<PartIn>,
    pub remove: Vec<String>,
    pub nets: Vec<Net>,
    pub nc: Vec<String>,
    pub summary: String,
    pub changes: Vec<Said>,
    pub checks: Vec<Point>,
    pub missing: Vec<Missing>,
}

// Auftrag des Nutzers, an dem die Änderungen gemessen werden
pub struct Scope<'a> {
    pub wish: &'a str,
    pub page: &'a str,
    pub selected: &'a [String],
}

fn plain(t: &str) -> String {
    t.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn new_page(d: &mut Design, name: &str, seed: &str) -> Result<String, String> {
    let name: String = name.trim().chars().filter(|c| !c.is_control() && !"/\\\"{}".contains(*c)).take(40).collect();
    if name.is_empty() {
        return Err("Bitte einen Namen für die Seite angeben.".into());
    }
    if d.pages.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) {
        return Err(format!("Die Seite „{}“ gibt es schon.", name));
    }
    let base: String = name.chars().map(|c| if c.is_alphanumeric() || "-_".contains(c) { c } else { '_' }).collect();
    let used = |f: &str| d.pages.iter().chain(&d.removed).any(|p| p.file.eq_ignore_ascii_case(f));
    let mut file = format!("{}.kicad_sch", base);
    let mut k = 2;
    while used(&file) {
        file = format!("{}_{}.kicad_sch", base, k);
        k += 1;
    }
    let n = d.pages.iter().chain(&d.removed).filter_map(|p| p.id.trim_start_matches('p').parse::<usize>().ok()).max().unwrap_or(0) + 1;
    let root = d.pages.first().ok_or("Der Schaltplan hat keine Seite.")?.path.clone();
    d.pages.push(Page { id: format!("p{}", n), name, file, own: true, path: format!("{}/{}", root, schdraw::uid(&format!("{}|{}|{}", root, n, seed))) });
    Ok(format!("p{}", n))
}

pub fn remove_page(d: &mut Design, id: &str, hand: &BTreeMap<String, Hand>) -> Result<(), String> {
    let i = d.pages.iter().position(|p| p.id == id).ok_or("Diese Seite gibt es nicht.")?;
    if i == 0 {
        return Err("Die erste Seite lässt sich nicht löschen.".into());
    }
    let p = d.pages[i].clone();
    if d.pages.iter().any(|q| q.path.starts_with(&format!("{}/", p.path))) {
        return Err("Diese Seite enthält weitere Seiten. Bitte zuerst diese löschen.".into());
    }
    d.pages.remove(i);
    let gone: HashSet<String> = d.parts.iter().filter(|x| x.page == id).map(|x| x.refdes.clone()).chain(hand.iter().filter(|h| h.1.page == id).map(|h| h.0.clone())).collect();
    drop_parts(d, &gone);
    d.removed.push(p);
    Ok(())
}

// Bauteile samt ihren Anschlüssen entfernen; ein allein übrig gebliebener Pin gilt als offen
fn drop_parts(d: &mut Design, gone: &HashSet<String>) {
    d.parts.retain(|p| !gone.contains(&p.refdes));
    d.nc.retain(|p| !gone.contains(split_pin(p).0));
    for n in &mut d.nets {
        n.pins.retain(|p| !gone.contains(split_pin(p).0));
    }
    tidy(d);
}

fn tidy(d: &mut Design) {
    let mut open = Vec::new();
    d.nets.retain(|n| {
        if n.pins.len() < 2 {
            open.extend(n.pins.iter().cloned());
        }
        n.pins.len() > 1
    });
    for p in open {
        if d.part(split_pin(&p).0).is_some() && !d.nc.contains(&p) {
            d.nc.push(p);
        }
    }
}

// Wendet die Angaben der KI an. Fehler gehen an die KI zurück, dann gilt nichts davon.
pub fn apply(old: &Design, s: &Submit, scope: &Scope, hand: &BTreeMap<String, Hand>, syms: &mut Syms, kit: &dyn Kit) -> Result<Design, Vec<String>> {
    let mut d = old.clone();
    let mut e: Vec<String> = Vec::new();
    d.edits.clear();
    for n in &s.new_pages {
        if let Err(x) = new_page(&mut d, n, scope.wish) {
            e.push(x);
        }
    }
    let shown = d.pages.iter().find(|p| p.id == scope.page).or(d.pages.first()).map(|p| p.id.clone()).unwrap_or_default();
    let page_of = |d: &Design, t: &str| if t.trim().is_empty() { Some(shown.clone()) } else { d.pages.iter().find(|p| p.id == t || p.name.eq_ignore_ascii_case(t.trim())).map(|p| p.id.clone()) };
    let missing: HashSet<&str> = s.missing.iter().map(|m| m.refdes.as_str()).collect();
    let mut touched: BTreeMap<String, BTreeSet<String>> = BTreeMap::new(); // Seite -> geänderte vorhandene Bauteile
    for r in &s.remove {
        if hand.contains_key(r) {
            e.push(format!("{}: Die Seite ist von Hand gezeichnet. Bauteile darauf lassen sich nicht entfernen, nur Wert und Footprint ändern.", r));
        } else if let Some(p) = d.part(r) {
            touched.entry(p.page.clone()).or_default().insert(r.clone());
        } else {
            e.push(format!("{}: Dieses Bauteil gibt es nicht.", r));
        }
    }
    for p in &s.parts {
        if let Some(h) = hand.get(&p.refdes) {
            if !p.symbol.is_empty() && p.symbol != h.lib_id {
                e.push(format!("{}: Die Seite ist von Hand gezeichnet. Dort lassen sich nur Wert und Footprint ändern, nicht das Symbol.", p.refdes));
            }
            for (k, v, was) in [("Value", &p.value, &h.value), ("Footprint", &p.footprint, &h.footprint)] {
                if !v.is_empty() && v != was {
                    d.edits.push(Edit { refdes: p.refdes.clone(), page: h.page.clone(), field: k.into(), value: v.clone() });
                    touched.entry(h.page.clone()).or_default().insert(p.refdes.clone());
                }
            }
            continue;
        }
        let page = match page_of(&d, &p.page) {
            Some(x) => x,
            None => {
                e.push(format!("{}: Die Seite „{}“ gibt es nicht.", p.refdes, p.page));
                continue;
            }
        };
        let was = d.part(&p.refdes).cloned();
        if let Some(w) = &was {
            touched.entry(w.page.clone()).or_default().insert(p.refdes.clone());
        } else if p.symbol.is_empty() && !missing.contains(p.refdes.as_str()) {
            e.push(format!("{}: Das Symbol fehlt. Gibt es kein passendes, gehört das Bauteil in missing.", p.refdes));
            continue;
        }
        let w = was.unwrap_or_default();
        let or = |a: &str, b: &str| if a.trim().is_empty() { b.to_string() } else { a.trim().to_string() };
        let mut n = Part { refdes: p.refdes.clone(), lib_id: or(&p.symbol, &w.lib_id), value: or(&p.value, &w.value), footprint: or(&p.footprint, &w.footprint), role: or(&p.role, &w.role), page: if p.page.trim().is_empty() && !w.page.is_empty() { w.page.clone() } else { page }, stage: p.stage.unwrap_or(w.stage) };
        if !n.lib_id.is_empty() && !syms.contains_key(&n.lib_id) {
            match kit.symbol(&n.lib_id) {
                Ok(x) => { syms.insert(n.lib_id.clone(), Sym::new(x)); }
                Err(x) => e.push(format!("{}: {}", n.refdes, x)),
            }
        }
        // ohne Angabe gilt der Footprint des Symbols
        if let Some(y) = syms.get(&n.lib_id) {
            let f = y.node.prop("Footprint").unwrap_or("");
            if n.footprint.is_empty() || w.lib_id != n.lib_id && p.footprint.is_empty() && !f.is_empty() {
                n.footprint = f.into();
            }
            if n.value.is_empty() {
                n.value = y.node.prop("Value").unwrap_or("").into();
            }
        }
        if n.footprint != w.footprint && !n.footprint.is_empty() {
            if let Err(x) = kit.footprint(&n.footprint).and_then(|t| board::read_foot(&t, &n.footprint)) {
                e.push(format!("{}: {}", n.refdes, x));
            }
        }
        match d.parts.iter_mut().find(|x| x.refdes == p.refdes) {
            Some(x) => *x = n,
            None => d.parts.push(n),
        }
    }
    let gone: HashSet<String> = s.remove.iter().cloned().collect();
    d.parts.retain(|p| !gone.contains(&p.refdes));
    d.nc.retain(|p| !gone.contains(split_pin(p).0));
    d.nets.iter_mut().for_each(|n| n.pins.retain(|p| !gone.contains(split_pin(p).0)));
    // genannte Netze gelten so, wie sie dastehen; ihre Pins verlassen andere Netze
    let given: HashSet<&String> = s.nets.iter().flat_map(|n| &n.pins).collect();
    for n in &mut d.nets {
        n.pins.retain(|p| !given.contains(p));
    }
    d.nc.retain(|p| !given.contains(p));
    for n in &s.nets {
        let name = n.name.trim().to_string();
        let was = d.nets.iter().position(|x| x.name == name);
        let kind = if ["power", "ground", "signal"].contains(&n.kind.as_str()) { n.kind.clone() } else { was.map(|i| d.nets[i].kind.clone()).unwrap_or_else(|| "signal".into()) };
        let mut seen = HashSet::new();
        let new = Net { amps: if n.amps > 0.0 { n.amps.min(100.0) } else { was.map(|i| d.nets[i].amps).unwrap_or(0.0) }, pins: n.pins.iter().map(|p| p.trim().to_string()).filter(|p| seen.insert(p.clone())).collect(), name, kind };
        match was {
            Some(i) => {
                // früher angeschlossene Pins, die nicht mehr genannt sind, müssen anderswo stehen
                let rest: Vec<String> = d.nets[i].pins.clone();
                d.nets[i] = new;
                for p in rest.into_iter().filter(|p| !s.nc.contains(p)) {
                    e.push(format!("{} war am Netz „{}“ und ist jetzt nirgends mehr genannt. Bitte in einem Netz oder in nc angeben.", p, d.nets[i].name));
                }
            }
            None if new.pins.is_empty() => {}
            None => d.nets.push(new),
        }
    }
    for p in &s.nc {
        d.nets.iter_mut().for_each(|n| n.pins.retain(|x| x != p));
        if !d.nc.contains(p) && !hand.contains_key(split_pin(p).0) {
            d.nc.push(p.clone());
        }
    }
    d.nets.retain(|n| !n.pins.is_empty());
    // durch Entfernen verwaiste Pins
    if !s.remove.is_empty() {
        tidy(&mut d);
    }
    // ein Wechsel des Symbols kann Pins verschwinden lassen
    schdraw::complete(&mut d, syms);

    // Seiten und Auswahl
    let quote_ok = |page: &str| s.changes.iter().any(|c| page_of(&d, &c.page).as_deref() == Some(page) && c.quote.trim().chars().count() > 2 && plain(scope.wish).contains(&plain(&c.quote)));
    for (page, refs) in &touched {
        let name = d.pages.iter().find(|p| p.id == *page).map(|p| p.name.as_str()).unwrap_or("");
        if *page != shown && scope.selected.is_empty() && !quote_ok(page) {
            e.push(format!("{}: Diese Bauteile stehen auf der Seite „{}“, angezeigt ist eine andere. Andere Seiten änderst du nur, wenn der Auftrag sie oder etwas darauf ausdrücklich nennt; gib dann in changes unter quote die Stelle aus dem Auftrag wörtlich an. Ist unklar, was gemeint ist, frage mit ask_user.", refs.iter().cloned().collect::<Vec<_>>().join(", "), name));
        }
        if !scope.selected.is_empty() {
            let more: Vec<&String> = refs.iter().filter(|r| !scope.selected.contains(r)).collect();
            if !more.is_empty() {
                e.push(format!("Der Nutzer hat nur {} zum Ändern ausgewählt. Nicht ändern: {}.", scope.selected.join(", "), more.into_iter().cloned().collect::<Vec<_>>().join(", ")));
            }
        }
    }
    let pins: BTreeMap<String, BTreeSet<String>> = hand.iter().map(|(r, h)| (r.clone(), h.pins.keys().cloned().collect())).collect();
    let mut all = schdraw::check(&d, syms, &pins);
    // fehlende Bauteile haben noch kein Symbol; gezeichnet wird erst, wenn es sie gibt
    if !missing.is_empty() {
        all.retain(|x| !missing.iter().any(|m| x.starts_with(&format!("{}:", m)) || x.contains(&format!(" {}.", m))));
    }
    e.extend(all);
    if e.is_empty() { Ok(d) } else { e.truncate(30); Err(e) }
}

pub fn ready(d: &Design) -> bool {
    !d.parts.is_empty() && d.parts.iter().all(|p| !p.lib_id.is_empty())
}

// ================================================================== Unterschiede zwischen zwei Ständen
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Change {
    pub page: String,
    #[serde(rename = "ref")]
    pub refdes: String,
    pub kind: String,   // new | changed | removed | net
    pub field: String,  // Value | Footprint | Symbol
    pub before: String,
    pub after: String,
}

pub fn diff(a: &Design, b: &Design, hand: &BTreeMap<String, Hand>) -> Vec<Change> {
    let mut out = Vec::new();
    for p in &b.parts {
        match a.part(&p.refdes) {
            None => out.push(Change { page: p.page.clone(), refdes: p.refdes.clone(), kind: "new".into(), after: p.value.clone(), ..Default::default() }),
            Some(o) => {
                for (k, x, y) in [("Value", &o.value, &p.value), ("Footprint", &o.footprint, &p.footprint), ("Symbol", &o.lib_id, &p.lib_id)] {
                    if x != y {
                        out.push(Change { page: p.page.clone(), refdes: p.refdes.clone(), kind: "changed".into(), field: k.into(), before: x.clone(), after: y.clone() });
                    }
                }
            }
        }
    }
    for p in a.parts.iter().filter(|p| b.part(&p.refdes).is_none()) {
        out.push(Change { page: p.page.clone(), refdes: p.refdes.clone(), kind: "removed".into(), before: p.value.clone(), ..Default::default() });
    }
    for e in &b.edits {
        let before = hand.get(&e.refdes).map(|h| if e.field == "Value" { h.value.clone() } else { h.footprint.clone() }).unwrap_or_default();
        out.push(Change { page: e.page.clone(), refdes: e.refdes.clone(), kind: "changed".into(), field: e.field.clone(), before, after: e.value.clone() });
    }
    // Netze, deren vorhandene Pins anders verbunden sind
    let set = |n: &Net| n.pins.iter().cloned().collect::<BTreeSet<_>>();
    let old: Vec<(&str, BTreeSet<String>)> = a.nets.iter().map(|n| (n.name.as_str(), set(n))).collect();
    for n in &b.nets {
        let s = set(n);
        if !old.iter().any(|o| o.1 == s) {
            let page = s.iter().find_map(|p| b.part(split_pin(p).0)).map(|p| p.page.clone()).unwrap_or_default();
            let was = old.iter().find(|o| o.0 == n.name).map(|o| o.1.iter().cloned().collect::<Vec<_>>().join(" ")).unwrap_or_default();
            out.push(Change { page, refdes: n.name.clone(), kind: "net".into(), before: was, after: s.into_iter().collect::<Vec<_>>().join(" "), ..Default::default() });
        }
    }
    out
}

// Änderungen, die in KiCad gemacht wurden: von Hand gezeichnete Teile zählen auf beiden Seiten mit
pub fn compare(a: &Design, hand_a: &BTreeMap<String, Hand>, b: &Design, hand_b: &BTreeMap<String, Hand>) -> Vec<Change> {
    let all = |d: &Design, h: &BTreeMap<String, Hand>| -> BTreeMap<String, (String, [String; 3])> {
        let own = d.parts.iter().map(|p| (p.refdes.clone(), (p.page.clone(), [p.value.clone(), p.footprint.clone(), p.lib_id.clone()])));
        own.chain(h.iter().map(|(r, h)| (r.clone(), (h.page.clone(), [h.value.clone(), h.footprint.clone(), h.lib_id.clone()])))).collect()
    };
    let (x, y) = (all(a, hand_a), all(b, hand_b));
    let mut out = Vec::new();
    for (r, (page, n)) in &y {
        let Some((_, o)) = x.get(r) else {
            out.push(Change { page: page.clone(), refdes: r.clone(), kind: "new".into(), after: n[0].clone(), ..Default::default() });
            continue;
        };
        for (i, f) in ["Value", "Footprint", "Symbol"].into_iter().enumerate().filter(|f| o[f.0] != n[f.0]) {
            out.push(Change { page: page.clone(), refdes: r.clone(), kind: "changed".into(), field: f.into(), before: o[i].clone(), after: n[i].clone() });
        }
    }
    out.extend(x.iter().filter(|o| !y.contains_key(o.0)).map(|(r, (page, o))| Change { page: page.clone(), refdes: r.clone(), kind: "removed".into(), before: o[0].clone(), ..Default::default() }));
    out
}

// Inhalt einer Seite ohne Werte, Footprints und das, was KiCad beim Speichern umschreibt
fn outline(page: &Node) -> Vec<String> {
    const SKIP: [&str; 11] = ["version", "generator", "generator_version", "uuid", "paper", "title_block", "lib_symbols", "sheet_instances", "symbol_instances", "embedded_fonts", "embedded_files"];
    fn points(n: &Node, out: &mut String) {
        for x in n.list().iter().skip(1) {
            if ["at", "xy", "size", "start", "mid", "end", "center"].contains(&x.head()) {
                x.list().iter().skip(1).for_each(|v| out.push_str(&format!(" {}", crate::sexp::num(num_or(v.text(), 0.0)))));
            } else if x.is("pts") {
                points(x, out);
            }
        }
    }
    let mut v: Vec<String> = page.list().iter().skip(1).filter(|x| !x.head().is_empty() && !SKIP.contains(&x.head())).map(|x| {
        let mut t = x.head().to_string();
        points(x, &mut t);
        if x.is("symbol") {
            t.push_str(&format!(" {} {} {} {} {} {}", x.val("lib_id"), x.val("unit"), x.val("mirror"), x.val("dnp") == "yes", x.val("in_bom") != "no", x.val("on_board") != "no"));
        } else if x.list().len() > 1 {
            t.push_str(&format!(" {}", x.arg(0)));
        }
        let mut p: Vec<String> = x.all("property").filter(|p| !["Value", "Footprint"].contains(&p.arg(0)) && !["", "~"].contains(&p.arg(1))).map(|p| format!("{}={}", p.arg(0), p.arg(1))).collect();
        p.sort();
        t + " " + &p.join("|")
    }).collect();
    v.sort();
    v
}

// Vom Programm gezeichnete Seiten, die KiCad nur neu gespeichert hat oder auf denen nur Werte und Footprints geändert sind,
// bleiben Seiten des Programms. Setzt die neuen Werte in old und die neuen Prüfsummen in drawn.
pub fn resaved(was: &Path, now: &Path, old: &mut Design, drawn: &mut BTreeMap<String, String>) {
    for p in old.pages.clone().iter().filter(|p| p.own) {
        let (Ok(a), Ok(b)) = (fs::read(was.join(&p.file)), fs::read(now.join(&p.file))) else { continue };
        if a == b || drawn.get(&p.file) != Some(&hash(&a)) {
            continue;
        }
        let read = |b: &[u8]| parse(&String::from_utf8_lossy(b)).ok();
        let (Some(x), Some(y)) = (read(&a), read(&b)) else { continue };
        if outline(&x) != outline(&y) {
            continue;
        }
        for s in y.all("symbol") {
            if let Some(q) = old.parts.iter_mut().find(|q| q.page == p.id && Some(q.refdes.as_str()) == s.prop("Reference")) {
                q.value = s.prop("Value").unwrap_or("").into();
                q.footprint = s.prop("Footprint").unwrap_or("").into();
            }
        }
        drawn.insert(p.file.clone(), hash(&b));
    }
}

// ================================================================== Zeichnen
// Projektdateien eines Stands: Projekt, Schaltplan, Layout und Bibliothekstabellen, ohne Sicherungen von KiCad
pub fn project_files(dir: &Path, stem: &str) -> Result<Vec<String>, String> {
    let mut v: Vec<String> = read_sheets(dir, stem)?.into_iter().map(|s| s.page.file).collect();
    for f in [format!("{}.kicad_pro", stem), format!("{}.kicad_pcb", stem), format!("{}.kicad_dru", stem), "sym-lib-table".into(), "fp-lib-table".into()] {
        if dir.join(&f).is_file() {
            v.push(f);
        }
    }
    v.sort();
    v.dedup();
    Ok(v)
}

pub fn copy_files(from: &Path, to: &Path, files: &[String]) -> Result<(), String> {
    for f in files {
        let t = to.join(f);
        if let Some(d) = t.parent() {
            fs::create_dir_all(d).map_err(|e| format!("{}: {}", d.display(), e))?;
        }
        fs::copy(from.join(f), &t).map_err(|e| format!("{}: {}", f, e))?;
    }
    Ok(())
}

pub fn hashes(dir: &Path, files: &[String]) -> BTreeMap<String, String> {
    files.iter().filter_map(|f| Some((f.clone(), hash(&fs::read(dir.join(f)).ok()?)))).collect()
}

fn blank_page(root: &Node, uuid: &str) -> Node {
    let mut n = Node::of("(kicad_sch (version 20250114) (generator \"eeschema\") (generator_version \"9.0\") (uuid \"\") (paper \"A4\") (lib_symbols) (embedded_fonts no))");
    n.put(Node::of(&format!("(uuid \"{}\")", uuid)));
    for k in ["version", "generator_version"] {
        if let Some(v) = root.get(k) {
            n.put(v.clone());
        }
    }
    if let Some(t) = root.get("title_block") {
        let l = n.list_mut().unwrap();
        let i = l.iter().position(|x| x.is("lib_symbols")).unwrap_or(l.len());
        l.insert(i, t.clone());
    }
    n
}

// Zeichnet new in den Ordner to (Kopie von from). Nur Seiten mit Änderungen werden neu geschrieben.
pub fn draw(from: &Path, to: &Path, stem: &str, old: &Design, new: &Design, kit: &dyn Kit) -> Result<(), String> {
    let files = project_files(from, stem)?;
    copy_files(from, to, &files)?;
    let sheets = read_sheets(from, stem)?;
    let mut syms = Syms::new();
    for p in &new.parts {
        if !syms.contains_key(&p.lib_id) {
            syms.insert(p.lib_id.clone(), Sym::new(kit.symbol(&p.lib_id)?));
        }
    }
    let hand = hand_parts(&sheets, new);
    // Anschlüsse an von Hand gezeichnete Seiten: je zusammenhängendem Stück ein globales Label
    let mut labels: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    if !hand.is_empty() {
        let nl = netlist(from, stem, kit)?;
        let full: HashMap<String, &str> = nl.nets.iter().filter(|n| n.1.len() > 1 || is_global(&n.0)).flat_map(|n| n.1.iter().map(move |p| (format!("{}.{}", p.0, p.1), n.0.as_str()))).collect();
        for n in &new.nets {
            let theirs: Vec<&String> = n.pins.iter().filter(|p| hand.contains_key(split_pin(p).0)).collect();
            let mut pieces: BTreeMap<String, &String> = BTreeMap::new();
            theirs.iter().for_each(|p| { pieces.entry(full.get(*p).map(|f| f.to_string()).unwrap_or_else(|| format!("unconnected-({})", p))).or_insert(p); });
            if pieces.len() < 2 && theirs.len() == n.pins.len() {
                continue;
            }
            for (f, p) in pieces {
                if is_global(&f) {
                    if board::short(&f) != n.name {
                        return Err(format!("Das Netz „{}“ heißt auf einer von Hand gezeichneten Seite „{}“. Bitte diesen Namen verwenden.", n.name, f));
                    }
                    continue;
                }
                labels.entry(hand[split_pin(p).0].page.clone()).or_default().push((p.clone(), n.name.clone()));
            }
        }
    }
    // Netze, an denen kein Ausgang hängt, brauchen ein PWR_FLAG für den ERC von KiCad
    let flagged = sheets.iter().any(|s| s.node.all("symbol").any(|x| x.val("lib_id") == "power:PWR_FLAG") && new.pages.iter().any(|p| p.path == s.page.path && !p.own));
    let kinds = |p: &String| { let (r, k) = split_pin(p); new.part(r).and_then(|x| syms.get(&x.lib_id)).and_then(|s| s.pin(k)).map(|p| p.kind.clone()).unwrap_or_default() };
    let flags: BTreeSet<String> = new.nets.iter().filter(|n| !(flagged && n.pins.iter().any(|p| hand.contains_key(split_pin(p).0)))).filter(|n| (n.kind != "signal" || n.pins.iter().any(|p| kinds(p) == "power_in")) && !n.pins.iter().any(|p| kinds(p) == "power_out")).map(|n| n.name.clone()).collect();
    let power = |n: &str| kit.symbol(&format!("power:{}", n)).ok().map(Sym::new);
    let root = &sheets[0];
    let number = |p: &Page| sheets.iter().find(|s| s.page.path == p.path).and_then(|s| s.number.parse::<usize>().ok());
    let mut last = sheets.iter().filter_map(|s| s.number.parse::<usize>().ok()).max().unwrap_or(1);
    let depth = |p: &Page| p.path.matches('/').count();
    let mut subs: Vec<(&Page, usize)> = Vec::new();
    for p in new.pages.iter().filter(|p| depth(p) == 2) {
        subs.push((p, number(p).unwrap_or_else(|| { last += 1; last })));
    }
    for (i, p) in new.pages.iter().enumerate() {
        let was = old.pages.iter().find(|o| o.path == p.path);
        let base = match sheets.iter().find(|s| s.page.path == p.path) {
            Some(s) => s.node.clone(),
            None => blank_page(&root.node, &schdraw::uid(&p.path)),
        };
        let structure = i == 0 && (old.pages.iter().map(|p| (&p.path, &p.name)).ne(new.pages.iter().map(|p| (&p.path, &p.name))));
        let node = if p.own {
            let mine = |d: &Design| -> (Vec<Part>, Vec<(String, String, Vec<String>, bool)>, Vec<String>) {
                let refs: HashSet<&str> = d.parts.iter().filter(|x| x.page == p.id).map(|x| x.refdes.as_str()).collect();
                let here = |q: &String| refs.contains(split_pin(q).0);
                (d.parts.iter().filter(|x| x.page == p.id).cloned().collect(), d.nets.iter().filter(|n| n.pins.iter().any(here)).map(|n| (n.name.clone(), n.kind.clone(), n.pins.iter().filter(|q| here(q)).cloned().collect(), n.pins.iter().all(here))).collect(), d.nc.iter().filter(|q| here(q)).cloned().collect())
            };
            if was.is_some() && !structure && mine(old) == mine(new) {
                continue;
            }
            let c = Ctx { project: stem, syms: &syms, power: &power, flags: &flags, sheets: if i == 0 { subs.clone() } else { vec![] } };
            schdraw::draw(new, p, &base, &c)?
        } else {
            let edits: Vec<&Edit> = new.edits.iter().filter(|e| e.page == p.id).collect();
            let marks = labels.remove(&p.id).unwrap_or_default();
            if edits.is_empty() && marks.is_empty() && !structure {
                continue;
            }
            let mut n = base;
            schdraw::patch(&mut n, &p.path, &edits, &marks)?;
            if structure {
                hand_root(&mut n, stem, p, &subs, new);
            }
            n
        };
        write(&to.join(&p.file), &node.write())?;
    }
    for p in &new.removed {
        if !new.pages.iter().any(|q| q.file == p.file) {
            let _ = fs::remove_file(to.join(&p.file));
        }
    }
    Ok(())
}

// Blattsymbole auf einer von Hand gezeichneten ersten Seite ergänzen, umbenennen und entfernen
fn hand_root(n: &mut Node, stem: &str, root: &Page, subs: &[(&Page, usize)], new: &Design) {
    let id = |p: &Page| p.path.rsplit('/').next().unwrap_or("").to_string();
    let gone: HashSet<String> = new.removed.iter().map(id).collect();
    let l = n.list_mut().unwrap();
    l.retain(|x| !x.is("sheet") || !gone.contains(x.val("uuid")));
    for (p, _) in subs {
        if let Some(s) = l.iter_mut().find(|x| x.is("sheet") && x.val("uuid") == id(p)) {
            if !s.set_prop("Sheetname", &p.name) {
                s.set_prop("Sheet name", &p.name);
            }
        }
    }
    let add: Vec<&(&Page, usize)> = subs.iter().filter(|(p, _)| !l.iter().any(|x| x.is("sheet") && x.val("uuid") == id(p))).collect();
    let b = schdraw::extent(l, &Syms::new());
    let grid = |v: f64| (v / schdraw::G).round() * schdraw::G;
    let at = l.iter().position(|x| x.is("sheet_instances") || x.is("embedded_fonts")).unwrap_or(l.len());
    let nodes: Vec<Node> = add.iter().enumerate().map(|(k, (p, no))| schdraw::sheet_node(stem, root, p, *no, (grid(b[0].max(15.0)) + (k % 5) as f64 * 40.0 * schdraw::G, grid(b[3] + 15.0) + (k / 5) as f64 * 20.0 * schdraw::G))).collect();
    l.splice(at..at, nodes);
}

// ================================================================== Prüfen
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Finding {
    pub severity: String, // error | warning
    pub kind: String,
    pub text: String,
    pub items: Vec<String>,
}

fn findings(list: &Value, out: &mut Vec<Finding>) {
    for v in list.as_array().into_iter().flatten() {
        if v["excluded"].as_bool() == Some(true) {
            continue;
        }
        let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
        out.push(Finding { severity: t("severity"), kind: t("type"), text: cut(&t("description")), items: v["items"].as_array().into_iter().flatten().filter_map(|i| i["description"].as_str()).map(cut).collect() });
    }
}

// Vergleich mit den Bibliotheken von KiCad: sagt nichts über die Schaltung aus
const LIBRARY_ISSUES: [&str; 5] = ["lib_symbol_issues", "lib_symbol_mismatch", "footprint_link_issues", "lib_footprint_issues", "lib_footprint_mismatch"];

pub fn erc(dir: &Path, stem: &str, kit: &dyn Kit) -> Result<Vec<Finding>, String> {
    let out = dir.join(WORK).join("erc.json");
    fs::create_dir_all(dir.join(WORK)).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&out);
    let r = kit.cli(&["sch", "erc", "--format", "json", "--severity-all", "-o", &out.to_string_lossy(), &dir.join(format!("{}.kicad_sch", stem)).to_string_lossy()]);
    let v: Value = match read(&out) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| e.to_string())?,
        Err(e) => return Err(r.err().unwrap_or(e)),
    };
    let mut f = Vec::new();
    v["sheets"].as_array().into_iter().flatten().for_each(|s| findings(&s["violations"], &mut f));
    f.retain(|x| !LIBRARY_ISSUES.contains(&x.kind.as_str()));
    Ok(f)
}

// Ist gezeichnet, was im Modell steht? Vergleicht jedes Netz mit der Netzliste von KiCad.
pub fn verify(d: &Design, nl: &Netlist, hand: &BTreeMap<String, Hand>) -> Vec<String> {
    let known = |r: &str| d.part(r).is_some() || hand.contains_key(r);
    let real: Vec<(&str, BTreeSet<String>)> = nl.nets.iter().map(|n| (n.0.as_str(), n.1.iter().filter(|p| known(&p.0)).map(|p| format!("{}.{}", p.0, p.1)).collect::<BTreeSet<_>>())).filter(|n| n.1.len() > 1).collect();
    let want: Vec<(&str, BTreeSet<String>)> = d.nets.iter().map(|n| (n.name.as_str(), n.pins.iter().cloned().collect())).collect();
    let mut e = Vec::new();
    for (n, s) in &want {
        if !real.iter().any(|r| r.1 == *s) {
            let got: Vec<String> = real.iter().filter(|r| !r.1.is_disjoint(s)).map(|r| r.1.iter().cloned().collect::<Vec<_>>().join(" ")).collect();
            e.push(format!("Netz {}: geplant {}, gezeichnet {}", n, s.iter().cloned().collect::<Vec<_>>().join(" "), if got.is_empty() { "nichts".into() } else { got.join(" | ") }));
        }
    }
    for (n, s) in &real {
        if !want.iter().any(|w| w.1 == *s) {
            e.push(format!("Netz {}: verbindet {}, das ist nicht geplant", n, s.iter().cloned().collect::<Vec<_>>().join(" ")));
        }
    }
    for p in d.parts.iter().filter(|p| !nl.comps.iter().any(|c| c.refdes == p.refdes)) {
        e.push(format!("{} fehlt in der Zeichnung", p.refdes));
    }
    e
}

// Seite als SVG, in Millimetern; i zählt ab 0 in der Reihenfolge von read_sheets. KiCad schreibt alle Seiten auf einmal
// und benennt die Dateien nach den Seitennamen; --pages liefert in KiCad 10.0.9 immer nur die erste Seite.
pub fn page_svg(dir: &Path, stem: &str, i: usize, kit: &dyn Kit) -> Result<String, String> {
    let d = dir.join(WORK).join("seiten");
    let sheets = read_sheets(dir, stem)?;
    if !d.is_dir() {
        let tmp = dir.join(WORK).join("seiten.neu");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        kit.cli(&["sch", "export", "svg", "-o", &tmp.to_string_lossy(), &dir.join(format!("{}.kicad_sch", stem)).to_string_lossy()])?;
        let _ = fs::rename(&tmp, &d);
    }
    let mut name = String::new();
    let mut k = i;
    while let Some(p) = sheets.get(k).ok_or("Diese Seite gibt es nicht.")?.parent {
        name = format!("-{}{}", sheets[k].page.name, name);
        k = p;
    }
    let key = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let want = key(&format!("{}{}", stem, name));
    let f = fs::read_dir(&d).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).find(|p| p.file_stem().is_some_and(|s| key(&s.to_string_lossy()) == want)).ok_or("KiCad hat kein Bild der Seite geliefert.")?;
    read(&f)
}

// Rechnung der KI nachrechnen: Zahlen mit + - * / ^, Klammern, sqrt, ln, log, exp
pub fn eval(t: &str) -> Option<f64> {
    struct P<'a>(std::iter::Peekable<std::str::Chars<'a>>);
    impl P<'_> {
        fn ws(&mut self) { while self.0.peek().is_some_and(|c| c.is_whitespace()) { self.0.next(); } }
        fn eat(&mut self, c: char) -> bool { self.ws(); if self.0.peek() == Some(&c) { self.0.next(); true } else { false } }
        fn sum(&mut self, n: u32) -> Option<f64> {
            let mut v = self.product(n)?;
            loop { if self.eat('+') { v += self.product(n)? } else if self.eat('-') { v -= self.product(n)? } else { return Some(v) } }
        }
        fn product(&mut self, n: u32) -> Option<f64> {
            let mut v = self.sign(n)?;
            loop { if self.eat('*') || self.eat('·') || self.eat('×') { v *= self.sign(n)? } else if self.eat('/') { v /= self.sign(n)? } else { return Some(v) } }
        }
        fn sign(&mut self, n: u32) -> Option<f64> { if n > 60 { return None } if self.eat('-') { Some(-self.sign(n + 1)?) } else { self.power(n) } }
        fn power(&mut self, n: u32) -> Option<f64> { let b = self.atom(n)?; if self.eat('^') { Some(b.powf(self.sign(n + 1)?)) } else { Some(b) } }
        fn atom(&mut self, n: u32) -> Option<f64> {
            if self.eat('(') { let v = self.sum(n + 1)?; return self.eat(')').then_some(v) }
            self.ws();
            let mut s = String::new();
            while let Some(c) = self.0.peek().copied() {
                let exp = s.starts_with(|c: char| c.is_ascii_digit() || c == '.') && s.ends_with(['e', 'E']) && (c == '-' || c == '+');
                if c.is_ascii_alphanumeric() || c == '.' || exp { s.push(c); self.0.next(); } else { break }
            }
            if let Ok(v) = s.parse::<f64>() { return Some(v) }
            let f: fn(f64) -> f64 = match s.as_str() { "sqrt" => f64::sqrt, "ln" => f64::ln, "log" => f64::log10, "exp" => f64::exp, "pi" => return Some(std::f64::consts::PI), _ => return None };
            if !self.eat('(') { return None }
            let v = self.sum(n + 1)?;
            self.eat(')').then(|| f(v))
        }
    }
    if t.len() > 400 { return None }
    let mut p = P(t.chars().peekable());
    let v = p.sum(0)?;
    p.ws();
    (p.0.peek().is_none() && v.is_finite()).then_some(v)
}

fn short_num(v: f64) -> String {
    if v != 0.0 && (v.abs() < 0.001 || v.abs() >= 1e6) { format!("{:.3e}", v) } else { let d = (3 - v.abs().max(1e-9).log10().floor() as i32).clamp(0, 6) as usize; let s = format!("{:.*}", d, v); if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').into() } else { s } }
}

// Prüfpunkte der KI mit nachgerechnetem Ergebnis, dazu eigene Prüfungen des Programms
pub fn points(list: &[Point], d: &Design, syms: &Syms) -> Vec<Point> {
    let mut out: Vec<Point> = list.iter().take(20).map(|p| {
        let mut p = Point { point: cut(&p.point), text: cut(&p.text), formula: cut(&p.formula), unit: p.unit.chars().take(8).collect(), ..p.clone() };
        match eval(&p.formula).filter(|_| p.min.is_some() || p.max.is_some()) {
            Some(v) => {
                let range = match (p.min, p.max) { (Some(a), Some(b)) => format!("{} bis {}", short_num(a), short_num(b)), (Some(a), None) => format!("≥ {}", short_num(a)), (None, Some(b)) => format!("≤ {}", short_num(b)), _ => String::new() };
                p.result = format!("{} {} ({} {})", short_num(v), p.unit, range, p.unit).replace(" )", ")").replace("  ", " ");
                p.state = if p.min.is_none_or(|m| v >= m - 1e-9) && p.max.is_none_or(|m| v <= m + 1e-9) { "ok" } else { "hint" }.into();
            }
            None => {
                p.result = String::new();
                p.state = "self".into();
            }
        }
        p
    }).collect();
    let ground = |n: &Net| n.kind == "ground";
    for u in d.parts.iter().filter(|p| p.refdes.starts_with('U')) {
        let Some(s) = syms.get(&u.lib_id) else { continue };
        let rails: BTreeSet<&str> = s.pins.iter().filter(|p| p.kind == "power_in").filter_map(|p| d.net_of(&format!("{}.{}", u.refdes, p.num))).map(|i| &d.nets[i]).filter(|n| !ground(n)).map(|n| n.name.as_str()).collect();
        for r in rails {
            let on = |c: &Part, f: &dyn Fn(&Net) -> bool| d.nets.iter().any(|n| f(n) && n.pins.iter().any(|p| split_pin(p).0 == c.refdes));
            let n = d.parts.iter().filter(|c| c.refdes.starts_with('C') && on(c, &|n| n.name == r) && on(c, &ground)).count();
            out.push(Point { point: "Abblockkondensator".into(), refdes: u.refdes.clone(), result: r.into(), text: if n == 0 { "fehlt".into() } else { "vorhanden".into() }, state: if n == 0 { "hint" } else { "ok" }.into(), ..Default::default() });
        }
    }
    out
}

// ================================================================== Layout
pub fn feet(nl: &Netlist, kit: &dyn Kit) -> Result<board::Feet, String> {
    let none: Vec<&str> = nl.comps.iter().filter(|c| c.footprint.trim().is_empty()).map(|c| c.refdes.as_str()).collect();
    if !none.is_empty() {
        return Err(format!("Ohne Footprint: {}. Bitte im Schaltplan zuordnen.", none.join(", ")));
    }
    let mut out = board::Feet::new();
    for c in &nl.comps {
        if !out.contains_key(&c.footprint) {
            out.insert(c.footprint.clone(), board::read_foot(&kit.footprint(&c.footprint).map_err(|e| format!("{}: {}", c.refdes, e))?, &c.footprint).map_err(|e| format!("{}: {}", c.refdes, e))?);
        }
    }
    Ok(out)
}

// Layout in den Ordner schreiben, Flächen füllen und prüfen
pub fn make_board(dir: &Path, stem: &str, nl: &Netlist, feet: &board::Feet, job: &Job, kit: &dyn Kit, step: &mut dyn FnMut(usize, usize) -> bool) -> Result<(board::Report, Vec<Finding>), String> {
    let (sch, pcb, pro) = (dir.join(format!("{}.kicad_sch", stem)), dir.join(format!("{}.kicad_pcb", stem)), dir.join(format!("{}.kicad_pro", stem)));
    let hole = if job.holes == 0 { None } else { let n = format!("MountingHole:{}", board::screw(job).0); Some(board::read_foot(&kit.footprint(&n)?, &n)?) };
    let empty = kit.empty_board(&sch, job)?;
    let (text, rep) = board::build(&empty, nl, feet, hole.as_ref(), job, stem, step)?;
    write(&pcb, &text)?;
    write(&pro, &board::write_rules(&read(&pro).unwrap_or_else(|_| "{}".into()), nl, job)?)?;
    let w = dir.join(WORK);
    fs::create_dir_all(&w).map_err(|e| e.to_string())?;
    let out = w.join("drc.json");
    let _ = fs::remove_file(&out);
    let (o, p) = (out.to_string_lossy().to_string(), pcb.to_string_lossy().to_string());
    let base = ["pcb", "drc", "--format", "json", "--severity-all", "--schematic-parity", "-o", &o];
    let fill = job.tracks != "none";
    let mut r = if fill { kit.cli(&[&base[..], &["--refill-zones", "--save-board", &p]].concat()) } else { kit.cli(&[&base[..], &[p.as_str()]].concat()) };
    if fill && !out.is_file() {
        // KiCad 9 kennt die beiden Schalter noch nicht
        kit.fill_old(&pcb)?;
        r = kit.cli(&[&base[..], &[p.as_str()]].concat());
    }
    let v: Value = match read(&out) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| e.to_string())?,
        Err(e) => return Err(r.err().unwrap_or(e)),
    };
    let mut f = Vec::new();
    findings(&v["violations"], &mut f);
    findings(&v["schematic_parity"], &mut f);
    if fill {
        findings(&v["unconnected_items"], &mut f);
    }
    f.retain(|x| !LIBRARY_ISSUES.contains(&x.kind.as_str()));
    Ok((rep, f))
}

pub fn board_svg(dir: &Path, stem: &str, bottom: bool, kit: &dyn Kit) -> Result<String, String> {
    let out = dir.join(WORK).join(if bottom { "unten.svg" } else { "oben.svg" });
    if let Ok(t) = read(&out) {
        return Ok(t);
    }
    fs::create_dir_all(dir.join(WORK)).map_err(|e| e.to_string())?;
    let l = if bottom { "B.Cu,B.Mask,B.SilkS,Edge.Cuts" } else { "F.Cu,F.Mask,F.SilkS,Edge.Cuts" };
    kit.cli(&["pcb", "export", "svg", "--mode-single", "--page-size-mode", "2", "--exclude-drawing-sheet", "-l", l, "-o", &out.to_string_lossy(), &dir.join(format!("{}.kicad_pcb", stem)).to_string_lossy()])?;
    read(&out)
}

// ================================================================== Ins Projekt übernehmen
// Sichert die bisherigen Dateien und ersetzt sie. base: Prüfsummen des Projekts, auf denen der Stand aufbaut
pub fn adopt(from: &Path, project: &Path, files: &[String], delete: &[String], base: &BTreeMap<String, String>, backup: &Path) -> Result<(), String> {
    for f in files.iter().chain(delete) {
        let now = fs::read(project.join(f)).ok().map(|b| hash(&b));
        if now.as_ref() != base.get(f) {
            return Err(format!("„{}“ hat sich seit Beginn des Auftrags geändert. Bitte das Projekt neu laden, sonst ginge die Änderung verloren.", f));
        }
    }
    let old: Vec<String> = files.iter().chain(delete).filter(|f| project.join(f).is_file()).cloned().collect();
    copy_files(project, backup, &old).map_err(|e| format!("Die Sicherung ist fehlgeschlagen: {}", e))?;
    // erst alle neuen Dateien daneben schreiben, dann tauschen
    let tmp = |f: &String| project.join(format!("{}.ked-neu", f));
    let clean = || files.iter().for_each(|f| { let _ = fs::remove_file(tmp(f)); });
    for f in files {
        if let Some(d) = project.join(f).parent() {
            let _ = fs::create_dir_all(d);
        }
        if let Err(e) = fs::copy(from.join(f), tmp(f)) {
            clean();
            return Err(format!("{}: {}", f, e));
        }
    }
    let undo = || { let _ = copy_files(backup, project, &old); clean(); };
    for f in files {
        if let Err(e) = fs::rename(tmp(f), project.join(f)) {
            undo();
            return Err(format!("{}: {}", f, e));
        }
    }
    for f in delete.iter().filter(|f| project.join(f).is_file()) {
        if let Err(e) = fs::remove_file(project.join(f)) {
            undo();
            return Err(format!("{}: {}", f, e));
        }
    }
    Ok(())
}
