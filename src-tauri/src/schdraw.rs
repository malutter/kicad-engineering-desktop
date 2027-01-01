// PCB-Design, Teil 1: Schaltplanseiten aus Bauteilen und Netzen zeichnen. Die KI liefert nur, welche Bauteile es gibt und was
// womit verbunden ist; Anordnung, Leitungen, Versorgungssymbole und Labels setzt das Programm auf dem 1,27-mm-Raster.
// Ob das Ergebnis elektrisch stimmt, prüft design.rs anschließend mit der Netzliste und dem ERC von kicad-cli.
use crate::sexp::{num, quote, Node};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

pub const G: f64 = 1.27; // Raster in mm

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Part {
    #[serde(rename = "ref")]
    pub refdes: String,
    pub lib_id: String,
    pub value: String,
    pub footprint: String,
    pub role: String,
    pub page: String, // Kennung der Seite
    pub stage: i32,   // Platz im Signalfluss, von links nach rechts
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Net {
    pub name: String,
    pub kind: String, // power | ground | signal
    pub amps: f64,
    pub pins: Vec<String>, // „U1.3“
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Page {
    pub id: String,
    pub name: String,
    pub file: String, // relativ zum Projektordner
    pub own: bool,    // vom Programm gezeichnet; fremde Seiten bleiben, wie sie sind
    pub path: String, // Instanzpfad im Projekt, z. B. /<Wurzel>/<Blatt>
}

// Änderung an einem Bauteil einer fremden Seite
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Edit {
    #[serde(rename = "ref")]
    pub refdes: String,
    pub page: String,
    pub field: String,
    pub value: String,
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Design {
    pub pages: Vec<Page>,
    pub parts: Vec<Part>,
    pub nets: Vec<Net>,
    pub nc: Vec<String>, // bewusst offene Pins
    pub edits: Vec<Edit>,
    pub removed: Vec<Page>, // gelöschte Seiten, ihre Dateien verschwinden beim Übernehmen
}

pub fn split_pin(p: &str) -> (&str, &str) {
    p.split_once('.').unwrap_or((p, ""))
}

impl Design {
    pub fn net_of(&self, pin: &str) -> Option<usize> {
        self.nets.iter().position(|n| n.pins.iter().any(|p| p == pin))
    }

    pub fn part(&self, r: &str) -> Option<&Part> {
        self.parts.iter().find(|p| p.refdes == r)
    }
}

// feste Kennung aus einem Text: Bauteile behalten sie beim Neuzeichnen, damit das Layout sie wiederfindet
pub fn uid(seed: &str) -> String {
    let h = |k: u8| {
        let mut h = DefaultHasher::new();
        k.hash(&mut h);
        seed.hash(&mut h);
        h.finish()
    };
    let s = format!("{:016x}{:016x}", h(1), h(2));
    format!("{}-{}-4{}-a{}-{}", &s[0..8], &s[8..12], &s[13..16], &s[17..20], &s[20..32])
}

// ================================================================== Symbole
#[derive(Clone, Debug)]
pub struct Pin {
    pub num: String,
    pub name: String,
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub out: (i32, i32), // Richtung vom Gehäuse weg, y nach oben
    pub unit: u32,
}

#[derive(Clone, Debug)]
pub struct Sym {
    pub node: Node,
    pub pins: Vec<Pin>,
    pub units: u32,
}

// Symbol samt Basissymbol aus einer Bibliotheksdatei, benannt wie im Schaltplan („Bibliothek:Name“)
pub fn flatten(lib: &Node, name: &str, lib_id: &str) -> Result<Node, String> {
    let find = |n: &str| lib.all("symbol").find(|s| s.arg(0) == n).ok_or_else(|| format!("Das Symbol „{}“ gibt es nicht.", n));
    let own = find(name)?;
    let mut chain = vec![own];
    while let Some(b) = chain[chain.len() - 1].get("extends") {
        if chain.len() > 8 {
            return Err(format!("Das Symbol „{}“ verweist auf sich selbst.", name));
        }
        chain.push(find(b.arg(0))?);
    }
    let base = chain[chain.len() - 1];
    let mut out = base.clone();
    for c in chain.iter().rev().skip(1) {
        for p in c.all("property") {
            let l = out.list_mut().unwrap();
            match l.iter().position(|x| x.is("property") && x.arg(0) == p.arg(0)) {
                Some(i) => l[i] = p.clone(),
                None => {
                    let i = l.iter().rposition(|x| x.is("property")).map(|i| i + 1).unwrap_or(l.len());
                    l.insert(i, p.clone());
                }
            }
        }
    }
    let short = lib_id.rsplit(':').next().unwrap_or(name).to_string();
    let old = base.arg(0).to_string();
    let l = out.list_mut().unwrap();
    l[1] = Node::Str(lib_id.into());
    for s in l.iter_mut().filter(|s| s.is("symbol")) {
        let n = s.arg(0).strip_prefix(&old).map(|r| format!("{}{}", short, r));
        if let (Some(n), Some(v)) = (n, s.list_mut()) {
            v[1] = Node::Str(n);
        }
    }
    Ok(out)
}

fn unit_style(name: &str) -> (u32, u32) {
    let mut it = name.rsplitn(3, '_');
    let s = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let u = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    (u, s)
}

impl Sym {
    pub fn new(node: Node) -> Sym {
        let mut pins = Vec::new();
        let mut units = 1;
        for s in node.all("symbol") {
            let (u, st) = unit_style(s.arg(0));
            units = units.max(u);
            if st > 1 {
                continue;
            }
            for p in s.all("pin") {
                let Some(at) = p.get("at") else { continue };
                let out = match at.f(2).round() as i32 {
                    0 => (-1, 0),
                    90 => (0, -1),
                    180 => (1, 0),
                    _ => (0, 1),
                };
                pins.push(Pin { num: p.val("number").into(), name: p.val("name").into(), kind: p.arg(0).into(), x: at.f(0), y: at.f(1), out, unit: u });
            }
        }
        Sym { node, pins, units }
    }

    pub fn pin(&self, n: &str) -> Option<&Pin> {
        self.pins.iter().find(|p| p.num == n)
    }

    // Kasten der Grafik einer Einheit ohne Pins, y nach oben: [links, unten, rechts, oben]
    pub fn body(&self, unit: u32) -> [f64; 4] {
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        let mut add = |x: f64, y: f64| b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        for s in self.node.all("symbol") {
            let (u, st) = unit_style(s.arg(0));
            if st > 1 || (u != 0 && u != unit) {
                continue;
            }
            for g in s.list() {
                match g.head() {
                    "rectangle" | "arc" => ["start", "mid", "end"].iter().filter_map(|k| g.get(k)).for_each(|p| add(p.f(0), p.f(1))),
                    "polyline" | "bezier" => g.get("pts").into_iter().flat_map(|p| p.all("xy")).for_each(|p| add(p.f(0), p.f(1))),
                    "circle" => {
                        if let (Some(c), Some(r)) = (g.get("center"), g.get("radius")) {
                            add(c.f(0) - r.f(0), c.f(1) - r.f(0));
                            add(c.f(0) + r.f(0), c.f(1) + r.f(0));
                        }
                    }
                    "pin" => {
                        if let (Some(at), Some(len)) = (g.get("at"), g.get("length")) {
                            let a = at.f(2).to_radians();
                            add(at.f(0) + a.cos() * len.f(0), at.f(1) + a.sin() * len.f(0));
                        }
                    }
                    _ => {}
                }
            }
        }
        if b[0] > b[2] { [-1.27, -1.27, 1.27, 1.27] } else { b }
    }
}

// Lage eines Symbols auf der Seite
#[derive(Clone, Copy, Debug, Default)]
pub struct Tr {
    pub x: f64,
    pub y: f64,
    pub rot: i32,
    pub mx: bool, // (mirror x): an der waagerechten Achse gespiegelt
    pub my: bool,
}

impl Tr {
    pub fn dir(&self, x: f64, y: f64) -> (f64, f64) {
        let (x, y) = (x, -y);
        let (mut a, mut b) = match self.rot.rem_euclid(360) {
            90 => (y, -x),
            180 => (-x, -y),
            270 => (-y, x),
            _ => (x, y),
        };
        if self.mx {
            b = -b;
        }
        if self.my {
            a = -a;
        }
        (a, b)
    }

    pub fn at(&self, x: f64, y: f64) -> (f64, f64) {
        let d = self.dir(x, y);
        (self.x + d.0, self.y + d.1)
    }

    pub fn of(sym: &Node) -> Tr {
        let m = sym.val("mirror");
        sym.get("at").map(|a| Tr { x: a.f(0), y: a.f(1), rot: a.f(2).round() as i32, mx: m == "x", my: m == "y" }).unwrap_or_default()
    }

    // [links, oben, rechts, unten] auf der Seite
    pub fn rect(&self, b: [f64; 4]) -> [f64; 4] {
        let (p, q) = (self.at(b[0], b[1]), self.at(b[2], b[3]));
        [p.0.min(q.0), p.1.min(q.1), p.0.max(q.0), p.1.max(q.1)]
    }
}

pub type Syms = BTreeMap<String, Sym>;

// ================================================================== Angaben der KI prüfen
pub fn good_ref(r: &str) -> bool {
    let l = r.trim_start_matches(|c: char| c.is_ascii_uppercase());
    !l.is_empty() && l.len() < r.len() && l.len() <= 4 && l.bytes().all(|b| b.is_ascii_digit())
}

// Pins an derselben Stelle sind in KiCad verbunden. Fehlt einer davon in den Netzen, gehört er zum Netz des anderen.
// Pins vom Typ „nicht verbunden“ bleiben offen.
pub fn complete(d: &mut Design, syms: &Syms) {
    for p in d.parts.clone() {
        let Some(s) = syms.get(&p.lib_id) else { continue };
        for a in &s.pins {
            let id = format!("{}.{}", p.refdes, a.num);
            if d.net_of(&id).is_some() {
                continue;
            }
            let twin = s.pins.iter().filter(|b| b.num != a.num && b.unit == a.unit && (b.x - a.x).abs() + (b.y - a.y).abs() < 0.01).find_map(|b| d.net_of(&format!("{}.{}", p.refdes, b.num)));
            if let Some(n) = twin {
                d.nc.retain(|x| *x != id);
                d.nets[n].pins.push(id);
            } else if (a.kind == "no_connect" || a.kind == "free") && !d.nc.contains(&id) {
                d.nc.push(id);
            }
        }
    }
}

// Fehler, die die KI verbessern soll. foreign: Bauteile auf fremden Seiten und ihre Pins
pub fn check(d: &Design, syms: &Syms, foreign: &BTreeMap<String, BTreeSet<String>>) -> Vec<String> {
    let mut e = Vec::new();
    let mut seen = BTreeSet::new();
    for p in &d.parts {
        if !good_ref(&p.refdes) {
            e.push(format!("{}: Die Referenz muss aus Großbuchstaben und einer Zahl bestehen, z. B. R1.", p.refdes));
        }
        if !seen.insert(&p.refdes) || foreign.contains_key(&p.refdes) {
            e.push(format!("{}: Diese Referenz gibt es mehrfach.", p.refdes));
        }
        if !d.pages.iter().any(|g| g.id == p.page && g.own) {
            e.push(format!("{}: Die Seite „{}“ gibt es nicht oder sie ist von Hand gezeichnet.", p.refdes, p.page));
        }
        if p.footprint.trim().is_empty() {
            e.push(format!("{}: Der Footprint fehlt.", p.refdes));
        }
        if !syms.contains_key(&p.lib_id) {
            e.push(format!("{}: Das Symbol „{}“ gibt es nicht.", p.refdes, p.lib_id));
        }
    }
    let mut used: HashMap<&str, &str> = HashMap::new();
    let mut names = BTreeSet::new();
    for n in &d.nets {
        if n.name.trim().is_empty() || n.name.contains(['"', '/', '{', '}', ' ', '\n']) {
            e.push(format!("Netz „{}“: Der Name darf nicht leer sein und keine Leerzeichen, Schrägstriche oder Klammern enthalten.", n.name));
        }
        if !names.insert(&n.name) {
            e.push(format!("Netz „{}“ gibt es mehrfach.", n.name));
        }
        if n.pins.len() < 2 {
            e.push(format!("Netz „{}“ hat nur {} Pin. Offene Pins gehören in nc.", n.name, n.pins.len()));
        }
        let mut drivers = Vec::new();
        for p in &n.pins {
            if let Some(o) = used.insert(p, &n.name) {
                e.push(format!("{} steht in den Netzen „{}“ und „{}“.", p, o, n.name));
            }
            let (r, k) = split_pin(p);
            if let Some(pins) = foreign.get(r) {
                if !pins.contains(k) {
                    e.push(format!("{}: {} hat keinen Pin {}.", n.name, r, k));
                }
                continue;
            }
            match d.part(r).and_then(|x| syms.get(&x.lib_id)) {
                None => e.push(format!("Netz „{}“: {} gehört zu keinem Bauteil.", n.name, p)),
                Some(s) => match s.pin(k) {
                    None => e.push(format!("{} hat keinen Pin {}. Vorhanden: {}", r, k, s.pins.iter().map(|x| x.num.as_str()).collect::<Vec<_>>().join(", "))),
                    // mehrere Pins an derselben Stelle zählen einmal
                    Some(x) if matches!(x.kind.as_str(), "output" | "power_out") => {
                        let at = (r.to_string(), (x.x * 100.0) as i64, (x.y * 100.0) as i64);
                        if !drivers.iter().any(|(a, _)| *a == at) {
                            drivers.push((at, p.clone()));
                        }
                    }
                    _ => {}
                },
            }
        }
        // parallele Ausgänge desselben Bauteils sind üblich
        if drivers.iter().map(|(a, _)| &a.0).collect::<BTreeSet<_>>().len() > 1 {
            e.push(format!("Netz „{}“ verbindet mehrere Ausgänge: {}.", n.name, drivers.iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join(", ")));
        }
    }
    for p in &d.parts {
        let Some(s) = syms.get(&p.lib_id) else { continue };
        let open: Vec<&str> = s.pins.iter().filter(|x| { let id = format!("{}.{}", p.refdes, x.num); !used.contains_key(id.as_str()) && !d.nc.contains(&id) }).map(|x| x.num.as_str()).collect();
        if !open.is_empty() {
            e.push(format!("{}: Pin {} ist weder in einem Netz noch in nc.", p.refdes, open.join(", ")));
        }
    }
    for p in &d.nc {
        if let Some(n) = used.get(p.as_str()) {
            e.push(format!("{} steht in nc und im Netz „{}“.", p, n));
        }
    }
    e.truncate(40);
    e
}

// ================================================================== Anordnung
type P = (i32, i32);

struct Inst<'a> {
    part: &'a Part,
    unit: u32,
    sym: &'a Sym,
    tr: Tr,
    shunt: bool,
}

struct PinAt {
    id: String,
    net: Option<usize>,
    p: P,
    out: P,
    nc: bool,
}

fn grid(v: f64) -> i32 {
    (v / G).round() as i32
}

impl Inst<'_> {
    fn pins(&self) -> impl Iterator<Item = &Pin> + '_ {
        self.sym.pins.iter().filter(|p| p.unit == 0 || p.unit == self.unit)
    }

    // zweipoliges Bauteil mit gegenüberliegenden Anschlüssen
    fn small(&self) -> bool {
        let p = &self.sym.pins;
        self.sym.units == 1 && p.len() == 2 && p[0].out == (-p[1].out.0, -p[1].out.1)
    }

    // Mitte und Breite von Referenz und Wert
    fn texts(&self) -> [(f64, f64, f64); 2] {
        let r = self.body();
        let (w1, w2) = (width(&self.part.refdes), width(&self.part.value));
        let dir = |p: &Pin| self.tr.dir(p.out.0 as f64, p.out.1 as f64);
        if self.small() && self.pins().all(|p| dir(p).0.abs() < 0.5) {
            let y = (r[1] + r[3]) / 2.0;
            [(r[2] + 1.3 + w1 / 2.0, y - G, w1), (r[2] + 1.3 + w2 / 2.0, y + G, w2)]
        } else if self.small() {
            let cx = (r[0] + r[2]) / 2.0;
            [(cx, r[1] - 1.9, w1), (cx, r[3] + 1.9, w2)]
        } else {
            let up = self.pins().filter(|p| dir(p).1 < -0.5).map(|p| self.tr.at(p.x, p.y).0).fold(f64::MIN, f64::max);
            let x = if up > f64::MIN { up + 1.5 } else { r[0] };
            // über der Pinnummer bleiben
            let y = self.pins().filter(|p| dir(p).0.abs() > 0.5).map(|p| self.tr.at(p.x, p.y).1 - 1.9).fold(r[1], f64::min);
            [(x + w1 / 2.0, y - 4.0, w1), (x + w2 / 2.0, y - 1.6, w2)]
        }
    }

    fn body(&self) -> [f64; 4] {
        self.tr.rect(self.sym.body(self.unit))
    }

    // Kasten samt Pins
    fn frame(&self) -> [f64; 4] {
        let mut b = self.body();
        for p in self.pins() {
            let (x, y) = self.tr.at(p.x, p.y);
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        }
        b
    }
}

