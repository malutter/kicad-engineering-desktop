// PCB-Design, Teil 2: Layout aus dem gespeicherten Schaltplan. Liest die Netzliste von kicad-cli, lädt die Footprints, sucht eine
// Platzierung (die KI gibt nur Wünsche vor: Rand, Nähe, Ströme), lässt route.rs verlegen und schreibt die .kicad_pcb.
use crate::route::{self, Shape};
use crate::schdraw::uid;
use crate::sexp::{num, parse, quote, Node};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const ORIGIN: (f64, f64) = (100.0, 80.0); // linke obere Ecke der Platine auf dem Blatt

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Rules {
    pub clearance: f64,
    pub track: f64,
    pub via: f64,
    pub drill: f64,
    pub edge: f64,
}

impl Default for Rules {
    fn default() -> Self {
        Rules { clearance: 0.15, track: 0.15, via: 0.6, drill: 0.3, edge: 0.3 }
    }
}

// Wunsch für ein Bauteil
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Hint {
    #[serde(rename = "ref")]
    pub refdes: String,
    pub edge: String, // left | right | top | bottom
    pub near: String, // dicht an diesem Bauteil
}

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Current {
    pub net: String,
    pub amps: f64,
    pub kind: String, // power | ground | signal
}

// Lage eines Bauteils, gemessen von der linken oberen Ecke der Platine
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Spot {
    #[serde(rename = "ref")]
    pub refdes: String,
    pub x: f64,
    pub y: f64,
    pub rot: f64,
    pub fixed: bool, // vom Nutzer festgelegt, bleibt liegen
}

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Job {
    pub width: f64,
    pub height: f64,
    pub layers: u32,
    pub rules: Rules,
    pub holes: u32,     // Befestigungslöcher in den Ecken, 0 oder 4
    pub screw: String,  // M2 | M2.5 | M3 | M4
    pub hints: Vec<Hint>,
    pub currents: Vec<Current>,
    pub spots: Vec<Spot>,
    pub tracks: String, // auto | power | none
}

// ================================================================== Netzliste
#[derive(Clone, Debug, Default)]
pub struct Comp {
    pub refdes: String,
    pub value: String,
    pub footprint: String,
    pub path: String,
    pub sheet: String,
    pub file: String,
    pub fields: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default)]
pub struct Netlist {
    pub comps: Vec<Comp>,
    pub nets: Vec<(String, Vec<(String, String)>)>,
}

pub fn read_netlist(t: &str) -> Result<Netlist, String> {
    let n = parse(t)?;
    let comps = n
        .get("components")
        .into_iter()
        .flat_map(|c| c.all("comp"))
        .filter(|c| !c.all("property").any(|p| p.val("name") == "exclude_from_board"))
        .map(|c| {
            let sp = c.get("sheetpath");
            Comp {
                refdes: c.val("ref").into(),
                value: c.val("value").into(),
                footprint: c.val("footprint").into(),
                path: format!("{}{}", sp.map(|s| s.val("tstamps")).unwrap_or("/"), c.val("tstamps")),
                sheet: sp.map(|s| s.val("names")).unwrap_or("/").into(),
                file: c.all("property").find(|p| p.val("name") == "Sheetfile").map(|p| p.val("value")).unwrap_or("").into(),
                fields: c.get("fields").into_iter().flat_map(|f| f.all("field")).map(|f| (f.val("name").to_string(), f.arg(1).to_string())).collect(),
            }
        })
        .collect();
    let nets = n
        .get("nets")
        .into_iter()
        .flat_map(|c| c.all("net"))
        .map(|x| (x.val("name").to_string(), x.all("node").map(|k| (k.val("ref").to_string(), k.val("pin").to_string())).collect()))
        .collect();
    Ok(Netlist { comps, nets })
}

// ================================================================== Footprints
#[derive(Clone, Debug)]
struct FPad {
    num: String,
    c: (f64, f64),
    shapes: Vec<Shape>, // ohne Drehung des Footprints
    layers: u32,
    drilled: bool,
    bare: bool, // Bohrung ohne Kupfer
}

#[derive(Clone, Debug)]
pub struct Foot {
    node: Node,
    pads: Vec<FPad>,
    court: [f64; 4],
    edge: Option<f64>, // Linie, an der die Platinenkante liegen soll
    horizontal: bool,
}

fn turn(p: (f64, f64), rot: f64) -> (f64, f64) {
    let (s, c) = rot.to_radians().sin_cos();
    (p.0 * c + p.1 * s, -p.0 * s + p.1 * c)
}

fn grow(b: &mut [f64; 4], x: f64, y: f64) {
    *b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
}

fn graphics(n: &Node, layer: &str) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for g in n.list().iter().filter(|g| g.val("layer") == layer) {
        match g.head() {
            "fp_circle" => {
                if let (Some(c), Some(e)) = (g.get("center"), g.get("end")) {
                    let r = (c.f(0) - e.f(0)).hypot(c.f(1) - e.f(1));
                    grow(&mut b, c.f(0) - r, c.f(1) - r);
                    grow(&mut b, c.f(0) + r, c.f(1) + r);
                }
            }
            "fp_line" | "fp_rect" | "fp_arc" => ["start", "mid", "end"].iter().filter_map(|k| g.get(k)).for_each(|p| grow(&mut b, p.f(0), p.f(1))),
            "fp_poly" => g.get("pts").into_iter().flat_map(|p| p.all("xy")).for_each(|p| grow(&mut b, p.f(0), p.f(1))),
            _ => {}
        }
    }
    b
}

