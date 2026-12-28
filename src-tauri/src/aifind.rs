// Bauteil mit KI anlegen, Teil 3: Vorarbeit ohne KI, damit eine Neuanlage weniger Token braucht.
// Das Programm ordnet das Bauteil anhand der LCSC-Kategorie ein, sucht das ähnlichste Symbol und passende
// Footprints, wählt die wichtigen Seiten des Datenblatts und kürzt Texte, bevor sie an die KI gehen.
use crate::aipart::{self, arg, children, second_arg};
use crate::airules::{self, Input};
use crate::{aimd, aisource, aitemplate};
use crate::library::{self, Part};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

// ================================================================== Einordnung
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Class {
    pub lib: &'static str, // übliche Bibliothek laut MD-Datei
    pub ic: bool,          // IC: das stärkere Modell liest das Datenblatt
    pub simple: bool,      // ungepolter Zweipoler: Vorlage kopieren genügt
    prefix: &'static str,  // Anfang der KiCad-Footprints bei Baugrößen wie 0402
}

const fn c(lib: &'static str, ic: bool, simple: bool, prefix: &'static str) -> Class {
    Class { lib, ic, simple, prefix }
}

// erster Treffer in Kategorie und Oberkategorie von LCSC gilt; ICs mit „led“, „diode“ … im Namen stehen deshalb vorn
const CLASSES: [(&[&str], Class); 17] = [
    (&["microcontroller", "mcu"], c("Microcontroller", true, false, "")),
    (&["regulator", "dc-dc", "ldo", "battery management"], c("Spannungsregler", true, false, "")),
    (
        &["driver", "controller", "sensor", "amplifier", "comparator", "interface", "transceiver", "logic", "memory", "eeprom", "converter", "reference", "supervisor", "clock generator", "real time clock", "isolator", "analog switch", "multiplexer", "power distribution", " ic ", " ics ", "integrated circuit"],
        c("Peripherie", true, false, ""),
    ),
    (&["current sense resistor", "shunt"], c("Shunt", false, true, "R_")),
    (&["resistor network", "resistor array", "potentiometer", "thermistor", "varistor", "through hole resistor"], c("Widerstand", false, false, "R_")),
    (&["resistor"], c("Widerstand", false, true, "R_")),
    (&["tantalum", "electrolytic", "polymer", "supercapacitor"], c("ELKO", false, false, "CP_")),
    (&["capacitor network", "capacitor array", "film capacitor", "trimmer", "safety capacitor", "through hole ceramic"], c("Kondensator", false, false, "C_")),
    (&["capacitor"], c("Kondensator", false, true, "C_")),
    (&["resettable"], c("Sicherung", false, true, "Fuse_")),
    (&["fuse"], c("Sicherung", false, false, "Fuse_")),
    (&["ferrite bead"], c("Ferrit", false, true, "L_")),
    (&["batter"], c("Batterie", false, false, "")),
    (&["crystal", "oscillator", "resonator"], c("Taktgeber", false, false, "")),
    (&["light emitting", " led ", " leds "], c("LED", false, false, "LED_")),
    (&["mosfet", "transistor", "igbt"], c("Transistor", false, false, "")),
    (&["diode", "tvs", "esd", "rectifier", "surge protection"], c("Diode", false, false, "D_")),
];
const LATE: [(&[&str], Class); 3] = [
    (&["switch", "button"], c("Taster", false, false, "")),
    (&["connector", "header", "socket", "terminal block"], c("Steckverbinder", false, false, "")),
    (&["inductor", "coil", "transformer", "filter", "relay", "buzzer", "hardware"], c("", false, false, "L_")),
];

fn txt(v: &Value, k: &str) -> String {
    match &v[k] {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

pub fn classify(lcsc: &Value) -> Option<Class> {
    // zuerst die genaue Kategorie, dann die Oberkategorie
    for k in ["catalogName", "parentCatalogName"] {
        let t = format!(" {} ", txt(lcsc, k).to_lowercase().replace(['(', ')', ',', '/'], " "));
        if t.trim().is_empty() {
            continue;
        }
        if let Some(x) = CLASSES.iter().chain(LATE.iter()).find(|(w, _)| w.iter().any(|w| t.contains(w))) {
            return Some(x.1);
        }
    }
    None
}

// ================================================================== Daten von LCSC, kurz
pub fn params(lcsc: &Value) -> Vec<(String, String)> {
    let one = |v: &Value, a: &str, b: &str| Some(txt(v, a)).filter(|x| !x.is_empty()).unwrap_or_else(|| txt(v, b));
    lcsc["paramVOList"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| (one(p, "paramNameEn", "paramName"), one(p, "paramValueEn", "paramValue")))
        .filter(|(n, v)| !n.is_empty() && !v.is_empty() && v != "-")
        .collect()
}

// Kenndaten als Zeilen; ohne Kenndaten None, dann geht die ganze Antwort (ohne Bilder) an die KI
pub fn lcsc_text(lcsc: &Value) -> Option<String> {
    let p = params(lcsc);
    if p.is_empty() {
        return None;
    }
    let mut out = String::new();
    for k in ["productCode", "productModel", "brandNameEn", "encapStandard", "parentCatalogName", "catalogName", "productNameEn", "productIntroEn", "productDescEn"] {
        let v = txt(lcsc, k);
        if !v.is_empty() {
            out.push_str(&format!("{}: {}\n", k, v.chars().take(600).collect::<String>()));
        }
    }
    for (n, v) in p {
        out.push_str(&format!("- {}: {}\n", n, v));
    }
    Some(out)
}

// ================================================================== Ähnlichkeit
fn words(t: &str) -> BTreeSet<String> {
    t.to_lowercase().split(|c: char| !(c.is_alphanumeric() || ".%+-/".contains(c))).map(|w| w.trim_matches(|c: char| ".-+/".contains(c)).to_string()).filter(|w| w.chars().count() >= 2).collect()
}

fn norm(t: &str) -> String {
    t.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_uppercase()
}

fn prefix_len(a: &str, b: &str) -> usize {
    a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count()
}

fn prop<'a>(p: &'a Part, k: &str) -> &'a str {
    p.props.get(k).map(String::as_str).unwrap_or("")
}

// Baugröße wie 0402, wenn die Gehäuseangabe nur daraus besteht
fn size_code(package: &str) -> Option<&str> {
    let p = package.trim();
    ((p.len() == 4 || p == "01005") && p.chars().all(|c| c.is_ascii_digit())).then_some(p)
}

fn has_token(t: &str, w: &str) -> bool {
    t.split(|c: char| !c.is_alphanumeric()).any(|x| x == w)
}

fn package_words(p: &str) -> Vec<String> {
    let p = p.to_uppercase().replace("SOIC", "SO").replace("SOP", "SO").replace(".0X", "X").replace(".0)", ")").replace("MM", "");
    // SSOP, TSSOP, MSOP … bleiben eigene Familien, weil nur die Endung ersetzt wird
    p.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.')).map(|w| w.trim_matches('.').to_string()).filter(|w| !w.is_empty()).collect()
}