// Breite eines Texts mit 1,27 mm Höhe
fn width(t: &str) -> f64 {
    t.chars().count() as f64 * 1.12
}

fn arrange<'a>(d: &'a Design, page: &str, syms: &'a Syms) -> Vec<Inst<'a>> {
    let nets: HashMap<&str, usize> = d.nets.iter().enumerate().flat_map(|(i, n)| n.pins.iter().map(move |p| (p.as_str(), i))).collect();
    let net = |r: &str, p: &Pin| nets.get(format!("{}.{}", r, p.num).as_str()).copied();
    let kind = |i: Option<usize>| i.map(|i| d.nets[i].kind.as_str()).unwrap_or("");
    let stage_of: HashMap<&str, i32> = d.parts.iter().filter(|p| p.page == page).map(|p| (p.refdes.as_str(), p.stage)).collect();
    let mut stages: Vec<i32> = stage_of.values().copied().collect();
    stages.sort();
    stages.dedup();
    let mut items: Vec<Inst> = Vec::new();
    for p in d.parts.iter().filter(|p| p.page == page) {
        let Some(s) = syms.get(&p.lib_id) else { continue };
        for unit in 1..=s.units {
            items.push(Inst { part: p, unit, sym: s, tr: Tr::default(), shunt: false });
        }
    }
    items.sort_by_key(|i| (i.part.stage, std::cmp::Reverse(i.sym.pins.len()), i.part.refdes.clone(), i.unit));

    // Drehung
    let two: HashSet<String> = items.iter().filter(|i| i.small()).map(|i| i.part.refdes.clone()).collect();
    for it in &mut items {
        let r = it.part.refdes.as_str();
        if two.contains(r) {
            let (a, b) = (&it.sym.pins[0], &it.sym.pins[1]);
            let (na, nb) = (net(r, a), net(r, b));
            let (ka, kb) = (kind(na), kind(nb));
            // Pins, mit denen das Netz auf dieser Seite verbunden ist: mittlere Spalte und Bauteil
            let others = |n: Option<usize>| -> Vec<&str> {
                n.map(|n| d.nets[n].pins.iter().map(|x| split_pin(x).0).filter(|x| *x != r && stage_of.contains_key(x)).collect()).unwrap_or_default()
            };
            let (oa, ob) = (others(na), others(nb));
            let same = ka == "signal" && kb == "signal" && oa.iter().any(|x| ob.contains(x) && !two.contains(*x));
            // Spulen, Sicherungen und Dioden vor einer Versorgung liegen im Signalfluss
            let name = r.trim_end_matches(|c: char| c.is_ascii_digit());
            let flow = ["L", "F", "FB", "D"].contains(&name) && ka != "ground" && kb != "ground" && (ka == "power" || kb == "power");
            let rail = !flow && (ka != "signal" || kb != "signal");
            it.shunt = rail || same;
            // upper: dieser Pin gehört nach oben bzw. nach links
            let level = |k: &str| match k { "ground" => 0, "signal" => 1, _ => 2 };
            let a_first = if same {
                let y = |n: Option<usize>| n.and_then(|n| d.nets[n].pins.iter().find_map(|x| { let (q, k) = split_pin(x); if two.contains(q) { return None } syms.get(&d.part(q)?.lib_id)?.pin(k).map(|p| p.y) })).unwrap_or(0.0);
                y(na) >= y(nb)
            } else if rail {
                level(ka) >= level(kb)
            } else if flow && ka != kb {
                let o = if ka == "power" { &ob } else { &oa };
                (ka != "power") == (o.iter().map(|x| stage_of[x]).min().unwrap_or(i32::MIN) <= it.part.stage)
            } else {
                let mean = |v: &Vec<&str>| if v.is_empty() { it.part.stage as f64 } else { v.iter().map(|x| stage_of[x] as f64).sum::<f64>() / v.len() as f64 };
                mean(&oa) <= mean(&ob)
            };
            for rot in [0, 90, 180, 270] {
                let t = Tr { rot, ..Default::default() };
                let (pa, pb) = (t.at(a.x, a.y), t.at(b.x, b.y));
                let (d0, d1) = if it.shunt { (pb.1 - pa.1, (pa.0 - pb.0).abs()) } else { (pb.0 - pa.0, (pa.1 - pb.1).abs()) };
                if d1 < 0.1 && (d0 > 0.0) == a_first {
                    it.tr = t;
                    break;
                }
            }
        } else if it.sym.units > 1 && it.pins().count() == 2 && it.pins().all(|p| p.kind == "power_in" && p.out.0 == 0) {
            it.shunt = true; // Versorgungsteil, z. B. eines Operationsverstärkers
        } else if it.sym.units == 1 && it.pins().count() > 0 {
            // Stecker: Pins zeigen zur Schaltung
            let left = it.pins().all(|p| p.out.0 < 0);
            let right = it.pins().all(|p| p.out.0 > 0);
            let first = stages.len() > 1 && it.part.stage == stages[0];
            it.tr.my = left && first || right && !first;
        }
    }

    // Spalten von links nach rechts; Bauteile an Masse oder Versorgung stehen nebeneinander, alle anderen übereinander
    let mut at: HashMap<usize, (f64, f64)> = HashMap::new(); // Netz -> zuletzt gesetzter Pin
    let mut foot: Vec<(usize, (f64, f64))> = Vec::new(); // untere Anschlüsse, unter denen noch Platz ist
    let mut x = 0.0;
    let (mut top, mut low) = (0.0, 0.0_f64);
    let mut i = 0;
    while i < items.len() {
        let stage = items[i].part.stage;
        let n = items[i..].iter().take_while(|k| k.part.stage == stage).count();
        // Zeile voll: darunter weiter
        if x > 330.0 {
            x = 0.0;
            top = low + 25.4;
            at.clear();
            foot.clear();
        }
        let mut next = x;
        let mut y = f64::MIN;
        let wish = |it: &Inst, at: &HashMap<usize, (f64, f64)>| it.pins().filter_map(|p| { let n = net(&it.part.refdes, p).filter(|n| d.nets[*n].kind != "ground")?; let q = at.get(&n)?; Some((d.nets[n].kind != "signal", q.1 - it.tr.dir(p.x, p.y).1)) }).min_by_key(|v| v.0).map(|v| v.1);
        items[i..i + n].sort_by(|a, b| wish(a, &at).unwrap_or(f64::MAX).total_cmp(&wish(b, &at).unwrap_or(f64::MAX)));
        for it in items[i..i + n].iter_mut().filter(|k| !k.shunt) {
            let f = it.frame();
            let w = if two.contains(&it.part.refdes) { 0.0 } else { 5.0 * G };
            // der erste Pin, dessen Netz links schon vorkommt, bestimmt die Höhe
            let want = wish(it, &at).unwrap_or(top);
            let yy = want.max(y - f[1]).max(top - 40.0);
            let t = Tr { x: ((x + w - f[0]) / G).ceil() * G, y: (yy / G).round() * G, ..it.tr };
            it.tr = t;
            let b = it.frame();
            y = b[3] + 7.0 * G;
            low = low.max(b[3]);
            next = next.max(b[2] + w);
        }
        for it in &items[i..i + n] {
            if !it.shunt {
                for p in it.pins() {
                    if let Some(n) = net(&it.part.refdes, p) {
                        at.insert(n, it.tr.at(p.x, p.y));
                    }
                }
            }
        }
        if next > x {
            x = next + 5.0 * G;
        }
        // zuerst Bauteile an der Versorgung, darunter die, die an ihrem unteren Anschluss hängen (Spannungsteiler, LED)
        let ends = |it: &Inst| { let v: Vec<&Pin> = it.pins().collect(); let (a, b) = (v[0], v[1]); if it.tr.dir(a.x, a.y).1 < it.tr.dir(b.x, b.y).1 { (a.clone(), b.clone()) } else { (b.clone(), a.clone()) } };
        items[i..i + n].sort_by_key(|k| k.shunt && k.small() && kind(net(&k.part.refdes, &ends(k).0)) == "signal");
        for it in items[i..i + n].iter_mut().filter(|k| k.shunt) {
            let f = it.frame();
            let (hi, lo) = ends(it);
            let (nh, nl) = (net(&it.part.refdes, &hi), net(&it.part.refdes, &lo));
            if let Some(k) = nh.filter(|_| kind(nh) == "signal").and_then(|n| foot.iter().position(|q| q.0 == n)) {
                let (_, p) = foot.remove(k);
                let o = it.tr.dir(hi.x, hi.y);
                it.tr = Tr { x: p.0 - o.0, y: p.1 + 3.0 * G - o.1, ..it.tr };
                low = low.max(it.frame()[3]);
                if let (Some(n), "signal") = (nl, kind(nl)) {
                    foot.push((n, it.tr.at(lo.x, lo.y)));
                }
                continue;
            }
            let up = Some(hi);
            let want = up.as_ref().and_then(|p| Some(at.get(&net(&it.part.refdes, p)?)?.1 - it.tr.dir(p.x, p.y).1 + if kind(net(&it.part.refdes, p)) == "signal" { 2.0 * G } else { 0.0 }));
            let t = Tr { x: ((x - f[0]) / G).ceil() * G, y: (want.unwrap_or(top) / G).round() * G, ..it.tr };
            it.tr = t;
            let b = it.frame();
            low = low.max(b[3]);
            let text = width(&it.part.value).max(width(&it.part.refdes)).min(24.0);
            x = b[2] + text + 4.0 * G;
            if let (Some(n), "signal") = (nl, kind(nl)) {
                foot.push((n, it.tr.at(lo.x, lo.y)));
            }
            for p in it.pins() {
                if let Some(n) = net(&it.part.refdes, p) {
                    at.entry(n).or_insert(it.tr.at(p.x, p.y));
                }
            }
        }
        i += n;
    }
    items
}