pub fn read_foot(t: &str, name: &str) -> Result<Foot, String> {
    let node = parse(t)?;
    if !node.is("footprint") && !node.is("module") {
        return Err(format!("{}: Das ist kein Footprint.", name));
    }
    let mut pads = Vec::new();
    for p in node.all("pad") {
        let (Some(at), Some(size)) = (p.get("at"), p.get("size")) else { continue };
        let (c, rot) = ((at.f(0), at.f(1)), at.f(2));
        let h = (size.f(0) / 2.0, size.f(1) / 2.0);
        let names: Vec<&str> = p.get("layers").map(|l| l.list()[1..].iter().map(|x| x.text()).collect()).unwrap_or_default();
        let all = names.iter().any(|l| *l == "*.Cu" || *l == "F&B.Cu");
        let layers = if all || p.arg(1) == "np_thru_hole" { u32::MAX } else { names.iter().any(|l| *l == "F.Cu") as u32 | (names.iter().any(|l| *l == "B.Cu") as u32) << 31 };
        let drilled = matches!(p.arg(1), "thru_hole" | "np_thru_hole");
        // Bohrung mit Versatz: das Kupfer liegt neben der Mitte
        let off = p.get("drill").and_then(|d| d.get("offset")).map(|o| turn((o.f(0), o.f(1)), rot)).unwrap_or_default();
        let c2 = (c.0 + off.0, c.1 + off.1);
        let min = h.0.min(h.1);
        let r = match p.arg(2) {
            "circle" | "oval" => min,
            "roundrect" => (min * 2.0 * p.val("roundrect_rratio").parse().unwrap_or(0.25)).min(min),
            _ => 0.0,
        };
        let mut shapes = vec![Shape::Box { c: c2, h, rot, r }];
        if p.arg(2) == "trapezoid" {
            let d = p.get("rect_delta").map(|d| d.f(0).abs().max(d.f(1).abs()) / 2.0).unwrap_or(0.0);
            shapes = vec![Shape::Box { c: c2, h: (h.0 + d, h.1 + d), rot, r: 0.0 }];
        }
        for g in p.get("primitives").map(|g| g.list()).unwrap_or(&[]) {
            let w = g.get("width").map(|w| w.f(0)).unwrap_or(0.0) / 2.0;
            let pt = |x: f64, y: f64| { let q = turn((x, y), rot); (c2.0 + q.0, c2.1 + q.1) };
            match g.head() {
                "gr_poly" => shapes.push(Shape::Poly(g.get("pts").map(|p| p.all("xy").map(|q| pt(q.f(0), q.f(1))).collect()).unwrap_or_default())),
                "gr_circle" | "gr_line" | "gr_rect" | "gr_arc" => {
                    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
                    if let (Some(m), Some(e)) = (g.get("center"), g.get("end")) {
                        let r = (m.f(0) - e.f(0)).hypot(m.f(1) - e.f(1));
                        grow(&mut b, m.f(0) - r, m.f(1) - r);
                        grow(&mut b, m.f(0) + r, m.f(1) + r);
                    } else {
                        ["start", "mid", "end"].iter().filter_map(|k| g.get(k)).for_each(|p| grow(&mut b, p.f(0), p.f(1)));
                    }
                    if b[0] <= b[2] {
                        shapes.push(Shape::Box { c: pt((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0), h: ((b[2] - b[0]) / 2.0 + w, (b[3] - b[1]) / 2.0 + w), rot, r: 0.0 });
                    }
                }
                _ => {}
            }
        }
        shapes.retain(|s| !matches!(s, Shape::Poly(v) if v.len() < 3));
        // reine Lötpasten- und Maskenflächen sind kein Hindernis
        if layers != 0 {
            pads.push(FPad { num: p.arg(0).into(), c: c2, shapes, layers, drilled, bare: p.arg(1) == "np_thru_hole" });
        }
    }
    let mut body = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    pads.iter().flat_map(|p| &p.shapes).map(|s| s.bounds()).for_each(|b| { grow(&mut body, b[0], b[1]); grow(&mut body, b[2], b[3]) });
    let mut court = graphics(&node, "F.CrtYd");
    if court[0] > court[2] {
        court = if body[0] > body[2] { [-1.0, -1.0, 1.0, 1.0] } else { [body[0] - 0.25, body[1] - 0.25, body[2] + 0.25, body[3] + 0.25] };
    }
    let low = name.to_lowercase();
    let horizontal = ["horizontal", "angled", "rightangle", "right_angle", "usb_", "barreljack", "microsd", "rj45"].iter().any(|k| low.contains(k)) && !low.contains("vertical");
    // Linie „PCB Edge“ der Steckerhersteller oder die Vorderkante des Gehäuses
    let edge = horizontal.then(|| {
        let line = node.all("fp_line").filter(|g| g.val("layer") == "Dwgs.User").filter_map(|g| { let (a, b) = (g.get("start")?, g.get("end")?); ((a.f(1) - b.f(1)).abs() < 0.01 && (a.f(0) - b.f(0)).abs() > 2.0 && a.f(1) >= body[3] - 0.1).then_some(a.f(1)) }).fold(f64::MIN, f64::max);
        let fab = graphics(&node, "F.Fab");
        if line > f64::MIN { line } else if fab[0] <= fab[2] && fab[3] > body[3] + 0.3 { fab[3] } else { court[3] }
    });
    Ok(Foot { node, pads, court, edge, horizontal })
}

// ================================================================== Ströme und Breiten
// Leiterbahnbreite nach IPC-2221, 35 µm Kupfer außen, 10 K Erwärmung
pub fn width_for(amps: f64, rules: &Rules) -> f64 {
    let area = (amps.max(0.0) / (0.048 * 10f64.powf(0.44))).powf(1.0 / 0.725); // mil²
    let w = area / 1.378 * 0.0254;
    let w = (w * 20.0).ceil() / 20.0;
    let base = rules.track.max(if amps >= 0.25 { 0.3 } else { 0.0 });
    w.max(base).min(6.0)
}

#[derive(Serialize, Clone, Debug)]
pub struct Width {
    pub net: String,
    pub kind: String,
    pub amps: f64,
    pub width: f64,
    pub plane: String, // Lage, falls das Netz eine eigene Fläche hat
}

pub fn short(net: &str) -> &str {
    net.rsplit('/').next().unwrap_or(net)
}

pub fn kind_of(net: &str) -> &'static str {
    let n = short(net).to_uppercase();
    if n.starts_with("GND") || ["AGND", "DGND", "PGND", "VSS", "0V", "EARTH"].contains(&n.as_str()) {
        "ground"
    } else if n.starts_with('+') || n.starts_with("VCC") || n.starts_with("VDD") || n.starts_with("VBUS") || n.starts_with("VBAT") || n.starts_with("VIN") || n.starts_with("-V") {
        "power"
    } else {
        "signal"
    }
}

// Lagen: 0 = oben, 1… = innen, letzte = unten. Gibt Signallagen sowie die Lagen für Masse und Versorgung zurück.
fn stack(n: u32) -> (Vec<u32>, Vec<u32>, Vec<u32>) {
    match n {
        4 => (vec![0, 3], vec![1], vec![2]),
        6 => (vec![0, 2, 5], vec![1, 4], vec![3]),
        8 => (vec![0, 2, 5, 7], vec![1, 3, 6], vec![4]),
        10 => (vec![0, 2, 3, 6, 7, 9], vec![1, 4, 8], vec![5]),
        _ => (vec![0, 1], vec![], vec![]),
    }
}

