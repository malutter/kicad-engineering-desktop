// Bauteil mit KI anlegen, Teil 8: Arbeitsanweisungen. Eine Hauptdatei, je Kategorie eine Datei, dazu die Anleitungen zum
// Zeichnen und zur weiteren Bezugsquelle. Die KI bekommt nur die Teile, die sie für das Bauteil braucht.

// ab hier folgen Vorlagen, die nur das Programm braucht
const END: &str = "<!-- ENDE DES TEILS FÜR DIE KI -->";

macro_rules! md {
    ($($n:literal),* $(,)?) => { [$(($n, include_str!(concat!("../../ai/", $n)))),*] };
}

const FILES: [(&str, &str); 23] = md![
    "00_Haupt.md",
    "kategorien/01_Widerstand.md",
    "kategorien/02_Kondensator.md",
    "kategorien/03_ELKO.md",
    "kategorien/04_Shunt.md",
    "kategorien/05_Sicherung.md",
    "kategorien/06_Ferrit.md",
    "kategorien/07_Diode.md",
    "kategorien/08_LED.md",
    "kategorien/09_Transistor.md",
    "kategorien/10_Taktgeber.md",
    "kategorien/11_Taster.md",
    "kategorien/12_Batterie.md",
    "kategorien/13_Steckverbinder.md",
    "kategorien/14_Spannungsregler.md",
    "kategorien/15_Microcontroller.md",
    "kategorien/16_Peripherie.md",
    "kategorien/17_Sonstiges.md",
    "zeichnen/Symbol_zeichnen.md",
    "zeichnen/Pins_anordnen.md",
    "zeichnen/Footprint_zeichnen.md",
    "zeichnen/3D-Modell_zeichnen.md",
    "Weitere_Quelle.md",
];

fn load(name: &str) -> String {
    FILES.iter().find(|f| f.0 == name).map(|f| f.1.replace("\r\n", "\n")).unwrap_or_default()
}

fn for_ai(name: &str) -> String {
    let t = load(name);
    t.split(END).next().unwrap_or("").trim().to_string()
}

pub fn main() -> String {
    for_ai("00_Haupt.md")
}

fn category_file(lib: &str) -> &'static str {
    FILES.iter().map(|f| f.0).find(|n| n.starts_with("kategorien/") && n.trim_end_matches(".md").rsplit('_').next() == Some(lib)).unwrap_or("kategorien/17_Sonstiges.md")
}

pub fn category(lib: &str) -> String {
    let t = for_ai(category_file(lib));
    if matches!(lib, "Spannungsregler" | "Microcontroller" | "Peripherie") {
        return format!("{}\n\n{}", t, for_ai("zeichnen/Pins_anordnen.md"));
    }
    t
}

pub fn drawing(symbol: bool, footprint: bool) -> String {
    let mut v = Vec::new();
    if symbol {
        v.push(for_ai("zeichnen/Symbol_zeichnen.md"));
    }
    if footprint {
        v.push(for_ai("zeichnen/Footprint_zeichnen.md"));
        v.push(for_ai("zeichnen/3D-Modell_zeichnen.md"));
    }
    v.join("\n\n")
}

// Zeichenregeln ohne den Ablauf der Neuanlage; what: Symbol oder Footprint
pub fn drawing_rules(what: &str) -> String {
    let t = crate::aifind::md_without(&for_ai(&format!("zeichnen/{}_zeichnen.md", what)), &["Ablauf"]);
    if what == "Symbol" { format!("{}\n\n{}", t, for_ai("zeichnen/Pins_anordnen.md")) } else { t }
}

pub fn source() -> String {
    for_ai("Weitere_Quelle.md")
}

// Symbolvorlagen einer Kategorie: (Überschrift, S-Ausdruck)
pub fn templates(lib: &str) -> Vec<(String, String)> {
    let t = load(category_file(lib));
    let Some((_, t)) = t.split_once(END) else { return Vec::new() };
    t.split("\n### ")
        .skip(1)
        .filter_map(|s| {
            let title = s.lines().next()?.trim().to_string();
            let body = s.split("```").nth(1)?.trim().to_string();
            body.starts_with("(symbol ").then_some((title, body))
        })
        .collect()
}

// Referenzpräfix einer Kategorie: der feste aus der Kopfzeile („Referenz `Q`“) und die Zeilen der Tabelle „Referenz“
// mit Stichwörtern der LCSC-Kategorie, z. B. X zu „oscillator“
pub fn references(lib: &str) -> (Option<String>, Vec<(String, Vec<String>)>) {
    let t = load(category_file(lib));
    let tick = |x: &str| x.split('`').nth(1).and_then(crate::airef::clean);
    let fixed = t.lines().find(|l| l.starts_with("Bibliothek ")).and_then(|l| l.split_once("Referenz ")).and_then(|x| tick(x.1));
    let table = t.split("\n## Referenz\n").nth(1).unwrap_or("").split("\n## ").next().unwrap_or("");
    let rows = table
        .lines()
        .filter_map(|l| {
            let mut c = l.trim().trim_matches('|').split('|').map(str::trim);
            let p = c.next().and_then(tick)?;
            Some((p, c.next()?.split(',').map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()).collect()))
        })
        .collect();
    (fixed, rows)
}

// Kategorien mit eigener Datei, also „Transistor“ zu „09_Transistor.md“
pub fn categories() -> impl Iterator<Item = &'static str> {
    FILES.iter().filter(|f| f.0.starts_with("kategorien/")).filter_map(|f| f.0.trim_end_matches(".md").rsplit('_').next())
}