// ================================================================== Leitungen
#[derive(Default)]
struct Board {
    body: HashSet<P>,            // gesperrt
    node: HashMap<P, usize>,     // Pins, Ecken, Enden: hier darf kein fremdes Netz durch
    wire: HashMap<(P, bool), usize>, // Leitung durch den Punkt, true: waagerecht
    edges: HashMap<usize, BTreeSet<(P, P)>>,
    text: HashSet<P>,
}

const DIRS: [P; 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

impl Board {
    fn foreign(&self, p: P, net: usize) -> bool {
        self.body.contains(&p) || self.node.get(&p).is_some_and(|n| *n != net)
    }

    fn crossed(&self, p: P, net: usize, hor: bool) -> bool {
        self.wire.get(&(p, hor)).is_some_and(|n| *n != net)
    }

    // kürzester Weg mit wenigen Ecken und Kreuzungen von einer Gruppe von Punkten zur anderen
    fn path(&self, net: usize, from: &[(P, Option<P>)], to: &HashSet<P>, limit: i32) -> Option<Vec<P>> {
        let center = { let (mut a, mut b, mut c, mut e) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN); for p in to { a = a.min(p.0); b = b.min(p.1); c = c.max(p.0); e = e.max(p.1); } (a, b, c, e) };
        let h = |p: P| (center.0 - p.0).max(p.0 - center.2).max(0) + (center.1 - p.1).max(p.1 - center.3).max(0);
        let mut best: HashMap<(P, usize), i32> = HashMap::new();
        let mut prev: HashMap<(P, usize), (P, usize)> = HashMap::new();
        let mut q = BinaryHeap::new();
        for (p, out) in from {
            for (k, d) in DIRS.iter().enumerate() {
                // am Pin nur vom Bauteil weg
                if out.is_some_and(|o| (o.0 * d.0 + o.1 * d.1) < 0) {
                    continue;
                }
                let c = if out.is_some_and(|o| o != *d) { 3 } else { 0 };
                best.insert((*p, k), c);
                q.push(std::cmp::Reverse((c + h(*p), c, *p, k)));
            }
        }
        while let Some(std::cmp::Reverse((_, c, p, k))) = q.pop() {
            if best.get(&(p, k)).is_some_and(|b| *b < c) {
                continue;
            }
            if to.contains(&p) && c > 0 {
                let mut v = vec![p];
                let mut s = (p, k);
                while let Some(x) = prev.get(&s) {
                    s = *x;
                    if *v.last().unwrap() != s.0 {
                        v.push(s.0);
                    }
                }
                v.reverse();
                return Some(v);
            }
            let straight = self.crossed(p, net, true) || self.crossed(p, net, false);
            for (k2, d) in DIRS.iter().enumerate() {
                if (k2 + 2) % 4 == k || (k2 != k && (straight || !prev.contains_key(&(p, k)))) {
                    continue;
                }
                let n = (p.0 + d.0, p.1 + d.1);
                let goal = to.contains(&n);
                if self.foreign(n, net) && !(goal && self.node.get(&n) == Some(&net)) || self.crossed(n, net, d.0 != 0) {
                    continue;
                }
                let cross = self.crossed(n, net, d.0 == 0);
                if goal && cross {
                    continue;
                }
                let c2 = c + 1 + if k2 != k { 3 } else { 0 } + if cross { 6 } else { 0 } + if self.text.contains(&n) { 4 } else { 0 };
                if c2 > limit || best.get(&(n, k2)).is_some_and(|b| *b <= c2) {
                    continue;
                }
                best.insert((n, k2), c2);
                prev.insert((n, k2), (p, k));
                q.push(std::cmp::Reverse((c2 + h(n), c2, n, k2)));
            }
        }
        None
    }

    fn lay(&mut self, net: usize, path: &[P]) {
        for w in path.windows(2) {
            let (a, b) = (w[0].min(w[1]), w[0].max(w[1]));
            self.edges.entry(net).or_default().insert((a, b));
            let hor = a.1 == b.1;
            self.wire.insert((a, hor), net);
            self.wire.insert((b, hor), net);
        }
        for (i, p) in path.iter().enumerate() {
            let corner = i == 0 || i + 1 == path.len() || (path[i - 1].0 != path[i + 1].0 && path[i - 1].1 != path[i + 1].1);
            if corner {
                self.node.insert(*p, net);
            }
        }
    }

    fn free(&self, p: P, net: usize, hor: bool) -> bool {
        !self.foreign(p, net) && !self.crossed(p, net, true) && !self.crossed(p, net, false) && !self.wire.contains_key(&(p, hor))
    }

    fn block(&mut self, a: P, b: P) {
        for x in a.0..=b.0 {
            for y in a.1..=b.1 {
                self.body.insert((x, y));
            }
        }
    }

    fn room(&self, a: P, b: P) -> usize {
        (a.0..=b.0).flat_map(|x| (a.1..=b.1).map(move |y| (x, y))).filter(|p| self.body.contains(p) || self.text.contains(p) || self.node.contains_key(p) || self.wire.contains_key(&(*p, true)) || self.wire.contains_key(&(*p, false))).count()
    }

    fn mark(&mut self, a: P, b: P) {
        for x in a.0..=b.0 {
            for y in a.1..=b.1 {
                self.text.insert((x, y));
            }
        }
    }
}