fn layer_name(i: u32, n: u32) -> String {
    if i == 0 { "F.Cu".into() } else if i + 1 == n { "B.Cu".into() } else { format!("In{}.Cu", i) }
}

pub fn widths(nl: &Netlist, job: &Job) -> Vec<Width> {
    let (_, gnd, pwr) = stack(job.layers);
    let mut v: Vec<Width> = nl
        .nets
        .iter()
        .filter(|n| n.1.len() > 1)
        .map(|(name, _)| {
            let c = job.currents.iter().find(|c| c.net == *name || c.net == short(name));
            let kind = c.map(|c| c.kind.as_str()).filter(|k| ["power", "ground", "signal"].contains(k)).unwrap_or(kind_of(name)).to_string();
            let amps = c.map(|c| c.amps.clamp(0.0, 50.0)).filter(|a| *a > 0.0).unwrap_or(if kind == "signal" { 0.0 } else { 0.5 });
            Width { net: name.clone(), width: width_for(amps, &job.rules), amps, kind, plane: String::new() }
        })
        .collect();
    let big = |v: &[Width], k: &str| (0..v.len()).filter(|i| v[*i].kind == k).max_by_key(|i| nl.nets.iter().find(|n| n.0 == v[*i].net).map(|n| n.1.len()).unwrap_or(0));
    for (k, l) in [("ground", gnd), ("power", pwr)] {
        if let (Some(i), false) = (big(&v, k), l.is_empty()) {
            v[i].plane = l.iter().map(|x| layer_name(*x, job.layers)).collect::<Vec<_>>().join(", ");
        }
    }
    v
}

// ================================================================== Platzierung
struct Item<'a> {
    refdes: &'a str,
    foot: &'a Foot,
    fixed: bool,
    edge: &'a str,
    near: Option<usize>,
    pos: (f64, f64),
    rot: usize, // Vierteldrehungen
}

fn rect(f: &Foot, pos: (f64, f64), rot: usize) -> [f64; 4] {
    let (a, b) = (turn((f.court[0], f.court[1]), rot as f64 * 90.0), turn((f.court[2], f.court[3]), rot as f64 * 90.0));
    [pos.0 + a.0.min(b.0), pos.1 + a.1.min(b.1), pos.0 + a.0.max(b.0), pos.1 + a.1.max(b.1)]
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn below(&mut self, n: usize) -> usize {
        ((self.next() * n as f64) as usize).min(n - 1)
    }
}

const SCREWS: [(&str, &str, f64); 4] = [("M2", "MountingHole_2.2mm_M2", 2.0), ("M2.5", "MountingHole_2.7mm_M2.5", 2.6), ("M3", "MountingHole_3.2mm_M3", 3.2), ("M4", "MountingHole_4.3mm_M4", 4.2)];

pub fn screw(job: &Job) -> (&'static str, f64) {
    let s = SCREWS.iter().find(|s| s.0 == job.screw).unwrap_or(&SCREWS[2]);
    (s.1, s.2)
}

// Mitten der Befestigungslöcher und der Radius, der frei bleiben muss (Schraubenkopf)
fn holes(job: &Job) -> Vec<(f64, f64, f64)> {
    let r = screw(job).1;
    let d = r + 0.5;
    if job.holes == 0 { vec![] } else { [(d, d), (job.width - d, d), (d, job.height - d), (job.width - d, job.height - d)].into_iter().map(|p| (p.0, p.1, r)).collect() }
}

pub fn size(f: &Foot) -> (f64, f64) {
    (f.court[2] - f.court[0], f.court[3] - f.court[1])
}

// Kästen der Bauteile auf der Platine, zum Anklicken und Verschieben in der Vorschau
pub fn boxes(nl: &Netlist, feet: &Feet, job: &Job) -> Vec<crate::schdraw::Spot> {
    job.spots.iter().filter_map(|s| {
        let c = nl.comps.iter().find(|c| c.refdes == s.refdes)?;
        let r = rect(feet.get(&c.footprint)?, (s.x, s.y), (s.rot / 90.0).round() as usize % 4);
        Some(crate::schdraw::Spot { refdes: s.refdes.clone(), value: c.value.clone(), rect: r })
    }).collect()
}

pub type Feet = BTreeMap<String, Foot>; // nach Footprint-Name

// Fläche, die die Bauteile mindestens brauchen, als Vorschlag Breite × Höhe
pub fn need(nl: &Netlist, feet: &Feet) -> (f64, f64) {
    let a: f64 = nl.comps.iter().filter_map(|c| feet.get(&c.footprint)).map(|f| (f.court[2] - f.court[0] + 1.0) * (f.court[3] - f.court[1] + 1.0)).sum();
    let long = nl.comps.iter().filter_map(|c| feet.get(&c.footprint)).map(|f| (f.court[2] - f.court[0]).max(f.court[3] - f.court[1])).fold(0.0, f64::max);
    let w = (a * 2.2 * 1.4).sqrt().max(long + 8.0);
    let up = |v: f64| (v / 5.0).ceil() * 5.0;
    (up(w), up((a * 2.2 / w).max(15.0)))
}

