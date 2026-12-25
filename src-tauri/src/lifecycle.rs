// Herkunft des Bauteilstatus und zuletzt automatisch ermittelter Status. Diese Angaben braucht nur das Programm, deshalb
// stehen sie nicht in den Symbolen der Library, sondern in %APPDATA%\KiCadEngineeringDesktop\part_status.txt:
//   Bibliothek:Symbol <Tab> Feld <Tab> Wert
// Der Status selbst („Lifecycle“, „Lifecycle 2“, „Lifecycle 3“) bleibt im Symbol. KED_Status.ps1 liest und schreibt dieselbe Datei.
use crate::extra::{remove_prop, top_symbols};
#[cfg(not(test))]
use crate::env;
use crate::{aipart, libedit, library};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

pub const FIELDS: [&str; 5] = ["Lifecycle Source", "Lifecycle Auto", "Lifecycle Auto Source", "Lifecycle 2 Source", "Lifecycle 3 Source"];
const HEAD: &str = "# Bauteilstatus: Herkunft und zuletzt ermittelter Wert (KiCad Engineering Desktop)";

pub type Entry = BTreeMap<String, String>;
type Store = BTreeMap<String, Entry>;
type Props = Vec<(String, String)>;

static LOCK: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn is_private(field: &str) -> bool {
    FIELDS.contains(&field)
}

fn file() -> PathBuf {
    #[cfg(test)]
    return std::env::temp_dir().join(format!("ked_part_status_{}.txt", std::process::id()));
    #[cfg(not(test))]
    env::app_data_dir().join("part_status.txt")
}

fn key(library: &str, symbol: &str) -> String {
    format!("{}:{}", library, symbol)
}

fn parse(text: &str) -> Store {
    let mut s = Store::new();
    for l in text.trim_start_matches('\u{feff}').lines() {
        let mut c = l.splitn(3, '\t');
        if let (Some(k), Some(f), Some(v)) = (c.next(), c.next(), c.next()) {
            if is_private(f) && !v.trim().is_empty() {
                s.entry(k.to_string()).or_default().insert(f.to_string(), v.trim().to_string());
            }
        }
    }
    s
}

fn load() -> Result<Store, String> {
    let f = file();
    if !f.is_file() {
        return Ok(Store::new());
    }
    fs::read_to_string(&f).map(|t| parse(&t)).map_err(|e| format!("{}: {}", f.display(), e))
}

fn update(change: impl FnOnce(&mut Store)) -> Result<(), String> {
    let _one = lock();
    let old = load()?;
    let mut new = old.clone();
    change(&mut new);
    new.retain(|_, e| !e.is_empty());
    if new == old {
        return Ok(());
    }
    let one_line = |v: &str| v.replace(['\t', '\r', '\n'], " ");
    let mut t = format!("{}\n", HEAD);
    for (k, e) in &new {
        for (f, v) in e {
            t.push_str(&format!("{}\t{}\t{}\n", one_line(k), f, one_line(v)));
        }
    }
    let f = file();
    if let Some(d) = f.parent() {
        fs::create_dir_all(d).map_err(|e| format!("{}: {}", d.display(), e))?;
    }
    let tmp = f.with_extension("neu");
    fs::write(&tmp, t).and_then(|_| fs::rename(&tmp, &f)).map_err(|e| format!("{}: {}", f.display(), e))
}

// Angaben den Feldern eines Bauteils hinzufügen; steht ein Feld noch im Symbol, gilt es
fn fill(props: &mut HashMap<String, String>, e: Option<&Entry>) {
    for (f, v) in e.into_iter().flatten() {
        props.entry(f.clone()).or_insert_with(|| v.clone());
    }
    // „Gesperrt“ setzt nur der Nutzer; ohne Eintrag (z. B. Library von einem anderen PC) bleibt der Status geschützt
    if !props.contains_key("Lifecycle Source") && props.get("Lifecycle").is_some_and(|v| v.trim() == "Gesperrt") {
        props.insert("Lifecycle Source".into(), "Benutzer".into());
    }
}

pub fn overlay(parts: &mut [library::Part]) {
    let _one = lock();
    let s = load().unwrap_or_default();
    for p in parts {
        fill(&mut p.props, s.get(&key(&p.library, &p.symbol)));
    }
}

pub fn get(library: &str, symbol: &str) -> Entry {
    let _one = lock();
    load().unwrap_or_default().remove(&key(library, symbol)).unwrap_or_default()
}

// Eintrag eines Bauteils ersetzen; leer: entfernen
pub fn put(library: &str, symbol: &str, e: Entry) -> Result<(), String> {
    update(|s| {
        s.insert(key(library, symbol), e);
    })
}