// Wie gut passt ein Footprintname zur Gehäuseangabe? 0 = gar nicht
fn footprint_score(name: &str, package: &str, class: Option<Class>) -> i32 {
    if let Some(s) = size_code(package) {
        let pre = class.map(|c| c.prefix).unwrap_or("");
        let ok = name.starts_with(&format!("{}{}", pre, s)) || (!pre.is_empty() && name.starts_with(pre) && has_token(name, s));
        return if ok { 100 - name.len().min(90) as i32 } else { 0 };
    }
    let (want, have) = (package_words(package), package_words(name));
    let Some(family) = want.iter().find(|w| w.chars().all(|c| c.is_ascii_alphabetic()) && w.len() >= 2 && *w != "SMD" && *w != "EP") else {
        // z. B. „SMD3225-4P“ oder „SMD,3.2x2.5mm“: nur Maße vergleichen
        let dims: Vec<&String> = want.iter().filter(|w| w.contains('X') && w.starts_with(|c: char| c.is_ascii_digit())).collect();
        let code = want.iter().filter_map(|w| w.strip_prefix("SMD")).find(|c| c.len() == 4 && c.chars().all(|x| x.is_ascii_digit()));
        let hit = dims.iter().any(|d| have.contains(d)) || code.map(|c| have.iter().any(|h| h == c)).unwrap_or(false);
        return if hit { 20 - (name.len() / 20) as i32 } else { 0 };
    };
    let Some(at) = have.iter().position(|h| h == family || (h.ends_with(family.as_str()) && h.len() <= family.len() + 1)) else { return 0 };
    // Mit Exposed Pad zählt das Pad mehr als der Buchstabe davor: „TSSOP-20-EP“ heißt bei KiCad meist „HTSSOP-20-1EP“
    let pad = want.iter().any(|w| w.trim_start_matches(|c: char| c.is_ascii_digit()) == "EP");
    let mut score = if have[at] == *family || pad { 30 } else { 18 };
    if pad && !have.iter().any(|w| w.trim_start_matches(|c: char| c.is_ascii_digit()) == "EP") {
        score -= 25;
    }
    if at > 0 {
        score -= 6; // Herstellername davor
    }
    // Zahlen der Reihe nach: SOT-23-5, QFN-16
    let nums = |v: &[String]| -> Vec<String> { v.iter().filter(|w| w.chars().all(|c| c.is_ascii_digit())).cloned().collect() };
    let base: Vec<String> = package_words(name.split('_').find(|x| package_words(x).contains(&have[at])).unwrap_or(name));
    let (mut wn, hn) = (nums(&want), nums(&base));
    // „SOT-23-3“ heißt bei KiCad „SOT-23“
    if family == "SOT" && wn.len() == 2 && wn[1] == "3" && hn.len() == 1 {
        wn.pop();
    }
    if wn.first() != hn.first() && !wn.is_empty() {
        return 0;
    }
    if wn == hn {
        score += 20;
    } else if family == "SOT" {
        return 0;
    }
    // Körpermaße: genau gleich zählt mehr; nennt der Name nur andere Maße, passt der Footprint nicht
    let size = |w: &String| -> Option<(f64, f64)> {
        let (a, b) = w.trim_end_matches("MM").split_once('X')?;
        let (a, b) = (a.parse::<f64>().ok()?, b.split('X').next()?.parse::<f64>().ok()?);
        Some((a.min(b), a.max(b)))
    };
    let body: Vec<(f64, f64)> = have.iter().filter_map(size).collect();
    for (d, (a, b)) in want.iter().filter_map(|w| Some((w, size(w)?))) {
        if have.contains(d) {
            score += 15;
        } else if body.iter().any(|h| (h.0 - a).abs() <= 0.25 && (h.1 - b).abs() <= 0.25) {
            score += 10;
        } else if !body.is_empty() {
            return 0;
        } else {
            score -= 10;
        }
    }
    if name.to_lowercase().contains("handsolder") || name.contains("ThermalVias") {
        score -= 8;
    }
    score.max(1) - (name.len() / 20) as i32
}

// ================================================================== kurze Darstellung
// Leerraum außerhalb von Zeichenketten auf das Nötige kürzen; der Inhalt bleibt gleich
pub fn dense(t: &str) -> String {
    let mut out = String::with_capacity(t.len() / 2);
    let (mut in_str, mut esc, mut gap) = (false, false, false);
    for ch in t.chars() {
        if in_str {
            out.push(ch);
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        if ch.is_whitespace() {
            gap = true;
            continue;
        }
        if gap && ch != ')' && !out.ends_with('(') && !out.is_empty() {
            out.push(' ');
        }
        gap = false;
        in_str = ch == '"';
        out.push(ch);
    }
    out
}

fn sub<'a>(t: &'a str, h: &str) -> Option<&'a str> {
    children(t).into_iter().find(|(x, _)| *x == h).map(|(_, x)| x)
}

// Zahlen bzw. Wörter nach dem Kopf: (at 0 1.27 90) -> „0 1.27 90“
fn rest(t: &str) -> String {
    let d = dense(t);
    d.trim_start_matches('(').trim_end_matches(')').split_once(' ').map(|x| x.1.to_string()).unwrap_or_default()
}

fn val(t: &str, h: &str) -> String {
    sub(t, h).map(rest).unwrap_or_default()
}

// Umriss aller Elemente, die pick auswählt
fn bounds<'a>(items: impl Iterator<Item = &'a str>) -> Option<[f64; 4]> {
    let mut b: Option<[f64; 4]> = None;
    for x in items {
        let mut pts: Vec<(f64, f64)> = Vec::new();
        let mut add = |t: &str| {
            let v: Vec<f64> = rest(t).split(' ').filter_map(|n| n.parse().ok()).collect();
            if v.len() >= 2 {
                pts.push((v[0], v[1]));
            }
        };
        for (h, y) in children(x) {
            match h {
                "start" | "end" | "mid" => add(y),
                "pts" => children(y).into_iter().for_each(|(_, p)| add(p)),
                _ => {}
            }
        }
        for (px, py) in pts {
            let r = b.get_or_insert([px, py, px, py]);
            *r = [r[0].min(px), r[1].min(py), r[2].max(px), r[3].max(py)];
        }
    }
    b
}

fn box_text(b: Option<[f64; 4]>) -> String {
    b.map(|b| format!("x {} bis {}, y {} bis {}", b[0], b[2], b[1], b[3])).unwrap_or_else(|| "keine Linien".into())
}

// Symbol: Felder mit Position, Umriss und Pins statt des vollständigen S-Ausdrucks
pub fn short_symbol(block: &str) -> String {
    let mut out = String::from("Felder (Name | Wert | sichtbar: x y Winkel, Schriftgröße):\n");
    let (mut pins, mut graphics) = (Vec::new(), Vec::new());
    for (h, x) in children(block) {
        match h {
            "property" => {
                let hidden = dense(x).contains("(hide yes)");
                let size = sub(x, "effects").and_then(|e| sub(e, "font")).map(|f| val(f, "size")).unwrap_or_default();
                let pos = if hidden { String::new() } else { format!(" | {}, {}", val(x, "at"), size.split(' ').next().unwrap_or("")) };
                out.push_str(&format!("{} | {}{}\n", arg(x), second_arg(x), pos));
            }
            "symbol" => {
                for (h, y) in children(x) {
                    if h == "pin" {
                        let kind = rest(y);
                        pins.push(format!("{} | {} | {} | {}", val(y, "number").split(" (").next().unwrap_or("").trim_matches('"'), sub(y, "name").map(arg).unwrap_or_default(), kind.split(' ').next().unwrap_or(""), val(y, "at")));
                    } else {
                        graphics.push(y);
                    }
                }
            }
            _ => {}
        }
    }
    out.push_str(&format!("Grafik: {} Elemente, {}\nPins (Nummer | Name | Typ | x y Winkel):\n{}\n", graphics.len(), box_text(bounds(graphics.into_iter())), pins.join("\n")));
    out
}