pub fn place(nl: &Netlist, feet: &Feet, job: &Job) -> Result<Vec<Spot>, String> {
    let idx: HashMap<&str, usize> = nl.comps.iter().enumerate().map(|(i, c)| (c.refdes.as_str(), i)).collect();
    let hint = |r: &str| job.hints.iter().find(|h| h.refdes == r);
    let old = |r: &str| job.spots.iter().find(|s| s.refdes == r);
    let w = widths(nl, job);
    let kind = |n: &str| w.iter().find(|x| x.net == n).map(|x| x.kind.as_str()).unwrap_or("signal");
    // Netze als Bauteil und Pad-Mitte
    let mut nets: Vec<(f64, Vec<(usize, (f64, f64))>)> = Vec::new();
    let mut by_part: Vec<Vec<usize>> = vec![Vec::new(); nl.comps.len()];
    for (name, pins) in nl.nets.iter().filter(|n| n.1.len() > 1) {
        let weight = match kind(name) { "ground" => continue, "power" => 0.3, _ => 1.0 };
        let v: Vec<(usize, (f64, f64))> = pins.iter().filter_map(|(r, p)| { let i = *idx.get(r.as_str())?; Some((i, feet.get(&nl.comps[i].footprint)?.pads.iter().find(|x| x.num == *p)?.c)) }).collect();
        for i in v.iter().map(|x| x.0).collect::<HashSet<_>>() {
            by_part[i].push(nets.len());
        }
        nets.push((weight, v));
    }
    // Abblockkondensatoren gehören an ein IC mit derselben Versorgung, auch wenn die KI nichts dazu sagt
    let mut load: HashMap<usize, usize> = HashMap::new();
    let part_nets: Vec<HashSet<&str>> = nl.comps.iter().map(|c| nl.nets.iter().filter(|n| n.1.iter().any(|p| p.0 == c.refdes)).map(|n| n.0.as_str()).collect()).collect();
    let mut items: Vec<Item> = Vec::new();
    for (i, c) in nl.comps.iter().enumerate() {
        let foot = feet.get(&c.footprint).ok_or_else(|| format!("{}: Der Footprint „{}“ fehlt.", c.refdes, c.footprint))?;
        let h = hint(&c.refdes);
        let mut near = h.and_then(|h| idx.get(h.near.as_str()).copied()).filter(|n| *n != i);
        if near.is_none() && c.refdes.starts_with('C') && part_nets[i].len() == 2 && part_nets[i].iter().all(|n| kind(n) != "signal") {
            near = (0..nl.comps.len()).filter(|k| nl.comps[*k].refdes.starts_with('U') && part_nets[i].is_subset(&part_nets[*k])).min_by_key(|k| (load.get(k).copied().unwrap_or(0), *k));
            if let Some(k) = near {
                *load.entry(k).or_default() += 1;
            }
        }
        let s = old(&c.refdes);
        items.push(Item { refdes: &c.refdes, foot, fixed: s.is_some_and(|s| s.fixed), edge: h.map(|h| h.edge.as_str()).filter(|e| ["left", "right", "top", "bottom"].contains(e)).unwrap_or(""), near, pos: s.map(|s| (s.x, s.y)).unwrap_or_default(), rot: s.map(|s| (s.rot / 90.0).round() as usize % 4).unwrap_or(0) });
    }
    let n = items.len();
    if n == 0 {
        return Ok(vec![]);
    }
    let holes = holes(job);
    let warm = items.iter().filter(|i| old(i.refdes).is_some()).count() * 2 > n; // Änderung an einer fertigen Platzierung
    let side = |e: &str| match e { "right" => 1, "top" => 2, "left" => 3, _ => 0 };
    // Lage am Rand: Stecker mit seitlicher Öffnung zeigen nach außen
    let snap = |it: &Item, pos: (f64, f64), rot: usize| -> ((f64, f64), usize) {
        if it.edge.is_empty() || it.fixed {
            return (pos, rot);
        }
        let rot = if it.foot.horizontal { side(it.edge) } else { rot };
        let r = rect(it.foot, (0.0, 0.0), rot);
        let gap = 0.5;
        let k = if it.foot.horizontal { it.foot.edge } else { None };
        (match it.edge {
            "left" => (k.unwrap_or(gap - r[0]), pos.1),
            "right" => (job.width - k.unwrap_or(r[2] + gap), pos.1),
            "top" => (pos.0, k.unwrap_or(gap - r[1])),
            _ => (pos.0, job.height - k.unwrap_or(r[3] + gap)),
        }, rot)
    };
    let pad = |st: &[((f64, f64), usize)], i: usize, c: (f64, f64)| { let q = turn(c, st[i].1 as f64 * 90.0); (st[i].0 .0 + q.0, st[i].0 .1 + q.1) };
    let shared = |i: usize, k: usize| -> Vec<((f64, f64), (f64, f64))> {
        nl.nets.iter().filter(|x| x.1.iter().any(|p| p.0 == items[i].refdes) && x.1.iter().any(|p| p.0 == items[k].refdes) && kind(&x.0) != "ground").filter_map(|x| {
            let f = |r: &str, it: &Item| x.1.iter().filter(|p| p.0 == r).filter_map(|p| it.foot.pads.iter().find(|q| q.num == p.1).map(|q| q.c)).next();
            Some((f(items[i].refdes, &items[i])?, f(items[k].refdes, &items[k])?))
        }).collect()
    };
    let near: Vec<Option<(usize, Vec<((f64, f64), (f64, f64))>)>> = (0..n).map(|i| items[i].near.map(|k| (k, shared(i, k)))).collect();
    let near_of: Vec<Vec<usize>> = (0..n).map(|k| (0..n).filter(|i| items[*i].near == Some(k)).collect()).collect();
    let lim = |v: f64, a: f64, b: f64| if a > b { (a + b) / 2.0 } else { v.clamp(a, b) };

    for (round, gap) in [1.0, 0.6, 0.3, 0.1, 0.02].into_iter().enumerate() {
        // um viele Anschlüsse herum mehr Platz für Leiterbahnen lassen
        let margin: Vec<f64> = items.iter().map(|i| gap / 2.0 * if i.foot.pads.len() > 20 { 2.0 } else if i.foot.pads.len() > 7 { 1.5 } else { 1.0 }).collect();
        let area = |st: &[((f64, f64), usize)], i: usize| { let r = rect(items[i].foot, st[i].0, st[i].1); [r[0] - margin[i], r[1] - margin[i], r[2] + margin[i], r[3] + margin[i]] };
        let clash = |a: [f64; 4], b: [f64; 4]| { let (x, y) = (a[2].min(b[2]) - a[0].max(b[0]), a[3].min(b[3]) - a[1].max(b[1])); if x > 1e-6 && y > 1e-6 { x.min(y) + 0.5 } else { 0.0 } };
        let hard = |st: &[((f64, f64), usize)], i: usize| -> f64 {
            let a = area(st, i);
            let mut c: f64 = (0..n).filter(|k| *k != i).map(|k| clash(a, area(st, k))).sum();
            c += holes.iter().map(|h| clash(a, [h.0 - h.2, h.1 - h.2, h.0 + h.2, h.1 + h.2])).sum::<f64>();
            // Pads müssen auf der Platine liegen, der Rest nur bei Bauteilen ohne Rand
            let r = rect(items[i].foot, st[i].0, st[i].1);
            let over = |r: [f64; 4], e: f64| (e - r[0]).max(0.0) + (e - r[1]).max(0.0) + (r[2] - job.width + e).max(0.0) + (r[3] - job.height + e).max(0.0);
            if items[i].edge.is_empty() { c += over(r, 0.2); }
            else { c += match items[i].edge { "left" | "right" => over([1.0, r[1], 1.0, r[3]], 0.2), _ => over([r[0], 1.0, r[2], 1.0], 0.2) }; }
            c
        };
        let soft = |st: &[((f64, f64), usize)], i: usize| -> f64 {
            let mut c = 0.0;
            for k in &by_part[i] {
                let (w, v) = &nets[*k];
                let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
                v.iter().for_each(|(p, o)| { let q = pad(st, *p, *o); grow(&mut b, q.0, q.1) });
                c += w * (b[2] - b[0] + b[3] - b[1]);
            }
            let pull = |i: usize| near[i].as_ref().map(|(k, v)| {
                let d = v.iter().map(|(a, b)| { let (p, q) = (pad(st, i, *a), pad(st, *k, *b)); (p.0 - q.0).hypot(p.1 - q.1) }).fold(f64::MAX, f64::min);
                3.0 * if d < f64::MAX { d } else { (st[i].0 .0 - st[*k].0 .0).hypot(st[i].0 .1 - st[*k].0 .1) }
            }).unwrap_or(0.0);
            c + pull(i) + near_of[i].iter().map(|k| pull(*k)).sum::<f64>()
        };
        let mut best: Option<(f64, Vec<((f64, f64), usize)>)> = None;
        for seed in 0..3u64 {
            let mut rng = Rng(0x9E3779B97F4A7C15 ^ (seed + 1).wrapping_mul(0xD1B54A32D192ED03) ^ round as u64);
            let mut st: Vec<((f64, f64), usize)> = items.iter().map(|it| {
                if it.fixed || warm && old(it.refdes).is_some() { snap(it, it.pos, it.rot) } else { snap(it, (rng.next() * job.width, rng.next() * job.height), rng.below(4)) }
            }).collect();
            let moves = (4000 * n).clamp(40_000, 400_000);
            let (t0, t1): (f64, f64) = (if warm { 2.0 } else { job.width.max(job.height) }, 0.05);
            for m in 0..moves {
                let f = m as f64 / moves as f64;
                let t = t0 * (t1 / t0).powf(f);
                let i = rng.below(n);
                if items[i].fixed {
                    continue;
                }
                let reach = (job.width.max(job.height) * (1.0 - f).powi(2)).max(0.6);
                let (p, r) = st[i];
                let mut k = None;
                let new = match rng.below(10) {
                    0 | 1 => (p, (r + 1 + rng.below(3)) % 4),
                    2 => {
                        let j = rng.below(n);
                        if j == i || items[j].fixed || !items[i].edge.is_empty() || !items[j].edge.is_empty() { continue }
                        k = Some((j, st[j]));
                        (st[j].0, r)
                    }
                    _ => ((p.0 + (rng.next() - 0.5) * 2.0 * reach, p.1 + (rng.next() - 0.5) * 2.0 * reach), r),
                };
                let tidy = |it: &Item, (q, r): ((f64, f64), usize)| {
                    let b = rect(it.foot, (0.0, 0.0), r);
                    let q = (lim((q.0 * 4.0).round() / 4.0, 0.25 - b[0], job.width - 0.25 - b[2]), lim((q.1 * 4.0).round() / 4.0, 0.25 - b[1], job.height - 0.25 - b[3]));
                    snap(it, q, r)
                };
                let hw = 20.0 + 200.0 * f;
                let sum = |st: &[((f64, f64), usize)]| hard(st, i) * hw + soft(st, i) + k.map(|(j, _)| hard(st, j) * hw + soft(st, j)).unwrap_or(0.0);
                let before = sum(&st);
                st[i] = tidy(&items[i], new);
                if let Some((j, s)) = k {
                    st[j] = tidy(&items[j], (p, s.1));
                }
                let d = sum(&st) - before;
                if d > 0.0 && rng.next() >= (-d / t).exp() {
                    st[i] = (p, r);
                    if let Some((j, s)) = k {
                        st[j] = s;
                    }
                }
            }
            // feste Bauteile dürfen sich untereinander berühren, dafür ist der Nutzer verantwortlich
            if (0..n).filter(|i| !items[*i].fixed).all(|i| hard(&st, i) < 1e-3) {
                let c = (0..n).map(|i| soft(&st, i)).sum::<f64>();
                if best.as_ref().is_none_or(|b| c < b.0) {
                    best = Some((c, st));
                }
            }
        }
        if let Some((_, mut st)) = best {
            // feine Pads auf das Raster der Leiterbahnen schieben
            for (i, it) in items.iter().enumerate().filter(|(_, it)| !it.fixed && it.foot.pads.len() > 7) {
                let off = |v: f64| ((v / route::STEP).round() * route::STEP - v).abs() < 0.01;
                let base = st[i].0;
                let pick = |f: &dyn Fn(f64) -> usize| [0.0, 0.05, -0.05].into_iter().max_by_key(|d| (f(*d), *d == 0.0)).unwrap_or(0.0);
                let fine = |p: &&FPad| p.shapes.first().is_some_and(|s| { let b = s.bounds(); (b[2] - b[0]).min(b[3] - b[1]) < 0.36 });
                let all = !it.foot.pads.iter().any(|p| fine(&p));
                let q: Vec<(f64, f64)> = it.foot.pads.iter().filter(|p| all || fine(p)).map(|p| pad(&st, i, p.c)).collect();
                let (dx, dy) = (pick(&|d| q.iter().filter(|p| off(p.0 + d)).count()), pick(&|d| q.iter().filter(|p| off(p.1 + d)).count()));
                st[i].0 = (base.0 + if matches!(it.edge, "left" | "right") { 0.0 } else { dx }, base.1 + if matches!(it.edge, "top" | "bottom") { 0.0 } else { dy });
            }
            return Ok(items.iter().zip(st).map(|(i, (p, r))| Spot { refdes: i.refdes.into(), x: (p.0 * 1000.0).round() / 1000.0, y: (p.1 * 1000.0).round() / 1000.0, rot: r as f64 * 90.0, fixed: i.fixed }).collect());
        }
    }
    let (w, h) = need(nl, feet);
    Err(format!("Die Bauteile passen nicht auf {} × {} mm. Nötig sind etwa {} × {} mm.", num(job.width), num(job.height), num(w), num(h)))
}

