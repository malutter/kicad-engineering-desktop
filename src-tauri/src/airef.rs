// Bauteil mit KI anlegen, Teil 12: Referenzpräfix (Q, R, U …). Er steht je Kategorie in den MD-Dateien und wird vom
// Programm eingetragen, nicht von der KI. Die mitgelieferten Vorlagen enthalten nur den Platzhalter „<Reference>“.
use crate::aifind::Class;
use crate::aimd;
use crate::aipart::{self, Field, PartSpec};
use serde_json::Value;
use std::path::Path;

const OTHER: &str = "Sonstiges";

// gültiger Präfix ohne angehängte Nummer („Q1“, „Q?“ -> „Q“); None bei leerem Wert oder Platzhalter
pub fn clean(v: &str) -> Option<String> {
    let p = v.trim().trim_end_matches(|c: char| c.is_ascii_digit() || c == '?' || c == '*');
    (!p.is_empty() && p.len() <= 5 && p.chars().all(|c| c.is_ascii_alphabetic())).then(|| p.to_uppercase())
}

fn category_of(library: &str) -> Option<&'static str> {
    aimd::categories().find(|c| *c != OTHER && c.eq_ignore_ascii_case(library.trim()))
}

// Präfix einer Kategorie: zuerst nach Stichwörtern der LCSC-Kategorie (genaue Kategorie, dann Oberkategorie), sonst der feste
fn of_category(category: &str, lcsc: &Value) -> Option<String> {
    let (fixed, words) = aimd::references(category);
    let hits = |k: &str| -> Vec<&String> {
        let t = lcsc[k].as_str().unwrap_or("").to_lowercase();
        words.iter().filter(|(_, w)| w.iter().any(|w| t.contains(w.as_str()))).map(|(p, _)| p).collect()
    };
    if let Some(p) = hits("catalogName").first() {
        return Some(p.to_string());
    }
    // Die Oberkategorie nennt oft mehrere Bauteilarten („Crystals, Oscillators, Resonators“) und zählt nur, wenn sie eindeutig ist
    match hits("parentCatalogName").as_slice() {
        [p] => Some(p.to_string()),
        _ => fixed,
    }
}

// Präfix für ein neues Bauteil
//   library: Zielbibliothek, own: Präfixe der Symbole darin, ai: Angabe der KI oder des Vorlagensymbols
pub fn decide(library: &str, class: Option<Class>, lcsc: &Value, own: &[String], ai: Option<&str>) -> Option<String> {
    // Transistor, Diode, Widerstand …: Die Kategorie legt ihn fest, auch in einer eigenen Bibliothek
    if let Some(p) = category_of(library).and_then(|c| of_category(c, lcsc)) {
        return Some(p);
    }
    let by_class = class.and_then(|c| of_category(if c.lib.is_empty() { OTHER } else { c.lib }, lcsc));
    let ic = class.is_some_and(|c| c.ic);
    if by_class.is_some() && !ic {
        return by_class;
    }
    // ICs erkennt das Programm an sehr allgemeinen Wörtern: In einer eigenen Bibliothek gehen deren Symbole und die KI vor
    let mut used: Vec<String> = own.iter().filter_map(|v| clean(v)).collect();
    used.sort();
    used.dedup();
    if used.len() == 1 {
        return used.pop();
    }
    ai.and_then(clean).or(by_class)
}

