// Bauteil mit KI anlegen, Teil 11: feste Schaltzeichen. Transistoren, Dioden und LEDs sehen immer gleich aus. Das Symbol
// kommt deshalb aus der Kategoriedatei, die Pinnummern aus dem Datenblatt.
use crate::aimd;
use crate::aipart::{arg, children, esc, Pin, PartSpec, TEMPLATE};
use std::collections::{BTreeMap, BTreeSet};

pub struct Template {
    pub category: String,
    pub title: String,
    pub block: String,
}

impl Template {
    pub fn label(&self) -> String {
        format!("{}: {}", self.category, self.title)
    }
}

// Kategorien mit festem Schaltzeichen, dort nie ein Kasten mit Pins
pub fn fixed(category: &str) -> bool {
    matches!(category, "Transistor" | "Diode" | "LED")
}

fn plain(t: &str) -> String {
    t.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

// Vorlage zu Bibliothek und Name, so wie die KI beides einträgt: „Vorlage“ + „Transistor: N-Kanal“, „Transistor“ + „N-Kanal“ oder nur der Name
pub fn find(library: &str, name: &str) -> Option<Template> {
    let strip = |t: &str| t.trim().trim_matches(':').trim().strip_prefix(TEMPLATE).map(|r| r.trim_start_matches([':', ' ']).to_string()).unwrap_or_else(|| t.trim().trim_matches(':').trim().to_string());
    let (l, n) = (strip(library), strip(name));
    if plain(&n).is_empty() {
        return None;
    }
    let mut same_title = Vec::new();
    for c in aimd::categories() {
        for (title, block) in aimd::templates(c) {
            let full = format!("{}{}", plain(c), plain(&title));
            if plain(&n) == full || plain(&format!("{}{}", l, n)) == full {
                return Some(Template { category: c.into(), title, block });
            }
            if plain(&n) == plain(&title) {
                same_title.push(Template { category: c.into(), title, block });
            }
        }
    }
    if same_title.len() == 1 { same_title.pop() } else { None }
}

// Namen aller Vorlagen einer Kategorie
pub fn titles(category: &str) -> Vec<String> {
    aimd::templates(category).into_iter().map(|t| t.0).collect()
}

// Anschluss der Vorlage zu einem Pinnamen aus dem Datenblatt: „Gate“ -> G, „Drain (Tab)“ -> D. None: nicht eindeutig
fn role(name: &str, roles: &[String]) -> Option<String> {
    let mut found: BTreeSet<&String> = BTreeSet::new();
    let upper = name.to_uppercase();
    for w in upper.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        let digits = w.trim_start_matches(char::is_alphabetic);
        let (word, digits) = (&w[..w.len() - digits.len()], digits);
        let short = match word {
            "GATE" => "G",
            "DRAIN" => "D",
            "SOURCE" => "S",
            "BASE" => "B",
            "COLLECTOR" | "KOLLEKTOR" => "C",
            "EMITTER" => "E",
            "ANODE" => "A",
            "CATHODE" | "KATHODE" | "CATHODES" => "K",
            "TAB" | "PIN" | "PAD" | "EP" | "EXPOSED" | "THERMAL" | "HEATSINK" if digits.is_empty() => continue,
            x => x,
        };
        let key = format!("{}{}", short, digits);
        let hit = roles.iter().find(|r| **r == key).or_else(|| roles.iter().find(|r| short == "C" && **r == format!("K{}", digits)));
        found.insert(hit?);
    }
    if found.len() == 1 { found.first().map(|x| x.to_string()) } else { None }
}

fn is_nc(name: &str) -> bool {
    matches!(plain(name).as_str(), "nc" | "noconnection" | "notconnected" | "noconnect")
}

fn pin_nodes(block: &str) -> Vec<String> {
    children(block).into_iter().filter(|(h, _)| *h == "symbol").flat_map(|(_, x)| children(x).into_iter().filter(|(h, _)| *h == "pin").map(|(_, p)| p.to_string()).collect::<Vec<_>>()).collect()
}

fn field(pin: &str, k: &str) -> String {
    children(pin).into_iter().find(|(h, _)| *h == k).map(|(_, x)| arg(x)).unwrap_or_default()
}