// ================================================================== Layout schreiben
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Report {
    pub open: Vec<String>, // Verbindungen ohne Leiterbahn
    pub tracks: usize,
    pub vias: usize,
    pub length: f64,
}

// empty: leeres Layout mit Lagen und Umriss aus extra::create_layout
pub fn build(empty: &str, nl: &Netlist, feet: &Feet, hole: Option<&Foot>, job: &Job, seed: &str, step: &mut dyn FnMut(usize, usize) -> bool) -> Result<(String, Report), String> {
    let mut out = parse(empty)?;
    let n = job.layers.max(2);
    let w = widths(nl, job);
    let id: HashMap<&str, usize> = nl.nets.iter().enumerate().map(|(i, x)| (x.0.as_str(), i + 1)).collect();
    let pin: HashMap<(&str, &str), &str> = nl.nets.iter().flat_map(|x| x.1.iter().map(move |p| ((p.0.as_str(), p.1.as_str()), x.0.as_str()))).collect();
    let l = out.list_mut().ok_or("Das Layout ist leer.")?;
    let at = l.iter().position(|x| x.is("net")).map(|i| i + 1).unwrap_or(l.len());
    l.splice(at..at, nl.nets.iter().enumerate().map(|(i, x)| Node::of(&format!("(net {} {})", i + 1, quote(&x.0)))));
    l.retain(|x| !x.is("embedded_fonts"));

    let (signal, ground, power) = stack(n);
    let plane = |k: &str| w.iter().find(|x| x.kind == k && !x.plane.is_empty()).map(|x| x.net.clone());
    let (gnd_plane, pwr_plane) = (plane("ground"), plane("power"));
    let main_gnd = gnd_plane.clone().or_else(|| w.iter().filter(|x| x.kind == "ground").max_by_key(|x| nl.nets.iter().find(|k| k.0 == x.net).map(|k| k.1.len())).map(|x| x.net.clone()));
    let none = job.tracks == "none";
    let rb_nets: Vec<route::Net> = nl.nets.iter().map(|(name, _)| {
        let x = w.iter().find(|x| x.net == *name);
        let kind = x.map(|x| x.kind.as_str()).unwrap_or("signal");
        let width = x.map(|x| x.width).unwrap_or(job.rules.track);
        let own = Some(name) == gnd_plane.as_ref() || Some(name) == pwr_plane.as_ref();
        route::Net { width: if own { width.min(0.5) } else { width }, narrow: job.rules.track.min(width), plane: own, route: x.is_some() && !none && (job.tracks != "power" || kind != "signal"), order: if own { 0 } else if kind == "ground" { 3 } else if kind == "power" { 1 } else { 2 } }
    }).collect();
    let mut pads: Vec<route::Pad> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut boxes: Vec<[f64; 4]> = Vec::new(); // Kästen der Pads, für die Beschriftung
    let mask = |l: u32| if l == u32::MAX { u32::MAX } else { (l & 1) | (l >> 31) << (n - 1) };
    let mut nodes = Vec::new();
    let mut labels: Vec<(usize, [f64; 4])> = Vec::new();
    for c in &nl.comps {
        let f = feet.get(&c.footprint).ok_or_else(|| format!("{}: Der Footprint „{}“ fehlt.", c.refdes, c.footprint))?;
        let s = job.spots.iter().find(|s| s.refdes == c.refdes).ok_or_else(|| format!("{}: Die Lage fehlt.", c.refdes))?;
        for p in &f.pads {
            let net = pin.get(&(c.refdes.as_str(), p.num.as_str())).filter(|_| !p.num.is_empty());
            let shapes: Vec<Shape> = p.shapes.iter().map(|x| moved(x, s)).collect();
            shapes.iter().for_each(|x| boxes.push(x.bounds()));
            pads.push(route::Pad { net: net.map(|n| id[n] - 1), layers: mask(p.layers), shapes, drilled: p.drilled, gap: if p.bare { 0.25 } else { 0.0 } });
            names.push(format!("{}.{}", c.refdes, p.num));
        }
        let q = rect(f, (0.0, 0.0), 0);
        let corners = [(q[0], q[1]), (q[2], q[1]), (q[0], q[3]), (q[2], q[3])].map(|p| { let t = turn(p, s.rot); (s.x + t.0, s.y + t.1) });
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        corners.iter().for_each(|p| grow(&mut b, p.0, p.1));
        labels.push((nodes.len(), b));
        nodes.push(footprint(f, c, s, &id, &pin, seed));
    }
    let hs = holes(job);
    if let Some(f) = hole {
        for (i, h) in hs.iter().enumerate() {
            let c = Comp { refdes: format!("H{}", i + 1), value: f.node.arg(0).rsplit(':').next().unwrap_or("").into(), footprint: format!("MountingHole:{}", f.node.arg(0).rsplit(':').next().unwrap_or("")), ..Default::default() };
            let s = Spot { refdes: c.refdes.clone(), x: h.0, y: h.1, ..Default::default() };
            let mut x = footprint(f, &c, &s, &id, &pin, seed);
            x.put(Node::of("(attr exclude_from_pos_files exclude_from_bom board_only)"));
            if let Some(l) = x.list_mut() {
                l.iter_mut().filter(|p| p.is("property")).for_each(|p| p.put(Node::of("(layer \"F.Fab\")")));
            }
            nodes.push(x);
            pads.push(route::Pad { net: None, layers: u32::MAX, shapes: vec![Shape::Box { c: (h.0, h.1), h: (h.2, h.2), rot: 0.0, r: h.2 }], drilled: true, gap: 0.0 });
            names.push(c.refdes);
        }
    }

    let rb = route::Board { w: job.width, h: job.height, cost: signal.iter().enumerate().map(|(i, _)| if i == 0 { 0 } else if n == 2 { 60 } else { 10 }).collect(), layers: signal.clone(), pads, nets: rb_nets, clearance: job.rules.clearance, edge: job.rules.edge, via: job.rules.via, limit: std::time::Duration::from_secs(90) };
    let r = if none { route::Result::default() } else { route::route(&rb, step) };
    let mut rep = Report { tracks: r.tracks.len(), vias: r.vias.len(), length: r.tracks.iter().map(|t| (t.a.0 - t.b.0).hypot(t.a.1 - t.b.1)).sum(), open: r.open.iter().map(|(k, p)| format!("{} ({})", short(&nl.nets[*k].0), names[*p])).collect() };
    rep.open.sort();
    rep.open.dedup();

    // Referenzen neben die Bauteile, wo weder Pads noch andere Texte liegen
    r.vias.iter().for_each(|v| boxes.push([v.1 - 0.3, v.2 - 0.3, v.1 + 0.3, v.2 + 0.3]));
    hs.iter().for_each(|h| boxes.push([h.0 - h.2, h.1 - h.2, h.0 + h.2, h.1 + h.2]));
    let bodies: Vec<[f64; 4]> = labels.iter().map(|l| l.1).collect();
    for (k, (i, b)) in labels.iter().enumerate() {
        let c = &nl.comps[k];
        let s = job.spots.iter().find(|s| s.refdes == c.refdes).unwrap();
        let (hw, hh) = (c.refdes.len() as f64 * 0.8 * 0.5 + 0.1, 0.55);
        let (mx, my) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
        let mut tries = vec![(mx, b[1] - hh), (mx, b[3] + hh), (b[0] - hw, my), (b[2] + hw, my), (b[0] + hw, b[1] - hh), (b[2] - hw, b[1] - hh), (b[0] + hw, b[3] + hh), (b[2] - hw, b[3] + hh), (b[0] - hw, b[1] + hh), (b[2] + hw, b[1] + hh), (b[0] - hw, b[3] - hh), (b[2] + hw, b[3] - hh)];
        if (b[2] - b[0]).min(b[3] - b[1]) > 4.0 {
            tries.push((mx, my));
        }
        let hit = |p: &(f64, f64)| {
            let q = [p.0 - hw, p.1 - hh, p.0 + hw, p.1 + hh];
            let o = |v: &[f64; 4]| q[0] < v[2] && v[0] < q[2] && q[1] < v[3] && v[1] < q[3];
            q[0] < 0.3 || q[1] < 0.3 || q[2] > job.width - 0.3 || q[3] > job.height - 0.3 || boxes.iter().any(o) || bodies.iter().enumerate().any(|(j, v)| j != k && o(v))
        };
        let found = tries.into_iter().find(|p| !hit(p));
        let p = found.unwrap_or((mx, my));
        boxes.push([p.0 - hw, p.1 - hh, p.0 + hw, p.1 + hh]);
        let q = turn((p.0 - s.x, p.1 - s.y), -s.rot);
        let t = Node::of(&format!("(property \"Reference\" {} (at {} {} 0) (unlocked yes) (layer {}) (uuid \"{}\") (effects (font (size 0.8 0.8) (thickness 0.12))))", quote(&c.refdes), num(q.0), num(q.1), if found.is_some() { "\"F.SilkS\"" } else { "\"F.Fab\"" }, uid(&format!("{}|{}|ref", seed, c.refdes))));
        let l = nodes[*i].list_mut().unwrap();
        if let Some(x) = l.iter_mut().find(|x| x.is("property") && x.arg(0) == "Reference") {
            *x = t;
        }
    }
    nodes.into_iter().for_each(|x| out.push(x));

    let pos = |p: (f64, f64)| format!("{} {}", num(ORIGIN.0 + p.0), num(ORIGIN.1 + p.1));
    for (i, t) in r.tracks.iter().enumerate() {
        out.push(Node::of(&format!("(segment (start {}) (end {}) (width {}) (layer \"{}\") (net {}) (uuid \"{}\"))", pos(t.a), pos(t.b), num(t.w), layer_name(t.layer, n), t.net + 1, uid(&format!("{}|t{}", seed, i)))));
    }
    for (i, v) in r.vias.iter().enumerate() {
        out.push(Node::of(&format!("(via (at {}) (size {}) (drill {}) (layers \"F.Cu\" \"B.Cu\") (net {}) (uuid \"{}\"))", pos((v.1, v.2)), num(job.rules.via), num(job.rules.drill), v.0 + 1, uid(&format!("{}|v{}", seed, i)))));
    }
    // Kupferflächen
    if !none {
        let mut zones: Vec<(String, u32, u32)> = Vec::new();
        if let Some(g) = &main_gnd {
            zones.push((g.clone(), 0, 0));
            zones.push((g.clone(), n - 1, 0));
            ground.iter().for_each(|l| zones.push((g.clone(), *l, 0)));
        }
        if let Some(p) = pwr_plane.as_ref().or(main_gnd.as_ref()) {
            power.iter().for_each(|l| zones.push((p.clone(), *l, 0)));
        }
        let e = job.rules.edge + 0.1;
        for (net, layer, prio) in zones {
            out.push(Node::of(&format!(
                "(zone (net {}) (net_name {}) (layer \"{}\") (uuid \"{}\") (hatch edge 0.5) (priority {}) (connect_pads (clearance {})) (min_thickness 0.2) (filled_areas_thickness no) (fill yes (thermal_gap 0.3) (thermal_bridge_width 0.35)) (polygon (pts (xy {}) (xy {}) (xy {}) (xy {}))))",
                id[net.as_str()], quote(&net), layer_name(layer, n), uid(&format!("{}|z{}", seed, layer)), prio, num(job.rules.clearance.max(0.2)), pos((e, e)), pos((job.width - e, e)), pos((job.width - e, job.height - e)), pos((e, job.height - e))
            )));
        }
    }
    out.push(Node::of("(embedded_fonts no)"));
    Ok((out.write(), rep))
}