// Trägt den Präfix ein. Nur bei unbekannter Bauteilart zählt die Angabe der KI, dann die des Vorlagensymbols;
// ohne beides bleibt das Feld leer, und die Prüfung fragt die KI danach.
pub fn apply(lib: &Path, class: Option<Class>, lcsc: &Value, s: &mut PartSpec) {
    let given = s.fields.iter().find(|f| f.name.trim() == "Reference").and_then(|f| clean(&f.value));
    let ai = given.or_else(|| aipart::symbol_block(lib, s.style_library.trim(), s.style_symbol.trim()).ok().and_then(|b| aipart::property(&b, "Reference")));
    let own = aipart::references(lib, s.library.trim());
    s.omitted_fields.retain(|x| x.trim() != "Reference");
    s.fields.retain(|f| f.name.trim() != "Reference");
    if let Some(value) = decide(&s.library, class, lcsc, &own, ai.as_deref()) {
        s.fields.insert(0, Field { name: "Reference".into(), value });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aifind::classify;
    use serde_json::json;

    fn get(library: &str, name: &str, parent: &str, own: &[&str], ai: Option<&str>) -> Option<String> {
        let l = json!({ "catalogName": name, "parentCatalogName": parent });
        let own: Vec<String> = own.iter().map(|x| x.to_string()).collect();
        decide(library, classify(&l), &l, &own, ai)
    }

    #[test]
    fn only_real_prefixes_count() {
        for (v, want) in [("Q", Some("Q")), ("Q?", Some("Q")), ("fb12", Some("FB")), ("<Reference>", None), ("", None), ("~", None), ("n/a", None), ("see datasheet", None), ("REF**", Some("REF"))] {
            assert_eq!(clean(v).as_deref(), want, "{}", v);
        }
    }

    #[test]
    fn every_category_has_a_prefix() {
        for c in aimd::categories().filter(|c| *c != OTHER) {
            let want = match c {
                "Widerstand" | "Shunt" => "R",
                "Kondensator" | "ELKO" => "C",
                "Sicherung" => "F",
                "Ferrit" => "FB",
                "Diode" | "LED" => "D",
                "Transistor" => "Q",
                "Taktgeber" => "Y",
                "Taster" => "SW",
                "Batterie" => "BT",
                "Steckverbinder" => "J",
                "Spannungsregler" | "Microcontroller" | "Peripherie" => "U",
                x => panic!("Kategorie {} ohne Prüfung", x),
            };
            // auch wenn das Vorlagensymbol nur den Platzhalter enthält oder die KI etwas anderes angibt
            for ai in [None, Some("<Reference>"), Some("X9")] {
                assert_eq!(get(c, "", "", &["<Reference>"], ai).as_deref(), Some(want), "{}", c);
            }
        }
    }

    // DMN3300U (C461020): neue Bibliothek, Vorlage „N-Kanal“, keine Angabe der KI
    #[test]
    fn transistors_are_always_q() {
        for l in ["Transistor", "transistor", "MOSFETs"] {
            for name in ["MOSFETs", "Bipolar (BJT)", "IGBT Transistors / Modules", "Darlington Transistors"] {
                assert_eq!(get(l, name, "Transistors/Thyristors", &[], Some("U")).as_deref(), Some("Q"), "{} {}", l, name);
            }
        }
    }

    #[test]
    fn prefix_follows_the_kind_of_part() {
        let parent = "Crystals, Oscillators, Resonators";
        for (name, want) in [("Crystals", "Y"), ("Ceramic Resonators", "Y"), ("Oscillators", "X"), ("Temperature Compensated Crystal Oscillators (TCXO)", "X"), ("", "Y")] {
            assert_eq!(get("Taktgeber", name, parent, &["Y"], None).as_deref(), Some(want), "{}", name);
        }
        for (name, want) in [("Power Inductors", "L"), ("Common Mode Filters", "FL"), ("Power Relays", "K"), ("Power Transformers", "T"), ("Buzzers", "BZ")] {
            assert_eq!(get("Neu", name, "", &[], None).as_deref(), Some(want), "{}", name);
        }
    }

    #[test]
    fn own_libraries_of_ics_keep_their_prefix() {
        assert_eq!(get("Module", "Motor Driver ICs", "", &["A", "A"], Some("U")).as_deref(), Some("A"));
        assert_eq!(get("Module", "Motor Driver ICs", "", &["A", "U"], Some("IC1")).as_deref(), Some("IC"));
        assert_eq!(get("Module", "Motor Driver ICs", "", &[], Some("<Reference>")).as_deref(), Some("U"));
        // unbekannte Art ohne Angabe: Die KI muss den Präfix nennen
        assert_eq!(get("Neu", "Unbekannt", "", &[], Some("<Reference>")), None);
        assert_eq!(get("Neu", "Unbekannt", "", &[], Some("m")).as_deref(), Some("M"));
    }
}