// Footprint: Beschreibung, Pads und Umrisse
pub fn short_footprint(t: &str) -> String {
    let c = children(t);
    let layer = |x: &str, l: &str| sub(x, "layer").map(|y| arg(y) == l).unwrap_or(false);
    let lines = |l: &str| box_text(bounds(c.iter().filter(|(h, x)| h.starts_with("fp_") && *h != "fp_text" && layer(x, l)).map(|(_, x)| *x)));
    let mut out = format!("Footprint {}\nBeschreibung: {}\nTyp: {}\nGehäuse (F.Fab): {}\nCourtyard: {}\nPads (Nummer | Art und Form | x y Winkel | Größe | Bohrung | Lagen):\n", arg(t), sub(t, "descr").map(arg).unwrap_or_default(), val(t, "attr"), lines("F.Fab"), lines("F.CrtYd"));
    let pads: Vec<&str> = c.iter().filter(|(h, _)| *h == "pad").map(|(_, x)| *x).collect();
    for x in pads.iter().take(150) {
        let r = rest(x);
        let form: Vec<&str> = r.split(" (").next().unwrap_or("").rsplitn(3, ' ').collect();
        out.push_str(&format!("{} | {} {} | {} | {} | {} | {}\n", arg(x), form.get(1).unwrap_or(&""), form.first().unwrap_or(&""), val(x, "at"), val(x, "size"), val(x, "drill"), val(x, "layers").replace('"', "")));
    }
    if pads.len() > 150 {
        out.push_str(&format!("… {} weitere Pads\n", pads.len() - 150));
    }
    let models: Vec<String> = c.iter().filter(|(h, _)| *h == "model").map(|(_, x)| arg(x)).collect();
    out.push_str(&format!("3D-Modell: {}\n", if models.is_empty() { "keines".into() } else { models.join(", ") }));
    out
}

// ================================================================== Vorschläge
// Vorlage: Das Symbol eines vorhandenen Bauteils derselben Art wird übernommen, Felder füllt soweit möglich das Programm
#[derive(Clone, Debug)]
pub struct Simple {
    pub library: String,
    pub symbol: String,
    pub footprint_kicad: bool, // aus KiCad statt aus der Library
    pub footprint_library: String,
    pub footprint: String,
    pub size: String,
    pub pins: Vec<(String, String)>,   // ab drei Anschlüssen: Belegung der Vorlage, die am Datenblatt geprüft wird
    pub name: Option<String>,          // Symbolname nach dem Schema
    pub known: Vec<(String, String)>,  // vom Programm gefüllt
    pub fields: Vec<(String, String)>, // offene Felder mit dem Wert der Vorlage, die füllt die KI
    pub copied: Vec<(String, String)>, // Felder, die das Programm aus der Vorlage übernimmt
    pub names: Vec<String>,            // Symbolnamen derselben Baugröße
    pub sheet: Option<String>,         // Datenblatt derselben Serie
}

#[derive(Default)]
pub struct Found {
    pub text: String,         // Abschnitt für die Anfrage
    pub footprint: bool,      // passender Footprint gefunden
    pub footprints: Vec<String>, // Treffer in Library und KiCad, die besten zuerst
    pub symbol: bool,         // Symbol mit gleicher Typreihe gefunden (Library oder KiCad)
    pub simple: Option<Simple>,
    pub makers: Vec<String>,
    pub known: Vec<(String, String)>, // Felder, die das Programm aus den Daten von LCSC kennt
    pub library: Option<String>,      // übliche Bibliothek, falls vorhanden
}

// Trägt der Footprint den Typ im Namen (Stecker, Taster, Batteriehalter)? Nur bei langer Übereinstimmung
fn model_score(name: &str, model: &str) -> i32 {
    let (n, m) = (norm(name), norm(model));
    let k = (7.max(m.len() * 3 / 5)..=m.len()).rev().find(|k| m.get(..*k).map(|x| n.contains(x)).unwrap_or(false));
    k.map(|k| 20 + k as i32).unwrap_or(0)
}

// Maß des Exposed Pads aus dem Namen, das auch im Datenblatt steht: „EP2.74x3.86mm“. Je genauer das Maß, desto sicherer
fn pad_bonus(name: &str, sheet: &str) -> i32 {
    let Some((a, b)) = name.split("_EP").nth(1).and_then(|t| t.split(['_', 'm']).next()).and_then(|t| t.split_once('x')) else { return 0 };
    let has = |n: &str| sheet.match_indices(n).any(|(i, _)| !sheet[..i].ends_with(|c: char| c.is_ascii_digit() || c == '.') && !sheet[i + n.len()..].starts_with(|c: char| c.is_ascii_digit()));
    let digits = |n: &str| n.split_once('.').map(|x| x.1.len()).unwrap_or(0) as i32;
    if has(a) && has(b) { 4 * (digits(a) + digits(b)) } else { 0 }
}

fn rank_footprints(list: Vec<(String, String)>, package: &str, model: &str, class: Option<Class>, own: Option<&str>, sheet: &str) -> Vec<(i32, String, String)> {
    let bonus = |l: &str| if own == Some(l) { 3 } else { 0 };
    let mut v: Vec<(i32, String, String)> = list.into_iter().map(|(l, n)| (footprint_score(&n, package, class).max(model_score(&n, model)), l, n)).filter(|x| x.0 > 0).map(|(s, l, n)| (s + bonus(&l) + pad_bonus(&n, sheet), l, n)).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| (&a.1, &a.2).cmp(&(&b.1, &b.2))));
    v.truncate(8);
    v
}

fn list_footprints(what: &str, v: &[(i32, String, String)]) -> String {
    format!("\nPassende Footprints ({}): {}\n", what, v.iter().map(|x| format!("{}:{}", x.1, x.2)).collect::<Vec<_>>().join(", "))
}

// KiCad-Bibliotheken online: Liste der Treffer und der beste im Einzelnen; None: nichts Passendes
pub fn online_footprints(lcsc: &Value, class: Option<Class>, sheet: &[String]) -> Result<Option<String>, String> {
    let (package, model) = (txt(lcsc, "encapStandard"), txt(lcsc, "productModel"));
    let installed: BTreeSet<(String, String)> = aipart::kicad_footprints().into_iter().collect();
    let all = aisource::kicad_list(class, &package, &airules::text_of(lcsc))?.into_iter().filter(|x| !installed.contains(x)).collect();
    let v = rank_footprints(all, &package, &model, class, None, &sheet.concat());
    let Some((_, l, n)) = v.first() else { return Ok(None) };
    aisource::kicad_get(l, n)?;
    Ok(Some(format!("{}{}", list_footprints("KiCad online, source „kicad“", &v), short_footprint(&aipart::read_kicad_footprint(l, n)?))))
}

// Suche der KI nach Footprints im Netz, wenn auf dem PC nichts passt
pub fn search_online(query: &str) -> Result<String, String> {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
    let hit = |n: &str| words.iter().all(|w| n.to_lowercase().contains(w.as_str()));
    let mut v: Vec<String> = aisource::kicad_list(None, query, "")?.into_iter().filter(|x| hit(&x.1)).map(|(l, n)| format!("{}:{}", l, n)).collect();
    v.truncate(40);
    if v.is_empty() {
        return Err("Keine Treffer.".into());
    }
    Ok(format!("KiCad online, source „kicad“:\n{}", v.join("\n")))
}

