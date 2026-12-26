// Ordnung in den Symbolen der Library, bei jedem Einlesen hergestellt (und damit nach jeder Änderung durch das Programm):
//   - Merkmale in fester Reihenfolge, gleichartige Felder der Quellen untereinander, Preise und Lager ganz unten
//   - Bauteile mit 2. oder 3. Quelle: „Datasheet“ zeigt auf den Ordner datasheets\<Bibliothek>\<Symbol> mit den Datenblättern
//     aller Quellen, damit KiCad mit „Datenblatt anzeigen“ diesen Ordner öffnet. Das Datenblatt der Hauptquelle steht dann in
//     „Datasheet 1“. Die Dateien im Ordner sind Kopien, die Originale bleiben liegen, weil sich mehrere Bauteile eines teilen können.
// library::parse_symbols liefert unter „Datasheet“ weiterhin das Datenblatt der Hauptquelle; der Ordner ist nur für KiCad da.
use crate::extra::{remove_prop, set_prop, top_symbols};
use crate::{ai, aipart, libedit};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const MAIN_SHEET: &str = "Datasheet 1";
const SHEETS: &str = "${KICAD_LIBRARY}/datasheets/";

type Props = HashMap<String, String>;

// ================================================================== Reihenfolge der Merkmale
// (Gruppe, Quelle); innerhalb gleicher Werte bleibt die bisherige Reihenfolge
fn rank(field: &str) -> (u32, u32) {
    const HEAD: [&str; 6] = ["Reference", "Value", "Footprint", "Datasheet", "Description", "Datasheet URL"];
    const SOURCE: [&str; 6] = ["Datasheet", "Manufacturer", "MPN", "LCSC", "Mouser", "Lifecycle"];
    if let Some(i) = HEAD.iter().position(|x| *x == field) {
        return (i as u32, 1);
    }
    let words: Vec<&str> = field.split(' ').collect();
    let number = |i: usize| words.get(i).and_then(|w| w.parse::<u32>().ok());
    if field.starts_with("ki_") {
        return (60, 1);
    }
    if words[0] == "Price" {
        return if words.get(1) == Some(&"Mouser") { (41, number(2).unwrap_or(1)) } else { (40, number(1).unwrap_or(1)) };
    }
    if words[0] == "Stock" {
        return (if field.ends_with("(Mouser)") { 51 } else { 50 }, number(1).unwrap_or(1));
    }
    match SOURCE.iter().position(|x| *x == words[0]) {
        Some(i) if words.len() == 1 || (words.len() == 2 && number(1).is_some()) => (10 + i as u32, number(1).unwrap_or(1)),
        _ => (30, 1),
    }
}

// Felder eines Symbolblocks ordnen; alles andere bleibt Zeichen für Zeichen gleich
pub fn sort_fields(block: &str) -> String {
    let fields: Vec<&str> = aipart::children(block).into_iter().filter(|(h, _)| *h == "property").map(|(_, x)| x).collect();
    let mut sorted: Vec<(&str, (u32, u32))> = fields.iter().map(|x| (*x, rank(&name_of(x)))).collect();
    sorted.sort_by_key(|x| x.1);
    let mut out = String::with_capacity(block.len());
    let mut last = 0;
    for (old, (new, _)) in fields.iter().zip(&sorted) {
        let at = old.as_ptr() as usize - block.as_ptr() as usize;
        out.push_str(&block[last..at]);
        out.push_str(new);
        last = at + old.len();
    }
    out.push_str(&block[last..]);
    out
}

// Feldname; „(property private "Name" …)“ kennzeichnet in KiCad private Felder
fn name_of(prop: &str) -> String {
    let n = aipart::arg(prop);
    if n == "private" && prop.starts_with("(property private") {
        return aipart::arg(&prop.replacen(" private", "", 1));
    }
    n
}