// zusammenhängender Teil eines Netzes auf der Seite
struct Group {
    pins: Vec<usize>,
    points: HashSet<P>,
}

// ================================================================== Seite zeichnen
pub struct Ctx<'a> {
    pub project: &'a str,
    pub syms: &'a Syms,
    pub power: &'a dyn Fn(&str) -> Option<Sym>, // Symbole der KiCad-Bibliothek „power“
    pub flags: &'a BTreeSet<String>,            // Netze, die ein PWR_FLAG brauchen
    pub sheets: Vec<(&'a Page, usize)>,         // Unterseiten mit Seitenzahl, nur auf der ersten Seite
}

fn prop(name: &str, value: &str, x: f64, y: f64, angle: i32, hide: bool) -> Node {
    Node::of(&format!("(property {} {} (at {} {} {}) {} (effects (font (size 1.27 1.27))))", quote(name), quote(value), num(x), num(y), angle, if hide { "(hide yes)" } else { "" }))
}

fn pt(p: P, o: P) -> String {
    format!("{} {}", num((p.0 + o.0) as f64 * G), num((p.1 + o.1) as f64 * G))
}

#[allow(clippy::too_many_arguments)]
fn instance(c: &Ctx, page: &Page, lib_id: &str, s: &Sym, refdes: &str, unit: u32, tr: &Tr, props: Vec<Node>, seed: &str) -> Node {
    let id = uid(&format!("{}|{}|{}|{}", page.path.split('/').nth(1).unwrap_or(""), seed, refdes, unit));
    let mut n = Node::of(&format!(
        "(symbol (lib_id {}) (at {} {} {}) {} (unit {}) (exclude_from_sim no) (in_bom {}) (on_board {}) (dnp no) (uuid \"{}\"))",
        quote(lib_id), num(tr.x), num(tr.y), tr.rot, if tr.my { "(mirror y)" } else { "" }, unit, yes(s.node.val("in_bom")), yes(s.node.val("on_board")), id
    ));
    props.into_iter().for_each(|p| n.push(p));
    for p in s.pins.iter().filter(|p| p.unit == 0 || p.unit == unit) {
        n.push(Node::of(&format!("(pin {} (uuid \"{}\"))", quote(&p.num), uid(&format!("{}|{}", id, p.num)))));
    }
    n.push(Node::of(&format!("(instances (project {} (path {} (reference {}) (unit {}))))", quote(c.project), quote(&page.path), quote(refdes), unit)));
    n
}