// Anordnung der Pins eines Symbols in einer Zeile: „links VIN, EN | rechts SW | unten GND“; None: zu wenige benannte Pins
fn pin_sides(block: &str) -> Option<String> {
    let mut sides: [Vec<(f64, String)>; 4] = Default::default();
    for (_, s) in children(block).into_iter().filter(|x| x.0 == "symbol") {
        for (_, p) in children(s).into_iter().filter(|x| x.0 == "pin") {
            let name = sub(p, "name").map(arg).unwrap_or_default();
            let at: Vec<f64> = val(p, "at").split(' ').filter_map(|n| n.parse().ok()).collect();
            if at.len() < 2 || name.is_empty() || name == "~" || sub(p, "hide").is_some() || dense(p).contains("(hide yes)") {
                continue;
            }
            // Ausrichtung des Pins: 0 zeigt nach rechts, er sitzt also links am Gehäuse
            let (side, pos) = match at.get(2).copied().unwrap_or(0.0) as i32 {
                0 => (0, -at[1]),
                180 => (1, -at[1]),
                270 => (2, at[0]),
                _ => (3, at[0]),
            };
            sides[side].push((pos, name));
        }
    }
    if sides.iter().map(Vec::len).sum::<usize>() < 4 {
        return None;
    }
    let row = |(v, side): (&mut Vec<(f64, String)>, &str)| {
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        let more = if v.len() > 12 { ", …" } else { "" };
        let mut t = String::new();
        for (i, (at, name)) in v.iter().take(12).enumerate() {
            // größerer Abstand als sonst: Dort beginnt eine neue Gruppe
            t.push_str(if i == 0 { "" } else if at - v[i - 1].0 > 2.6 { " / " } else { ", " });
            t.push_str(name);
        }
        (!v.is_empty()).then(|| format!("{} {}{}", side, t, more))
    };
    let t: Vec<String> = sides.iter_mut().zip(["links", "rechts", "oben", "unten"]).filter_map(row).collect();
    Some(t.join(" | ").chars().take(300).collect())
}

// Vorbilder für die Anordnung der Pins: bis zu drei ICs der Library, die ähnlichsten zuerst. Eine Zeile je Bauteil hält die Anfrage klein
fn arrangement(lib: &Path, parts: &[&Part], own_lib: Option<&str>) -> String {
    let mut ics: Vec<&&Part> = parts.iter().filter(|p| prop(p, "Reference").starts_with('U')).collect();
    ics.sort_by_key(|p| own_lib != Some(p.library.as_str()));
    let mut out: Vec<String> = Vec::new();
    for p in ics.into_iter().take(12) {
        let Some(t) = aipart::symbol_block(lib, &p.library, &p.symbol).ok().and_then(|b| pin_sides(&b)) else { continue };
        if !out.iter().any(|x| x.ends_with(&format!(": {}", t))) {
            out.push(format!("- {}: {}", p.symbol, t));
        }
        if out.len() == 3 {
            break;
        }
    }
    if out.is_empty() {
        return String::new();
    }
    format!("\nAnordnung der Pins bei vorhandenen ICs der Library, Vorbild für ein neues Symbol (links und rechts von oben nach unten, oben und unten von links nach rechts, „/“ trennt Gruppen):\n{}\n", out.join("\n"))
}

// Lage von Pad 1, Zählrichtung und Ursprung eines Footprints; None: weniger als vier nummerierte Pads
fn pad_layout(fp: &str) -> Option<String> {
    let mut pads: BTreeMap<u32, (f64, f64)> = BTreeMap::new();
    for (_, p) in children(fp).into_iter().filter(|x| x.0 == "pad") {
        let at: Vec<f64> = val(p, "at").split(' ').filter_map(|n| n.parse().ok()).collect();
        if let (Ok(n), [x, y, ..]) = (arg(p).parse(), at.as_slice()) {
            pads.entry(n).or_insert((*x, *y));
        }
    }
    if pads.len() < 4 {
        return None;
    }
    let p: Vec<(f64, f64)> = pads.into_values().collect();
    let span = |f: fn(&(f64, f64)) -> f64| (p.iter().map(f).fold(f64::MAX, f64::min), p.iter().map(f).fold(f64::MIN, f64::max));
    let (x, y) = (span(|p| p.0), span(|p| p.1));
    let place = |v: f64, s: (f64, f64), names: [&'static str; 2]| {
        let d = v - (s.0 + s.1) / 2.0;
        if d.abs() <= (s.1 - s.0) * 0.1 { "" } else if d < 0.0 { names[0] } else { names[1] }
    };
    let corner = [place(p[0].1, y, ["oben", "unten"]), place(p[0].0, x, ["links", "rechts"])].join(" ");
    // Y zeigt nach unten: positive Fläche heißt im Uhrzeigersinn
    let area: f64 = (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
    let turn = if area.abs() < 0.01 { "Zählung in einer Reihe" } else if area > 0.0 { "Zählung im Uhrzeigersinn" } else { "Zählung gegen den Uhrzeigersinn" };
    let middle = (x.0 + x.1).abs() < 0.2 && (y.0 + y.1).abs() < 0.2;
    Some(format!("Pad 1 {}, {}, Ursprung {}", corner.trim(), turn, if middle { "in der Mitte" } else { "nicht in der Mitte" }))
}

// Vorbilder für die Lage der Pads beim eigenen Footprint, bis zu drei aus der Library
pub fn pad_examples(lib: &Path, library: Option<&str>) -> String {
    let mut all = aipart::own_footprints(lib);
    all.sort_by_key(|x| library != Some(x.0.as_str()));
    let rows: Vec<String> = all.iter().take(20).filter_map(|(l, n)| Some(format!("- {}: {}", n, pad_layout(&aipart::read_footprint(lib, l, n).ok()?)?))).take(3).collect();
    if rows.is_empty() { String::new() } else { format!("\n\nLage der Pads bei vorhandenen Footprints der Library:\n{}", rows.join("\n")) }
}

// own: vom Nutzer gewählte Bibliothek statt der üblichen, sheet: Text des Datenblatts je Seite
pub fn find(lib: &Path, lcsc: &Value, class: Option<Class>, own: Option<&str>, sheet: &[String]) -> Found {
    let parts: Vec<Part> = library::scan(lib).parts.into_iter().filter(|p| !p.power).collect();
    let (model, maker, package) = (txt(lcsc, "productModel"), txt(lcsc, "brandNameEn"), txt(lcsc, "encapStandard"));
    let mut wanted = format!("{} {} {} {}", txt(lcsc, "catalogName"), txt(lcsc, "productIntroEn"), package, maker);
    for (_, v) in params(lcsc) {
        wanted.push(' ');
        wanted.push_str(&v);
    }
    let wanted = words(&wanted);
    let own_lib = own.map(String::from).or_else(|| class.and_then(|c| aipart::libraries(lib).into_iter().find(|l| l.eq_ignore_ascii_case(c.lib))));

    // seltene gemeinsame Wörter zählen mehr
    let texts: Vec<BTreeSet<String>> = parts.iter().map(|p| words(&["Description", "ki_keywords", "Package", "Value", "Technology", "Manufacturer"].map(|k| prop(p, k)).join(" "))).collect();
    let mut df: HashMap<&str, usize> = HashMap::new();
    for t in &texts {
        for w in t.intersection(&wanted) {
            *df.entry(w.as_str()).or_default() += 1;
        }
    }
    let n = parts.len().max(1) as f64;
    let m = norm(&model);
    let mut ranked: Vec<(f64, usize)> = (0..parts.len())
        .map(|i| {
            let p = &parts[i];
            let mut s: f64 = texts[i].intersection(&wanted).map(|w| (n / df[w.as_str()] as f64).ln().max(0.1)).sum();
            if own_lib.as_deref() == Some(p.library.as_str()) {
                s += 8.0;
            }
            let k = prefix_len(&norm(prop(p, "MPN")), &m);
            if k >= 4 {
                s += k as f64;
            }
            if !package.is_empty() && norm(prop(p, "Package")).contains(&norm(&package)) {
                s += 3.0;
            }
            (s, i)
        })
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));

    let mut f = Found::default();
    let mut makers: BTreeSet<String> = parts.iter().map(|p| prop(p, "Manufacturer").to_string()).filter(|x| !x.is_empty()).collect();
    let first = maker.split_whitespace().next().unwrap_or("").to_lowercase();
    makers.retain(|x| !first.is_empty() && x.to_lowercase().contains(&first));
    f.makers = makers.into_iter().collect();
    if let (Some(c), Some(l)) = (class, own_lib.as_deref()) {
        let maker = f.makers.iter().find(|m| m.eq_ignore_ascii_case(&maker)).or(f.makers.first()).cloned().unwrap_or_else(|| maker.clone());
        f.simple = simple(lib, lcsc, c, l, &package, &maker, &parts, &ranked);
        if f.simple.is_none() {
            f.known = known_fields(lcsc, c, l, &package, &maker, &parts);
        }
    }
    f.library = own_lib.clone();

    let mut out = String::new();
    if let Some(l) = &own_lib {
        out.push_str(&format!("Übliche Bibliothek laut LCSC-Kategorie: {}\n", l));
    }
    if !f.makers.is_empty() {
        out.push_str(&format!("Schreibweise des Herstellers in der Library: {}\n", f.makers.join(", ")));
    }
    let top: Vec<&Part> = ranked.iter().take(6).filter(|x| x.0 > 0.0).map(|x| &parts[x.1]).collect();
    if let Some(p) = top.first() {
        out.push_str("\nÄhnlichste Symbole der Library (Symbol | Value | MPN | Package | Footprint):\n");
        for p in &top {
            out.push_str(&format!("{}:{} | {} | {} | {} | {}\n", p.library, p.symbol, prop(p, "Value"), prop(p, "MPN"), prop(p, "Package"), prop(p, "Footprint")));
        }
        if let Ok(b) = aipart::symbol_block(lib, &p.library, &p.symbol) {
            out.push_str(&format!("\nVorschlag für style_symbol, {}:{}\n{}", p.library, p.symbol, short_symbol(&b)));
        }
        f.symbol = prefix_len(&norm(prop(p, "MPN")), &m) >= 5;
    }

    if class.is_some_and(|c| c.ic) {
        let order: Vec<&Part> = ranked.iter().map(|x| &parts[x.1]).collect();
        out.push_str(&arrangement(lib, &order, own_lib.as_deref()));
    }

    // Footprints: Library, dann KiCad
    let sheet = sheet.concat();
    let own = rank_footprints(aipart::own_footprints(lib), &package, &model, class, own_lib.as_deref(), &sheet);
    let kicad = rank_footprints(aipart::kicad_footprints(), &package, &model, class, None, &sheet);
    f.footprints = own.iter().chain(&kicad).map(|x| format!("{}:{}", x.1, x.2)).collect();
    f.footprint = !own.is_empty() || !kicad.is_empty();
    // ein Footprint im Einzelnen genügt; der aus der Library geht vor
    let detail = if let Some((_, l, n)) = own.first() { aipart::read_footprint(lib, l, n) } else if let Some((_, l, n)) = kicad.first() { aipart::read_kicad_footprint(l, n) } else { Err(String::new()) };
    for (v, what) in [(&own, "Library"), (&kicad, "KiCad")] {
        if !v.is_empty() {
            out.push_str(&list_footprints(what, v));
        }
        if what == if own.is_empty() { "KiCad" } else { "Library" } {
            out.push_str(&detail.as_deref().map(short_footprint).unwrap_or_default());
        }
    }
    if !f.footprint {
        out.push_str(&format!("\nZum Gehäuse „{}“ hat das Programm in Library und KiCad keinen Footprint gefunden.\n", package));
    }

    // KiCad-Symbole derselben Typreihe; bei R, C und ähnlichen ist die Vorlage der Library besser
    if class.map(|c| !c.simple).unwrap_or(true) {
        let hits = aipart::kicad_symbols_like(&m);
        if !hits.is_empty() {
            f.symbol = true;
            out.push_str(&format!("\nKiCad-Symbole ähnlicher Typen:\n{}\n", hits.join("\n")));
        }
    }
    // feste Schaltzeichen: Vorlagen immer nennen, sonst nur bei neuer oder leerer Bibliothek
    if let Some(c) = class.filter(|c| aitemplate::fixed(c.lib)) {
        f.symbol = true;
        let fits = aitemplate::titles(c.lib);
        out.push_str(&format!("\nFeste Schaltzeichen für {}, mit graphics.source „template“ und als graphics.symbol: {}. Nimm eines davon, wenn kein Symbol der Library in Art und Pinbelegung passt. Die Pinnummern setzt das Programm aus datasheet_pins ein. Hat die Bibliothek noch kein Symbol, bleiben style_library und style_symbol leer.\n", c.lib, fits.join("; ")));
    } else if let Some(c) = class.filter(|_| !parts.iter().any(|p| own_lib.as_deref() == Some(p.library.as_str()))) {
        let t: Vec<String> = aimd::templates(c.lib).into_iter().map(|t| format!("{}: {}", c.lib, t.0)).collect();
        if !t.is_empty() {
            f.symbol = true;
            out.push_str(&format!("\nDie Bibliothek hat noch kein Symbol. Mitgelieferte Vorlagen, mit style_library „{}“ und als style_symbol: {}\n", aipart::TEMPLATE, t.join("; ")));
        }
    }
    if !f.known.is_empty() {
        out.push_str(&format!("\nVom Programm aus den Daten von LCSC gefüllt (Name | Wert). Nur angeben, wenn das Datenblatt etwas anderes nennt:\n{}\n", f.known.iter().map(|(k, v)| format!("{} | {}", k, v)).collect::<Vec<_>>().join("\n")));
    }
    f.text = out;
    f
}