// ================================================================== Ordner mit den Datenblättern aller Quellen
// „%“ und „$“ löst KiCad unter Windows als Umgebungsvariable auf, sie dürfen im Pfad nicht vorkommen
fn folder_name(symbol: &str) -> String {
    let t: String = symbol.replace('%', "pct").chars().map(|c| if "\\/:*?\"<>|${}".contains(c) || c.is_control() { '_' } else { c }).collect();
    t.trim().trim_end_matches(['.', ' ']).to_string()
}

fn file_part(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_alphanumeric() || "-_.+".contains(c) { c } else { '-' }).collect();
    t.trim_matches('-').to_string()
}

fn folder_value(library: &str, symbol: &str) -> String {
    format!("{}{}/{}", SHEETS, library, folder_name(symbol))
}

// (Bibliothek, Ordner), wenn der Wert auf einen Ordner mit Datenblättern zeigt
fn folder_of(value: &str) -> Option<(String, String)> {
    let v = value.trim().replace('\\', "/");
    let (l, d) = v.strip_prefix(SHEETS)?.trim_end_matches('/').split_once('/')?;
    (!d.is_empty() && !d.contains('/') && !d.to_lowercase().ends_with(".pdf")).then(|| (l.to_string(), d.to_string()))
}

fn text(p: &Props, k: &str) -> String {
    p.get(k).map(|v| v.trim()).filter(|v| *v != "~").unwrap_or("").to_string()
}

// Datenblatt der Hauptquelle, auch wenn „Datasheet“ auf den Ordner zeigt
fn main_sheet(p: &Props) -> String {
    let d = text(p, "Datasheet");
    if d.is_empty() || folder_of(&d).is_some() { text(p, MAIN_SHEET) } else { d }
}

// Felder so, wie sie das Programm verwendet: „Datasheet“ ist das Datenblatt der Hauptquelle
pub fn plain_props(p: &mut Props) {
    if folder_of(&text(p, "Datasheet")).is_some() {
        p.insert("Datasheet".into(), text(p, MAIN_SHEET));
    }
    p.remove(MAIN_SHEET);
}

// Symbolblock ohne das, was beim Einlesen von selbst entsteht: geordnete Felder, Datenblatt der Hauptquelle statt Ordner
pub fn plain_block(block: &str) -> String {
    let mut b = aipart::lf(block);
    let p = block_props(&b);
    if folder_of(&text(&p, "Datasheet")).is_some() {
        set_prop(&mut b, "Datasheet", &main_sheet(&p));
        while remove_prop(&mut b, MAIN_SHEET) {}
    }
    sort_fields(&b)
}

// Nach dem Austausch eines Symbols: ohne weitere Quelle wird sein Ordner nicht mehr gebraucht
pub fn drop_unused_folder(lib: &Path, library: &str, symbol: &str, before: &str, after: &str) {
    let own = (library.to_string(), folder_name(symbol));
    if folder_of(&text(&block_props(before), "Datasheet")).as_ref() == Some(&own) && !several(&block_props(after)) {
        clean(&lib.join("datasheets").join(&own.0).join(&own.1), &[]);
    }
}

fn several(p: &Props) -> bool {
    (2..=3).any(|n| aipart::source_used(p, n))
}

struct Source {
    n: u8,
    value: String,
    name: String,
    urls: Vec<String>,
}

fn sources(p: &Props) -> Vec<Source> {
    let mut out = Vec::new();
    for n in 1..=3u8 {
        if n > 1 && !aipart::source_used(p, n) {
            continue;
        }
        let g = |k: &str| if n == 1 { text(p, k) } else { text(p, &format!("{} {}", k, n)) };
        let value = if n == 1 { main_sheet(p) } else { g("Datasheet") };
        let lcsc = aipart::valid_lcsc(&g("LCSC"));
        let mut urls = vec![value.clone()];
        if n == 1 {
            urls.push(text(p, "Datasheet URL"));
        }
        urls.extend(lcsc.iter().map(|c| format!("https://www.lcsc.com/datasheet/{}.pdf", c)));
        urls.retain(|u| u.starts_with("https://") || u.starts_with("http://"));
        urls.dedup();
        let name = [g("Manufacturer"), g("MPN"), lcsc.unwrap_or_default()].iter().map(|x| file_part(x)).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("_");
        out.push(Source { n, value, name: if name.is_empty() { "Datasheet".into() } else { name }, urls });
    }
    out
}

