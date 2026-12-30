// Erstellt am und zuletzt geändert am: Felder „Created“ und „Modified“ an jedem Symbol, als „JJJJ-MM-TT HH:MM“. Beim
// Einlesen der Library vergleicht das Programm jedes Symbol mit dem zuletzt gesehenen Stand (part_dates.json) und trägt
// die Zeiten ein, egal ob dieses Programm oder KiCad das Bauteil geändert hat. Preise und Lagerbestände zählen nicht.
use crate::extra::{remove_prop, top_symbols};
use crate::{aipart, arrange, library, libedit};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const CREATED: &str = "Created";
pub const MODIFIED: &str = "Modified";
const HISTORY_MAX: Duration = Duration::from_secs(20); // so lange darf das Lesen der Git-Historie beim ersten Mal dauern

pub fn is_date(field: &str) -> bool {
    field == CREATED || field == MODIFIED
}

// für Kopien: Die Zeiten gehören zum ursprünglichen Bauteil
pub fn forget(block: &mut String) {
    for k in [CREATED, MODIFIED] {
        while remove_prop(block, k) {}
    }
}

// Preise und Lagerbestände ändern sich bei jeder Abfrage, sie sind keine Änderung am Bauteil
pub fn is_supplier(field: &str) -> bool {
    field.starts_with("Price") || field.starts_with("Stock")
}

// ================================================================== Inhalt eines Symbols
// Zeichnung samt Pins ohne die Felder, unabhängig von Einrückung, Zahlenschreibweise und Symbolname
pub fn drawing(block: &str, name: &str) -> String {
    let mut out = String::with_capacity(block.len() / 2);
    for (head, x) in aipart::children(block) {
        // Felder zählen getrennt; diese Angaben ergänzt KiCad beim Speichern von selbst
        if matches!(head, "property" | "embedded_fonts" | "exclude_from_sim" | "in_pos_files" | "duplicate_pin_numbers_are_jumpers") {
            continue;
        }
        plain(x, name, &mut out);
        out.push('\n');
    }
    out
}

fn plain(t: &str, name: &str, out: &mut String) {
    let b = t.as_bytes();
    let own = format!("\"{}_", name);
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            c if c.is_ascii_whitespace() => i += 1,
            c @ (b'(' | b')') => {
                out.push(c as char);
                i += 1;
            }
            b'"' => {
                let a = i;
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                i = (i + 1).min(b.len());
                let s = &t[a..i];
                // Untersymbole heißen „<Symbol>_0_1“
                match s.strip_prefix(&own) {
                    Some(rest) if out.ends_with("(symbol ") => {
                        out.push_str("\"_");
                        out.push_str(rest);
                    }
                    _ => out.push_str(s),
                }
                out.push(' ');
            }
            _ => {
                let a = i;
                while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'(' | b')' | b'"') {
                    i += 1;
                }
                let s = &t[a..i];
                match s.parse::<f64>() {
                    Ok(n) if n.is_finite() => out.push_str(&(n + 0.0).to_string()),
                    _ => out.push_str(s),
                }
                out.push(' ');
            }
        }
    }
}

fn content(p: &library::Part, block: &str) -> String {
    let props: BTreeMap<&String, &str> = p.props.iter().filter(|(k, _)| !is_date(k) && !is_supplier(k) && !crate::lifecycle::is_private(k)).map(|(k, v)| (k, v.trim())).collect();
    let mut h = Sha1::new();
    for (k, v) in props {
        h.update(format!("{}\t{}\n", k, v).as_bytes());
    }
    h.update(drawing(block, &p.symbol).as_bytes());
    h.finalize().iter().take(10).map(|x| format!("{:02x}", x)).collect()
}

struct Sym {
    name: String,
    at: (usize, usize),
    hash: String,
    created: String,
    modified: String,
}