// Gehäuse in der Schreibweise der Library: „CASE-B-3528-21(mm)“ -> „3528-B“, „SMD,D10xL12.5mm“ -> „D10x12.5“
fn package_label(class: Class, package: &str) -> String {
    let p = package.trim();
    if class.lib == "ELKO" {
        if let Some((l, r)) = p.strip_prefix("CASE-").and_then(|r| r.split_once('-')) {
            return format!("{}-{}", r.split('-').next().unwrap_or(r), l);
        }
        if let Some((_, d)) = p.split_once(",D") {
            return format!("D{}{}", d.replace("xL", "x").trim_end_matches("mm"), if p.starts_with("Through") { " THT" } else { "" });
        }
    }
    let p = if class.lib == "Taktgeber" { p.replacen("SMD", "SMD ", 1).replace("  ", " ") } else { p.to_string() };
    match p.split_once('(') {
        Some((a, b)) => format!("{} ({}", a.trim(), b),
        None => p,
    }
}

// Footprintnamen, die zu einem genormten Gehäuse sicher passen
fn standard_footprint(class: Class, label: &str) -> Box<dyn Fn(&str) -> bool> {
    if size_code(label).is_some() && !class.prefix.is_empty() && class.lib != "Shunt" {
        let pre = format!("{}{}_", class.prefix, label);
        // R_0805_2012Metric, ohne die Varianten zum Handlöten
        return Box::new(move |n| n.strip_prefix(&pre).and_then(|r| r.strip_suffix("Metric")).map(|r| r.len() == 4 && r.chars().all(|c| c.is_ascii_digit())).unwrap_or(false));
    }
    let names: Vec<String> = match class.lib {
        "Diode" => vec![format!("D_{}", label.split(" (").next().unwrap_or(label))],
        "ELKO" => match label {
            "2012-R" | "2012-P" => vec!["CP_EIA-2012-12_Kemet-R".into()],
            "3216-A" => vec!["CP_EIA-3216-18_Kemet-A".into()],
            "3528-B" => vec!["CP_EIA-3528-21_Kemet-B".into()],
            "6032-C" => vec!["CP_EIA-6032-28_Kemet-C".into()],
            "7343-D" => vec!["CP_EIA-7343-31_Kemet-D".into()],
            l if l.starts_with('D') && !l.contains(' ') => vec![format!("CP_Elec_{}", &l[1..])],
            _ => vec![],
        },
        "Transistor" if label == "SOT-23" => vec!["SOT-23".into()],
        _ => vec![],
    };
    Box::new(move |n| names.iter().any(|x| x == n))
}