// Datenblatt, das noch aus dem Netz geladen werden muss
#[derive(Clone)]
pub struct Missing {
    urls: Vec<String>,
    pdf: PathBuf,
}

// Dateien im Ordner beginnen mit der Nummer der Quelle, alles andere darin gehört dem Nutzer
fn is_own_file(name: &str) -> bool {
    let l = name.to_lowercase();
    ["1_", "2_", "3_"].iter().any(|x| l.starts_with(x)) && (l.ends_with(".pdf") || l.ends_with(".url"))
}

fn clean(dir: &Path, keep: &[String]) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if is_own_file(&n) && !keep.iter().any(|k| k.eq_ignore_ascii_case(&n)) {
            let _ = fs::remove_file(e.path());
        }
    }
    let _ = fs::remove_dir(dir); // nur, wenn er leer ist
}

// Ordner füllen. Was nur im Netz liegt, ist zunächst eine Verknüpfung (.url) und steht in der Liste. Liefert die Anzahl der Einträge.
fn fill(lib: &Path, dir: &Path, sources: &[Source]) -> Result<(usize, Vec<Missing>), String> {
    let err = |p: &Path, e: std::io::Error| format!("{}: {}", p.display(), e);
    let (mut keep, mut missing) = (Vec::new(), Vec::new());
    let mut ready = false;
    for s in sources {
        let local = PathBuf::from(s.value.replace("${KICAD_LIBRARY}", &lib.to_string_lossy()));
        let have = !s.value.is_empty() && local.is_file();
        if !have && s.urls.is_empty() {
            continue;
        }
        if !ready {
            fs::create_dir_all(dir).map_err(|e| err(dir, e))?;
            ready = true;
        }
        if have {
            let n = format!("{}_{}", s.n, local.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default());
            let to = dir.join(&n);
            let size = |p: &Path| fs::metadata(p).map(|m| m.len()).ok();
            if size(&to) != size(&local) {
                fs::copy(&local, &to).map_err(|e| err(&to, e))?;
            }
            keep.push(n);
            continue;
        }
        let (pdf, url) = (format!("{}_{}.pdf", s.n, s.name), format!("{}_{}.url", s.n, s.name));
        if dir.join(&pdf).is_file() {
            keep.push(pdf);
            continue;
        }
        let to = dir.join(&url);
        if !to.is_file() {
            fs::write(&to, format!("[InternetShortcut]\r\nURL={}\r\n", s.urls[0])).map_err(|e| err(&to, e))?;
        }
        keep.push(url);
        // die Datei kann inzwischen im Hintergrund geladen worden sein
        missing.push(Missing { urls: s.urls.clone(), pdf: dir.join(&pdf) });
        keep.push(pdf);
    }
    if dir.is_dir() {
        clean(dir, &keep);
    }
    Ok((fs::read_dir(dir).into_iter().flatten().count(), missing))
}

fn download(m: &Missing) -> bool {
    let part = m.pdf.with_extension("part");
    let ok = m.urls.iter().any(|u| ai::download_pdf(u, "", &part).is_ok()) && fs::rename(&part, &m.pdf).is_ok();
    let _ = fs::remove_file(if ok { m.pdf.with_extension("url") } else { part });
    ok
}

// fehlende Datenblätter im Hintergrund laden, jedes höchstens einmal je Programmstart
pub fn download_later(list: Vec<Missing>) {
    static TRIED: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);
    let mut tried = TRIED.lock().unwrap_or_else(|e| e.into_inner());
    let tried = tried.get_or_insert_with(HashSet::new);
    let list: Vec<Missing> = list.into_iter().filter(|m| tried.insert(m.pdf.clone())).collect();
    if !list.is_empty() {
        std::thread::spawn(move || {
            for m in &list {
                download(m);
            }
        });
    }
}