// Pinnummern aus dem Datenblatt in die Vorlage einsetzen. Mehrere Pins eines Anschlusses liegen verdeckt übereinander.
// pads: Pads des Footprints; steht das Datenblatt für ein gemeinsames Pad auf mehreren Nummern, bleiben nur die vorhandenen
pub fn numbered(t: &Template, pins: &[Pin], pads: &BTreeSet<String>) -> Result<String, String> {
    let nodes = pin_nodes(&t.block);
    let roles: Vec<String> = nodes.iter().map(|p| field(p, "name")).collect();
    // ohne Polung bleiben die Nummern der Vorlage
    if !fixed(&t.category) || roles.iter().any(|r| r == "~") {
        return Ok(t.block.clone());
    }
    let list = roles.join(", ");
    let mut numbers: Vec<(String, String)> = Vec::new();
    for p in pins.iter().filter(|p| !is_nc(&p.name)) {
        let r = role(&p.name, &roles).ok_or_else(|| format!("datasheet_pins: Pin {} („{}“) passt zu keinem Anschluss der Vorlage „{}“ ({}). Jeden Pin mit genau einem dieser Namen angeben, unbelegte mit NC. Hat das Bauteil andere Anschlüsse, eine andere Vorlage nehmen.", p.number, p.name, t.title, list))?;
        for n in crate::aipart::expand_number(p.number.trim()) {
            if !numbers.iter().any(|x| x.1 == n) {
                numbers.push((r.clone(), n));
            }
        }
    }
    let mut out = t.block.clone();
    for (node, r) in nodes.iter().zip(&roles) {
        let mine: Vec<&String> = numbers.iter().filter(|x| &x.0 == r).map(|x| &x.1).collect();
        if mine.is_empty() {
            return Err(format!("datasheet_pins: Der Anschluss {} fehlt. Die Vorlage „{}“ braucht {}.", r, t.title, list));
        }
        let with_pad: Vec<&String> = mine.iter().copied().filter(|n| pads.contains(*n)).collect();
        let mut mine = if with_pad.is_empty() { mine } else { with_pad };
        mine.sort_by_key(|n| crate::aipart::pin_key(n));
        let old = field(node, "number");
        let copies: Vec<String> = mine
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let x = node.replacen(&format!("(number \"{}\"", esc(&old)), &format!("(number \"{}\"", esc(n)), 1);
                if i == 0 { x } else { x.replacen("(name ", "(hide yes)\n\t\t\t\t(name ", 1).replacen("(pin input ", "(pin passive ", 1) }
            })
            .collect();
        out = out.replacen(node.as_str(), &copies.join("\n\t\t\t"), 1);
    }
    Ok(out)
}

// Pins, deren Anschluss im Symbol einem anderen im Datenblatt entspricht; nur bei Symbolen mit den Anschlüssen eines Transistors oder einer Diode
pub fn contradictions(pins: &[(String, String)], sheet: &BTreeMap<String, String>) -> Vec<String> {
    let roles: Vec<String> = pins.iter().map(|p| p.1.clone()).collect::<BTreeSet<_>>().into_iter().collect();
    if roles.len() < 2 || !roles.iter().all(|r| matches!(r.as_str(), "G" | "D" | "S" | "B" | "C" | "E" | "K" | "A")) {
        return Vec::new();
    }
    pins.iter()
        .filter_map(|(n, r)| {
            let d = sheet.get(n)?;
            role(d, &roles).filter(|x| x != r).map(|_| format!("{} ({}, laut Datenblatt {})", n, r, d))
        })
        .collect()
}

// Vorlage, die sicher zum Bauteil passt; about: Angaben von LCSC und Felder der KI, klein geschrieben
pub fn fitting(category: &str, about: &str, pins: &[Pin]) -> Option<Template> {
    let has = |w: &[&str]| w.iter().any(|x| about.contains(x));
    let one = |a: bool, b: bool, x: &'static str, y: &'static str| match (a, b) {
        (true, false) => Some(x),
        (false, true) => Some(y),
        _ => None,
    };
    let two = pins.iter().filter(|p| !is_nc(&p.name)).count() == 2;
    let title = match category {
        "Transistor" if has(&["jfet", "igbt", "darlington", "digital transistor", "pre-biased", "prebiased", "dual ", "array", "half bridge", "half-bridge"]) => None,
        "Transistor" => one(has(&["n-channel", "n-kanal", "n channel"]), has(&["p-channel", "p-kanal", "p channel"]), "N-Kanal", "P-Kanal").or_else(|| one(has(&["npn"]), has(&["pnp"]), "NPN", "PNP")),
        "Diode" if !two || has(&["photodiode", "varactor", "varicap", "tunnel", "diac"]) => None,
        "Diode" if has(&["schottky"]) => Some("Schottky, zweipolig"),
        "Diode" if has(&["tvs", "esd protection", "electrostatic"]) => one(has(&["bidirectional"]), has(&["unidirectional"]), "TVS, bidirektional", "TVS, unidirektional"),
        "Diode" if has(&["zener"]) => Some("Zener, zweipolig"),
        "Diode" if has(&["rectifier", "switching diode", "general purpose", "fast recovery"]) => Some("Gleichrichter, zweipolig"),
        "LED" if two && !has(&["rgb", "infrared receiver"]) => Some("Einfarbig"),
        _ => None,
    }?;
    let t = find(category, title)?;
    // nur mit einer Pinbelegung, die ganz zur Vorlage passt
    numbered(&t, pins, &BTreeSet::new()).is_ok().then_some(t)
}