fn yes(v: &str) -> &str {
    if v == "no" { "no" } else { "yes" }
}

const PAPERS: [(&str, f64, f64); 5] = [("A4", 297.0, 210.0), ("A3", 420.0, 297.0), ("A2", 594.0, 420.0), ("A1", 841.0, 594.0), ("A0", 1189.0, 841.0)];

// Seite neu zeichnen. base: bisherige Datei; Schriftfeld, freie Texte und Bilder daraus bleiben.
pub fn draw(d: &Design, page: &Page, base: &Node, c: &Ctx) -> Result<Node, String> {
    let items = arrange(d, &page.id, c.syms);
    let nets: HashMap<&str, usize> = d.nets.iter().enumerate().flat_map(|(i, n)| n.pins.iter().map(move |p| (p.as_str(), i))).collect();
    let mut b = Board::default();
    let mut pins: Vec<PinAt> = Vec::new();
    let mut out: Vec<Node> = Vec::new();
    let mut lib: BTreeMap<String, Node> = BTreeMap::new();
    for it in &items {
        let r = it.body();
        b.block(((r[0] / G - 0.01).ceil() as i32, (r[1] / G - 0.01).ceil() as i32), ((r[2] / G + 0.01).floor() as i32, (r[3] / G + 0.01).floor() as i32));
        for p in it.pins() {
            let (x, y) = it.tr.at(p.x, p.y);
            let g = (grid(x), grid(y));
            if (g.0 as f64 * G - x).abs() + (g.1 as f64 * G - y).abs() > 0.01 {
                return Err(format!("{}: Die Pins des Symbols {} liegen nicht im 1,27-mm-Raster.", it.part.refdes, it.part.lib_id));
            }
            let id = format!("{}.{}", it.part.refdes, p.num);
            let o = it.tr.dir(p.out.0 as f64, p.out.1 as f64);
            pins.push(PinAt { net: nets.get(id.as_str()).copied(), nc: d.nc.contains(&id), id, p: g, out: (o.0.round() as i32, o.1.round() as i32) });
        }
    }
    // Pinlinien sperren, Anschlusspunkte freihalten
    for it in &items {
        let r = it.body();
        for p in it.pins() {
            let (x, y) = it.tr.at(p.x, p.y);
            let o = it.tr.dir(p.out.0 as f64, p.out.1 as f64);
            for k in 1..12 {
                let q = (x - o.0 * G * k as f64, y - o.1 * G * k as f64);
                if q.0 > r[0] && q.0 < r[2] && q.1 > r[1] && q.1 < r[3] || (q.0 - r[0]).min(r[2] - q.0) < -0.01 && o.1 != 0.0 || (q.1 - r[1]).min(r[3] - q.1) < -0.01 && o.0 != 0.0 {
                    break;
                }
                b.body.insert((grid(q.0), grid(q.1)));
                if o.0 > 0.0 && q.0 <= r[2] || o.0 < 0.0 && q.0 >= r[0] || o.1 > 0.0 && q.1 <= r[3] || o.1 < 0.0 && q.1 >= r[1] {
                    break;
                }
            }
        }
    }
    for (i, p) in pins.iter().enumerate() {
        b.body.remove(&p.p);
        b.node.insert(p.p, p.net.unwrap_or(1_000_000 + i));
    }
    // Referenz und Wert, zugleich Platz dafür freihalten
    for it in &items {
        lib.entry(it.part.lib_id.clone()).or_insert_with(|| it.sym.node.clone());
        for (x, y, w) in it.texts() {
            b.mark((((x - w / 2.0) / G).floor() as i32, ((y - 0.6) / G).floor() as i32), (((x + w / 2.0) / G).ceil() as i32, ((y + 0.6) / G).ceil() as i32));
        }
    }

    // Leitungen: kurze Netze zuerst
    let mut by_net: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, p) in pins.iter().enumerate() {
        if let Some(n) = p.net {
            by_net.entry(n).or_default().push(i);
        }
    }
    let span = |v: &[usize]| { let f = |g: fn(&P) -> i32| { let k: Vec<i32> = v.iter().map(|i| g(&pins[*i].p)).collect(); k.iter().max().unwrap() - k.iter().min().unwrap() }; f(|p| p.0) + f(|p| p.1) };
    let mut order: Vec<(usize, Vec<usize>)> = by_net.into_iter().collect();
    order.sort_by_key(|(n, v)| (d.nets[*n].kind != "signal", span(v), *n));
    let mut groups: Vec<(usize, Vec<Group>)> = Vec::new();
    for (n, v) in order {
        let signal = d.nets[n].kind == "signal";
        let limit = if !signal { 6 } else if v.len() > 8 { 40 } else { 130 };
        let mut g: Vec<Group> = Vec::new();
        for i in v {
            match g.iter_mut().find(|x| x.points.contains(&pins[i].p)) {
                Some(x) => x.pins.push(i),
                None => g.push(Group { pins: vec![i], points: HashSet::from([pins[i].p]) }),
            }
        }
        let mut failed: HashSet<(P, P)> = HashSet::new();
        loop {
            let mut best: Option<(i32, usize, usize, (P, P))> = None;
            for a in 0..g.len() {
                for e in a + 1..g.len() {
                    let key = (pins[g[a].pins[0]].p, pins[g[e].pins[0]].p);
                    if failed.contains(&key) {
                        continue;
                    }
                    let dist = g[a].points.iter().map(|p| g[e].points.iter().map(|q| (p.0 - q.0).abs() + (p.1 - q.1).abs()).min().unwrap()).min().unwrap();
                    if best.as_ref().is_none_or(|x| dist < x.0) {
                        best = Some((dist, a, e, key));
                    }
                }
            }
            let Some((_, a, e, key)) = best else { break };
            let single = g[a].points.len() == 1;
            let from: Vec<(P, Option<P>)> = if single { vec![(pins[g[a].pins[0]].p, Some(pins[g[a].pins[0]].out))] } else { g[a].points.iter().filter(|p| !b.crossed(**p, n, true) && !b.crossed(**p, n, false)).map(|p| (*p, g[a].pins.iter().find(|i| pins[**i].p == *p).map(|i| pins[*i].out))).collect() };
            match b.path(n, &from, &g[e].points, limit) {
                Some(path) => {
                    b.lay(n, &path);
                    let x = g.remove(e);
                    g[a].pins.extend(x.pins);
                    g[a].points.extend(x.points);
                    g[a].points.extend(path);
                }
                None => {
                    failed.insert(key);
                }
            }
        }
        groups.push((n, g));
    }

    // Versorgungssymbole und Labels
    let mut count = 0;
    for (n, g) in &groups {
        let net = &d.nets[*n];
        let elsewhere = net.pins.iter().any(|p| !pins.iter().any(|x| x.id == *p));
        for x in g {
            if net.kind != "signal" {
                let (s, lib_id) = power_symbol(c, net)?;
                lib.entry(lib_id.clone()).or_insert_with(|| s.node.clone());
                let down: i32 = if net.kind == "ground" { 1 } else { -1 };
                let (at, dir) = spot(&mut b, *n, x, &pins, down, width(&net.name));
                count += 1;
                // (0, down): aufrecht, sonst liegt das Symbol in Richtung des Pins
                let rot = match (dir.0 * down, dir.1) { (1, 0) => 90, (-1, 0) => 270, (0, y) if y != down => 180, _ => 0 };
                let tr = Tr { x: at.0 as f64 * G, y: at.1 as f64 * G, rot, ..Default::default() };
                let y = tr.y + dir.1 as f64 * if down > 0 { 3.4 } else { 3.6 };
                let tx = tr.x + dir.0 as f64 * (3.2 + width(&net.name) / 2.0);
                let r = format!("#PWR{:02}{:02}", c.page_no(page), count);
                let p = vec![prop("Reference", &r, tr.x, tr.y, 0, true), prop("Value", &net.name, tx, y, if rot % 180 != 0 { 90 } else { 0 }, false), prop("Footprint", "", tr.x, tr.y, 0, true), prop("Datasheet", "", tr.x, tr.y, 0, true)];
                out.push(instance(c, page, &lib_id, &s, &r, 1, &tr, p, "pwr"));
            } else {
                let many = g.len() > 1 || elsewhere;
                let (at, angle) = label_spot(&mut b, *n, x, &pins, &net.name, many);
                let just = if angle == 180 || angle == 270 { "right" } else { "left" };
                let kind = if elsewhere { "global_label" } else { "label" };
                let shape = if elsewhere { "(shape passive)" } else { "" };
                out.push(Node::of(&format!("({} {} {} (at {} {}) (effects (font (size 1.27 1.27)) (justify {}{})) (uuid \"{}\"))", kind, quote(&net.name), shape, pt(at, (0, 0)), if angle == 180 { 180 } else if angle == 270 { 270 } else { angle }, just, if elsewhere { "" } else { " bottom" }, uid(&format!("{}|lbl|{}|{:?}", page.path, net.name, at)))));
            }
        }
    }
    for p in pins.iter().filter(|p| p.nc && p.net.is_none()) {
        out.push(Node::of(&format!("(no_connect (at {}) (uuid \"{}\"))", pt(p.p, (0, 0)), uid(&format!("{}|nc|{}", page.path, p.id)))));
    }
    for it in &items {
        out.push(part_node(c, page, it));
    }

    // Leitungen zu möglichst langen Stücken zusammenfassen
    for (n, e) in &b.edges {
        let mut deg: HashMap<P, Vec<P>> = HashMap::new();
        for (p, q) in e {
            deg.entry(*p).or_default().push(*q);
            deg.entry(*q).or_default().push(*p);
        }
        let stop = |p: &P| { let v = &deg[p]; v.len() != 2 || (v[0].0 != v[1].0 && v[0].1 != v[1].1) };
        for (p, v) in &deg {
            let pin = pins.iter().any(|x| x.p == *p && x.net == Some(*n));
            if v.len() >= 3 || v.len() == 2 && pin {
                out.push(Node::of(&format!("(junction (at {}) (diameter 0) (color 0 0 0 0) (uuid \"{}\"))", pt(*p, (0, 0)), uid(&format!("{}|j|{:?}", page.path, p)))));
            }
            if !stop(p) {
                continue;
            }
            for q in v {
                let dir = (q.0 - p.0, q.1 - p.1);
                let mut r = *q;
                while !stop(&r) {
                    r = (r.0 + dir.0, r.1 + dir.1);
                }
                if *p < r {
                    out.push(Node::of(&format!("(wire (pts (xy {}) (xy {})) (stroke (width 0) (type default)) (uuid \"{}\"))", pt(*p, (0, 0)), pt(r, (0, 0)), uid(&format!("{}|w|{:?}{:?}", page.path, p, r)))));
                }
            }
        }
    }

    // PWR_FLAG: Anschluss liegt auf dem des Versorgungssymbols bzw. Labels
    let mut bounds = extent(&out, c.syms);
    let flags: Vec<&Net> = groups.iter().map(|(n, _)| &d.nets[*n]).filter(|n| c.flags.contains(&n.name) && first_page(d, n) == Some(page.id.as_str())).collect();
    if !flags.is_empty() {
        let f = (c.power)("PWR_FLAG").ok_or("Das Symbol power:PWR_FLAG von KiCad fehlt.")?;
        lib.insert("power:PWR_FLAG".into(), f.node.clone());
        let y = grid(bounds[3]) + 12;
        for (k, net) in flags.iter().enumerate() {
            let p = (grid(bounds[0]) + 4 + k as i32 * 12, y);
            let (x0, y0) = (p.0 as f64 * G, p.1 as f64 * G);
            let up = net.kind != "power";
            let r = format!("#FLG{:02}{:02}", c.page_no(page), k + 1);
            let tr = Tr { x: x0, y: y0, rot: if up { 0 } else { 180 }, ..Default::default() };
            let pr = vec![prop("Reference", &r, x0, y0, 0, true), prop("Value", "PWR_FLAG", x0, y0 + if up { -4.4 } else { 4.4 }, 0, false), prop("Footprint", "", x0, y0, 0, true), prop("Datasheet", "", x0, y0, 0, true)];
            out.push(instance(c, page, "power:PWR_FLAG", &f, &r, 1, &tr, pr, "flg"));
            if net.kind == "signal" {
                let global = net.pins.iter().any(|q| !pins.iter().any(|x| x.id == *q));
                out.push(Node::of(&format!("({} {} {} (at {} 0) (effects (font (size 1.27 1.27)) (justify left{})) (uuid \"{}\"))", if global { "global_label" } else { "label" }, quote(&net.name), if global { "(shape passive)" } else { "" }, pt(p, (0, 0)), if global { "" } else { " bottom" }, uid(&format!("{}|flgl|{}", page.path, net.name)))));
            } else {
                let (s, lib_id) = power_symbol(c, net)?;
                count += 1;
                let r = format!("#PWR{:02}{:02}", c.page_no(page), count);
                let dy = if net.kind == "ground" { 3.4 } else { -3.6 };
                let pr = vec![prop("Reference", &r, x0, y0, 0, true), prop("Value", &net.name, x0, y0 + dy, 0, false), prop("Footprint", "", x0, y0, 0, true), prop("Datasheet", "", x0, y0, 0, true)];
                out.push(instance(c, page, &lib_id, &s, &r, 1, &Tr { x: x0, y: y0, ..Default::default() }, pr, "pwr"));
            }
        }
        bounds = extent(&out, c.syms);
    }

    // Blattgröße wählen und die Zeichnung in die Mitte rücken; unten rechts steht das Schriftfeld
    let rows = c.sheets.len().div_ceil(5);
    let (w, h) = (bounds[2] - bounds[0], bounds[3] - bounds[1]);
    let need = (w + 34.0, h + 76.0 + rows as f64 * 25.0);
    let paper = PAPERS.iter().find(|p| p.1 >= need.0 && p.2 >= need.1).unwrap_or(&PAPERS[4]);
    let off = (grid((paper.1 - w) / 2.0 - bounds[0]), grid(((paper.2 - 50.0 - rows as f64 * 25.0 - h) / 2.0).max(18.0) - bounds[1]));
    out.iter_mut().for_each(|n| shift(n, off));
    for (k, (s, no)) in c.sheets.iter().enumerate() {
        let (x, y) = (grid(20.0) + (k as i32 % 5) * 40, grid(paper.2 - 42.0) - (rows as i32 - 1 - k as i32 / 5) * 20);
        out.push(sheet_node(c.project, page, s, *no, (x as f64 * G, y as f64 * G)));
    }

    let mut n = base.clone();
    let l = n.list_mut().ok_or("Die Schaltplandatei ist leer.")?;
    let generated = ["symbol", "wire", "bus", "bus_entry", "junction", "no_connect", "label", "global_label", "hierarchical_label", "netclass_flag", "sheet", "lib_symbols"];
    l.retain(|x| !generated.contains(&x.head()));
    n.put(Node::List(vec![Node::Atom("paper".into()), Node::Str(paper.0.into())]));
    let mut ls = vec![Node::Atom("lib_symbols".into())];
    ls.extend(lib.into_values());
    let l = n.list_mut().unwrap();
    let i = l.iter().position(|x| ["text", "image", "rectangle", "polyline", "circle", "arc", "text_box", "table", "sheet_instances", "embedded_fonts"].contains(&x.head())).unwrap_or(l.len());
    l.insert(i, Node::List(ls));
    let i = l.iter().position(|x| x.is("sheet_instances") || x.is("embedded_fonts")).unwrap_or(l.len());
    l.splice(i..i, out);
    Ok(n)
}