// Bauteil derselben Serie: gleicher Hersteller, gleiches Gehäuse, gleicher Anfang der Herstellernummer. Bei
// Kondensatoren hängt die Bauhöhe auch von Wert und Spannung ab.
fn series_of<'a>(parts: &'a [Part], class: Class, lib: &str, label: &str, maker: &str, model: &str, value: Option<&str>) -> Option<&'a Part> {
    let m = norm(model);
    parts
        .iter()
        .filter(|p| p.library == lib && prop(p, "Manufacturer") == maker && norm(prop(p, "Package")) == norm(label))
        .filter(|p| !matches!(class.lib, "Kondensator" | "ELKO") || Some(prop(p, "Value")) == value)
        .map(|p| (prefix_len(&norm(prop(p, "MPN")), &m), p))
        .filter(|x| x.0 >= 4)
        .max_by_key(|x| x.0)
        .map(|x| x.1)
}

// Kenndaten nach den Regeln der Kategorie, für alle Felder, die in der Bibliothek vorkommen
fn known_fields(lcsc: &Value, class: Class, lib: &str, package: &str, maker: &str, parts: &[Part]) -> Vec<(String, String)> {
    let (ps, model, label) = (params(lcsc), txt(lcsc, "productModel"), package_label(class, package));
    let mut i = Input { lib: class.lib, params: &ps, text: airules::text_of(lcsc), mpn: &model, maker, package: &label, series: None };
    let value = i.value();
    i.series = series_of(parts, class, lib, &label, maker, &model, value.as_deref());
    let names: BTreeSet<&String> = parts.iter().filter(|p| p.library == lib).flat_map(|p| p.props.keys()).filter(|k| !aipart::is_program_field(k) && !aipart::is_other_source(k)).collect();
    names.into_iter().filter(|k| !matches!(k.as_str(), "Description" | "ki_keywords")).filter_map(|k| Some((k.clone(), i.field(k)?))).collect()
}

// Vorlage derselben Art suchen; None: vollständiger Ablauf
#[allow(clippy::too_many_arguments)]
fn simple(lib: &Path, lcsc: &Value, class: Class, own_lib: &str, package: &str, maker: &str, parts: &[Part], ranked: &[(f64, usize)]) -> Option<Simple> {
    let text = airules::text_of(lcsc);
    let category = txt(lcsc, "catalogName").to_lowercase();
    if ["array", "network", "4-terminal", "four terminal", "kelvin", "feedthrough", "feed through", "x2y", "through hole resistor", "bidirectional", "dual "].iter().any(|w| text.contains(w)) {
        return None;
    }
    let (ps, model, label) = (params(lcsc), txt(lcsc, "productModel"), package_label(class, package));
    if model.is_empty() || ps.is_empty() {
        return None;
    }
    let mut i = Input { lib: class.lib, params: &ps, text, mpn: &model, maker, package: &label, series: None };
    let value = i.value()?;
    let par = |n: &str| ps.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|x| x.1.to_lowercase()).unwrap_or_default();
    let built_in = !par("Built - in Load Capacitance").is_empty();
    let dims = |t: &str| -> Option<String> { t.split([',', ' ']).find(|w| w.contains('x') && w.starts_with(|c: char| c.is_ascii_digit())).map(|w| w.trim_end_matches("mm").to_string()) };

    let common = |t: &str| -> (bool, bool) { let t = t.to_lowercase(); (t.contains("commoncathode"), t.contains("commonanode")) };

    // Art des Bauteils: nur Vorlagen mit demselben Schaltzeichen
    let same_kind = |p: &Part| -> bool {
        let about = format!("{} {}", prop(p, "Description"), prop(p, "ki_keywords")).to_lowercase();
        match class.lib {
            // 0-Ohm-Brücken haben andere Felder als Widerstände
            "Widerstand" => (prop(p, "Value") == "0R") == (value == "0R"),
            "Sicherung" => p.props.contains_key("Hold Current"),
            // Einzeldiode, gemeinsame Kathode und gemeinsame Anode haben verschiedene Symbole
            "Diode" if common(&norm(&p.symbol)) != common(&norm(&par("Diode Configuration"))) => false,
            "Diode" if common(&norm(&p.symbol)) == (false, false) && ["_x2", "serial", "series"].iter().any(|w| p.symbol.to_lowercase().contains(w)) => false,
            "Diode" => i.diode().map(|d| about.contains(&d.0.to_lowercase())).unwrap_or(false) && (!i.is_tvs() || par("Polarity") == "unidirectional" && prop(p, "Polarity") == "Unidirectional"),
            "LED" => size_code(&label).is_some() && prop(p, "Color") != "RGB" && !par("Diode Configuration").contains("common"),
            "Transistor" => i.channel() == Some(prop(p, "Polarity")),
            "Taktgeber" => !category.contains("oscillator") && prop(p, "Reference") == "Y" && prop(p, "Load Capacitance").contains("built-in") == built_in,
            "Taster" => prop(p, "Manufacturer") == maker && prefix_len(&norm(prop(p, "MPN")), &norm(&model)) >= 5 && dims(prop(p, "Package")).is_some() && dims(prop(p, "Package")) == dims(package),
            l => class.simple || l == "ELKO",
        }
    };
    let same_package = |p: &Part| class.lib == "Taster" || norm(prop(p, "Package")) == norm(&label) || (class.lib == "Transistor" && prop(p, "Package").split(" (").next() == Some(label.as_str()));
    // DFN und ähnliche Gehäuse heißen gleich, haben aber je Hersteller andere Pads
    let own_pads = |p: &Part| class.lib != "Transistor" || !label.contains("DFN") && !label.contains("DI3333") || prop(p, "Manufacturer") == maker;
    let candidates: Vec<&Part> = ranked.iter().map(|x| &parts[x.1]).filter(|p| p.library == own_lib && !prop(p, "MPN").is_empty() && same_kind(p) && own_pads(p)).collect();

    // zuerst eine Vorlage mit demselben Gehäuse samt Footprint, sonst ein genormter Footprint zu einem anderen
    let pins_of = |p: &Part| -> Option<Vec<(String, String)>> {
        let block = aipart::symbol_block(lib, own_lib, &p.symbol).ok()?;
        sub(&block, "extends").is_none().then(|| aipart::pins_of(&block))
    };
    let count = |v: &[(String, String)]| v.iter().map(|x| x.0.as_str()).collect::<BTreeSet<_>>().len();
    let fits = |pins: &[(String, String)], fp: &str| pins.iter().map(|x| x.0.clone()).collect::<BTreeSet<String>>() == aipart::pads_of(fp);
    let mut hit = candidates.iter().filter(|p| same_package(p)).find_map(|p| {
        let (l, n) = prop(p, "Footprint").split_once(':')?;
        let pins = pins_of(p)?;
        fits(&pins, &aipart::read_footprint(lib, l, n).ok()?).then(|| (*p, pins, false, l.to_string(), n.to_string()))
    });
    if hit.is_none() && !matches!(class.lib, "Transistor" | "Taktgeber" | "Taster") {
        let ok = standard_footprint(class, &label);
        let own = aipart::own_footprints(lib);
        let found = own.iter().find(|(l, n)| l == own_lib && ok(n)).or_else(|| own.iter().find(|x| ok(&x.1))).map(|x| (false, x.clone()));
        let (kicad, (l, n)) = found.or_else(|| aipart::kicad_footprints().into_iter().find(|x| ok(&x.1)).map(|x| (true, x)))?;
        let fp = if kicad { aipart::read_kicad_footprint(&l, &n) } else { aipart::read_footprint(lib, &l, &n) }.ok()?;
        hit = candidates.iter().find_map(|p| {
            let pins = pins_of(p)?;
            (count(&pins) == 2 && fits(&pins, &fp)).then(|| (*p, pins, kicad, l.clone(), n.clone()))
        });
    }
    let (p, pins, footprint_kicad, footprint_library, footprint) = hit?;
    i.series = series_of(parts, class, own_lib, prop(p, "Package"), maker, &model, Some(value.as_str()));

    let same = same_package(p);
    // beim selben Gehäuse gilt die Schreibweise der Vorlage
    let shown = if same { prop(p, "Package").to_string() } else { label.clone() };
    i.package = &shown;
    let block = aipart::symbol_block(lib, own_lib, &p.symbol).ok()?;
    let (mut known, mut fields, mut copied) = (Vec::new(), Vec::new(), Vec::new());
    for (_, x) in children(&block).into_iter().filter(|(h, _)| *h == "property") {
        let (k, v) = (arg(x), second_arg(x));
        if aipart::is_program_field(&k) || aipart::is_other_source(&k) {
            continue;
        }
        match k.as_str() {
            "Reference" => copied.push((k, v)),
            "Package" => copied.push((k, shown.clone())),
            // Filter der Vorlage nennt bei anderem Gehäuse den falschen Footprint
            "ki_fp_filters" if same || class.simple || class.lib == "ELKO" => copied.push((k, v)),
            "ki_fp_filters" => copied.push((k, format!("{}*", footprint))),
            _ => match i.field(&k) {
                Some(n) => known.push((k, n)),
                None => fields.push((k, v)),
            },
        }
    }
    let names = parts.iter().filter(|q| q.library == own_lib && norm(prop(q, "Package")) == norm(&shown)).take(8).map(|q| format!("{} ({} {})", q.symbol, prop(q, "Manufacturer"), prop(q, "MPN"))).collect();
    // Seriendatenblatt: nur bei Teilen, die sich allein im Wert unterscheiden
    let sheet = i.series.filter(|q| class.simple && prefix_len(&norm(prop(q, "MPN")), &norm(&model)) >= 6).and_then(|q| prop(q, "Datasheet").strip_prefix(&format!("${{KICAD_LIBRARY}}/datasheets/{}/", own_lib))).filter(|s| aipart::sheets(lib, own_lib).iter().any(|x| x == s)).map(String::from);
    // vergebener Name: Hersteller anhängen
    let taken = |n: &str| parts.iter().any(|q| q.symbol.eq_ignore_ascii_case(n));
    let tail: String = maker.split(' ').next().unwrap_or("").chars().filter(|c| c.is_alphanumeric()).collect();
    let name = i.name().map(|n| if taken(&n) { format!("{}_{}", n, tail) } else { n }).filter(|n| !taken(n));
    let pins = if count(&pins) > 2 { pins } else { Vec::new() };
    Some(Simple { library: own_lib.into(), symbol: p.symbol.clone(), footprint_kicad, footprint_library, footprint, size: shown, pins, name, known, fields, copied, names, sheet })
}