fn moved(s: &Shape, at: &Spot) -> Shape {
    let f = |p: &(f64, f64)| { let q = turn(*p, at.rot); (at.x + q.0, at.y + q.1) };
    match s {
        Shape::Box { c, h, rot, r } => Shape::Box { c: f(c), h: *h, rot: rot + at.rot, r: *r },
        Shape::Poly(v) => Shape::Poly(v.iter().map(f).collect()),
    }
}

fn footprint(f: &Foot, c: &Comp, s: &Spot, id: &HashMap<&str, usize>, pin: &HashMap<(&str, &str), &str>, seed: &str) -> Node {
    let mut n = f.node.clone();
    let key = format!("{}|{}", seed, c.refdes);
    let l = n.list_mut().unwrap();
    l[0] = Node::Atom("footprint".into());
    l[1] = Node::Str(c.footprint.clone());
    l.retain(|x| !["version", "generator", "generator_version", "tedit", "tstamp", "layer", "at", "uuid", "path", "sheetname", "sheetfile", "embedded_fonts"].contains(&x.head()));
    let fields: Vec<&(String, String)> = c.fields.iter().filter(|x| !["Reference", "Value", "Footprint"].contains(&x.0.as_str()) && !x.0.starts_with("ki_")).collect();
    l.retain(|x| !(x.is("property") && !["Reference", "Value", "Datasheet", "Description"].contains(&x.arg(0))));
    for x in l.iter_mut() {
        if x.is("property") || x.is("fp_text") {
            let k = x.arg(0).to_string();
            let v = match k.as_str() { "Reference" | "reference" => Some(c.refdes.clone()), "Value" | "value" => Some(c.value.clone()), _ => fields.iter().find(|q| q.0 == k).map(|q| q.1.clone()) };
            if let (Some(v), Some(q)) = (v, x.list_mut()) {
                q[2] = Node::Str(v);
            }
        }
        // Winkel von Texten und Pads zählen auf der Platine absolut
        if x.is("property") || x.is("fp_text") || x.is("pad") {
            if let Some(a) = x.get_mut("at").and_then(|a| a.list_mut()) {
                let rot: f64 = a.get(3).map(|v| v.text().parse().unwrap_or(0.0)).unwrap_or(0.0);
                let keep: Vec<Node> = a.iter().skip(4).cloned().collect();
                a.truncate(3);
                a.push(Node::Atom(num((rot + s.rot).rem_euclid(360.0))));
                a.extend(keep);
            }
        }
        if x.is("pad") {
            if let Some(net) = pin.get(&(c.refdes.as_str(), x.arg(0))).filter(|_| !x.arg(0).is_empty()) {
                x.push(Node::of(&format!("(net {} {})", id[net], quote(net))));
            }
        }
    }
    let have: HashSet<String> = l.iter().filter(|x| x.is("property")).map(|x| x.arg(0).to_string()).collect();
    let mut head = vec![Node::of("(layer \"F.Cu\")"), Node::of(&format!("(uuid \"{}\")", uid(&key))), Node::of(&format!("(at {} {} {})", num(ORIGIN.0 + s.x), num(ORIGIN.1 + s.y), num(s.rot)))];
    for (k, v) in fields.into_iter().filter(|q| !have.contains(&q.0)) {
        head.push(Node::of(&format!("(property {} {} (at 0 0 {}) (unlocked yes) (layer \"F.Fab\") (hide yes) (uuid \"{}\") (effects (font (size 1 1) (thickness 0.15))))", quote(k), quote(v), num(s.rot), uid(&format!("{}|{}", key, k)))));
    }
    if !c.path.is_empty() {
        head.push(Node::of(&format!("(path {})", quote(&c.path))));
        head.push(Node::of(&format!("(sheetname {})", quote(&c.sheet))));
        head.push(Node::of(&format!("(sheetfile {})", quote(&c.file))));
    }
    l.splice(2..2, head);
    n
}