// Seite, auf der ein Netz zuerst vorkommt
fn first_page<'a>(d: &'a Design, n: &Net) -> Option<&'a str> {
    d.pages.iter().map(|p| p.id.as_str()).find(|g| n.pins.iter().any(|p| d.part(split_pin(p).0).is_some_and(|x| x.page == *g)))
}

impl Ctx<'_> {
    fn page_no(&self, p: &Page) -> usize {
        p.id.bytes().filter(|b| b.is_ascii_digit()).fold(0, |a, b| (a * 10 + (b - b'0') as usize) % 100)
    }
}

// Blattsymbol einer Unterseite
pub fn sheet_node(project: &str, parent: &Page, s: &Page, no: usize, at: (f64, f64)) -> Node {
    let id = s.path.rsplit('/').next().unwrap_or("");
    Node::of(&format!(
        "(sheet (at {x} {y}) (size 40.64 12.7) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) (stroke (width 0.1524) (type solid)) (fill (color 0 0 0 0)) (uuid \"{id}\") (property \"Sheetname\" {name} (at {x} {y1} 0) (effects (font (size 1.27 1.27)) (justify left bottom))) (property \"Sheetfile\" {file} (at {x} {y2} 0) (effects (font (size 1.27 1.27)) (justify left top))) (instances (project {project} (path {path} (page \"{no}\")))))",
        x = num(at.0), y = num(at.1), y1 = num(at.1 - 0.8), y2 = num(at.1 + 13.3), id = id, name = quote(&s.name), file = quote(&s.file), project = quote(project), path = quote(&parent.path), no = no
    ))
}