// ================================================================== Arbeitsanweisung kürzen
// Abschnitte weglassen, deren Überschrift eines der Wörter enthält (samt Unterabschnitten)
pub fn md_without(md: &str, drop: &[&str]) -> String {
    let mut out = String::new();
    let (mut skip, mut fence) = (0usize, false);
    for line in md.lines() {
        if line.trim_start().starts_with("```") {
            fence = !fence;
        }
        let level = line.chars().take_while(|c| *c == '#').count();
        if !fence && level > 0 && line[level..].starts_with(' ') {
            if skip == 0 || level <= skip {
                skip = if level > 1 && drop.iter().any(|d| line.contains(d)) { level } else { 0 };
            }
        }
        if skip == 0 {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

// ================================================================== Datenblatt: wichtige Seiten
const GROUPS: [(&str, &[&str]); 4] = [
    ("Pinbelegung", &["pin configuration", "pin description", "pin assignment", "pin function", "pin definition", "pinout", "pin name", "terminal function", "pinning", "引脚", "管脚"]),
    ("Kenndaten", &["electrical characteristics", "absolute maximum", "maximum ratings", "recommended operating", "electrical specification", "thermal characteristics", "电气", "极限", "特性"]),
    ("Gehäuse und Lötpad", &["package outline", "package dimension", "package information", "outline dimension", "mechanical data", "mechanical dimension", "land pattern", "recommended footprint", "solder pad", "pad layout", "recommended pad", "footprint", "soldering footprint", "封装", "尺寸", "外形"]),
    ("Bestellnummern", &["ordering information", "order information", "ordering code", "part numbering", "how to order", "selection guide", "订购"]),
];

// Text je Seite; leer, wenn das PDF keinen lesbaren Text hat
pub fn page_texts(p: &Path) -> Vec<String> {
    texts_of(lopdf::Document::load(p).ok())
}

pub fn texts_of(d: Option<lopdf::Document>) -> Vec<String> {
    let start = std::time::Instant::now();
    let Some(d) = d else { return Vec::new() };
    let mut v: Vec<String> = d
        .get_pages()
        .keys()
        .map(|n| {
            if start.elapsed().as_secs() >= 15 {
                return String::new();
            }
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| d.extract_text(&[*n]).unwrap_or_default())).unwrap_or_default()
        })
        .map(|t| if t.contains("Identity-H Unimplemented") { String::new() } else { t })
        .collect();
    let readable = v.iter().filter(|t| t.chars().filter(|c| c.is_alphanumeric()).count() >= 40).count();
    if readable * 2 < v.len() {
        v.clear();
    }
    v
}

// (Seiten ab 1, Hinweis auf die übrigen Seiten)
// max: Seiten je Gruppe in der Reihenfolge von GROUPS
pub fn pick_pages(texts: &[String], pages: usize, package: &str, model: &str, max: [usize; 4]) -> (Vec<usize>, String) {
    let mut chosen: BTreeSet<usize> = BTreeSet::from([1]);
    if texts.len() != pages {
        // kein lesbarer Text: vorn stehen Pinbelegung und Kenndaten, hinten das Gehäuse
        chosen.extend(1..=(max[0] + 2 * max[1]).clamp(3, 8).min(pages));
        if max[2] > 0 {
            chosen.extend(pages.saturating_sub(max[2] - 1).max(1)..=pages);
        }
        return (chosen.into_iter().collect(), String::new());
    }
    let low: Vec<String> = texts.iter().map(|t| t.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    let (pk, md) = (package.to_lowercase(), model.to_lowercase());
    // Inhaltsverzeichnisse nennen alle Stichwörter
    let toc = |t: &str| t.matches(". . . .").count() + t.matches(".....").count() >= 5;
    let mut later: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for ((name, keys), max) in GROUPS.into_iter().zip(max) {
        let mut s: Vec<(usize, usize)> = low
            .iter()
            .enumerate()
            .filter(|(_, t)| !toc(t))
            .map(|(i, t)| {
                let hits: usize = keys.iter().map(|k| t.matches(k).count().min(3)).sum();
                let extra = if hits > 0 { (pk.len() >= 4 && t.contains(&pk)) as usize * 2 + (md.len() >= 5 && t.contains(&md)) as usize } else { 0 };
                (hits + extra, i + 1)
            })
            .filter(|x| x.0 > 0)
            .collect();
        s.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        for (k, (_, page)) in s.into_iter().enumerate() {
            if k < max {
                chosen.insert(page);
            } else {
                later.entry(name).or_default().push(page);
            }
        }
    }
    let list = |v: &[usize]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ");
    let note: Vec<String> = later
        .into_iter()
        .filter_map(|(n, mut v)| {
            v.retain(|p| !chosen.contains(p));
            v.sort_unstable();
            v.truncate(20);
            (!v.is_empty()).then(|| format!("{}: Seite {}", n, list(&v)))
        })
        .collect();
    (chosen.into_iter().collect(), note.join("; "))
}

// Textsuche im Datenblatt: Zeilen mit allen Suchwörtern, sonst mit einem davon
pub fn search_text(texts: &[String], query: &str) -> String {
    if texts.is_empty() {
        return "Dieses Datenblatt enthält keinen durchsuchbaren Text. Bitte die Seiten mit read_datasheet_pages lesen.".into();
    }
    let ws: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
    let run = |all: bool| -> Vec<String> {
        let mut out = Vec::new();
        for (i, t) in texts.iter().enumerate() {
            let lines: Vec<&str> = t.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
            let mut last = None;
            for (k, l) in lines.iter().enumerate() {
                let x = l.to_lowercase();
                let hit = |w: &String| x.contains(w.as_str());
                if ws.is_empty() || !(if all { ws.iter().all(hit) } else { ws.iter().any(hit) }) || last.map(|e| k <= e).unwrap_or(false) {
                    continue;
                }
                // Tabellen zerfallen beim Auslesen in Zeilen: die folgenden gehören meist dazu
                let e = (k + 6).min(lines.len() - 1);
                last = Some(e);
                out.push(format!("Seite {}: {}", i + 1, lines[k..=e].join(" ").chars().take(300).collect::<String>()));
            }
        }
        out
    };
    let mut r = run(true);
    if r.is_empty() {
        r = run(false);
    }
    let n = r.len();
    r.truncate(20);
    match n {
        0 => "Keine Treffer.".into(),
        _ => format!("{}{}", r.join("\n"), if n > 20 { format!("\n… {} weitere Treffer", n - 20) } else { String::new() }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Auszug der KiCad-Bibliothek Package_SO
    const SO: [&str; 21] = [
        "ETSSOP-20-1EP_4.4x6.5mm_P0.65mm_EP3x4.2mm",
        "HTSSOP-16-1EP_4.4x5mm_P0.65mm_EP3.4x5mm",
        "HTSSOP-16-1EP_4.4x5mm_P0.65mm_EP3.4x5mm_Mask2.46x2.31mm",
        "HTSSOP-16-1EP_4.4x5mm_P0.65mm_EP3.4x5mm_Mask2.46x2.31mm_ThermalVias",
        "HTSSOP-16-1EP_4.4x5mm_P0.65mm_EP3.4x5mm_Mask3x3mm_ThermalVias",
        "HTSSOP-16-1EP_4.4x5mm_P0.65mm_EP3x3mm",
        "HTSSOP-20-1EP_4.4x6.5mm_P0.65mm_EP2.74x3.86mm",
        "HTSSOP-20-1EP_4.4x6.5mm_P0.65mm_EP2.85x4mm",
        "HTSSOP-20-1EP_4.4x6.5mm_P0.65mm_EP3.4x6.5mm",
        "HTSSOP-20-1EP_4.4x6.5mm_P0.65mm_EP3.4x6.5mm_Mask2.4x3.7mm",
        "HTSSOP-20-1EP_4.4x6.5mm_P0.65mm_EP3.4x6.5mm_Mask2.75x3.43mm",
        "HTSSOP-20-1EP_4.4x6.5mm_P0.65mm_EP3.4x6.5mm_Mask2.75x3.43mm_ThermalVias",
        "HTSSOP-20-1EP_4.4x6.5mm_P0.65mm_EP3.4x6.5mm_Mask2.75x3.43mm_ThermalVias_HandSolder",
        "HTSSOP-20-1EP_4.4x6.5mm_P0.65mm_EP3.4x6.5mm_Mask2.96x2.96mm",
        "HTSSOP-20-1EP_4.4x6.5mm_P0.65mm_EP3.4x6.5mm_Mask2.96x2.96mm_ThermalVias",
        "HTSSOP-20-1EP_4.4x6.5mm_P0.65mm_EP3.4x6.5mm_ThermalVias",
        "TSSOP-20-1EP_4.4x6.5mm_P0.65mm_EP2.15x3.35mm",
        "TSSOP-20_4.4x5mm_P0.4mm",
        "TSSOP-20_4.4x5mm_P0.5mm",
        "TSSOP-20_4.4x6.5mm_P0.65mm",
        "Texas_PW0020A_TSSOP-20_4.4x6.5mm_P0.65mm",
    ];

    fn so() -> Vec<(String, String)> {
        SO.iter().map(|n| ("Package_SO".to_string(), n.to_string())).collect()
    }

    // C686092: LCSC nennt TSSOP-20-EP, das Datenblatt ein Exposed Pad von 3.86 x 2.74 mm
    #[test]
    fn exposed_pad_wins() {
        let v = rank_footprints(so(), "TSSOP-20-EP", "", None, None, "FE Package 6.40 - 6.60 3.86 (.152) 2.74 (.108) 0.65 BSC");
        assert_eq!(v[0].2, "HTSSOP-20-1EP_4.4x6.5mm_P0.65mm_EP2.74x3.86mm");
        let v = rank_footprints(so(), "TSSOP-20-EP", "", None, None, "");
        assert!(v[0].2.contains("-20-1EP"), "{}", v[0].2);
        let v = rank_footprints(so(), "TSSOP-20", "", None, None, "");
        assert!(!v[0].2.contains("EP"), "{}", v[0].2);
    }

    #[test]
    fn pad_size_must_match_whole_number() {
        assert!(pad_bonus("HTSSOP-20-1EP_4.4x6.5mm_P0.65mm_EP2.74x3.86mm", "2.74 mm 3.86 mm") > 0);
        assert_eq!(pad_bonus("HTSSOP-20-1EP_4.4x6.5mm_P0.65mm_EP2.74x3.86mm", "12.74 mm 3.865 mm"), 0);
        assert_eq!(pad_bonus("TSSOP-20_4.4x6.5mm_P0.65mm", "4.4 6.5"), 0);
    }

    #[test]
    fn pin_order_in_one_line() {
        let pin = |name: &str, x: f64, y: f64, a: u32, n: u32, more: &str| format!("(pin power_in line (at {} {} {}) (length 2.54) {} (name \"{}\" (effects (font (size 1.27 1.27)))) (number \"{}\"))", x, y, a, more, name, n);
        let s = format!(
            "(symbol \"X\" (property \"Reference\" \"U\") (symbol \"X_1_1\" {} {} {} {} {} {}))",
            pin("EN", -10.0, -2.54, 0, 1, ""), pin("VIN", -10.0, 2.54, 0, 2, ""), pin("SW", 10.0, 2.54, 180, 3, ""),
            pin("GND", 0.0, -10.0, 90, 4, ""), pin("VDD", 0.0, 10.0, 270, 5, ""), pin("NC", 5.0, 10.0, 270, 6, "(hide yes)")
        );
        assert_eq!(pin_sides(&s).as_deref(), Some("links VIN / EN | rechts SW | oben VDD | unten GND"));
        assert_eq!(pin_sides("(symbol \"R\" (symbol \"R_1_1\"))"), None);
    }

    #[test]
    fn pad_one_and_direction() {
        let fp = |p: [(f64, f64); 4]| format!("(footprint \"X\" {})", p.iter().enumerate().map(|(i, (x, y))| format!("(pad \"{}\" smd rect (at {} {}) (size 1 1))", i + 1, x, y)).collect::<String>());
        assert_eq!(pad_layout(&fp([(-2.0, -1.0), (-2.0, 1.0), (2.0, 1.0), (2.0, -1.0)])).as_deref(), Some("Pad 1 oben links, Zählung gegen den Uhrzeigersinn, Ursprung in der Mitte"));
        assert_eq!(pad_layout(&fp([(0.0, 0.0), (4.0, 0.0), (4.0, 2.0), (0.0, 2.0)])).as_deref(), Some("Pad 1 oben links, Zählung im Uhrzeigersinn, Ursprung nicht in der Mitte"));
        assert_eq!(pad_layout("(footprint \"X\" (pad \"1\" smd rect (at 0 0)))"), None);
    }
}