#[derive(Serialize)]
pub struct SheetFolder {
    pub folder: String,
    pub count: usize,
    pub errors: Vec<String>, // Datenblätter, die es nur als Verknüpfung gibt
}

// Ordner eines Bauteils zum Öffnen vorbereiten, fehlende Datenblätter gleich laden
pub fn open_folder(lib: &Path, library: &str, symbol: &str) -> Result<SheetFolder, String> {
    let props = block_props(&aipart::symbol_block(lib, library, symbol)?);
    let dir = lib.join("datasheets").join(library).join(folder_name(symbol));
    let (count, missing) = fill(lib, &dir, &sources(&props))?;
    let errors = missing.iter().filter(|m| !download(m)).map(|m| m.urls[0].clone()).collect();
    Ok(SheetFolder { folder: dir.to_string_lossy().to_string(), count, errors })
}

fn block_props(block: &str) -> Props {
    aipart::children(block).into_iter().filter(|(h, _)| *h == "property").map(|(_, x)| (aipart::arg(x), aipart::second_arg(x))).collect()
}

// „Datasheet“ eines Bauteils auf den Ordner bzw. ohne weitere Quelle zurück auf die Datei stellen.
// known: Ordnernamen aller Symbole je Bibliothek
fn link_sheets(lib: &Path, library: &str, symbol: &str, block: &mut String, known: &HashSet<(String, String)>, missing: &mut Vec<Missing>) -> Result<(), String> {
    let p = block_props(block);
    let now = folder_of(&text(&p, "Datasheet"));
    let several = several(&p);
    if !several && now.is_none() && !p.contains_key(MAIN_SHEET) {
        return Ok(());
    }
    let main = main_sheet(&p);
    let own = (library.to_string(), folder_name(symbol));
    let path = |f: &(String, String)| lib.join("datasheets").join(&f.0).join(&f.1);
    let dir = path(&own);
    let mut linked = false;
    if several {
        // umbenanntes oder verschobenes Bauteil: seinen Ordner mitnehmen, solange kein anderes Symbol dazu gehört
        if let Some(old) = now.as_ref().filter(|o| **o != own && !known.contains(o) && !dir.exists() && path(o).is_dir()) {
            if let Some(d) = dir.parent() {
                let _ = fs::create_dir_all(d);
            }
            let _ = fs::rename(path(old), &dir);
        }
        let (count, m) = fill(lib, &dir, &sources(&p))?;
        missing.extend(m);
        linked = count > 0;
    } else if now.as_ref() == Some(&own) {
        clean(&dir, &[]);
    }
    if !linked {
        set_prop(block, "Datasheet", &main);
        while remove_prop(block, MAIN_SHEET) {}
        return Ok(());
    }
    set_prop(block, "Datasheet", &folder_value(library, symbol));
    if main.is_empty() {
        while remove_prop(block, MAIN_SHEET) {}
    } else if p.contains_key(MAIN_SHEET) {
        set_prop(block, MAIN_SHEET, &main);
    } else {
        // neues Feld mit der Darstellung eines vorhandenen, verborgenen Feldes
        let at = |k: &str| aipart::children(block).into_iter().find(|(h, x)| *h == "property" && aipart::arg(x) == k).map(|(_, x)| (x.as_ptr() as usize - block.as_ptr() as usize + x.len(), aipart::prop_from(x, MAIN_SHEET, &main)));
        match at("MPN").filter(|x| x.1.contains("(hide yes)")).or_else(|| at("Datasheet")) {
            Some((end, new)) => block.insert_str(end, &format!("{}\t\t{}", if block.contains("\r\n") { "\r\n" } else { "\n" }, new)),
            None => set_prop(block, MAIN_SHEET, &main),
        }
    }
    Ok(())
}