// ================================================================== Designregeln in die .kicad_pro
pub fn write_rules(pro: &str, nl: &Netlist, job: &Job) -> Result<String, String> {
    use serde_json::{json, Value};
    let mut v: Value = serde_json::from_str(pro).map_err(|e| format!("Die Projektdatei ist nicht lesbar: {}", e))?;
    let r = &job.rules;
    fn dig<'a>(v: &'a mut Value, keys: &[&str]) -> &'a mut serde_json::Map<String, Value> {
        let mut v = v;
        for k in keys {
            if !v.is_object() {
                *v = json!({});
            }
            v = v.as_object_mut().unwrap().entry(k.to_string()).or_insert_with(|| json!({}));
        }
        if !v.is_object() {
            *v = json!({});
        }
        v.as_object_mut().unwrap()
    }
    let m = dig(&mut v, &["board", "design_settings", "rules"]);
    for (k, x) in [("min_clearance", r.clearance), ("min_track_width", r.track), ("min_via_diameter", r.via), ("min_through_hole_diameter", r.drill.min(0.3)), ("min_copper_edge_clearance", r.edge), ("min_via_annular_width", ((r.via - r.drill) / 2.0 * 1000.0).floor() / 1000.0), ("min_hole_to_hole", 0.25), ("min_hole_clearance", r.clearance.min(0.19)), ("min_resolved_spokes", 1.0)] {
        m.insert(k.into(), if k == "min_resolved_spokes" { json!(1) } else { json!(x) });
    }
    // Netzklasse je Breite; eigene Klassen des Projekts bleiben
    let ns = dig(&mut v, &["net_settings"]);
    let class = |name: &str, w: f64, prio: i64| json!({"name": name, "priority": prio, "clearance": r.clearance, "track_width": w, "via_diameter": r.via, "via_drill": r.drill, "bus_width": 12, "diff_pair_gap": 0.2, "diff_pair_via_gap": 0.25, "diff_pair_width": r.track, "line_style": 0, "microvia_diameter": 0.3, "microvia_drill": 0.1, "pcb_color": "rgba(0, 0, 0, 0.000)", "schematic_color": "rgba(0, 0, 0, 0.000)", "wire_width": 6});
    let mut classes: Vec<Value> = ns.get("classes").and_then(|c| c.as_array()).cloned().unwrap_or_default();
    classes.retain(|c| { let n = c["name"].as_str().unwrap_or(""); n != "Default" && !n.starts_with("PCB-Design ") });
    let mut pats: Vec<Value> = ns.get("netclass_patterns").and_then(|c| c.as_array()).cloned().unwrap_or_default();
    pats.retain(|c| !c["netclass"].as_str().unwrap_or("").starts_with("PCB-Design "));
    classes.insert(0, class("Default", r.track, 2147483647));
    let mut seen: Vec<String> = Vec::new();
    for w in widths(nl, job).iter().filter(|w| w.width > r.track) {
        let n = format!("PCB-Design {} mm", num(w.width));
        if !seen.contains(&n) {
            classes.push(class(&n, w.width, seen.len() as i64));
            seen.push(n.clone());
        }
        pats.push(json!({"netclass": n, "pattern": w.net}));
    }
    ns.insert("classes".into(), json!(classes));
    ns.insert("netclass_patterns".into(), json!(pats));
    ns.entry("meta").or_insert(json!({"version": 4}));
    serde_json::to_string_pretty(&v).map_err(|e| e.to_string())
}
