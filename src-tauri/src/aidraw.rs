// Bauteil mit KI anlegen, Teil 6: Zeichnen ohne KI. Aus einer Pinliste entsteht ein IC-Symbol (Rechteck und Pins),
// aus dem SVG von kicad-cli ein PNG, das die KI bei selbst gezeichneten Teilen zur Kontrolle ansieht.
use crate::aipart::Position;
use serde::Deserialize;

const GRID: f64 = 1.27;
const PITCH: f64 = 2.54;
const TYPES: [&str; 11] = ["power_in", "power_out", "input", "output", "bidirectional", "open_collector", "open_emitter", "passive", "tri_state", "no_connect", "unspecified"];

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct PinSpec {
    pub number: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub side: String, // left | right | top | bottom
    pub gap: bool,    // vor diesem Pin einen Platz frei lassen (neue Gruppe)
}

pub struct Drawn {
    pub graphics: String,
    pub pins: String,
    pub positions: Vec<Position>, // Referenz und Wert im Rahmen
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn up(v: f64, step: f64) -> f64 {
    (v / step - 1e-6).ceil() * step
}

fn num(v: f64) -> String {
    let t = format!("{:.4}", if v.abs() < 1e-6 { 0.0 } else { v });
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

// Platz eines Pins auf seiner Seite und die Pins, die verdeckt auf ihm liegen
struct Slot<'a> {
    at: usize,
    pins: Vec<&'a PinSpec>,
}

pub const TEXT: f64 = 1.778; // Schrift von Referenz und Wert im Rahmen, größer als die Pinnamen
const PIN_TEXT: f64 = 1.27;
const LINE: f64 = 2.54; // Abstand der Zeilen von Referenz und Wert
const AIR: f64 = 1.27; // Luft um Referenz und Wert und zwischen den Pinnamen

// Breite eines Textes in mm, eher zu groß als zu klein
fn width(t: &str, size: f64) -> f64 {
    let t = t.replace("~{", "").replace('}', "");
    t.trim().chars().map(|c| if "Iil.,:;'|()[]".contains(c) { 0.6 } else if "MWmw+-@%".contains(c) { 1.2 } else { 1.0 }).sum::<f64>() * size
}

// Reset-Eingänge gehören nach links, das Exposed Pad nach unten, auch wenn die KI sie anders setzt
fn fixed_side(p: &PinSpec) -> Option<&'static str> {
    let name = p.name.to_uppercase().replace("~{", "").replace('}', "");
    let words: Vec<&str> = name.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    let is = |list: &[&str]| words.iter().any(|w| list.contains(w));
    if is(&["EP", "EPAD", "EXPOSED", "THERMAL", "PAD"]) && !is(&["OUT", "IN"]) {
        return Some("bottom");
    }
    (is(&["RESET", "NRST", "NRESET", "RESETN", "RESETB", "RST", "RSTN", "RSTB", "MCLR"]) && !matches!(p.kind.as_str(), "output" | "open_collector" | "open_emitter" | "power_out")).then_some("left")
}

#[derive(Clone, Copy)]
struct Area {
    x: (f64, f64),
    y: (f64, f64),
}

impl Area {
    fn hits(&self, o: &Area, air: f64) -> bool {
        self.x.0 < o.x.1 + air - 1e-6 && o.x.0 < self.x.1 + air - 1e-6 && self.y.0 < o.y.1 + 1e-6 && o.y.0 < self.y.1 + 1e-6
    }
}

struct Layout {
    half: (f64, f64),
    first: f64,        // Höhe der ersten Reihe links und rechts
    cols: (f64, f64),  // erster Pin oben und unten
    text: (f64, f64),  // Mitte von Referenz und Wert
}