// Setzt die Vorlage ein, wo die KI einen Kasten, eine eigene Zeichnung oder ein KiCad-Symbol abgibt. Ergebnis: Name der Vorlage
pub fn enforce(s: &mut PartSpec, category: &str, about: &str) -> Option<String> {
    if !fixed(category) || !matches!(s.graphics.source.as_str(), "pins" | "custom" | "kicad") {
        return None;
    }
    let own: String = s.fields.iter().filter(|f| matches!(f.name.trim(), "Polarity" | "Description" | "ki_keywords")).map(|f| format!(" {}", f.value)).collect();
    let t = fitting(category, &format!("{}{}", about, own).to_lowercase(), &s.datasheet_pins)?;
    s.graphics = crate::aipart::Graphics { source: "template".into(), symbol: t.label(), ..Default::default() };
    Some(t.label())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aipart::pins_of;

    fn pins(list: &[(&str, &str)]) -> Vec<Pin> {
        list.iter().map(|(n, x)| Pin { number: n.to_string(), name: x.to_string() }).collect()
    }

    fn pads(list: &[&str]) -> BTreeSet<String> {
        list.iter().map(|x| x.to_string()).collect()
    }

    fn numbers(block: &str) -> Vec<(String, String)> {
        let mut v = pins_of(block);
        v.sort();
        v
    }

    #[test]
    fn every_template_is_found_under_each_spelling() {
        let mut n = 0;
        for c in aimd::categories() {
            for t in titles(c) {
                for (l, s) in [(TEMPLATE, format!("{}: {}", c, t)), (c, t.clone()), ("", format!("{}: {}: {}", TEMPLATE, c, t)), (TEMPLATE, format!("{}:{}", c, t)), (c, format!("{}: {}", c, t))] {
                    let x = find(l, &s).unwrap_or_else(|| panic!("{} | {}", l, s));
                    assert_eq!((x.category.as_str(), &x.title), (c, &t));
                }
                n += 1;
            }
        }
        assert!(n >= 25, "{}", n);
        assert!(find(TEMPLATE, "Transistor: gibt es nicht").is_none());
        assert_eq!(find("", "N-Kanal").unwrap().category, "Transistor");
    }

    // C461020 aus dem Fehlerbild: 1 G, 2 S, 3 D
    #[test]
    fn mosfet_gets_its_numbers() {
        let t = find("Transistor", "N-Kanal").unwrap();
        let b = numbered(&t, &pins(&[("1", "Gate"), ("2", "S"), ("3", "Drain (Tab)")]), &pads(&["1", "2", "3"])).unwrap();
        assert_eq!(numbers(&b), numbers(&t.block));
        assert!(!b.contains("(rectangle") && b.contains("(circle"));
        let b = numbered(&t, &pins(&[("1", "G"), ("2", "D"), ("3", "S")]), &pads(&["1", "2", "3"])).unwrap();
        assert_eq!(numbers(&b), [("1", "G"), ("2", "D"), ("3", "S")].map(|(a, b)| (a.to_string(), b.to_string())));
    }

    #[test]
    fn several_pins_are_stacked() {
        let t = find("Transistor", "N-Kanal").unwrap();
        let dfn = pins(&[("1", "S"), ("2", "S"), ("3", "S"), ("4", "G"), ("5", "D"), ("6", "D"), ("7", "D"), ("8", "D")]);
        let b = numbered(&t, &dfn, &pads(&["1", "2", "3", "4", "5"])).unwrap();
        assert_eq!(numbers(&b), [("1", "S"), ("2", "S"), ("3", "S"), ("4", "G"), ("5", "D")].map(|(a, b)| (a.to_string(), b.to_string())));
        let shown = pin_nodes(&b).iter().filter(|p| !p.contains("(hide yes)")).count();
        assert_eq!(shown, 3);
        let b = numbered(&t, &dfn, &pads(&["1", "2", "3", "4", "5", "6", "7", "8"])).unwrap();
        assert_eq!(pin_nodes(&b).len(), 8);
        crate::aipart::single_list(&b).unwrap();
    }

    #[test]
    fn unclear_pins_are_refused() {
        let t = find("Transistor", "N-Kanal").unwrap();
        for bad in [vec![("1", "G"), ("2", "S")], vec![("1", "G1"), ("2", "S"), ("3", "D")], vec![("1", "G"), ("2", "S/D"), ("3", "D")]] {
            assert!(numbered(&t, &pins(&bad), &BTreeSet::new()).is_err(), "{:?}", bad);
        }
        let d = find("Diode", "Doppelt, gemeinsame Kathode").unwrap();
        assert!(numbered(&d, &pins(&[("1", "Anode 1"), ("2", "A2"), ("3", "K")]), &BTreeSet::new()).is_err());
        assert!(numbered(&d, &pins(&[("1", "Anode1"), ("2", "A2"), ("3", "C")]), &BTreeSet::new()).is_ok());
    }

    #[test]
    fn program_picks_the_template() {
        let gds = pins(&[("1", "G"), ("2", "S"), ("3", "D")]);
        let bec = pins(&[("1", "B"), ("2", "E"), ("3", "C")]);
        let ka = pins(&[("1", "K"), ("2", "A")]);
        let pick = |c: &str, a: &str, p: &[Pin]| fitting(c, a, p).map(|t| t.title);
        assert_eq!(pick("Transistor", "single fets, mosfets type n-channel", &gds).as_deref(), Some("N-Kanal"));
        assert_eq!(pick("Transistor", "p-channel mosfet", &gds).as_deref(), Some("P-Kanal"));
        assert_eq!(pick("Transistor", "n-channel + p-channel", &gds), None);
        assert_eq!(pick("Transistor", "bipolar (bjt) npn", &bec).as_deref(), Some("NPN"));
        assert_eq!(pick("Transistor", "bipolar pnp", &bec).as_deref(), Some("PNP"));
        assert_eq!(pick("Transistor", "npn pre-biased", &bec), None);
        assert_eq!(pick("Transistor", "n-channel igbt", &pins(&[("1", "G"), ("2", "C"), ("3", "E")])), None);
        assert_eq!(pick("Transistor", "n-channel", &bec), None);
        assert_eq!(pick("Diode", "zener diodes", &ka).as_deref(), Some("Zener, zweipolig"));
        assert_eq!(pick("Diode", "tvs bidirectional", &pins(&[("1", "1"), ("2", "2")])).as_deref(), Some("TVS, bidirektional"));
        assert_eq!(pick("Diode", "schottky", &gds), None);
        assert_eq!(pick("LED", "red led", &pins(&[("1", "Anode"), ("2", "Cathode")])).as_deref(), Some("Einfarbig"));
    }

    #[test]
    fn box_becomes_template() {
        let mut s = PartSpec { datasheet_pins: pins(&[("1", "G"), ("2", "S"), ("3", "D")]), ..Default::default() };
        s.graphics.source = "pins".into();
        assert_eq!(enforce(&mut s, "Transistor", "mosfets n-channel").as_deref(), Some("Transistor: N-Kanal"));
        assert_eq!(s.graphics.source, "template");
        s.graphics.source = "pins".into();
        assert!(enforce(&mut s, "Peripherie", "n-channel driver").is_none());
        s.graphics.source = "style".into();
        assert!(enforce(&mut s, "Transistor", "n-channel").is_none());
    }

    // Ganzer Ablauf wie bei C461020: neue Bibliothek Transistor, die KI nennt die Vorlage auf verschiedene Weise
    #[test]
    fn new_transistor_library_from_template() {
        use crate::aipart::{self, prepare_part, write_new, Order};
        let base = std::env::temp_dir().join(format!("ked_template_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let lib = base.join("lib");
        let pad = |n: u8| format!("\n\t(pad \"{}\" smd rect (at {} 0) (size 1 1) (layers \"F.Cu\"))", n, n);
        write_new(&aipart::sym_path(&lib, "Regler"), b"(kicad_symbol_lib\n\t(version 20251024)\n\t(generator \"kicad_symbol_editor\")\n)\n").unwrap();
        write_new(&aipart::fp_path(&lib, "Regler", "SOT-23"), format!("(footprint \"SOT-23\"\n\t(version 20260206)\n\t(layer \"F.Cu\"){}{}{}\n)\n", pad(1), pad(2), pad(3)).as_bytes()).unwrap();
        let o = Order { lib, facts: Default::default(), slot: 1, target: Default::default(), new_library: Some("Transistor".into()), sheet: None, sheet_url: String::new(), stage: base.join("neu"), own: Vec::new() };
        let fields: Vec<serde_json::Value> = [["Reference", "Q"], ["Value", "DMN3300U"], ["Description", "N-Channel MOSFET 30V 2A"], ["MPN", "DMN3300U-7"], ["Manufacturer", "Diodes Incorporated"], ["Package", "SOT-23"], ["Polarity", "N-Channel"], ["ki_keywords", "Q transistor"], ["ki_fp_filters", "SOT-23*"]].iter().map(|x| serde_json::json!({ "name": x[0], "value": x[1] })).collect();
        let spec = |graphics: serde_json::Value, style: (&str, &str)| -> PartSpec {
            serde_json::from_value(serde_json::json!({
                "library": "Transistor", "symbol_name": "Q_NMOS_DMN3300U", "style_library": style.0, "style_symbol": style.1, "graphics": graphics,
                "fields": fields,
                "footprint": { "source": "library", "library": "Regler", "name": "SOT-23" }, "model": { "source": "none" },
                "datasheet_pins": [{ "number": "1", "name": "G" }, { "number": "2", "name": "S" }, { "number": "3", "name": "D" }]
            }))
            .unwrap()
        };
        let full = (TEMPLATE, "Transistor: N-Kanal");
        for (g, style) in [(serde_json::json!({ "source": "template", "symbol": "N-Kanal" }), full), (serde_json::json!({ "source": "style" }), full), (serde_json::json!({ "source": "style" }), ("Transistor", "N-Kanal")), (serde_json::json!({ "source": "template", "symbol": "Transistor: N-Kanal" }), full)] {
            let mut s = spec(g, style);
            aipart::split_name(&mut s.style_library, &mut s.style_symbol);
            aipart::split_name(&mut s.graphics.library, &mut s.graphics.symbol);
            let d = prepare_part(&o, &s).unwrap_or_else(|e| panic!("{:?}: {}", style, e));
            assert!(d.origin[0].value.contains("Transistor: N-Kanal"), "{}", d.origin[0].value);
            assert!(d.block.contains("(center -0.889 0)") && !d.block.contains("(rectangle") && !d.block.contains('<'), "{}", d.block);
            assert_eq!(d.pins.iter().map(|p| (p.number.as_str(), p.symbol.as_str())).collect::<Vec<_>>(), [("1", "G"), ("2", "S"), ("3", "D")]);
            let value = children(&d.block).into_iter().find(|(h, x)| *h == "property" && arg(x) == "Value").unwrap().1.to_string();
            assert!(value.contains("(at 3.048 0 90)") && !value.contains("(hide yes)"), "{}", value);
        }
        // ohne Angabe der KI, mit Platzhalter oder falschem Buchstaben: Das Programm trägt Q ein
        let lcsc = serde_json::json!({ "catalogName": "MOSFETs", "parentCatalogName": "Transistors/Thyristors" });
        for given in [None, Some("<Reference>"), Some("U")] {
            let mut s = spec(serde_json::json!({ "source": "template", "symbol": "Transistor: N-Kanal" }), full);
            s.fields.retain(|f| f.name != "Reference");
            if let Some(v) = given {
                s.fields.push(aipart::Field { name: "Reference".into(), value: v.into() });
            }
            if given != Some("U") {
                assert!(prepare_part(&o, &s).is_err());
            }
            crate::airef::apply(&o.lib, crate::aifind::classify(&lcsc), &lcsc, &mut s);
            let d = prepare_part(&o, &s).unwrap();
            assert_eq!(aipart::property(&d.block, "Reference").as_deref(), Some("Q"));
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn wrong_pinning_of_a_library_symbol() {
        let s = |v: &[(&str, &str)]| v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        let sym = s(&[("1", "G"), ("2", "S"), ("3", "D")]);
        let sheet = |v| s(v).into_iter().collect::<BTreeMap<_, _>>();
        assert!(contradictions(&sym, &sheet(&[("1", "Gate"), ("2", "Source"), ("3", "Drain")])).is_empty());
        assert_eq!(contradictions(&sym, &sheet(&[("1", "G"), ("2", "D"), ("3", "S")])).len(), 2);
        assert!(contradictions(&s(&[("1", "VIN"), ("2", "S")]), &sheet(&[("1", "GND"), ("2", "D")])).is_empty());
    }
}
