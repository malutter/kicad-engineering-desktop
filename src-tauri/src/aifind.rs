// Bauteil mit KI anlegen, Teil 3: Vorarbeit ohne KI, damit eine Neuanlage weniger Token braucht.
// Das Programm ordnet das Bauteil anhand der LCSC-Kategorie ein, sucht das ähnlichste Symbol und passende
// Footprints, wählt die wichtigen Seiten des Datenblatts und kürzt Texte, bevor sie an die KI gehen.
use crate::aipart::{self, arg, children, second_arg};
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
fn params(lcsc: &Value) -> Vec<(String, String)> {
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
    let mut score = if have[at] == *family { 30 } else { 18 };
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
    for d in want.iter().filter(|w| w.contains('X') && w.starts_with(|c: char| c.is_ascii_digit())) {
        score += if have.contains(d) { 15 } else { -10 };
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
// Vorlage für einen ungepolten Zweipoler: Symbol, Footprint und 3D-Modell werden unverändert übernommen
#[derive(Clone, Debug)]
pub struct Simple {
    pub library: String,
    pub symbol: String,
    pub footprint: String,
    pub size: String,
    pub fields: Vec<(String, String)>, // Felder der Vorlage, die die KI ausfüllt
    pub copied: Vec<(String, String)>, // Felder, die das Programm aus der Vorlage übernimmt
    pub names: Vec<String>,            // Symbolnamen derselben Baugröße
    pub sheets: Vec<String>,           // vorhandene Datenblätter der Bibliothek
}

#[derive(Default)]
pub struct Found {
    pub text: String,         // Abschnitt für die Anfrage
    pub footprint: bool,      // passender Footprint gefunden
    pub symbol: bool,         // Symbol mit gleicher Typreihe gefunden (Library oder KiCad)
    pub simple: Option<Simple>,
    pub makers: Vec<String>,
}

const COPIED: [&str; 3] = ["Reference", "Package", "ki_fp_filters"];

pub fn find(lib: &Path, lcsc: &Value, class: Option<Class>) -> Found {
    let parts: Vec<Part> = library::scan(lib).parts.into_iter().filter(|p| !p.power).collect();
    let (model, maker, package) = (txt(lcsc, "productModel"), txt(lcsc, "brandNameEn"), txt(lcsc, "encapStandard"));
    let mut wanted = format!("{} {} {} {}", txt(lcsc, "catalogName"), txt(lcsc, "productIntroEn"), package, maker);
    for (_, v) in params(lcsc) {
        wanted.push(' ');
        wanted.push_str(&v);
    }
    let wanted = words(&wanted);
    let own_lib = class.and_then(|c| aipart::libraries(lib).into_iter().find(|l| l.eq_ignore_ascii_case(c.lib)));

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
    f.simple = simple(lib, lcsc, class, own_lib.as_deref(), &package, &parts, &ranked);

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

    // Footprints: Library, dann KiCad
    let mut own: Vec<(i32, String)> = aipart::own_footprints(lib)
        .into_iter()
        .map(|(l, n)| (footprint_score(&n, &package, class) + if own_lib.as_deref() == Some(l.as_str()) { 3 } else { 0 }, format!("{}:{}", l, n)))
        .filter(|x| x.0 > 3)
        .collect();
    let mut kicad: Vec<(i32, String)> = aipart::kicad_footprints().into_iter().map(|(l, n)| (footprint_score(&n, &package, class), format!("{}:{}", l, n))).filter(|x| x.0 > 0).collect();
    let has_own = !own.is_empty();
    for (v, what, read) in [(&mut own, "Library", true), (&mut kicad, "KiCad", false)] {
        v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        v.truncate(8);
        if v.is_empty() {
            continue;
        }
        f.footprint = true;
        out.push_str(&format!("\nPassende Footprints ({}): {}\n", what, v.iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join(", ")));
        // ein Footprint im Einzelnen genügt; der aus der Library geht vor
        if !read && has_own {
            continue;
        }
        let (l, n) = v[0].1.split_once(':').unwrap_or(("", ""));
        if let Ok(t) = if read { aipart::read_footprint(lib, l, n) } else { aipart::read_kicad_footprint(l, n) } {
            out.push_str(&short_footprint(&t));
        }
    }
    if !f.footprint {
        out.push_str(&format!("\nZum Gehäuse „{}“ hat das Programm keinen Footprint gefunden.\n", package));
    }

    // KiCad-Symbole derselben Typreihe; bei R, C und ähnlichen ist die Vorlage der Library besser
    if class.map(|c| !c.simple).unwrap_or(true) {
        let hits = aipart::kicad_symbols_like(&m);
        if !hits.is_empty() {
            f.symbol = true;
            out.push_str(&format!("\nKiCad-Symbole ähnlicher Typen:\n{}\n", hits.join("\n")));
        }
    }
    f.text = out;
    f
}

fn simple(lib: &Path, lcsc: &Value, class: Option<Class>, own_lib: Option<&str>, package: &str, parts: &[Part], ranked: &[(f64, usize)]) -> Option<Simple> {
    let (class, own_lib, size) = (class.filter(|c| c.simple)?, own_lib?, size_code(package)?);
    let text = format!("{} {} {}", txt(lcsc, "catalogName"), txt(lcsc, "productIntroEn"), txt(lcsc, "productDescEn")).to_lowercase();
    if ["array", "network", "4-terminal", "four terminal", "kelvin", "feedthrough", "feed through", "x2y"].iter().any(|w| text.contains(w)) {
        return None;
    }
    // 0-Ohm-Brücken haben andere Felder als Widerstände
    let zero_text = |t: &str| {
        let t = t.trim().to_lowercase().replace(' ', "");
        matches!(t.as_str(), "0" | "0r" | "0ω" | "0ohm" | "0ohms" | "0mω")
    };
    let zero = params(lcsc).iter().any(|(n, v)| n.to_lowercase().contains("resistance") && zero_text(v));
    let fits = |p: &Part| -> Option<String> {
        if p.library != own_lib || !has_token(prop(p, "Package"), size) || prop(p, "MPN").is_empty() || (class.prefix == "R_" && zero_text(prop(p, "Value")) != zero) {
            return None;
        }
        let (fl, name) = prop(p, "Footprint").split_once(':')?;
        if fl != own_lib || !name.contains(size) {
            return None;
        }
        let two = |v: BTreeSet<String>| v.len() == 2 && v.contains("1") && v.contains("2");
        let block = aipart::symbol_block(lib, own_lib, &p.symbol).ok()?;
        let fp = aipart::read_footprint(lib, own_lib, name).ok()?;
        let own = sub(&block, "extends").is_none() && two(aipart::pins_of(&block).into_iter().map(|x| x.0).collect()) && two(aipart::pads_of(&fp));
        own.then(|| name.to_string())
    };
    let (p, footprint) = ranked.iter().map(|x| &parts[x.1]).find_map(|p| Some((p, fits(p)?)))?;
    let block = aipart::symbol_block(lib, own_lib, &p.symbol).ok()?;
    let (mut fields, mut copied) = (Vec::new(), Vec::new());
    for (_, x) in children(&block).into_iter().filter(|(h, _)| *h == "property") {
        let (k, v) = (arg(x), second_arg(x));
        if aipart::is_program_field(&k) || aipart::is_other_source(&k) {
            continue;
        }
        if COPIED.contains(&k.as_str()) && !v.is_empty() { &mut copied } else { &mut fields }.push((k, v));
    }
    let names = ranked.iter().map(|x| &parts[x.1]).filter(|q| q.library == own_lib && has_token(prop(q, "Package"), size)).take(8).map(|q| format!("{} ({} {})", q.symbol, prop(q, "Manufacturer"), prop(q, "MPN"))).collect();
    Some(Simple { library: own_lib.into(), symbol: p.symbol.clone(), footprint, size: size.into(), fields, copied, names, sheets: aipart::sheets(lib, own_lib) })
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
const GROUPS: [(&str, usize, &[&str]); 4] = [
    ("Pinbelegung", 3, &["pin configuration", "pin description", "pin assignment", "pin function", "pin definition", "pinout", "pin name", "terminal function", "pinning", "引脚", "管脚"]),
    ("Kenndaten", 3, &["electrical characteristics", "absolute maximum", "maximum ratings", "recommended operating", "electrical specification", "thermal characteristics", "电气", "极限", "特性"]),
    ("Gehäuse und Lötpad", 4, &["package outline", "package dimension", "package information", "outline dimension", "mechanical data", "mechanical dimension", "land pattern", "recommended footprint", "solder pad", "pad layout", "recommended pad", "footprint", "soldering footprint", "封装", "尺寸", "外形"]),
    ("Bestellnummern", 1, &["ordering information", "order information", "ordering code", "part numbering", "how to order", "selection guide", "订购"]),
];

// Text je Seite; leer, wenn das PDF keinen lesbaren Text hat
pub fn page_texts(p: &Path) -> Vec<String> {
    let start = std::time::Instant::now();
    let Ok(d) = lopdf::Document::load(p) else { return Vec::new() };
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
pub fn pick_pages(texts: &[String], pages: usize, package: &str, model: &str) -> (Vec<usize>, String) {
    let mut chosen: BTreeSet<usize> = BTreeSet::from([1]);
    if texts.len() != pages {
        // kein lesbarer Text: vorn stehen Pinbelegung und Kenndaten, hinten das Gehäuse
        chosen.extend(1..=8.min(pages));
        chosen.extend(pages.saturating_sub(3).max(1)..=pages);
        return (chosen.into_iter().collect(), String::new());
    }
    let low: Vec<String> = texts.iter().map(|t| t.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    let (pk, md) = (package.to_lowercase(), model.to_lowercase());
    // Inhaltsverzeichnisse nennen alle Stichwörter
    let toc = |t: &str| t.matches(". . . .").count() + t.matches(".....").count() >= 5;
    let mut later: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (name, max, keys) in GROUPS {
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