// Kleinster Rahmen, in dem sich Pinnamen, Referenz und Wert nicht berühren. text: Breite von Referenz und Wert
fn layout(sides: &[Vec<Slot>; 4], text: f64) -> Layout {
    let [left, right, top, bottom] = sides;
    let slots = |v: &[Slot]| v.last().map(|x| x.at + 1).unwrap_or(0);
    let name = |s: &Slot| width(&s.pins[0].name, PIN_TEXT);
    let rows = slots(left).max(slots(right));
    let span = slots(top).max(slots(bottom)) as f64;
    let inset = 0.508; // Abstand der Pinnamen vom Rand
    let half_text = PIN_TEXT * 0.6;
    let tall = LINE + TEXT;
    let fit = |hw: f64, hh: f64, first: f64| -> Option<Layout> {
        let mut names: Vec<Area> = Vec::new();
        for (v, l) in [(left, true), (right, false)] {
            for s in v.iter().filter(|s| name(s) > 0.0) {
                let y = first - s.at as f64 * PITCH;
                let x = if l { (-hw, -hw + inset + name(s)) } else { (hw - inset - name(s), hw) };
                names.push(Area { x, y: (y - half_text, y + half_text) });
            }
        }
        if names.iter().enumerate().any(|(i, a)| names[..i].iter().any(|b| a.hits(b, AIR))) {
            return None;
        }
        // Pins oben und unten so nah wie möglich an der Mitte
        let mut cols = [0.0, 0.0];
        for (k, v) in [top, bottom].into_iter().enumerate() {
            if v.is_empty() {
                continue;
            }
            let start = -((slots(v) - 1) as f64 * PITCH / 2.0 / GRID).round() * GRID;
            let set = |x0: f64| -> Option<Vec<Area>> {
                let a: Vec<Area> = v
                    .iter()
                    .map(|s| {
                        let (x, l) = (x0 + s.at as f64 * PITCH, inset + name(s));
                        Area { x: (x - half_text, x + half_text), y: if k == 0 { (hh - l, hh) } else { (-hh, -hh + l) } }
                    })
                    .collect();
                let ok = a.iter().all(|a| a.x.0 > -hw + 0.4 && a.x.1 < hw - 0.4 && !names.iter().any(|n| a.hits(n, 0.5)));
                ok.then_some(a)
            };
            let (x0, a) = (0..=(hw / GRID) as i32).flat_map(|d| [d, -d]).map(|d| start + d as f64 * GRID).find_map(|x| set(x).map(|a| (x, a)))?;
            cols[k] = x0;
            names.extend(a);
        }
        // Referenz und Wert nahe der Mitte
        let steps = (4.0 * hh / GRID) as i32;
        let mut ys: Vec<f64> = (0..=steps).map(|i| hh - i as f64 * GRID / 2.0).filter(|y| y.abs() + tall / 2.0 + AIR / 2.0 <= hh).collect();
        ys.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
        ys.into_iter().find_map(|y| {
            let band = (y - tall / 2.0 - AIR, y + tall / 2.0 + AIR);
            let (mut lo, mut hi) = (-hw, hw);
            for a in names.iter().filter(|a| a.y.0 < band.1 && band.0 < a.y.1) {
                // links außen, rechts außen oder mitten im Weg
                if a.x.0 <= -hw {
                    lo = lo.max(a.x.1);
                } else if a.x.1 >= hw {
                    hi = hi.min(a.x.0);
                } else if (a.x.0 + a.x.1) / 2.0 < (lo + hi) / 2.0 {
                    lo = lo.max(a.x.1);
                } else {
                    hi = hi.min(a.x.0);
                }
            }
            (hi - lo >= text + 2.0 * AIR).then(|| {
                // in die Mitte des Rahmens, wenn dort Platz ist, sonst in die Mitte der Lücke
                let room = text / 2.0 + AIR;
                let x = if lo + room <= 0.0 && 0.0 <= hi - room { 0.0 } else { (lo + hi) / 2.0 };
                Layout { half: (hw, hh), first, cols: (cols[0], cols[1]), text: ((x * 1000.0).round() / 1000.0, y) }
            })
        })
    };
    let mut best: Option<(f64, Layout)> = None;
    let least = (span * PITCH / 2.0).max(5.08);
    let longest = sides.iter().flatten().map(name).fold(0.0, f64::max);
    let most = least + 2.0 * longest + text + 10.0;
    // mehr Höhe als für die Reihen nötig schafft Platz für Texte über oder unter den Pins
    let more = ((2.0 * longest + tall + 4.0 * PITCH) / PITCH) as usize + 1;
    for rows_all in rows.max(2)..=rows.max(2) + more {
        let hh = rows_all as f64 * GRID;
        // Reihen oben, in der Mitte oder unten
        let spare = rows_all - rows;
        for above in [0, spare / 2, spare] {
            let first = hh - GRID - above as f64 * PITCH;
            let mut hw = up(least, GRID);
            while hw <= most {
                // etwas Zuschlag für lange, schmale Rahmen
                let cost = 4.0 * hw * hh + 4.0 * (hw + hh);
                if best.as_ref().is_some_and(|b| cost >= b.0 - 1e-6) {
                    break;
                }
                if let Some(l) = fit(hw, hh, first) {
                    best = Some((cost, l));
                    break;
                }
                hw += GRID;
            }
        }
    }
    best.map(|b| b.1).unwrap_or_else(|| {
        let hh = (rows + more) as f64 * GRID;
        Layout { half: (up(most, GRID), hh), first: hh - GRID, cols: (0.0, 0.0), text: (0.0, 0.0) }
    })
}