fn part_node(c: &Ctx, page: &Page, it: &Inst) -> Node {
    let s = it.sym;
    let (ref_text, val) = (it.part.refdes.as_str(), it.part.value.as_str());
    let [a, v] = it.texts();
    // Felder drehen sich mit dem Symbol; 90° gleicht das aus
    let angle = if it.tr.rot % 180 != 0 { 90 } else { 0 };
    let mut props = vec![prop("Reference", ref_text, a.0, a.1, angle, false), prop("Value", val, v.0, v.1, angle, false), prop("Footprint", &it.part.footprint, it.tr.x, it.tr.y, 0, true)];
    for p in s.node.all("property") {
        if ["Reference", "Value", "Footprint"].contains(&p.arg(0)) || p.arg(0).starts_with("ki_") {
            continue;
        }
        props.push(prop(p.arg(0), p.arg(1), it.tr.x, it.tr.y, 0, true));
    }
    instance(c, page, &it.part.lib_id, s, ref_text, it.unit, &it.tr, props, "part")
}

fn power_symbol(c: &Ctx, net: &Net) -> Result<(Sym, String), String> {
    let plain = net.name.trim_start_matches('+');
    for n in [net.name.as_str(), plain, if net.kind == "ground" { "GND" } else { "VCC" }] {
        if let Some(s) = (c.power)(n).filter(|s| s.pins.len() == 1 && s.pins[0].x == 0.0 && s.pins[0].y == 0.0) {
            return Ok((s, format!("power:{}", n)));
        }
    }
    Err("Die Symbole für Masse und Versorgung fehlen in der KiCad-Installation.".into())
}

// Platz für ein Versorgungssymbol und seine Richtung; nötige Leitungen werden verlegt. down: 1 nach unten (Masse), -1 nach oben
fn spot(b: &mut Board, net: usize, g: &Group, pins: &[PinAt], down: i32, text: f64) -> (P, P) {
    let half = (text / 2.0 / G).ceil() as i32;
    // Flächen von Symbol und Name
    let areas = |e: P, d: P| -> [(P, P); 2] {
        let w = (text / G).ceil() as i32 + 1;
        let bx = |k0: i32, k1: i32, s: i32| { let (p, q) = ((e.0 + d.0 * k0 - d.1.abs() * s, e.1 + d.1 * k0 - d.0.abs() * s), (e.0 + d.0 * k1 + d.1.abs() * s, e.1 + d.1 * k1 + d.0.abs() * s)); ((p.0.min(q.0), p.1.min(q.1)), (p.0.max(q.0), p.1.max(q.1))) };
        if d.0 == 0 { [bx(1, 2, 1), bx(3, 3, half)] } else { [bx(1, 2, 1), bx(3, 2 + w, 0)] }
    };
    let mut best: Option<(usize, Vec<P>, P)> = None;
    for i in &g.pins {
        let PinAt { p, out, .. } = pins[*i];
        let mut tries: Vec<(Vec<P>, P, usize)> = Vec::new();
        let line = |k: i32| -> Vec<P> { (0..=k).map(|j| (p.0 + j * out.0, p.1 + j * out.1)).collect() };
        if out == (0, down) {
            (0..4).for_each(|k| tries.push((line(k), out, 0)));
        } else {
            (0..5).for_each(|k| tries.push((line(k), out, 7)));
            let side = if out.0 == 0 { vec![(1, 0), (-1, 0)] } else { vec![out] };
            for s in side {
                for a in 1..6 {
                    for e in 0..4 {
                        let mut v: Vec<P> = vec![p];
                        if out.0 == 0 {
                            v.push((p.0, p.1 + out.1));
                        }
                        let q = *v.last().unwrap();
                        v.extend((1..=a).map(|j| (q.0 + j * s.0, q.1)));
                        let q = *v.last().unwrap();
                        v.extend((1..=e).map(|j| (q.0, q.1 + j * down)));
                        tries.push((v, (0, down), 0));
                    }
                }
            }
        }
        for (v, dir, extra) in tries {
            if !v.iter().skip(1).all(|q| b.free(*q, net, true) && b.free(*q, net, false)) {
                continue;
            }
            let [s, t] = areas(*v.last().unwrap(), dir);
            let cost = (b.room(s.0, s.1) * 2 + b.room(t.0, t.1)) * 10 + v.len() + extra;
            if best.as_ref().is_none_or(|x| cost < x.0) {
                best = Some((cost, v, dir));
            }
        }
    }
    let (_, v, dir) = best.unwrap_or_else(|| (0, vec![pins[g.pins[0]].p], (0, down)));
    let e = *v.last().unwrap();
    if v.len() > 1 {
        b.lay(net, &v);
    }
    let [s, t] = areas(e, dir);
    b.block(s.0, s.1);
    b.mark(t.0, t.1);
    (e, dir)
}

// Stelle und Richtung eines Labels. Ist das Netz auf der Seite durchgehend verdrahtet, steht es auf einer waagerechten Leitung.
fn label_spot(b: &mut Board, net: usize, g: &Group, pins: &[PinAt], name: &str, needed: bool) -> (P, i32) {
    let w = (width(name) / G).ceil() as i32 + if needed { 3 } else { 1 };
    if !needed || g.pins.len() > 1 {
        let mut best: Option<(usize, P, i32)> = None;
        for p in g.points.iter().filter(|p| !b.crossed(**p, net, true) && !b.crossed(**p, net, false)) {
            for s in [1, -1] {
                let on = (0..=w).take_while(|k| b.wire.get(&((p.0 + k * s, p.1), true)) == Some(&net)).count();
                let (x0, x1) = (p.0.min(p.0 + s * w), p.0.max(p.0 + s * w));
                // neben der Leitung frei stehen oder über ihr
                let row = if on > 1 { b.room((x0, p.1 - 2), (x1, p.1 - 1)) } else { b.room((x0.max(p.0 + 1 - (w + 1) * (s < 0) as i32), p.1 - 1), (if s < 0 { p.0 - 1 } else { x1 }, p.1)) };
                let c = (row * 10 + (w as usize + 1).saturating_sub(on) + if s < 0 { 2 } else { 0 }, *p, if s < 0 { 180 } else { 0 });
                if best.is_none_or(|x| c < x) {
                    best = Some(c);
                }
            }
        }
        if let Some((_, p, a)) = best.filter(|x| !needed || x.0 < 10 + w as usize) {
            let z = if a == 0 { p.0 + w } else { p.0 - w };
            b.mark((p.0.min(z), p.1 - 1), (p.0.max(z), p.1 - 1));
            return (p, a);
        }
    }
    let mut best: Option<(usize, Vec<P>, P)> = None;
    for i in &g.pins {
        let PinAt { p, out, .. } = pins[*i];
        for k in 0..6 {
            let v: Vec<P> = (0..=k).map(|j| (p.0 + j * out.0, p.1 + j * out.1)).collect();
            if !v.iter().skip(1).all(|q| b.free(*q, net, true) && b.free(*q, net, false)) {
                break;
            }
            let e = *v.last().unwrap();
            let z = (e.0 + out.0 * w, e.1 + out.1 * w);
            let s = (e.0 + out.0, e.1 + out.1);
            let cost = b.room((s.0.min(z.0), s.1.min(z.1)), (s.0.max(z.0), s.1.max(z.1))) * 10 + if k == 0 { 3 } else { k as usize };
            if best.as_ref().is_none_or(|x| cost < x.0) {
                best = Some((cost, v, out));
            }
        }
    }
    let (_, v, out) = best.unwrap_or_else(|| (0, vec![pins[g.pins[0]].p], pins[g.pins[0]].out));
    let e = *v.last().unwrap();
    if v.len() > 1 {
        b.lay(net, &v);
    }
    let z = (e.0 + out.0 * w, e.1 + out.1 * w);
    b.mark((e.0.min(z.0), e.1.min(z.1)), (e.0.max(z.0), e.1.max(z.1)));
    (e, match out { (1, 0) => 0, (-1, 0) => 180, (0, 1) => 270, _ => 90 })
}