pub fn rename(library: &str, old: &str, new: &str) -> Result<(), String> {
    update(|s| {
        if let Some(e) = s.remove(&key(library, old)) {
            s.insert(key(library, new), e);
        }
    })
}

fn change(e: &mut Entry, set: &Props, remove: &[String]) {
    e.retain(|k, _| !remove.contains(k));
    for (k, v) in set {
        if v.trim().is_empty() {
            e.remove(k);
        } else {
            e.insert(k.clone(), v.trim().to_string());
        }
    }
}

pub fn set(items: &[(String, String)], props: &Props, remove: &[String]) -> Result<(), String> {
    if props.is_empty() && !remove.iter().any(|k| is_private(k)) {
        return Ok(());
    }
    update(|s| {
        for (l, n) in items {
            change(s.entry(key(l, n)).or_default(), props, remove);
        }
    })
}

// Eintrag für eine Kopie: Angaben der Vorlage mit den gewünschten Änderungen
pub fn copied(library: &str, symbol: &str, props: &Props, remove: &[String]) -> Entry {
    let mut e = get(library, symbol);
    change(&mut e, props, remove);
    e
}

// (Felder fürs Symbol, Felder für diese Datei)
pub fn split(props: &[(String, String)]) -> (Props, Props) {
    props.iter().cloned().partition(|p| !is_private(&p.0))
}

// Angaben aus einem Symbolblock herausnehmen
pub fn take(block: &mut String) -> Entry {
    let mut e = Entry::new();
    if !block.contains("(property \"Lifecycle ") {
        return e;
    }
    for f in FIELDS {
        if let Some(v) = aipart::property(block, f).filter(|v| !v.trim().is_empty()) {
            e.insert(f.to_string(), v.trim().to_string());
        }
        while remove_prop(block, f) {}
    }
    e
}

// Block mit den Angaben, für den Papierkorb des Programms und für „Rückgängig“
pub fn with_entry(block: &str, e: &Entry) -> String {
    let mut b = block.to_string();
    for (f, v) in e {
        crate::extra::set_prop(&mut b, f, v);
    }
    b
}

