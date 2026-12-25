// Bauteil mit KI anlegen, Teil 8: Arbeitsanweisungen. Eine Hauptdatei, je Kategorie eine Datei, dazu die Anleitungen zum
// Zeichnen und zur weiteren Bezugsquelle. Die KI bekommt nur die Teile, die sie für das Bauteil braucht.
// In den Einstellungen lässt sich ein eigener Ordner wählen: Gleichnamige Dateien darin ersetzen die mitgelieferten.
use crate::env;
use std::fs;
use std::path::{Path, PathBuf};

const SET_DIR: &str = "AiMdDir";
// ab hier folgen Vorlagen, die nur das Programm braucht
const END: &str = "<!-- ENDE DES TEILS FÜR DIE KI -->";

macro_rules! md {
    ($($n:literal),* $(,)?) => { [$(($n, include_str!(concat!("../../ai/", $n)))),*] };
}

const FILES: [(&str, &str); 22] = md![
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
    "zeichnen/Footprint_zeichnen.md",
    "zeichnen/3D-Modell_zeichnen.md",
    "Weitere_Quelle.md",
];

pub fn dir() -> String {
    env::get_setting(SET_DIR).unwrap_or_default().trim().to_string()
}

pub fn set_dir(path: &str) -> Result<(), String> {
    let p = path.trim();
    if !p.is_empty() {
        check(Path::new(p))?;
    }
    env::set_setting(SET_DIR, p);
    Ok(())
}

// Ordner lesbar und mindestens eine der Dateien darin?
fn check(d: &Path) -> Result<(), String> {
    if !d.is_dir() {
        return Err(format!("{}: Den Ordner gibt es nicht.", d.display()));
    }
    let own: Vec<PathBuf> = FILES.iter().map(|f| d.join(f.0)).filter(|p| p.is_file()).collect();
    if own.is_empty() {
        return Err(format!("{}: In diesem Ordner liegt keine der MD-Dateien (z. B. 00_Haupt.md).", d.display()));
    }
    own.iter().try_for_each(|p| read(p).map(|_| ()))
}

pub fn ok() -> Result<(), String> {
    let d = dir();
    if d.is_empty() { Ok(()) } else { check(Path::new(&d)) }
}

fn read(p: &Path) -> Result<String, String> {
    let b = fs::read(p).map_err(|e| format!("{}: {}", p.display(), e))?;
    let t = String::from_utf8(b).map_err(|_| format!("{}: Die Datei ist kein Text in UTF-8.", p.display()))?;
    let t = t.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    if t.trim().is_empty() {
        return Err(format!("{}: Die Datei ist leer.", p.display()));
    }
    if t.len() > 400_000 {
        return Err(format!("{}: Die Datei ist zu groß.", p.display()));
    }
    Ok(t)
}

fn load(name: &str) -> String {
    let d = dir();
    let own = Path::new(&d).join(name);
    if !d.is_empty() && own.is_file() {
        if let Ok(t) = read(&own) {
            return t;
        }
    }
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
    for_ai(category_file(lib))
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

// Vorlage „<Kategorie>: <Überschrift>“
pub fn template(name: &str) -> Option<String> {
    let (lib, title) = name.split_once(':')?;
    templates(lib.trim()).into_iter().find(|t| t.0 == title.trim()).map(|t| t.1)
}

// alle Dateien hintereinander, für die Anzeige in den Einstellungen
pub fn all() -> Vec<(String, String)> {
    FILES.iter().map(|f| (f.0.to_string(), load(f.0))).collect()
}

// mitgelieferte Dateien in einen Ordner schreiben, als Ausgangspunkt für eigene; vorhandene bleiben unverändert
pub fn export(to: &str) -> Result<usize, String> {
    let d = Path::new(to.trim());
    if !d.is_dir() {
        return Err(format!("{}: Den Ordner gibt es nicht.", d.display()));
    }
    let mut n = 0;
    for (name, text) in FILES {
        let p = d.join(name);
        if p.exists() {
            continue;
        }
        if let Some(x) = p.parent() {
            fs::create_dir_all(x).map_err(|e| format!("{}: {}", x.display(), e))?;
        }
        fs::write(&p, text).map_err(|e| format!("{}: {}", p.display(), e))?;
        n += 1;
    }
    Ok(n)
}