// ================================================================== Lage auf der Seite
// Kasten aller Elemente [links, oben, rechts, unten]
pub fn extent(v: &[Node], syms: &Syms) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut add = |x: f64, y: f64| b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    for n in v {
        match n.head() {
            "symbol" => {
                let t = Tr::of(n);
                let r = syms.get(n.val("lib_id")).map(|s| t.rect(s.body(n.val("unit").parse().unwrap_or(1)))).unwrap_or([t.x - 2.0, t.y - 3.0, t.x + 2.0, t.y + 3.0]);
                add(r[0], r[1]);
                add(r[2], r[3]);
                for p in n.all("property").filter(|p| !p.flag("hide")) {
                    if let Some(a) = p.get("at") {
                        let w = width(p.arg(1)) / 2.0;
                        add(a.f(0) - w, a.f(1) - 1.0);
                        add(a.f(0) + w, a.f(1) + 1.0);
                    }
                }
            }
            "wire" | "polyline" => n.get("pts").into_iter().flat_map(|p| p.all("xy")).for_each(|p| add(p.f(0), p.f(1))),
            "label" | "global_label" | "hierarchical_label" => {
                if let Some(a) = n.get("at") {
                    let (w, r) = (width(n.arg(0)) + 3.0, a.f(2).to_radians());
                    add(a.f(0), a.f(1) - 1.0);
                    add(a.f(0) + r.cos() * w, a.f(1) - r.sin() * w);
                }
            }
            "sheet" => {
                if let (Some(a), Some(s)) = (n.get("at"), n.get("size")) {
                    add(a.f(0), a.f(1));
                    add(a.f(0) + s.f(0), a.f(1) + s.f(1));
                }
            }
            _ => {}
        }
    }
    if b[0] > b[2] { [0.0; 4] } else { b }
}

// Element samt Feldern um ganze Rasterschritte verschieben
fn shift(n: &mut Node, o: P) {
    let h = n.head().to_string();
    let Some(l) = n.list_mut() else { return };
    if h == "at" || h == "xy" {
        for (i, k) in [(1, o.0), (2, o.1)] {
            let v: f64 = l[i].text().parse().unwrap_or(0.0);
            l[i] = Node::Atom(num(v + k as f64 * G));
        }
    } else {
        l.iter_mut().filter(|x| matches!(x, Node::List(_))).for_each(|x| shift(x, o));
    }
}

// Bauteile einer Seite mit ihrem Kasten, zum Anklicken in der Vorschau
#[derive(Serialize, Clone, Debug)]
pub struct Spot {
    #[serde(rename = "ref")]
    pub refdes: String,
    pub value: String,
    pub rect: [f64; 4],
}

pub struct Placed {
    pub refdes: String,
    pub node: Node,
    pub pins: Vec<(String, f64, f64, (i32, i32))>,
    pub rect: [f64; 4],
}

// Referenz eines Symbols in diesem Projekt
fn ref_of(s: &Node, path: &str) -> String {
    s.get("instances").into_iter().flat_map(|i| i.all("project")).flat_map(|p| p.all("path")).find(|p| p.arg(0) == path).map(|p| p.val("reference").to_string()).filter(|r| !r.is_empty()).unwrap_or_else(|| s.prop("Reference").unwrap_or("").into())
}

pub fn placed(page: &Node, path: &str) -> Vec<Placed> {
    let syms: HashMap<&str, Sym> = page.get("lib_symbols").into_iter().flat_map(|l| l.all("symbol")).map(|s| (s.arg(0), Sym::new(s.clone()))).collect();
    page.all("symbol")
        .filter_map(|n| {
            let key = if n.val("lib_name").is_empty() { n.val("lib_id") } else { n.val("lib_name") };
            let s = syms.get(key)?;
            let (t, unit) = (Tr::of(n), n.val("unit").parse().unwrap_or(1));
            let mut rect = t.rect(s.body(unit));
            let pins: Vec<_> = s.pins.iter().filter(|p| p.unit == 0 || p.unit == unit).map(|p| { let (x, y) = t.at(p.x, p.y); let o = t.dir(p.out.0 as f64, p.out.1 as f64); (p.num.clone(), x, y, (o.0.round() as i32, o.1.round() as i32)) }).collect();
            if pins.len() <= 2 {
                for p in &pins {
                    rect = [rect[0].min(p.1), rect[1].min(p.2), rect[2].max(p.1), rect[3].max(p.2)];
                }
            }
            Some(Placed { refdes: ref_of(n, path), node: n.clone(), pins, rect })
        })
        .collect()
}

pub fn spots(page: &Node, path: &str) -> Vec<Spot> {
    placed(page, path).into_iter().filter(|p| !p.refdes.starts_with('#') && !p.refdes.is_empty()).map(|p| Spot { value: p.node.prop("Value").unwrap_or("").into(), refdes: p.refdes, rect: p.rect }).collect()
}

// fremde Seite: Werte und Felder ändern, globale Labels an Pins ergänzen. Alles andere bleibt, wie es ist.
pub fn patch(page: &mut Node, path: &str, edits: &[&Edit], labels: &[(String, String)]) -> Result<(), String> {
    for e in edits {
        let mut hit = false;
        for s in page.list_mut().into_iter().flatten().filter(|n| n.is("symbol")) {
            if ref_of(s, path) != e.refdes {
                continue;
            }
            hit = true;
            if !s.set_prop(&e.field, &e.value) {
                let t = Tr::of(s);
                let i = s.list().iter().rposition(|x| x.is("property")).map(|i| i + 1).unwrap_or(s.list().len());
                s.list_mut().unwrap().insert(i, prop(&e.field, &e.value, t.x, t.y, 0, true));
            }
        }
        if !hit {
            return Err(format!("{} gibt es auf dieser Seite nicht mehr.", e.refdes));
        }
    }
    let all = placed(page, path);
    for (pin, net) in labels {
        let (r, k) = split_pin(pin);
        let Some((_, x, y, o)) = all.iter().filter(|p| p.refdes == r).flat_map(|p| &p.pins).find(|p| p.0 == k).cloned() else { return Err(format!("{} gibt es auf dieser Seite nicht mehr.", pin)) };
        let angle = match o { (1, 0) => 0, (-1, 0) => 180, (0, 1) => 270, _ => 90 };
        let id = uid(&format!("{}|ext|{}|{}", path, pin, net));
        let l = page.list_mut().unwrap();
        if l.iter().any(|n| n.is("global_label") && n.val("uuid") == id) {
            continue;
        }
        let i = l.iter().position(|x| x.is("symbol") || x.is("sheet_instances")).unwrap_or(l.len());
        l.insert(i, Node::of(&format!("(global_label {} (shape passive) (at {} {} {}) (effects (font (size 1.27 1.27)) (justify {})) (uuid \"{}\"))", quote(net), num(x), num(y), angle, if angle == 180 || angle == 270 { "right" } else { "left" }, id)));
    }
    Ok(())
}

pub fn num_or(t: &str, d: f64) -> f64 {
    t.trim().parse().unwrap_or(d)
}
