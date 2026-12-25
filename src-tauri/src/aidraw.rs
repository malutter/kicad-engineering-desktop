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
    pub positions: Vec<Position>, // Referenz und Wert über dem Rechteck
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

// mcu: Pinlänge 3,81 mm wie bei den Microcontrollern der Library, sonst 2,54 mm; text: Schriftgröße von Referenz und Wert
pub fn symbol(list: &[PinSpec], mcu: bool, text: f64) -> Result<Drawn, String> {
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
    let (left, right, top, bottom) = (side("left"), side("right"), side("top"), side("bottom"));
    let placed: usize = [&left, &right, &top, &bottom].iter().flat_map(|v| v.iter()).map(|s| s.pins.len()).sum();
    if placed != list.len() {
        return Err("graphics.pins: side muss left, right, top oder bottom sein.".into());
    }
    let len = if mcu { 3.81 } else { 2.54 };
    let slots = |v: &[Slot]| v.last().map(|x| x.at + 1).unwrap_or(0);
    let wide = |v: &[Slot]| v.iter().map(|x| x.pins[0].name.replace("~{", "").replace('}', "").chars().count()).max().unwrap_or(0) as f64 * 1.27 + 1.0;
    // Pinnamen oben und unten stehen senkrecht zwischen den Namen links und rechts
    let cols = slots(&top).max(slots(&bottom));
    let middle = if cols > 0 { (cols + 1) as f64 * PITCH } else { PITCH };
    let half_w = up((2.0 * wide(&left).max(wide(&right)) + middle) / 2.0, GRID).max(5.08);
    let rows = slots(&left).max(slots(&right));
    let vertical = if top.is_empty() { 0.0 } else { wide(&top) } + if bottom.is_empty() { 0.0 } else { wide(&bottom) };
    let half_h = up(((rows + 1) as f64 * PITCH).max(vertical + PITCH) / 2.0, PITCH);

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
    // erste Reihe so, dass die Pins mittig und auf dem Raster liegen
    let first = |n: usize| ((n.max(1) - 1) as f64 * PITCH / 2.0 / GRID).round() * GRID;
    for s in &left {
        put(s, -half_w - len, first(rows) - s.at as f64 * PITCH, 0);
    }
    for s in &right {
        put(s, half_w + len, first(rows) - s.at as f64 * PITCH, 180);
    }
    for s in &top {
        put(s, s.at as f64 * PITCH - first(slots(&top)), half_h + len, 270);
    }
    for s in &bottom {
        put(s, s.at as f64 * PITCH - first(slots(&bottom)), -half_h - len, 90);
    }
    let graphics = format!("(rectangle\n\t\t\t\t(start {} {})\n\t\t\t\t(end {} {})\n\t\t\t\t(stroke\n\t\t\t\t\t(width 0.254)\n\t\t\t\t\t(type default)\n\t\t\t\t)\n\t\t\t\t(fill\n\t\t\t\t\t(type background)\n\t\t\t\t)\n\t\t\t)", num(-half_w), num(half_h), num(half_w), num(-half_h));
    let line = up(text * 1.5, 0.254);
    let base = half_h + if top.is_empty() { 0.0 } else { len } + line;
    let positions = vec![Position { field: "Value".into(), x: 0.0, y: base, rotation: 0.0 }, Position { field: "Reference".into(), x: 0.0, y: base + line, rotation: 0.0 }];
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