// Angaben aus den Symbolen der Library in die Datei übernehmen und dort entfernen (Bibliotheken aus früheren Versionen oder
// von einem anderen PC). Erst sind die Werte gesichert, dann werden die Symboldateien geschrieben. Liefert Fehler je Bibliothek.
pub fn migrate(lib: &Path, backup_dir: &Path) -> Vec<String> {
    let mut errors = Vec::new();
    for name in aipart::libraries(lib) {
        let f = aipart::sym_path(lib, &name);
        let Ok(t) = fs::read_to_string(&f) else { continue };
        if !FIELDS.iter().any(|x| t.contains(&format!("(property \"{}\"", x))) {
            continue;
        }
        let mut out = String::with_capacity(t.len());
        let mut last = 0;
        let mut found: Vec<(String, Entry)> = Vec::new();
        for (sym, a, z) in top_symbols(&t) {
            let mut b = t[a..=z].to_string();
            let e = take(&mut b);
            if b.len() == z + 1 - a {
                continue;
            }
            out.push_str(&t[last..a]);
            out.push_str(&b);
            last = z + 1;
            found.push((sym, e));
        }
        out.push_str(&t[last..]);
        if out == t {
            continue;
        }
        let r = aipart::copy_backup(&f, backup_dir, 100)
            .and_then(|_| {
                update(|s| {
                    for (sym, e) in found {
                        s.entry(key(&name, &sym)).or_default().extend(e);
                    }
                })
            })
            .and_then(|_| libedit::write_atomic(&f, &out));
        if let Err(e) = r {
            errors.push(format!("{}: {}", name, e));
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extra;

    const OLD: &str = "(kicad_symbol_lib\n\t(version 20251024)\n\t(symbol \"A\"\n\t\t(property \"Value\" \"A\"\n\t\t\t(at 0 0 0)\n\t\t)\n\t\t(property \"Lifecycle\" \"EOL\"\n\t\t\t(at 0 0 0)\n\t\t)\n\t\t(property \"Lifecycle Source\" \"Benutzer (01.02.2026)\"\n\t\t\t(at 0 0 0)\n\t\t)\n\t\t(property \"Lifecycle Auto\" \"NRND\"\n\t\t\t(at 0 0 0)\n\t\t)\n\t\t(property \"Lifecycle Auto Source\" \"LCSC (01.02.2026)\"\n\t\t\t(at 0 0 0)\n\t\t)\n\t\t(property \"Lifecycle 2\" \"NRND\"\n\t\t\t(at 0 0 0)\n\t\t)\n\t\t(property \"Lifecycle 2 Source\" \"Mouser (01.02.2026)\"\n\t\t\t(at 0 0 0)\n\t\t)\n\t\t(symbol \"A_1_1\"\n\t\t)\n\t)\n\t(symbol \"a\"\n\t\t(property \"Value\" \"a\"\n\t\t\t(at 0 0 0)\n\t\t)\n\t\t(symbol \"a_1_1\"\n\t\t)\n\t)\n)\n";

    fn lib(name: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("ked_status_{}_{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("symbols")).unwrap();
        fs::write(aipart::sym_path(&base, name), OLD).unwrap();
        let b = base.join("sicherung");
        (base, b)
    }

    fn own(l: &str, n: &str) -> Vec<(String, String)> {
        vec![(l.into(), n.into())]
    }

    fn text(p: &Path, l: &str) -> String {
        fs::read_to_string(aipart::sym_path(p, l)).unwrap()
    }

    #[test]
    fn values_move_out_of_the_symbols_and_stay_visible() {
        let (p, b) = lib("Umzug");
        assert!(migrate(&p, &b).is_empty());
        let t = text(&p, "Umzug");
        assert!(FIELDS.iter().all(|f| !t.contains(&format!("\"{}\"", f))), "{}", t);
        assert!(t.contains("(property \"Lifecycle\" \"EOL\"") && t.contains("(property \"Lifecycle 2\" \"NRND\""));
        assert_eq!(fs::read_dir(&b).unwrap().count(), 1, "Sicherung der alten Datei");
        let mut parts = library::scan(&p).parts;
        overlay(&mut parts);
        let a = parts.iter().find(|x| x.symbol == "A").unwrap();
        assert_eq!(a.props["Lifecycle Source"], "Benutzer (01.02.2026)");
        assert_eq!(a.props["Lifecycle Auto"], "NRND");
        assert_eq!(a.props["Lifecycle 2 Source"], "Mouser (01.02.2026)");
        assert!(!parts.iter().find(|x| x.symbol == "a").unwrap().props.contains_key("Lifecycle Source"), "Groß- und Kleinschreibung zählt");
        // zweiter Lauf ändert nichts
        migrate(&p, &b);
        assert_eq!(text(&p, "Umzug"), t);
        let _ = fs::remove_dir_all(p);
    }

    #[test]
    fn setting_status_writes_no_private_field() {
        let (p, b) = lib("Setzen");
        migrate(&p, &b);
        let props = vec![("Lifecycle".to_string(), "NRND".to_string()), ("Lifecycle Source".to_string(), "Benutzer (02.03.2026)".to_string())];
        extra::set_symbol_props(&p, &own("Setzen", "a"), &props, &["Lifecycle Auto".to_string()]).unwrap();
        let t = text(&p, "Setzen");
        assert!(t.matches("(property \"Lifecycle\"").count() == 2 && !t.contains("Lifecycle Source"));
        assert_eq!(get("Setzen", "a")["Lifecycle Source"], "Benutzer (02.03.2026)");
        extra::set_symbol_props(&p, &own("Setzen", "a"), &[], &["Lifecycle Source".to_string()]).unwrap();
        assert!(get("Setzen", "a").is_empty());
        let _ = fs::remove_dir_all(p);
    }

    #[test]
    fn values_follow_the_part() {
        let (p, b) = lib("Folgen");
        migrate(&p, &b);
        let e = get("Folgen", "A");
        libedit::rename_symbol(&p, "Folgen", "A", "B").unwrap();
        assert!(get("Folgen", "A").is_empty());
        assert_eq!(get("Folgen", "B"), e);
        let gone = libedit::delete_symbols(&p, &own("Folgen", "B")).unwrap();
        assert!(get("Folgen", "B").is_empty());
        libedit::restore_symbol(&p, "Folgen", &gone[0].block).unwrap();
        assert_eq!(get("Folgen", "B"), e);
        assert!(!text(&p, "Folgen").contains("Lifecycle Source"));
        libedit::copy_symbol(&p, "Folgen", "B", "Folgen", "C", &[], &["Lifecycle Source".to_string()], false).unwrap();
        let mut c = e.clone();
        c.remove("Lifecycle Source");
        assert_eq!(get("Folgen", "C"), c);
        assert_eq!(get("Folgen", "B"), e);
        let _ = fs::remove_dir_all(p);
    }

    #[test]
    fn blocked_parts_stay_protected() {
        let mut p = HashMap::from([("Lifecycle".to_string(), "Gesperrt".to_string())]);
        fill(&mut p, None);
        assert_eq!(p["Lifecycle Source"], "Benutzer");
    }
}