// mcu: Pinlänge 3,81 mm wie bei den Microcontrollern der Library, sonst 2,54 mm; reference, value: Texte im Rahmen
pub fn symbol(list: &[PinSpec], mcu: bool, reference: &str, value: &str) -> Result<Drawn, String> {
    if list.is_empty() {
        return Err("graphics.pins ist leer.".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    for p in list {
        if p.number.trim().is_empty() || p.number.contains(char::is_whitespace) {
            return Err(format!("graphics.pins: Der Pin „{}“ hat keine gültige Nummer.", p.name));
        }
        if !seen.insert(p.number.trim()) {
            return Err(format!("graphics.pins: Die Pinnummer {} kommt doppelt vor.", p.number));
        }
        if !TYPES.contains(&p.kind.as_str()) {
            return Err(format!("graphics.pins: Pin {}: Der Typ „{}“ ist unbekannt ({}).", p.number, p.kind, TYPES.join(", ")));
        }
    }
    // feste Seiten durchsetzen: Das Exposed Pad kommt ans Ende, ein Reset hinter die erste Gruppe links
    let mut list: Vec<PinSpec> = list.to_vec();
    let mut moved = Vec::new();
    for p in &mut list {
        if ["left", "right", "top", "bottom"].contains(&p.side.as_str()) {
            if let Some(s) = fixed_side(p).filter(|s| *s != p.side) {
                p.side = s.into();
                p.gap = s == "left";
                moved.push(p.number.clone());
            }
        }
    }
    let (mut list, late): (Vec<PinSpec>, Vec<PinSpec>) = list.into_iter().partition(|p| !moved.contains(&p.number));
    for p in late {
        let first = list.iter().position(|x| x.side == "left").unwrap_or(0);
        let at = list.iter().skip(first + 1).position(|x| x.side == "left" && x.gap).map(|i| i + first + 1);
        match at.filter(|_| p.side == "left") {
            Some(i) => list.insert(i, p),
            None => list.push(p),
        }
    }
    // gleichnamige Versorgungspins einer Seite liegen verdeckt auf dem ersten
    let side = |s: &str| -> Vec<Slot> {
        let mut v: Vec<Slot> = Vec::new();
        for p in list.iter().filter(|p| p.side == s) {
            let same = p.kind == "power_in" && !p.name.trim().is_empty();
            if let Some(x) = v.iter_mut().find(|x| same && x.pins[0].name == p.name && x.pins[0].kind == p.kind) {
                x.pins.push(p);
                continue;
            }
            let at = v.last().map(|x| x.at + if p.gap { 2 } else { 1 }).unwrap_or(0);
            v.push(Slot { at, pins: vec![p] });
        }
        v
    };
    let sides = [side("left"), side("right"), side("top"), side("bottom")];
    let placed: usize = sides.iter().flatten().map(|s| s.pins.len()).sum();
    if placed != list.len() {
        return Err("graphics.pins: side muss left, right, top oder bottom sein.".into());
    }
    let len = if mcu { 3.81 } else { 2.54 };
    // die Nummer hinter der Referenz vergibt KiCad erst im Schaltplan
    let l = layout(&sides, width(&format!("{}000", reference.trim()), TEXT).max(width(value, TEXT)));
    let (half_w, half_h) = l.half;

    let mut pins = String::new();
    let mut put = |s: &Slot, x: f64, y: f64, rot: u16| {
        for (i, p) in s.pins.iter().enumerate() {
            let hidden = if i > 0 { "\n\t\t\t\t(hide yes)" } else { "" };
            let name = if p.name.trim().is_empty() { "~" } else { p.name.trim() };
            pins.push_str(&format!(
                "(pin {} line\n\t\t\t\t(at {} {} {})\n\t\t\t\t(length {}){}\n\t\t\t\t(name \"{}\"\n\t\t\t\t\t(effects\n\t\t\t\t\t\t(font\n\t\t\t\t\t\t\t(size 1.27 1.27)\n\t\t\t\t\t\t)\n\t\t\t\t\t)\n\t\t\t\t)\n\t\t\t\t(number \"{}\"\n\t\t\t\t\t(effects\n\t\t\t\t\t\t(font\n\t\t\t\t\t\t\t(size 1.016 1.016)\n\t\t\t\t\t\t)\n\t\t\t\t\t)\n\t\t\t\t)\n\t\t\t)\n",
                if i > 0 { "passive" } else { p.kind.as_str() }, num(x), num(y), rot, num(len), hidden, esc(name), esc(p.number.trim())
            ));
        }
    };
    let [left, right, top, bottom] = &sides;
    for s in left {
        put(s, -half_w - len, l.first - s.at as f64 * PITCH, 0);
    }
    for s in right {
        put(s, half_w + len, l.first - s.at as f64 * PITCH, 180);
    }
    for s in top {
        put(s, l.cols.0 + s.at as f64 * PITCH, half_h + len, 270);
    }
    for s in bottom {
        put(s, l.cols.1 + s.at as f64 * PITCH, -half_h - len, 90);
    }
    let graphics = format!("(rectangle\n\t\t\t\t(start {} {})\n\t\t\t\t(end {} {})\n\t\t\t\t(stroke\n\t\t\t\t\t(width 0.254)\n\t\t\t\t\t(type default)\n\t\t\t\t)\n\t\t\t\t(fill\n\t\t\t\t\t(type background)\n\t\t\t\t)\n\t\t\t)", num(-half_w), num(half_h), num(half_w), num(-half_h));
    let at = |field: &str, y: f64| Position { field: field.into(), x: l.text.0, y: (y * 1000.0).round() / 1000.0, rotation: 0.0 };
    let positions = vec![at("Reference", l.text.1 + LINE / 2.0), at("Value", l.text.1 - LINE / 2.0)];
    Ok(Drawn { graphics, pins, positions })
}

// SVG auf weißem Grund als PNG, längere Seite max Pixel
pub fn png(svg: &str, max: f32) -> Option<Vec<u8>> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let s = tree.size();
    let k = max / s.width().max(s.height());
    let (w, h) = (((s.width() * k).ceil() as u32).max(1), ((s.height() * k).ceil() as u32).max(1));
    let mut map = tiny_skia::Pixmap::new(w, h)?;
    map.fill(tiny_skia::Color::WHITE);
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut map.as_mut());
    map.encode_png().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pins(list: &[(&str, &str, &str, bool)]) -> Vec<PinSpec> {
        list.iter().enumerate().map(|(i, (n, k, s, g))| PinSpec { number: (i + 1).to_string(), name: n.to_string(), kind: k.to_string(), side: s.to_string(), gap: *g }).collect()
    }

    // Schaltregler mit 21 Pins, Microcontroller mit 56 Pins, Regler mit 5 Pins
    fn samples() -> Vec<(&'static str, Vec<PinSpec>)> {
        let buck = pins(&[
            ("VIN", "power_in", "left", false), ("RUN", "input", "left", false), ("INTVCC", "power_out", "left", true), ("EXTVCC", "power_in", "left", false),
            ("PLLIN/MODE", "input", "left", true), ("PLLLPF", "passive", "left", false), ("TRACK/SS", "passive", "left", true), ("ITH", "passive", "left", false),
            ("FREQ", "passive", "left", true), ("ILIM", "passive", "left", false), ("BOOST", "passive", "right", false), ("TG", "output", "right", false),
            ("SW", "passive", "right", false), ("BG", "output", "right", false), ("SENSE+", "input", "right", true), ("SENSE-", "input", "right", false),
            ("VFB", "input", "right", true), ("PGOOD", "open_collector", "right", true), ("SGND", "power_in", "bottom", false), ("PGND", "power_in", "bottom", false), ("EP", "passive", "bottom", false),
        ]);
        let mut mcu = pins(&[("VDD", "power_in", "left", false), ("VDDA", "power_in", "left", false), ("NRST", "input", "right", false), ("GND", "power_in", "bottom", false), ("EP", "passive", "right", false)]);
        for i in 0..51 {
            let (l, side) = if i < 25 { ("PA", "left") } else { ("PB", "right") };
            mcu.push(PinSpec { number: (i + 6).to_string(), name: format!("{}{}", l, i % 25), kind: "bidirectional".into(), side: side.into(), gap: i == 0 || i == 25 });
        }
        let ldo = pins(&[("VIN", "power_in", "left", false), ("EN", "input", "left", false), ("VOUT", "power_out", "right", false), ("FB", "input", "right", false), ("GND", "power_in", "bottom", false)]);
        vec![("LTC3807EFE#TRPBF", buck), ("STM32G0B1KBU6N", mcu), ("AP2112K-3.3TRG1", ldo)]
    }

    fn drawn(name: &str, p: &[PinSpec]) -> Drawn {
        symbol(p, name.starts_with("STM"), "U", name).unwrap()
    }

    fn frame(d: &Drawn) -> (f64, f64) {
        let t = d.graphics.split("(end ").nth(1).unwrap().split(')').next().unwrap();
        let v: Vec<f64> = t.split(' ').map(|x| x.parse().unwrap()).collect();
        (v[0], -v[1])
    }

    #[test]
    fn text_fits_into_a_small_frame() {
        for (name, p) in samples() {
            let d = drawn(name, &p);
            let (w, h) = frame(&d);
            eprintln!("{} {} x {} mm, Text {:?}", name, 2.0 * w, 2.0 * h, d.positions.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>());
            for t in &d.positions {
                assert!(t.x.abs() + width(name, TEXT) / 2.0 < w && t.y.abs() + TEXT / 2.0 < h, "{}", name);
            }
            // alle Anschlusspunkte auf dem Raster
            for a in d.pins.split("(at ").skip(1) {
                for v in a.split(' ').take(2) {
                    let k = v.parse::<f64>().unwrap() / GRID;
                    assert!((k - k.round()).abs() < 1e-3, "{} {}", name, v);
                }
            }
        }
    }

    // Schreibt Symbole und, wenn kicad-cli da ist, Bilder nach %TEMP%\ked_samples; Aufruf: cargo test -- --ignored kicad_draws_samples
    #[test]
    #[ignore = "Bilder zum Ansehen, braucht KiCad"]
    fn kicad_draws_samples() {
        let lib = std::env::temp_dir().join("ked_samples");
        let _ = std::fs::remove_dir_all(&lib);
        std::fs::create_dir_all(lib.join("symbols")).unwrap();
        let mut t = crate::libedit::new_head(&lib);
        for (i, (name, p)) in samples().iter().enumerate() {
            let d = drawn(name, p);
            t.push_str(&format!("\n\t(symbol \"S{}\"\n\t\t(in_bom yes)\n\t\t(on_board yes)", i));
            for (k, q) in d.positions.iter().zip(["U", *name]) {
                t.push_str(&format!("\n\t\t(property \"{}\" \"{}\" (at {} {} 0) (effects (font (size {} {}))))", k.field, q, k.x, k.y, TEXT, TEXT));
            }
            t.push_str(&format!("\n\t\t(symbol \"S{0}_0_1\" {1})\n\t\t(symbol \"S{0}_1_1\" {2})\n\t)", i, d.graphics, d.pins));
        }
        t.push_str("\n)\n");
        std::fs::write(lib.join("symbols/Probe.kicad_sym"), t).unwrap();
        for i in 0..samples().len() {
            let svg = crate::extra::render_symbol(&lib, "Probe", &format!("S{}", i)).unwrap();
            std::fs::write(lib.join(format!("S{}.png", i)), png(&svg, 1400.0).unwrap()).unwrap();
        }
    }

    #[test]
    fn reset_left_and_pad_down() {
        let d = drawn("STM32G0B1KBU6N", &samples()[1].1);
        let rot = |n: &str| d.pins.split("(pin ").find(|x| x.contains(&format!("(name \"{}\"", n))).unwrap().split("(at ").nth(1).unwrap().split(')').next().unwrap().rsplit(' ').next().unwrap().to_string();
        assert_eq!((rot("NRST").as_str(), rot("EP").as_str()), ("0", "90"));
        let side = |n: &str, k: &str| fixed_side(&PinSpec { name: n.into(), kind: k.into(), ..Default::default() });
        assert_eq!(side("PF2-NRST", "bidirectional"), Some("left"));
        assert_eq!(side("~{RESET}", "output"), None);
        assert_eq!(side("PADOUT", "output"), None);
        assert_eq!(side("RSTSEL", "input"), None);
    }
}