// auf alle Prozessorkerne verteilt, Reihenfolge bleibt: Große Libraries haben 200 MB und mehr
pub fn spread<T: Sync, R: Send>(list: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let n = if list.len() < 64 { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get()) };
    if n == 1 {
        return list.iter().map(f).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let blocks: Vec<&[T]> = list.chunks(32).collect();
    let mut done: Vec<(usize, Vec<R>)> = std::thread::scope(|s| {
        let work = || {
            let mut own = Vec::new();
            while let Some((i, b)) = Some(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).and_then(|i| Some((i, blocks.get(i)?))) {
                own.push((i, b.iter().map(&f).collect()));
            }
            own
        };
        let all: Vec<_> = (0..n).map(|_| s.spawn(work)).collect();
        all.into_iter().flat_map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    });
    done.sort_by_key(|x| x.0);
    done.into_iter().flat_map(|x| x.1).collect()
}

fn symbols(t: &str) -> Vec<Sym> {
    let get = |p: &library::Part, k: &str| p.props.get(k).map(|v| v.trim().to_string()).unwrap_or_default();
    spread(&top_symbols(t), |(name, a, z)| {
        let p = library::parse_symbols(&format!("(l {})", &t[*a..=*z]), "").pop()?;
        Some(Sym { hash: content(&p, &t[*a..=*z]), created: get(&p, CREATED), modified: get(&p, MODIFIED), at: (*a, *z), name: name.clone() })
    }).into_iter().flatten().collect()
}

// ================================================================== Zuletzt gesehener Stand
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
struct Seen {
    h: String,
    c: String,
    m: String,
    // Stand davor: Wer ihn mit „Rückgängig“ zurückholt, bekommt auch dessen Datum zurück
    ph: String,
    pm: String,
}

#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
struct Lib {
    files: BTreeMap<String, String>, // Bibliothek -> Zeit und Größe der Datei, unverändert wird sie nicht gelesen
    parts: BTreeMap<String, Seen>,   // Bibliothek:Symbol
}

type Store = BTreeMap<String, Lib>;
static LOCK: Mutex<()> = Mutex::new(());