// ================================================================== ganze Library
// Liefert Fehler je Bibliothek und die Datenblätter, die noch fehlen. Geschrieben wird nur, was sich ändert; vorher Sicherung.
pub fn run(lib: &Path, backup_dir: &Path) -> (Vec<String>, Vec<Missing>) {
    let (mut errors, mut missing) = (Vec::new(), Vec::new());
    let files: Vec<(String, String)> = aipart::libraries(lib).into_iter().filter_map(|n| fs::read_to_string(aipart::sym_path(lib, &n)).ok().map(|t| (n, t))).collect();
    let known: HashSet<(String, String)> = files.iter().flat_map(|(l, t)| top_symbols(t).into_iter().map(move |s| (l.clone(), folder_name(&s.0)))).collect();
    for (name, t) in &files {
        let mut out = String::with_capacity(t.len() + 1024);
        let mut last = 0;
        for (sym, a, z) in top_symbols(t) {
            let mut b = t[a..=z].to_string();
            if let Err(e) = link_sheets(lib, name, &sym, &mut b, &known, &mut missing) {
                errors.push(format!("{}:{}: {}", name, sym, e));
                b = t[a..=z].to_string();
            }
            out.push_str(&t[last..a]);
            out.push_str(&sort_fields(&b));
            last = z + 1;
        }
        out.push_str(&t[last..]);
        if out == *t {
            continue;
        }
        let f = aipart::sym_path(lib, name);
        if let Err(e) = aipart::copy_backup(&f, backup_dir, 60).and_then(|_| libedit::write_atomic(&f, &out)) {
            errors.push(format!("{}: {}", name, e));
        }
    }
    (errors, missing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{extra, library};

    fn prop(k: &str, v: &str) -> String {
        format!("\t\t(property \"{}\" \"{}\"\r\n\t\t\t(at 0 0 0)\r\n\t\t\t(hide yes)\r\n\t\t)\r\n", k, v)
    }

    fn symbol(name: &str, fields: &[(&str, &str)]) -> String {
        let f: String = fields.iter().map(|(k, v)| prop(k, v)).collect();
        format!("\t(symbol \"{0}\"\r\n\t\t(in_bom yes)\r\n{1}\t\t(symbol \"{0}_1_1\"\r\n\t\t)\r\n\t)\r\n", name, f)
    }

    fn setup(name: &str, symbols: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("ked_arrange_{}_{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("symbols")).unwrap();
        fs::create_dir_all(base.join("datasheets/Lib")).unwrap();
        fs::write(base.join("datasheets/Lib/a.pdf"), b"%PDF a").unwrap();
        fs::write(base.join("datasheets/Lib/b.pdf"), b"%PDF bb").unwrap();
        write(&base, symbols);
        let b = base.join("sicherung");
        (base, b)
    }

    fn write(base: &Path, symbols: &str) {
        fs::write(aipart::sym_path(base, "Lib"), format!("(kicad_symbol_lib\r\n\t(version 20251024)\r\n{})\r\n", symbols)).unwrap();
    }

    fn names(base: &Path, dir: &str) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(base.join("datasheets/Lib").join(dir)).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        v.sort();
        v
    }

    fn raw(base: &Path, symbol: &str) -> Props {
        block_props(&aipart::symbol_block(base, "Lib", symbol).unwrap())
    }

    const TWO: [(&str, &str); 7] = [
        ("Reference", "R"), ("Value", "1K"), ("Datasheet", "${KICAD_LIBRARY}/datasheets/Lib/a.pdf"), ("MPN", "A"), ("LCSC", "C1"),
        ("MPN 2", "B"), ("Datasheet 2", "${KICAD_LIBRARY}/datasheets/Lib/b.pdf"),
    ];

    #[test]
    fn fields_are_grouped_and_supplier_data_comes_last() {
        let given = [
            "Reference", "Value", "Footprint", "Datasheet", "Datasheet URL", "Description", "MPN", "Manufacturer", "LCSC", "Price (EUR, 100 pcs)", "Stock (LCSC)", "Mouser",
            "Price Mouser (EUR, 100 pcs)", "Stock (Mouser)", "Lifecycle", "Package", "Tolerance", "ki_keywords", "ki_fp_filters", "LCSC 3", "Stock 3 (Mouser)", "Price Mouser 3 (EUR, 100 pcs)",
            "Price 3 (EUR, 100 pcs)", "Mouser 2", "Price 2 (EUR, 100 pcs)", "Stock 2 (LCSC)", "Lifecycle 2", "MPN 2", "LCSC 2", "Datasheet 2", "Datasheet 1", "Height",
        ];
        let b = symbol("A", &given.map(|k| (k, "x")));
        let s = sort_fields(b.trim());
        let order: Vec<String> = aipart::children(&s).into_iter().filter(|c| c.0 == "property").map(|c| aipart::arg(c.1)).collect();
        assert_eq!(order, [
            "Reference", "Value", "Footprint", "Datasheet", "Description", "Datasheet URL", "Datasheet 1", "Datasheet 2", "Manufacturer", "MPN", "MPN 2", "LCSC", "LCSC 2", "LCSC 3", "Mouser", "Mouser 2",
            "Lifecycle", "Lifecycle 2", "Package", "Tolerance", "Height", "Price (EUR, 100 pcs)", "Price 2 (EUR, 100 pcs)", "Price 3 (EUR, 100 pcs)", "Price Mouser (EUR, 100 pcs)",
            "Price Mouser 3 (EUR, 100 pcs)", "Stock (LCSC)", "Stock 2 (LCSC)", "Stock (Mouser)", "Stock 3 (Mouser)", "ki_keywords", "ki_fp_filters",
        ]);
        assert_eq!(sort_fields(&s), s);
        assert_eq!(s.len(), b.trim().len());
        assert!(!s.replace("\r\n", "").contains('\n'));
    }

    #[test]
    fn second_source_links_the_folder_and_back() {
        let (p, bak) = setup("hin", &format!("{}{}", symbol("R_0.5%", &TWO), symbol("One", &TWO[..5])));
        assert!(run(&p, &bak).0.is_empty());
        let r = raw(&p, "R_0.5%");
        assert_eq!(r["Datasheet"], "${KICAD_LIBRARY}/datasheets/Lib/R_0.5pct");
        assert_eq!(r[MAIN_SHEET], TWO[2].1);
        assert_eq!(names(&p, "R_0.5pct"), ["1_a.pdf", "2_b.pdf"]);
        assert_eq!(raw(&p, "One")["Datasheet"], TWO[2].1);
        assert!(p.join("datasheets/Lib/a.pdf").is_file(), "Original bleibt");
        // das Programm sieht weiter das Datenblatt der Hauptquelle
        let parts = library::scan(&p).parts;
        assert_eq!(parts[0].props["Datasheet"], TWO[2].1);
        assert!(!parts[0].props.contains_key(MAIN_SHEET));
        // zweiter Lauf ändert nichts
        let t = fs::read_to_string(aipart::sym_path(&p, "Lib")).unwrap();
        assert!(!t.replace("\r\n", "").contains('\n'));
        run(&p, &bak);
        assert_eq!(fs::read_to_string(aipart::sym_path(&p, "Lib")).unwrap(), t);
        assert_eq!(fs::read_dir(&bak).unwrap().count(), 1);
        // anderes Datenblatt der Hauptquelle
        let item = [("Lib".to_string(), "R_0.5%".to_string())];
        extra::set_symbol_props(&p, &item, &[("Datasheet".into(), TWO[6].1.into())], &[]).unwrap();
        run(&p, &bak);
        assert_eq!(names(&p, "R_0.5pct"), ["1_b.pdf", "2_b.pdf"]);
        // zweite Quelle entfernt: wieder die Datei
        extra::set_symbol_props(&p, &item, &[], &["MPN 2".into(), "Datasheet 2".into()]).unwrap();
        run(&p, &bak);
        let r = raw(&p, "R_0.5%");
        assert_eq!(r["Datasheet"], TWO[6].1);
        assert!(!r.contains_key(MAIN_SHEET) && !p.join("datasheets/Lib/R_0.5pct").exists());
        let _ = fs::remove_dir_all(p);
    }

    #[test]
    fn missing_sheet_becomes_a_link_and_own_files_stay() {
        let mut f = TWO.to_vec();
        f[6] = ("LCSC 2", "C22");
        let (p, bak) = setup("netz", &symbol("A", &f));
        fs::create_dir_all(p.join("datasheets/Lib/A")).unwrap();
        fs::write(p.join("datasheets/Lib/A/Notiz.pdf"), "x").unwrap();
        fs::write(p.join("datasheets/Lib/A/3_alt.pdf"), "x").unwrap();
        let (e, m) = run(&p, &bak);
        assert!(e.is_empty() && m.len() == 1 && m[0].urls == ["https://www.lcsc.com/datasheet/C22.pdf"]);
        assert_eq!(names(&p, "A"), ["1_a.pdf", "2_B_C22.url", "Notiz.pdf"]);
        // im Hintergrund geladen
        fs::write(&m[0].pdf, "%PDF").unwrap();
        assert!(run(&p, &bak).1.is_empty());
        assert_eq!(names(&p, "A"), ["1_a.pdf", "2_B_C22.pdf", "Notiz.pdf"]);
        let _ = fs::remove_dir_all(p);
    }

    #[test]
    fn folder_follows_a_renamed_part_but_not_a_copy() {
        let (p, bak) = setup("name", &symbol("A", &TWO));
        run(&p, &bak);
        libedit::copy_symbol(&p, "Lib", "A", "Lib", "K", &[], &[], false).unwrap();
        run(&p, &bak);
        assert_eq!(raw(&p, "K")["Datasheet"], "${KICAD_LIBRARY}/datasheets/Lib/K");
        assert_eq!((names(&p, "A").len(), names(&p, "K").len()), (2, 2));
        libedit::rename_symbol(&p, "Lib", "A", "B").unwrap();
        run(&p, &bak);
        assert_eq!(raw(&p, "B")["Datasheet"], "${KICAD_LIBRARY}/datasheets/Lib/B");
        assert!(names(&p, "B").len() == 2 && !p.join("datasheets/Lib/A").exists());
        // Kopie ohne weitere Quellen: Datei der Hauptquelle, der Ordner der Vorlage bleibt
        libedit::copy_symbol(&p, "Lib", "B", "Lib", "N", &[], &["MPN 2".into(), "Datasheet 2".into()], false).unwrap();
        run(&p, &bak);
        assert_eq!(raw(&p, "N")["Datasheet"], TWO[2].1);
        assert_eq!(names(&p, "B").len(), 2);
        let _ = fs::remove_dir_all(p);
    }

    #[test]
    fn added_source_can_be_undone_after_arranging() {
        let one = symbol("A", &TWO[..5]);
        let (p, bak) = setup("undo", &one);
        let two = symbol("A", &TWO);
        let mut s = aipart::Swap { library: "Lib".into(), symbol: "A".into(), from: one.trim().into(), to: two.trim().into(), footprint: None };
        run(&p, &bak);
        aipart::swap(&p, &s).unwrap();
        run(&p, &bak);
        assert_eq!(names(&p, "A"), ["1_a.pdf", "2_b.pdf"]);
        std::mem::swap(&mut s.from, &mut s.to);
        aipart::swap(&p, &s).unwrap();
        run(&p, &bak);
        assert_eq!(raw(&p, "A")["Datasheet"], TWO[2].1);
        assert!(!p.join("datasheets/Lib/A").exists());
        let _ = fs::remove_dir_all(p);
    }

    // Probelauf auf einer Kopie der echten Library: KED_ARRANGE_LIB=<Ordner> cargo test arrange_library -- --ignored
    #[test]
    #[ignore]
    fn arrange_library() {
        let lib = PathBuf::from(std::env::var("KED_ARRANGE_LIB").unwrap());
        let (e, m) = run(&lib, &lib.with_file_name("sicherung"));
        assert!(e.is_empty(), "{:?}", e);
        for x in m {
            println!("fehlt: {} <- {:?}", x.pdf.display(), x.urls);
        }
    }
}
