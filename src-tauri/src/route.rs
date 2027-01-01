// PCB-Design, Teil 3: Leiterbahnen verlegen. Raster-Router auf allen Signallagen: Jedes Netz sucht den günstigsten Weg, darf dabei
// andere Netze gegen Aufpreis verdrängen, und die verdrängten suchen danach neu. Was am Ende keinen Platz hat, bleibt offen und
// wird gemeldet; Abstände werden nie unterschritten.
use std::collections::{BinaryHeap, HashSet, VecDeque};
use std::time::{Duration, Instant};

pub const STEP: f64 = 0.1; // Raster in mm

#[derive(Clone, Debug)]
pub enum Shape {
    // Mitte, halbe Breite und Höhe, Drehung (Grad, gegen den Uhrzeigersinn), Eckenradius
    Box { c: (f64, f64), h: (f64, f64), rot: f64, r: f64 },
    Poly(Vec<(f64, f64)>),
}

fn seg_dist(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx * dx + dy * dy;
    let t = if l == 0.0 { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l).clamp(0.0, 1.0) };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

impl Shape {
    // Abstand eines Punkts zum Rand, innen negativ
    pub fn dist(&self, p: (f64, f64)) -> f64 {
        match self {
            Shape::Box { c, h, rot, r } => {
                let (s, k) = rot.to_radians().sin_cos();
                let d = (p.0 - c.0, p.1 - c.1);
                let q = ((d.0 * k - d.1 * s).abs() - h.0 + r, (d.0 * s + d.1 * k).abs() - h.1 + r);
                q.0.max(0.0).hypot(q.1.max(0.0)) + q.0.max(q.1).min(0.0) - r
            }
            Shape::Poly(v) => {
                let (mut d, mut inside) = (f64::MAX, false);
                for i in 0..v.len() {
                    let (a, b) = (v[i], v[(i + 1) % v.len()]);
                    d = d.min(seg_dist(p, a, b));
                    if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
                        inside = !inside;
                    }
                }
                if inside { -d } else { d }
            }
        }
    }

    pub fn bounds(&self) -> [f64; 4] {
        match self {
            Shape::Box { c, h, rot, .. } => {
                let (s, k) = rot.to_radians().sin_cos();
                let (w, t) = ((h.0 * k).abs() + (h.1 * s).abs(), (h.0 * s).abs() + (h.1 * k).abs());
                [c.0 - w, c.1 - t, c.0 + w, c.1 + t]
            }
            Shape::Poly(v) => v.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Pad {
    pub net: Option<usize>,
    pub layers: u32, // Kupferlagen als Bits, 0 = oben
    pub shapes: Vec<Shape>,
    pub drilled: bool,
    pub gap: f64, // eigener Mindestabstand, z. B. um Befestigungslöcher
}

#[derive(Clone, Debug)]
pub struct Net {
    pub width: f64,
    pub narrow: f64,  // erlaubt dicht an den eigenen Pads
    pub plane: bool,  // liegt auf einer eigenen Lage: Pads brauchen nur eine Durchkontaktierung dorthin
    pub route: bool,
    pub order: i32,   // kleinere zuerst
}

pub struct Board {
    pub w: f64,
    pub h: f64,
    pub layers: Vec<u32>, // Signallagen
    pub cost: Vec<u32>,   // Aufpreis je Signallage in Prozent
    pub pads: Vec<Pad>,
    pub nets: Vec<Net>,
    pub clearance: f64,
    pub edge: f64,
    pub via: f64,
    pub limit: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    pub net: usize,
    pub layer: u32,
    pub a: (f64, f64),
    pub b: (f64, f64),
    pub w: f64,
}

#[derive(Default, Debug)]
pub struct Result {
    pub tracks: Vec<Track>,
    pub vias: Vec<(usize, f64, f64)>,
    pub open: Vec<(usize, usize)>, // Netz und Pad ohne Verbindung
}

const DIRS: [(i32, i32, u32); 8] = [(1, 0, 10), (1, 1, 14), (0, 1, 10), (-1, 1, 14), (-1, 0, 10), (-1, -1, 14), (0, -1, 10), (1, -1, 14)];
const VIA: u32 = 250;
const SAFE: f64 = 0.01; // Reserve für schräge Schritte zwischen zwei Rasterpunkten

#[derive(Default, Clone)]
struct Done {
    tracks: Vec<Track>,
    vias: Vec<(f64, f64)>,
    cells: Vec<(u32, u32)>, // Lage (Index) und Rasterpunkt
    open: Vec<usize>,
}

struct Maps {
    wide: Vec<u8>, // Bit 0: gesperrt, Bit 1: fremde Leiterbahn
    thin: Vec<u8>,
    via: Vec<u8>, // nur eine Ebene
}

struct Router<'a> {
    b: &'a Board,
    w: usize,
    h: usize,
    hist: Vec<u16>,
    done: Vec<Done>,
}

// Bleibt etwas offen, beginnt ein neuer Versuch mit den offenen Netzen; der beste zählt
pub fn route(b: &Board, step: &mut dyn FnMut(usize, usize) -> bool) -> Result {
    let start = Instant::now();
    let mut first: Vec<i32> = vec![0; b.nets.len()];
    let mut best: Option<Result> = None;
    for k in 1..=6 {
        let r = attempt(b, &first, step);
        r.open.iter().for_each(|(n, _)| first[*n] = k);
        if best.as_ref().is_none_or(|x| r.open.len() < x.open.len()) {
            best = Some(r);
        }
        if best.as_ref().is_some_and(|x| x.open.is_empty()) || start.elapsed() * (k as u32 + 1) / k as u32 > b.limit || !step(0, 1) {
            break;
        }
    }
    best.unwrap_or_default()
}

fn attempt(b: &Board, first: &[i32], step: &mut dyn FnMut(usize, usize) -> bool) -> Result {
    let (w, h) = ((b.w / STEP) as usize + 1, (b.h / STEP) as usize + 1);
    let mut r = Router { b, w, h, hist: vec![0; w * h * b.layers.len()], done: vec![Done::default(); b.nets.len()] };
    let start = Instant::now();
    let pins = |n: usize| b.pads.iter().filter(move |p| p.net == Some(n));
    let span = |n: usize| {
        let c = pins(n).flat_map(|p| p.shapes.iter().map(|s| s.bounds())).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
        ((c[2] - c[0] + c[3] - c[1]) * 10.0) as i64
    };
    let mut todo: Vec<usize> = (0..b.nets.len()).filter(|n| b.nets[*n].route && pins(*n).count() > if b.nets[*n].plane { 0 } else { 1 }).collect();
    todo.sort_by_key(|n| (-first[*n], b.nets[*n].order, span(*n)));
    let total = todo.len();
    let mut count = vec![0usize; b.nets.len()];
    let mut q: VecDeque<usize> = todo.iter().copied().collect();
    while let Some(n) = q.pop_front() {
        if !step(total - q.len().min(total), total) {
            break;
        }
        count[n] += 1;
        // zu oft verdrängt oder Zeit um: nur noch freien Platz nehmen
        let soft = count[n] <= 16 && start.elapsed() < b.limit;
        let (d, hit) = r.net(n, soft);
        r.done[n] = d;
        for m in hit {
            r.done[m] = Done::default();
            if !q.contains(&m) {
                q.push_back(m);
            }
        }
    }
    // zweiter Durchgang auf freiem Platz: kürzt Umwege und schließt Reste
    for n in &todo {
        if start.elapsed() > b.limit * 2 {
            break;
        }
        let old = std::mem::take(&mut r.done[*n]);
        let (new, _) = r.net(*n, false);
        let len = |d: &Done| d.tracks.iter().map(|t| (t.a.0 - t.b.0).hypot(t.a.1 - t.b.1)).sum::<f64>() + d.vias.len() as f64 * 2.5;
        r.done[*n] = if (new.open.len(), len(&new)) < (old.open.len(), len(&old)) || old.tracks.is_empty() && old.vias.is_empty() { new } else { old };
    }
    let mut out = Result::default();
    for (n, d) in r.done.into_iter().enumerate() {
        out.tracks.extend(d.tracks);
        out.vias.extend(d.vias.into_iter().map(|v| (n, v.0, v.1)));
        out.open.extend(d.open.into_iter().map(|p| (n, p)));
    }
    out
}

impl Router<'_> {
    fn at(&self, i: usize) -> (f64, f64) {
        ((i % self.w) as f64 * STEP, (i / self.w) as f64 * STEP)
    }

    // Rasterpunkte, die näher als r an der Form liegen
    fn near(&self, bb: [f64; 4], r: f64, dist: &dyn Fn((f64, f64)) -> f64, f: &mut dyn FnMut(usize)) {
        let x0 = ((bb[0] - r) / STEP).ceil().max(0.0) as usize;
        let y0 = ((bb[1] - r) / STEP).ceil().max(0.0) as usize;
        let x1 = ((bb[2] + r) / STEP).floor().min(self.w as f64 - 1.0);
        let y1 = ((bb[3] + r) / STEP).floor().min(self.h as f64 - 1.0);
        if x1 < 0.0 || y1 < 0.0 {
            return;
        }
        for y in y0..=y1 as usize {
            for x in x0..=x1 as usize {
                if dist((x as f64 * STEP, y as f64 * STEP)) < r {
                    f(y * self.w + x);
                }
            }
        }
    }

    fn maps(&self, n: usize) -> Maps {
        let (b, size, l) = (self.b, self.w * self.h, self.b.layers.len());
        let net = &b.nets[n];
        let (hw, ht, hv) = (net.width / 2.0, net.narrow / 2.0, b.via / 2.0);
        let mut m = Maps { wide: vec![0; size * l], thin: vec![0; size * l], via: vec![0; size] };
        // Platinenrand
        for i in 0..size {
            let (x, y) = self.at(i);
            let d = x.min(y).min(b.w - x).min(b.h - y);
            for k in 0..l {
                m.wide[k * size + i] = (d < b.edge + hw) as u8;
                m.thin[k * size + i] = (d < b.edge + ht) as u8;
            }
            m.via[i] = (d < b.edge + hv) as u8;
        }
        for p in &b.pads {
            let own = p.net == Some(n);
            let c = b.clearance.max(p.gap) + SAFE;
            for s in &p.shapes {
                let (bb, d) = (s.bounds(), |q: (f64, f64)| s.dist(q));
                // keine Durchkontaktierung in einem Pad, auch nicht im eigenen
                self.near(bb, if own { hv } else { hv + c }, &d, &mut |i| m.via[i] |= 1);
                if own {
                    continue;
                }
                for k in (0..l).filter(|k| p.layers >> b.layers[*k] & 1 == 1) {
                    self.near(bb, hw + c, &d, &mut |i| m.wide[k * size + i] |= 1);
                    self.near(bb, ht + c, &d, &mut |i| m.thin[k * size + i] |= 1);
                }
            }
        }
        let c = b.clearance + SAFE;
        for (_, d) in self.done.iter().enumerate().filter(|(k, _)| *k != n) {
            for t in &d.tracks {
                let k = b.layers.iter().position(|x| *x == t.layer).unwrap();
                let bb = [t.a.0.min(t.b.0), t.a.1.min(t.b.1), t.a.0.max(t.b.0), t.a.1.max(t.b.1)];
                let (f, r) = (|q: (f64, f64)| seg_dist(q, t.a, t.b), t.w / 2.0 + c);
                self.near(bb, r + hw, &f, &mut |i| m.wide[k * size + i] |= 2);
                self.near(bb, r + ht, &f, &mut |i| m.thin[k * size + i] |= 2);
                self.near(bb, r + hv, &f, &mut |i| m.via[i] |= 2);
            }
            for v in &d.vias {
                let (f, r, bb) = (|q: (f64, f64)| (q.0 - v.0).hypot(q.1 - v.1), b.via / 2.0 + c, [v.0, v.1, v.0, v.1]);
                for k in 0..l {
                    self.near(bb, r + hw, &f, &mut |i| m.wide[k * size + i] |= 2);
                    self.near(bb, r + ht, &f, &mut |i| m.thin[k * size + i] |= 2);
                }
                self.near(bb, r + hv, &f, &mut |i| m.via[i] |= 2);
            }
        }
        m
    }

    // ein Netz verlegen; gibt auch die verdrängten Netze zurück
    fn net(&mut self, n: usize, soft: bool) -> (Done, HashSet<usize>) {
        let (b, size, l) = (self.b, self.w * self.h, self.b.layers.len());
        let net = b.nets[n].clone();
        let mut m = self.maps(n);
        let mut out = Done::default();
        // Rasterpunkte in den eigenen Pads und der Bereich, in dem die Bahn schmaler werden darf
        let mut pad_of = vec![u16::MAX; size * l];
        let mut close = vec![false; if net.narrow < net.width { size } else { 0 }];
        let mut pads: Vec<usize> = b.pads.iter().enumerate().filter(|(_, p)| p.net == Some(n)).map(|(i, _)| i).collect();
        let mut cells: Vec<Vec<(usize, usize)>> = vec![Vec::new(); pads.len()];
        for (j, i) in pads.iter().enumerate() {
            let p = &b.pads[*i];
            for s in &p.shapes {
                let d = |q: (f64, f64)| s.dist(q);
                let mut inner = Vec::new();
                // ein Stück innerhalb, damit das Bahnende sicher auf dem Kupfer liegt
                for inset in [-0.06, 0.0] {
                    self.near(s.bounds(), inset, &d, &mut |c| inner.push(c));
                    if !inner.is_empty() {
                        break;
                    }
                }
                for k in (0..l).filter(|k| p.layers >> b.layers[*k] & 1 == 1) {
                    for c in &inner {
                        pad_of[k * size + c] = j as u16;
                        cells[j].push((k, *c));
                    }
                }
                if !close.is_empty() {
                    self.near(s.bounds(), (net.width * 1.2).clamp(0.6, 2.5), &d, &mut |c| close[c] = true);
                }
            }
        }
        // gebohrte Pads eines Netzes mit eigener Lage sind schon verbunden
        let mut joined: Vec<bool> = pads.iter().map(|i| net.plane && b.pads[*i].drilled).collect();
        let mut tree: Vec<(usize, usize)> = Vec::new();
        let mut in_tree = vec![false; size * l];
        let add = |tree: &mut Vec<(usize, usize)>, seen: &mut Vec<bool>, c: (usize, usize)| {
            if !seen[c.0 * size + c.1] {
                seen[c.0 * size + c.1] = true;
                tree.push(c);
            }
        };
        if !net.plane {
            joined[0] = true;
            cells[0].iter().for_each(|c| add(&mut tree, &mut in_tree, *c));
        } else {
            (0..pads.len()).filter(|j| joined[*j]).collect::<Vec<_>>().into_iter().for_each(|j| cells[j].iter().for_each(|c| add(&mut tree, &mut in_tree, *c)));
        }
        let mut g = vec![u32::MAX; size * l];
        let mut from = vec![u8::MAX; size * l];
        let mut failed = vec![false; pads.len()];
        while let Some(first) = (0..pads.len()).find(|j| !joined[*j] && !failed[*j]) {
            g.fill(u32::MAX);
            from.fill(u8::MAX);
            let mut q = BinaryHeap::new();
            // bei einer eigenen Lage startet jedes Pad für sich, sonst wächst das Netz vom verbundenen Teil aus
            let starts: &Vec<(usize, usize)> = if net.plane { &cells[first] } else { &tree };
            let goal_box = (0..pads.len()).filter(|j| !joined[*j] && !failed[*j]).flat_map(|j| b.pads[pads[j]].shapes.iter().map(|s| s.bounds())).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
            let bx = goal_box.map(|v| (v / STEP) as i32);
            let w = self.w;
            let est = |c: usize| -> u32 {
                if net.plane {
                    return 0;
                }
                let (x, y) = ((c % w) as i32, (c / w) as i32);
                let (dx, dy) = ((bx[0] - x).max(x - bx[2]).max(0), (bx[1] - y).max(y - bx[3]).max(0));
                (dx.max(dy) * 10 + dx.min(dy) * 4) as u32
            };
            // Mitten der Pads bevorzugen
            for (k, c) in starts {
                let i = k * size + c;
                let j = pad_of[i];
                let p = self.at(*c);
                let extra = if j != u16::MAX { let pad = &b.pads[pads[j as usize]]; let bb = pad.shapes[0].bounds(); ((p.0 - (bb[0] + bb[2]) / 2.0).hypot(p.1 - (bb[1] + bb[3]) / 2.0) / STEP * 3.0) as u32 } else { 0 };
                if m.thin[i] & 1 == 1 && (m.wide[i] & 1 == 1) {
                    continue;
                }
                g[i] = extra;
                q.push(std::cmp::Reverse((extra + est(*c), extra, i as u32)));
            }
            let price = |flag: u8, h: u16| if flag & 2 == 2 { 60 + 40 * h as u32 } else { 0 };
            let mut end = None;
            let mut alt = None; // Durchkontaktierung, die ein anderes Netz verdrängt
            while let Some(std::cmp::Reverse((_, c, i))) = q.pop() {
                let i = i as usize;
                if g[i] < c {
                    continue;
                }
                let (k, cell) = (i / size, i % size);
                let j = pad_of[i];
                let hit_pad = j != u16::MAX && !joined[j as usize] && !(net.plane && j as usize == first);
                let hit_tree = net.plane && c > 0 && in_tree[i];
                if !net.plane && hit_pad || hit_tree {
                    end = Some((i, false));
                    break;
                }
                let via_ok = m.via[cell] & 1 == 0 && (soft || m.via[cell] == 0);
                if net.plane && via_ok && from[i] != u8::MAX {
                    if m.via[cell] == 0 {
                        end = Some((i, true));
                        break;
                    }
                    alt = alt.or(Some((i, true)));
                }
                let (x, y) = ((cell % w) as i32, (cell / w) as i32);
                let back = from[i];
                for (di, (dx, dy, len)) in DIRS.iter().enumerate() {
                    // höchstens 45° abbiegen
                    let turn = if back < 8 { let t = (di as i32 - back as i32).rem_euclid(8); t.min(8 - t) } else { 0 };
                    if turn > 1 {
                        continue;
                    }
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= self.h as i32 {
                        continue;
                    }
                    let nc = ny as usize * w + nx as usize;
                    let ni = k * size + nc;
                    let (wide, thin) = (m.wide[ni], m.thin[ni]);
                    let (flag, extra) = if wide & 1 == 0 && (soft || wide == 0) { (wide, 0) } else if !close.is_empty() && close[nc] && thin & 1 == 0 && (soft || thin == 0) { (thin, 6) } else { continue };
                    let nc2 = c + (len * (100 + b.cost[k])) / 100 + extra + turn as u32 * 8 + price(flag, self.hist[ni]);
                    if nc2 < g[ni] {
                        g[ni] = nc2;
                        from[ni] = di as u8;
                        q.push(std::cmp::Reverse((nc2 + est(nc), nc2, ni as u32)));
                    }
                }
                if via_ok && l > 1 && (back < 8 || in_tree[i] && !net.plane) {
                    for k2 in (0..l).filter(|k2| *k2 != k) {
                        let ni = k2 * size + cell;
                        let free = |v: u8| v & 1 == 0 && (soft || v == 0);
                        if !free(m.wide[ni]) && !(!close.is_empty() && close[cell] && free(m.thin[ni])) {
                            continue;
                        }
                        let nc2 = c + VIA + price(m.via[cell], self.hist[ni]);
                        if nc2 < g[ni] {
                            g[ni] = nc2;
                            from[ni] = 8 + k as u8;
                            q.push(std::cmp::Reverse((nc2 + est(cell), nc2, ni as u32)));
                        }
                    }
                }
            }
            let Some((mut i, via)) = end.or(alt) else {
                // vom verbundenen Teil aus ist nichts mehr erreichbar
                for j in 0..pads.len() {
                    if !joined[j] && (!net.plane || j == first) {
                        failed[j] = true;
                    }
                }
                continue;
            };
            let seen = out.vias.len();
            if via {
                out.vias.push(self.at(i % size));
                for k in 0..l {
                    add(&mut tree, &mut in_tree, (k, i % size));
                }
            }
            let hit = pad_of[i];
            let mut path = vec![i];
            while from[i] != u8::MAX {
                let d = from[i];
                i = if d >= 8 { (d as usize - 8) * size + i % size } else { let (dx, dy, _) = DIRS[d as usize]; (i as i64 - dx as i64 - dy as i64 * w as i64) as usize };
                path.push(i);
            }
            path.reverse();
            if net.plane {
                joined[first] = true;
            } else {
                joined[hit as usize] = true;
            }
            for i in &path {
                add(&mut tree, &mut in_tree, (i / size, i % size));
                out.cells.push(((i / size) as u32, (i % size) as u32));
                let j = pad_of[*i];
                if j != u16::MAX {
                    joined[j as usize] = true;
                }
            }
            for j in 0..pads.len() {
                // Pads, die übereinander liegen, gehören zusammen
                joined[j] |= cells[j].iter().any(|c| in_tree[c.0 * size + c.1]);
                if joined[j] {
                    cells[j].iter().for_each(|c| add(&mut tree, &mut in_tree, *c));
                }
            }
            // Strecken gleicher Richtung, Lage und Breite zusammenfassen
            let thin = |i: usize| m.wide[i] & 1 == 1 || (!soft && m.wide[i] != 0);
            let mut s = 0;
            while s + 1 < path.len() {
                let (a, z) = (path[s], path[s + 1]);
                if a / size != z / size {
                    out.vias.push(self.at(a % size));
                    s += 1;
                    continue;
                }
                let d = z as i64 - a as i64;
                let narrow = thin(a) || thin(z);
                let mut e = s + 1;
                while e + 1 < path.len() && path[e + 1] as i64 - path[e] as i64 == d && path[e + 1] / size == a / size && (thin(path[e]) || thin(path[e + 1])) == narrow {
                    e += 1;
                }
                out.tracks.push(Track { net: n, layer: b.layers[a / size], a: self.at(a % size), b: self.at(path[e] % size), w: if narrow { net.narrow } else { net.width } });
                s = e;
            }
            // auch eigene Bohrungen brauchen Abstand voneinander
            for v in &out.vias[seen..] {
                self.near([v.0, v.1, v.0, v.1], b.via + 0.05, &|q| (q.0 - v.0).hypot(q.1 - v.1), &mut |c| m.via[c] |= 1);
            }
        }
        out.open = (0..pads.len()).filter(|j| !joined[*j]).map(|j| pads[j]).collect();
        pads.clear();
        let mut hit = HashSet::new();
        if soft {
            hit = self.conflicts(n, &out);
            if !hit.is_empty() {
                for (k, c) in &out.cells {
                    let i = *k as usize * size + *c as usize;
                    if m.wide[i] & 2 == 2 {
                        self.hist[i] = (self.hist[i] + 1).min(200);
                    }
                }
            }
        }
        (out, hit)
    }

    fn conflicts(&self, n: usize, d: &Done) -> HashSet<usize> {
        let b = self.b;
        let c = b.clearance;
        let pts = |t: &Track| { let k = ((t.a.0 - t.b.0).hypot(t.a.1 - t.b.1) / STEP).ceil().max(1.0) as usize; (0..=k).map(|i| { let f = i as f64 / k as f64; (t.a.0 + (t.b.0 - t.a.0) * f, t.a.1 + (t.b.1 - t.a.1) * f) }).collect::<Vec<_>>() };
        let mine: Vec<(Vec<(f64, f64)>, &Track)> = d.tracks.iter().map(|t| (pts(t), t)).collect();
        let apart = |a: &Track, b: &Track, r: f64| a.a.0.max(a.b.0) + r < b.a.0.min(b.b.0) || b.a.0.max(b.b.0) + r < a.a.0.min(a.b.0) || a.a.1.max(a.b.1) + r < b.a.1.min(b.b.1) || b.a.1.max(b.b.1) + r < a.a.1.min(a.b.1);
        self.done.iter().enumerate().filter(|(k, _)| *k != n).filter(|(_, o)| {
            o.tracks.iter().any(|t| {
                mine.iter().any(|(p, m)| { let r = (t.w + m.w) / 2.0 + c; m.layer == t.layer && !apart(m, t, r) && p.iter().any(|q| seg_dist(*q, t.a, t.b) < r) })
                    || d.vias.iter().any(|v| seg_dist(*v, t.a, t.b) < t.w / 2.0 + b.via / 2.0 + c)
            }) || o.vias.iter().any(|v| {
                d.tracks.iter().any(|t| seg_dist(*v, t.a, t.b) < t.w / 2.0 + b.via / 2.0 + c) || d.vias.iter().any(|u| (u.0 - v.0).hypot(u.1 - v.1) < b.via + c)
            })
        }).map(|(k, _)| k).collect()
    }
}