fn store_key(lib: &Path) -> String {
    lib.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

fn load(file: &Path) -> Store {
    fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save(file: &Path, s: &Store) -> Result<(), String> {
    let text = |e: std::io::Error| format!("{}: {}", file.display(), e);
    if let Some(d) = file.parent() {
        fs::create_dir_all(d).map_err(text)?;
    }
    let tmp = file.with_extension("neu");
    fs::write(&tmp, serde_json::to_string(s).map_err(|e| e.to_string())?).and_then(|_| fs::rename(&tmp, file)).map_err(text)
}

fn secs(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn stamp(file: &Path) -> String {
    fs::metadata(file).ok().map(|m| format!("{}-{}", m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0), m.len())).unwrap_or_default()
}

// Tage seit 1970 und zurück (gregorianischer Kalender)
fn day_of(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + (153 * ((m + 9) % 12) + 2) / 5 + d - 1 - 719_468
}

fn local_secs(t: &str) -> Option<i64> {
    let n = |a: usize, z: usize| t.get(a..z)?.parse::<i64>().ok();
    Some((day_of(n(0, 4)?, n(5, 7)?, n(8, 10)?) * 24 + n(11, 13)?) * 3600 + n(14, 16)? * 60)
}

fn show(local: i64) -> String {
    let (days, s) = (local.div_euclid(86_400) + 719_468, local.rem_euclid(86_400));
    let era = days.div_euclid(146_097);
    let doe = days - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{:02}-{:02} {:02}:{:02}", yoe + era * 400 + i64::from(m <= 2), m, d, s / 3600, s / 60 % 60)
}

// Zeit einer Datei in Ortszeit; now ist die Ortszeit der Oberfläche, daraus ergibt sich der Abstand zur Weltzeit
fn file_times(file: &Path, now: &str) -> (String, String) {
    let offset = local_secs(now).map(|n| ((n - secs(SystemTime::now())) as f64 / 900.0).round() as i64 * 900).unwrap_or(0);
    let Ok(m) = fs::metadata(file) else { return (now.into(), now.into()) };
    let modified = m.modified().map(secs).unwrap_or(0);
    let created = m.created().map(secs).unwrap_or(modified).min(modified);
    if modified <= 0 { (now.into(), now.into()) } else { (show(created + offset), show(modified + offset)) }
}

// ------------------------------------------------------------------ Git-Historie der Library
// Ist der Bibliotheksordner ein Git-Arbeitsverzeichnis, steht dort, wann ein Symbol dazukam und wann es sich zuletzt
// geändert hat. Ergebnis: Bibliothek:Symbol -> (Prüfsumme, erstellt, geändert)
fn history(lib: &Path) -> HashMap<String, (String, String, String)> {
    let mut out: HashMap<String, (String, String, String)> = HashMap::new();
    if !lib.join(".git").exists() {
        return out;
    }
    let Ok(log) = crate::extra::git(lib, &["log", "--reverse", "--no-renames", "--diff-filter=AM", "--raw", "--no-abbrev", "--date=format-local:%Y-%m-%d %H:%M", "--format=@%ad", "--", "symbols"]) else { return out };
    let mut jobs: Vec<(String, String, String)> = Vec::new(); // (Zeit, Bibliothek, Nummer des Inhalts)
    let mut at = String::new();
    for l in log.lines() {
        if let Some(d) = l.strip_prefix('@') {
            at = d.trim().into();
        } else if let Some((meta, path)) = l.split_once('\t') {
            if let (Some(sha), Some(name)) = (meta.split(' ').nth(3), path.rsplit('/').next().and_then(|n| n.strip_suffix(".kicad_sym"))) {
                jobs.push((at.clone(), name.into(), sha.into()));
            }
        }
    }
    let start = Instant::now();
    let mut c = crate::extra::git_command(lib);
    c.args(["cat-file", "--batch"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    let Ok(mut p) = c.spawn() else { return out };
    if let (Some(mut i), Some(o)) = (p.stdin.take(), p.stdout.take()) {
        let mut o = BufReader::new(o);
        for (at, name, sha) in jobs {
            if start.elapsed() > HISTORY_MAX {
                out.clear(); // eine halbe Historie ergäbe falsche Zeiten
                break;
            }
            let mut read = || -> Option<String> {
                i.write_all(format!("{}\n", sha).as_bytes()).ok()?;
                i.flush().ok()?;
                let mut head = String::new();
                o.read_line(&mut head).ok()?;
                let mut b = vec![0; head.trim().rsplit(' ').next()?.parse::<usize>().ok()? + 1];
                o.read_exact(&mut b).ok()?;
                b.pop();
                String::from_utf8(b).ok()
            };
            let Some(t) = read() else { break };
            for s in symbols(&t) {
                let e = out.entry(format!("{}:{}", name, s.name)).or_insert_with(|| (String::new(), at.clone(), at.clone()));
                if e.0 != s.hash {
                    (e.0, e.2) = (s.hash, at.clone());
                }
            }
        }
    }
    let _ = p.kill();
    let _ = p.wait();
    out
}

// ================================================================== Eintragen
fn state_file() -> PathBuf {
    crate::env::app_data_dir().join("part_dates.json")
}

// now: Ortszeit „JJJJ-MM-TT HH:MM“ der Oberfläche. Ergebnis: Meldungen
pub fn run(lib: &Path, now: &str, backup_dir: &Path) -> Vec<String> {
    run_with(lib, now, backup_dir, &state_file())
}

fn run_with(lib: &Path, now: &str, backup_dir: &Path, state: &Path) -> Vec<String> {
    let mut errors = Vec::new();
    if local_secs(now).is_none() {
        return errors;
    }
    let _one = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut all = load(state);
    let first = !all.contains_key(&store_key(lib));
    let old = all.get(&store_key(lib)).cloned().unwrap_or_default();
    let mut new = Lib::default();
    let mut texts: Vec<(String, PathBuf, String, Vec<Sym>)> = Vec::new();
    for name in aipart::libraries(lib) {
        let file = lib.join("symbols").join(format!("{}.kicad_sym", name));
        let st = stamp(&file);
        let own = format!("{}:", name);
        let mut keep = || new.parts.extend(old.parts.range(own.clone()..).take_while(|(k, _)| k.starts_with(&own)).map(|(k, v)| (k.clone(), v.clone())));
        if !st.is_empty() && old.files.get(&name) == Some(&st) {
            keep();
            new.files.insert(name, st);
            continue;
        }
        match fs::read_to_string(&file) {
            Ok(t) => {
                let s = symbols(&t);
                texts.push((name, file, t, s));
            }
            Err(_) => keep(),
        }
    }
    if texts.is_empty() && new == old {
        return errors;
    }
    let past = if first { history(lib) } else { HashMap::new() };
    let now_there: BTreeMap<String, (String, String)> = texts.iter().flat_map(|(l, _, _, v)| v.iter().map(move |s| (format!("{}:{}", l, s.name), (s.hash.clone(), s.created.clone())))).chain(new.parts.iter().map(|(k, v)| (k.clone(), (v.h.clone(), v.c.clone())))).collect();
    let mut same: HashMap<(&str, &str), Vec<&String>> = HashMap::new(); // (Prüfsumme, erstellt) -> bekannte Bauteile
    for (k, p) in &old.parts {
        same.entry((&p.h, &p.c)).or_default().push(k);
    }
    for (name, file, t, syms) in texts {
        let times = if first { file_times(&file, now) } else { (now.into(), now.into()) };
        let mut edits = Vec::new();
        let mut found = Vec::new();
        for s in syms {
            let key = format!("{}:{}", name, s.name);
            let e = match old.parts.get(&key) {
                Some(p) => known(p, &s, now),
                None => {
                    let twin = |gone: bool| !s.created.is_empty() && same.get(&(s.hash.as_str(), s.created.as_str())).is_some_and(|l| l.iter().any(|k| **k != key && now_there.contains_key(*k) != gone));
                    let (c, m) = if first {
                        match past.get(&key) {
                            Some((h, c, m)) => (c.clone(), if *h == s.hash { m.clone() } else { times.1.clone() }),
                            None => times.clone(),
                        }
                    } else {
                        (now.to_string(), now.to_string())
                    };
                    let (c, m) = if first || !twin(false) && !twin(true) {
                        // Zeiten, die schon am Symbol stehen, gelten (z. B. von GitHub geladen)
                        let or = |v: &String, x: String| if local_secs(v).is_some() { v.clone() } else { x };
                        (or(&s.created, c), or(&s.modified, m))
                    } else if twin(true) {
                        (s.created.clone(), now.to_string()) // umbenannt oder verschoben
                    } else {
                        (now.to_string(), now.to_string()) // Kopie in KiCad
                    };
                    Seen { h: s.hash.clone(), c, m, ..Default::default() }
                }
            };
            if e.c != s.created || e.m != s.modified {
                edits.push((s.at, e.c.clone(), e.m.clone()));
            }
            found.push((key, e));
        }
        if !edits.is_empty() {
            let blocks = spread(&edits, |((a, z), c, m)| {
                let mut b = t[*a..=*z].to_string();
                arrange::put_hidden(&mut b, CREATED, c);
                arrange::put_hidden(&mut b, MODIFIED, m);
                arrange::sort_fields(&b)
            });
            let mut out = String::with_capacity(t.len() + edits.len() * 500);
            let mut last = 0;
            for (((a, z), _, _), b) in edits.iter().zip(&blocks) {
                out.push_str(&t[last..*a]);
                out.push_str(b);
                last = z + 1;
            }
            out.push_str(&t[last..]);
            if let Err(e) = aipart::copy_backup(&file, backup_dir, 100).and_then(|_| libedit::write_atomic(&file, &out)) {
                // Datei gerade gesperrt: beim nächsten Einlesen noch einmal
                errors.push(format!("{}: {}", name, e));
                let own = format!("{}:", name);
                new.parts.extend(old.parts.iter().filter(|(k, _)| k.starts_with(&own)).map(|(k, v)| (k.clone(), v.clone())));
                continue;
            }
        }
        new.parts.extend(found);
        new.files.insert(name, stamp(&file));
    }
    // beim ersten Mal muss jede Datei geklappt haben, sonst gingen die Zeiten aus der Historie verloren
    if new != old && !(first && !errors.is_empty()) {
        all.insert(store_key(lib), new);
        if let Err(e) = save(state, &all) {
            errors.push(e);
        }
    }
    errors
}

// Zeiten eines schon bekannten Symbols
fn known(p: &Seen, s: &Sym, now: &str) -> Seen {
    let c = if local_secs(&s.created).is_some() { s.created.clone() } else { p.c.clone() };
    let there = local_secs(&s.modified).is_some();
    if p.h == s.hash {
        return Seen { c, m: if there { s.modified.clone() } else { p.m.clone() }, ..p.clone() };
    }
    let undone = s.hash == p.ph && s.modified == p.pm;
    // ein Datum, das hier noch nicht stand, kommt mit dem neuen Stand von woanders (GitHub)
    let foreign = there && s.modified != p.m && s.modified != p.pm;
    let m = if undone || foreign { s.modified.clone() } else { now.to_string() };
    Seen { h: s.hash.clone(), c, m, ph: p.h.clone(), pm: p.m.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sym(name: &str, value: &str, more: &str) -> String {
        format!("\t(symbol \"{name}\"\n\t\t(property \"Reference\" \"R\"\n\t\t)\n\t\t(property \"Value\" \"{value}\"\n\t\t)\n{more}\t\t(symbol \"{name}_0_1\"\n\t\t\t(rectangle\n\t\t\t\t(start -1.0 0)\n\t\t\t)\n\t\t)\n\t)\n")
    }

    struct Env(PathBuf);
    impl Drop for Env {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    impl Env {
        fn new(name: &str) -> Env {
            let d = std::env::temp_dir().join(format!("ked_dates_{}_{}", std::process::id(), name));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(d.join("lib").join("symbols")).unwrap();
            Env(d)
        }
        fn write(&self, lib: &str, s: &[String]) {
            self.put(lib, &format!("(kicad_symbol_lib\n\t(version 20241209)\n{})\n", s.concat()));
        }
        // Windows zählt die Dateizeit in Schritten von bis zu 16 ms; bei gleicher Länge fiele die Änderung sonst nicht auf
        fn put(&self, lib: &str, t: &str) {
            std::thread::sleep(Duration::from_millis(50));
            fs::write(self.file(lib), t).unwrap();
        }
        fn file(&self, lib: &str) -> PathBuf {
            self.0.join("lib").join("symbols").join(format!("{}.kicad_sym", lib))
        }
        fn run(&self, now: &str) {
            let e = run_with(&self.0.join("lib"), now, &self.0.join("backup"), &self.0.join("state.json"));
            assert!(e.is_empty(), "{:?}", e);
        }
        fn dates(&self, lib: &str, s: &str) -> (String, String) {
            let t = fs::read_to_string(self.file(lib)).unwrap();
            let p = library::parse_symbols(&t, lib).into_iter().find(|p| p.symbol == s).unwrap().props;
            (p[CREATED].clone(), p[MODIFIED].clone())
        }
        fn edit(&self, lib: &str, a: &str, b: &str) {
            let t = fs::read_to_string(self.file(lib)).unwrap();
            assert!(t.contains(a), "{}", a);
            self.put(lib, &t.replace(a, b));
        }
    }

    const A: &str = "2026-12-01 08:00";
    const B: &str = "2026-12-02 09:30";
    const C: &str = "2026-12-03 10:45";

    fn pair(a: &str, b: &str) -> (String, String) {
        (a.into(), b.into())
    }

    #[test]
    fn calendar() {
        for t in ["1970-01-01 00:00", "2024-02-29 23:59", "2026-12-29 10:13", "2000-03-01 00:01"] {
            assert_eq!(show(local_secs(t).unwrap()), t);
        }
        assert_eq!(local_secs("1970-01-02 00:01"), Some(86_460));
        assert!(local_secs("").is_none() && local_secs("gestern").is_none());
    }

    #[test]
    fn dates_follow_the_part() {
        let e = Env::new("folgen");
        e.write("T", &[sym("Alt", "1k", "")]);
        // Datei von gestern: Die Zeitzone wird auf Viertelstunden gerundet, eine frische Datei träfe sonst manchmal genau A
        fs::File::options().write(true).open(e.file("T")).unwrap().set_modified(SystemTime::now() - Duration::from_secs(86_400)).unwrap();
        e.run(A);
        // vorhandenes Bauteil: Zeit der Datei, nicht der Einrichtung
        let first = e.dates("T", "Alt");
        assert!(local_secs(&first.0).is_some() && first.0 <= first.1 && first.1 != A);
        let t = fs::read_to_string(e.file("T")).unwrap();
        assert!(t.contains("(property \"Created\" ") && t.contains("(hide yes)"));

        // neu dazu
        e.edit("T", "(version 20241209)\n", &format!("(version 20241209)\n{}", sym("Neu", "2k", "\t\t(property \"Price LCSC (EUR, 100 pcs)\" \"1\"\n\t\t)\n")));
        e.run(A);
        assert_eq!(e.dates("T", "Neu"), pair(A, A));
        assert_eq!(e.dates("T", "Alt"), first);
        // Preise zählen nicht, der Wert schon
        e.edit("T", "pcs)\" \"1\"", "pcs)\" \"22\"");
        e.run(B);
        assert_eq!(e.dates("T", "Neu"), pair(A, A));
        let before = fs::read_to_string(e.file("T")).unwrap();
        e.edit("T", "\"2k\"", "\"2,2k\"");
        e.run(B);
        assert_eq!(e.dates("T", "Neu"), pair(A, B));
        // Zeichnung
        e.edit("T", "(start -1.0 0)", "(start -1 0)"); // KiCad schreibt Zahlen anders, das ist keine Änderung
        e.run(C);
        assert_eq!(e.dates("T", "Neu"), pair(A, B));
        // „Rückgängig“ holt auch das Datum zurück
        e.put("T", &before);
        e.run(C);
        assert_eq!(e.dates("T", "Neu"), pair(A, A));
        // KiCad hatte die Datei noch offen und speichert mit dem alten Datum
        e.edit("T", "\"2k\"", "\"2,2k\"");
        e.run(B);
        e.put("T", &before.replace("\"2k\"", "\"3,3k\""));
        e.run(C);
        assert_eq!(e.dates("T", "Neu"), pair(A, C));
    }

    #[test]
    fn rename_copy_and_import() {
        let e = Env::new("kopie");
        e.write("T", &[sym("X", "x", "")]);
        e.run(A);
        e.write("T", &[sym("X", "x", ""), sym("N", "n", "")]);
        e.run(B);
        assert_eq!(e.dates("T", "N"), pair(B, B));
        // in KiCad kopiert: beginnt neu; umbenannt: behält „Created“
        let t = fs::read_to_string(e.file("T")).unwrap();
        let (_, a, z) = top_symbols(&t).into_iter().find(|x| x.0 == "N").unwrap();
        let copy = t[a..=z].replace("\"N", "\"N2").replace("\"N2\"\n", "\"N2\"\n");
        fs::write(e.file("T"), libedit::append_block(&t, &copy).unwrap()).unwrap();
        e.run(C);
        assert_eq!((e.dates("T", "N"), e.dates("T", "N2")), (pair(B, B), pair(C, C)));
        e.edit("T", "\"N\"", "\"Umbenannt\"");
        e.edit("T", "\"N_0_1\"", "\"Umbenannt_0_1\"");
        e.run(C);
        assert_eq!(e.dates("T", "Umbenannt"), pair(B, C));
        // von GitHub geladen: die Zeiten am Symbol gelten
        e.write("G", &[sym("G", "g", &format!("\t\t(property \"Created\" \"{A}\"\n\t\t)\n\t\t(property \"Modified\" \"{B}\"\n\t\t)\n"))]);
        e.run(C);
        assert_eq!(e.dates("G", "G"), pair(A, B));
        e.edit("G", "\"g\"", "\"g neu\"");
        e.edit("G", B, "2026-12-02 11:11");
        e.run(C);
        assert_eq!(e.dates("G", "G"), pair(A, "2026-12-02 11:11"));
        // gelöschte Angaben kommen zurück
        e.edit("G", A, "");
        e.run(C);
        assert_eq!(e.dates("G", "G").0, A);
    }

    #[test]
    fn first_dates_come_from_git() {
        let e = Env::new("git");
        let lib = e.0.join("lib");
        let git = |a: &[&str], at: &str| {
            let d = format!("{} +0000", at);
            let o = std::process::Command::new("git").arg("-C").arg(&lib).args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"]).args(a).env("GIT_AUTHOR_DATE", &d).env("GIT_COMMITTER_DATE", &d).output();
            o.map(|o| o.status.success()).unwrap_or(false)
        };
        if !git(&["init", "-q"], "2026-01-01 00:00:00") {
            return; // kein Git auf diesem PC
        }
        let commit = |at: &str| assert!(git(&["add", "."], at) && git(&["commit", "-q", "-m", "x"], at));
        e.write("T", &[sym("X", "1", ""), sym("Y", "1", ""), sym("Z", "1", "")]);
        commit("2026-01-10 12:00:00");
        e.write("T", &[sym("X", "2", ""), sym("Y", "1", ""), sym("Z", "1", "")]);
        commit("2026-02-10 12:00:00");
        e.write("T", &[sym("X", "2", ""), sym("Y", "1", ""), sym("Z", "anders", "")]);
        e.run(C);
        let day = |x: &str| { let d = e.dates("T", x); (d.0[..10].to_string(), d.1[..10].to_string()) };
        assert_eq!(day("X"), pair("2026-01-10", "2026-02-10"));
        assert_eq!(day("Y"), pair("2026-01-10", "2026-01-10"));
        // noch nicht eingecheckt geändert: Zeit der Datei
        assert_eq!(day("Z").0, "2026-01-10");
        assert!(day("Z").1 != "2026-01-10");
    }

    // Kopie einer echten Library samt .git: KED_LIB_DIR (wird nur gelesen)
    #[test]
    #[ignore]
    fn real_library_gets_dates() {
        let from = PathBuf::from(std::env::var("KED_LIB_DIR").unwrap());
        let e = Env::new("echt");
        let lib = e.0.join("lib");
        for f in fs::read_dir(from.join("symbols")).unwrap().flatten().filter(|f| f.path().is_file()) {
            fs::copy(f.path(), lib.join("symbols").join(f.file_name())).unwrap();
        }
        if from.join(".git").is_dir() {
            crate::aichange::copy_dir(&from.join(".git"), &lib.join(".git")).unwrap();
        }
        let texts = || -> BTreeMap<String, String> { aipart::libraries(&lib).into_iter().map(|n| (n.clone(), fs::read_to_string(e.file(&n)).unwrap())).collect() };
        let before = texts();
        for (round, now) in [A, B, C].into_iter().enumerate() {
            let t = Instant::now();
            e.run(now);
            println!("Durchgang {}: {:?}", round + 1, t.elapsed());
        }
        for (name, t) in texts() {
            assert!(crate::libsync::sound(&t), "{}", name);
            let old: BTreeMap<_, _> = library::parse_symbols(&before[&name], &name).into_iter().map(|p| (p.symbol.clone(), p.props)).collect();
            let new = library::parse_symbols(&t, &name);
            assert_eq!(old.len(), new.len());
            for mut p in new {
                let (c, m) = (p.props.remove(CREATED).unwrap(), p.props.remove(MODIFIED).unwrap());
                assert!(c <= m, "{}:{} {} {}", name, p.symbol, c, m);
                let mut o = old[&p.symbol].clone();
                o.retain(|k, _| !is_date(k));
                assert_eq!(p.props, o);
            }
            if let Some(p) = library::parse_symbols(&t, &name).first() {
                println!("{}:{} {} {}", name, p.symbol, p.props[CREATED], p.props[MODIFIED]);
            }
        }
    }
}
