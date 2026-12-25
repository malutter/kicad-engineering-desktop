// Erweiterungen: Vorschaubilder, Bibliotheksdateien, Verwendung in Projekten, Revisionen,
// Git-Änderungen, Update-Prüfung, LCSC-Abfrage, neues Symbol aus Vorlage, Aufgabenplanung, alte Versionen
use crate::env;
use crate::library;
use crate::lifecycle;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

// ================================================================== Hilfen
fn kicad_cli() -> Result<String, String> {
    env::find_kicad()
        .into_iter()
        .find_map(|k| k.cli_exe)
        .ok_or_else(|| "kicad-cli wurde nicht gefunden (KiCad installieren).".to_string())
}

fn run_cli(args: &[&str]) -> Result<(), String> {
    let mut c = Command::new(kicad_cli()?);
    c.args(args);
    env::no_window(&mut c);
    let o = c.output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(format!(
            "kicad-cli: {} {}",
            String::from_utf8_lossy(&o.stdout).trim(),
            String::from_utf8_lossy(&o.stderr).trim()
        ));
    }
    Ok(())
}

fn tmp_dir(tag: &str) -> Result<PathBuf, String> {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let d = std::env::temp_dir().join(format!("KED_{}_{}_{}", tag, std::process::id(), n));
    fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}

fn first_file(dir: &Path, ext: &str) -> Option<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().map(|x| x.eq_ignore_ascii_case(ext)).unwrap_or(false))
        .collect();
    v.sort();
    v.into_iter().next()
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(data: &[u8]) -> String {
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for ch in data.chunks(3) {
        let b = [ch[0], *ch.get(1).unwrap_or(&0), *ch.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if ch.len() > 1 { B64[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if ch.len() > 2 { B64[n as usize & 63] as char } else { '=' });
    }
    out
}

// Ordner, die beim Durchsuchen von Projekten übersprungen werden
fn skip_dir(name: &str) -> bool {
    let l = name.to_lowercase();
    l.starts_with('.') || l.ends_with("-backups") || l == "fertigung" || l == "production" || l == "cam-data" || l == "layout" || l == "revisionen" || l == "bom" || l == "documents" || l == "node_modules"
}

fn walk_files(dir: &Path, ext: &str, depth: u32, out: &mut Vec<PathBuf>) {
    if depth > 6 {
        return;
    }
    let rd = match fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return,
    };
    for e in rd.flatten() {
        let p = e.path();
        let n = e.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            if !skip_dir(&n) {
                walk_files(&p, ext, depth + 1, out);
            }
        } else if n.to_lowercase().ends_with(ext) {
            out.push(p);
        }
    }
}

fn rel(lib: &Path, p: &Path) -> String {
    p.strip_prefix(lib).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default()
}

// ================================================================== Vorschaubilder
pub fn render_symbol(lib: &Path, library: &str, symbol: &str) -> Result<String, String> {
    let file = lib.join("symbols").join(format!("{}.kicad_sym", library));
    let out = tmp_dir("sym")?;
    let r = run_cli(&["sym", "export", "svg", "--output", &out.to_string_lossy(), "--symbol", symbol, &file.to_string_lossy()]);
    let svg = r.and_then(|_| {
        let f = first_file(&out, "svg").ok_or_else(|| "kein Bild erzeugt".to_string())?;
        fs::read_to_string(f).map_err(|e| e.to_string())
    });
    let _ = fs::remove_dir_all(&out);
    svg
}

pub fn render_footprint(lib: &Path, fp: &str) -> Result<String, String> {
    let (l, n) = fp.split_once(':').ok_or_else(|| "Footprint ohne Bibliothek".to_string())?;
    let dir = lib.join("footprints").join(format!("{}.pretty", l));
    if !dir.is_dir() {
        return Err(format!("Footprint-Bibliothek nicht gefunden: {}", l));
    }
    let out = tmp_dir("fp")?;
    let r = run_cli(&["fp", "export", "svg", "--output", &out.to_string_lossy(), "--footprint", n, &dir.to_string_lossy()]);
    let svg = r.and_then(|_| {
        let f = first_file(&out, "svg").ok_or_else(|| "kein Bild erzeugt".to_string())?;
        fs::read_to_string(f).map_err(|e| e.to_string())
    });
    let _ = fs::remove_dir_all(&out);
    svg
}

// 3D-Ansicht der Leiterplatte als PNG (data-URL)
pub fn render_board(pcb: &str, side: &str) -> Result<String, String> {
    let out = tmp_dir("pcb")?;
    let png = out.join("board.png");
    let side = if side == "bottom" { "bottom" } else { "top" };
    let render = |file: &str| {
        run_cli(&["pcb", "render", "--output", &png.to_string_lossy(), "--side", side, "--width", "2200", "--height", "1400", "--quality", "basic", "--preset", "follow_plot_settings", file])
    };
    // Lotpaste ausblenden: Kopie des Layouts (im selben Ordner, damit ${KIPRJMOD} stimmt), in deren
    // Plot-Einstellungen F.Paste/B.Paste abgewählt sind; die 3D-Ansicht folgt den Plot-Einstellungen
    let mut r = Err(String::new());
    if let Ok(t) = fs::read_to_string(pcb) {
        if let Some(t2) = without_paste(&t) {
            let tmp = Path::new(pcb).with_file_name(format!("~ked_render_{}.kicad_pcb", std::process::id()));
            if fs::write(&tmp, t2).is_ok() {
                r = render(&tmp.to_string_lossy());
                let _ = fs::remove_file(&tmp);
            }
        }
    }
    if r.is_err() {
        r = render(pcb);
    }
    let res = r.and_then(|_| fs::read(&png).map_err(|e| e.to_string())).map(|b| format!("data:image/png;base64,{}", base64(&b)));
    let _ = fs::remove_dir_all(&out);
    res
}

// Ebenenauswahl der Plot-Einstellungen ohne Lotpaste (Bits 13 = F.Paste, 15 = B.Paste, Nummerierung ab KiCad 9)
fn without_paste(t: &str) -> Option<String> {
    const DEFAULT: &str = "0x00000000_00000000_55555555_575555ff";
    if let Some(i) = t.find("(layerselection ") {
        let v0 = i + "(layerselection ".len();
        let v1 = v0 + t[v0..].find(')')?;
        let val = t[v0..v1].trim();
        let groups: Vec<&str> = val.trim_start_matches("0x").split('_').collect();
        if groups.len() != 4 {
            return None;
        }
        let low = u32::from_str_radix(groups[3], 16).ok()? & !((1u32 << 13) | (1u32 << 15));
        let new = format!("0x{}_{}_{}_{:08x}", groups[0], groups[1], groups[2], low);
        return Some(format!("{}{}{}", &t[..v0], new, &t[v1..]));
    }
    // keine Plot-Einstellungen: am Ende des setup-Blocks anhängen
    let i = t.find("(setup")?;
    let e = block_end(t, i)?;
    Some(format!("{}\t(pcbplotparams\n\t\t\t(layerselection {})\n\t\t\t(plot_on_all_layers_selection 0x00000000_00000000_00000000_00000000)\n\t\t)\n\t{}", &t[..e], DEFAULT, &t[e..]))
}

// ================================================================== Bibliotheksdateien (für „Bibliothek prüfen“)
#[derive(Serialize, Default)]
pub struct LibFiles {
    pub footprints: Vec<String>,                  // "Bibliothek:Name"
    pub fp_models: HashMap<String, Vec<String>>,  // Footprint -> 3D-Modellpfade wie eingetragen
    pub models: Vec<String>,                      // "3dmodels/…" (relativ zur Bibliothek)
    pub datasheets: Vec<String>,                  // "datasheets/…"
}

fn all_files(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    if depth > 4 {
        return;
    }
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                all_files(&p, out, depth + 1);
            } else {
                out.push(p);
            }
        }
    }
}

pub fn library_files(lib: &Path) -> LibFiles {
    let mut r = LibFiles::default();
    if let Ok(rd) = fs::read_dir(lib.join("footprints")) {
        for e in rd.flatten() {
            let d = e.path();
            let n = e.file_name().to_string_lossy().to_string();
            if !d.is_dir() || !n.to_lowercase().ends_with(".pretty") {
                continue;
            }
            let libname = &n[..n.len() - 7];
            if let Ok(fr) = fs::read_dir(&d) {
                for f in fr.flatten() {
                    let p = f.path();
                    if !p.extension().map(|x| x.eq_ignore_ascii_case("kicad_mod")).unwrap_or(false) {
                        continue;
                    }
                    let key = format!("{}:{}", libname, p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
                    let mut models = Vec::new();
                    if let Ok(t) = fs::read_to_string(&p) {
                        let mut rest = t.as_str();
                        while let Some(i) = rest.find("(model \"") {
                            let after = &rest[i + 8..];
                            if let Some(j) = after.find('"') {
                                models.push(after[..j].to_string());
                                rest = &after[j..];
                            } else {
                                break;
                            }
                        }
                    }
                    r.fp_models.insert(key.clone(), models);
                    r.footprints.push(key);
                }
            }
        }
    }
    let mut v = Vec::new();
    all_files(&lib.join("3dmodels"), &mut v, 0);
    r.models = v.iter().map(|p| rel(lib, p)).collect();
    let mut d = Vec::new();
    all_files(&lib.join("datasheets"), &mut d, 0);
    r.datasheets = d.iter().map(|p| rel(lib, p)).collect();
    r.footprints.sort();
    r
}

// ================================================================== Projekte und Verwendung
#[derive(Serialize, Clone)]
pub struct ProjectInfo {
    pub name: String,
    pub dir: String,
    pub pro: String,
}

pub fn find_projects(root: &Path) -> Vec<ProjectInfo> {
    let mut v = Vec::new();
    walk_files(root, ".kicad_pro", 0, &mut v);
    let mut r: Vec<ProjectInfo> = v
        .into_iter()
        .map(|p| ProjectInfo {
            name: {
                let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                match p.parent().and_then(rev_label) {
                    Some(r) => format!("{} · Rev {}", stem, r),
                    None => stem,
                }
            },
            dir: p.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default(),
            pro: p.to_string_lossy().to_string(),
        })
        .collect();
    r.sort_by_key(|p| p.name.to_lowercase());
    r
}

#[derive(Serialize, Clone)]
pub struct Use {
    pub project: String,
    pub sch: String,
    pub count: u32,
}

// "Bibliothek:Symbol" -> Verwendungen in allen Schaltplänen unter dem Projektordner
pub fn symbol_usage(root: &Path) -> HashMap<String, Vec<Use>> {
    let mut files = Vec::new();
    walk_files(root, ".kicad_sch", 0, &mut files);
    let mut map: HashMap<String, Vec<Use>> = HashMap::new();
    for f in files {
        let t = match fs::read_to_string(&f) {
            Ok(t) => t,
            Err(_) => continue,
        };
        // Projektname: .kicad_pro im selben Ordner, sonst der Ordnername
        let dir = f.parent().map(|d| d.to_path_buf()).unwrap_or_default();
        let project = fs::read_dir(&dir)
            .ok()
            .and_then(|rd| {
                rd.flatten()
                    .map(|e| e.path())
                    .find(|p| p.extension().map(|x| x.eq_ignore_ascii_case("kicad_pro")).unwrap_or(false))
            })
            .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_string()))
            .unwrap_or_else(|| dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
        // neue Struktur <Projekt>\<Revision>\…: Revision mit anzeigen
        let project = match rev_label(&dir) {
            Some(r) => format!("{} · Rev {}", project, r),
            None => project,
        };
        let mut counts: BTreeMap<String, u32> = BTreeMap::new();
        let mut rest = t.as_str();
        while let Some(i) = rest.find("(lib_id \"") {
            let after = &rest[i + 9..];
            if let Some(j) = after.find('"') {
                *counts.entry(after[..j].to_string()).or_insert(0) += 1;
                rest = &after[j..];
            } else {
                break;
            }
        }
        for (k, c) in counts {
            map.entry(k).or_default().push(Use { project: project.clone(), sch: f.to_string_lossy().to_string(), count: c });
        }
    }
    map
}

// ================================================================== Revision
#[derive(Serialize)]
pub struct RevResult {
    pub old: String,
    pub new: String,
    pub files: Vec<String>,
}

pub fn next_rev(old: &str) -> String {
    let o = old.trim();
    if o.is_empty() {
        return "1".into();
    }
    // letzte Zahl erhöhen ("3" -> "4", "V1.2" -> "V1.3")
    let chars: Vec<char> = o.chars().collect();
    let mut end = chars.len();
    while end > 0 && !chars[end - 1].is_ascii_digit() {
        end -= 1;
    }
    if end > 0 {
        let mut st = end;
        while st > 0 && chars[st - 1].is_ascii_digit() {
            st -= 1;
        }
        let num: String = chars[st..end].iter().collect();
        if let Ok(n) = num.parse::<u64>() {
            let pre: String = chars[..st].iter().collect();
            let post: String = chars[end..].iter().collect();
            return format!("{}{}{}", pre, n + 1, post);
        }
    }
    // einzelner Buchstabe: A -> B
    if chars.len() == 1 && chars[0].is_ascii_alphabetic() && chars[0] != 'z' && chars[0] != 'Z' {
        return (((chars[0] as u8) + 1) as char).to_string();
    }
    format!("{}-2", o)
}

fn find_value(t: &str, key: &str, from: usize, to: usize) -> Option<(usize, usize)> {
    let pat = format!("({} \"", key);
    let i = t[from..to].find(&pat)? + from + pat.len();
    let j = t[i..to].find('"')? + i;
    Some((i, j))
}

pub(crate) fn title_block(t: &str) -> Option<(usize, usize)> {
    let s = t.find("(title_block")?;
    let b = t.as_bytes();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut k = s;
    while k < b.len() {
        let c = b[k];
        if in_str {
            if c == b'\\' {
                k += 1;
            } else if c == b'"' {
                in_str = false;
            }
        } else if c == b'"' {
            in_str = true;
        } else if c == b'(' {
            depth += 1;
        } else if c == b')' {
            depth -= 1;
            if depth == 0 {
                return Some((s, k));
            }
        }
        k += 1;
    }
    None
}

pub(crate) fn read_rev(path: &Path) -> Option<String> {
    let t = fs::read_to_string(path).ok()?;
    let (s, e) = title_block(&t)?;
    let (i, j) = find_value(&t, "rev", s, e)?;
    Some(t[i..j].to_string())
}

pub(crate) fn write_rev(path: &Path, rev: &str, date: &str) -> Result<(), String> {
    let mut t = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let (s, e) = match title_block(&t) {
        Some(x) => x,
        None => {
            // kein Schriftfeld: hinter der ersten Zeile einfügen
            let i = t.find('\n').ok_or("Datei ist leer")? + 1;
            t.insert_str(i, &format!("\t(title_block\n\t\t(date \"{}\")\n\t\t(rev \"{}\")\n\t)\n", date, rev));
            fs::write(path, t).map_err(|e| e.to_string())?;
            return Ok(());
        }
    };
    let mut block = t[s..=e].to_string();
    let blen = block.len();
    if let Some((i, j)) = find_value(&block, "rev", 0, blen) {
        block.replace_range(i..j, rev);
    } else {
        let ins = "(title_block".len();
        block.insert_str(ins, &format!("\n\t\t(rev \"{}\")", rev));
    }
    let blen = block.len();
    if let Some((i, j)) = find_value(&block, "date", 0, blen) {
        block.replace_range(i..j, date);
    }
    t.replace_range(s..=e, &block);
    fs::write(path, t).map_err(|e| e.to_string())
}

pub fn bump_revision(pro: &str, date: &str) -> Result<RevResult, String> {
    let base = pro.trim_end_matches(".kicad_pro").trim_end_matches(".kicad_pcb").trim_end_matches(".kicad_sch").to_string();
    let sch = PathBuf::from(format!("{}.kicad_sch", base));
    let pcb = PathBuf::from(format!("{}.kicad_pcb", base));
    let old = read_rev(&sch).or_else(|| read_rev(&pcb)).unwrap_or_default();
    let new = next_rev(&old);
    let mut files = Vec::new();
    for f in [&sch, &pcb] {
        if f.is_file() {
            write_rev(f, &new, date)?;
            files.push(f.to_string_lossy().to_string());
        }
    }
    if files.is_empty() {
        return Err("Weder Schaltplan noch Leiterplatte gefunden.".into());
    }
    Ok(RevResult { old, new, files })
}

pub fn read_revision(pro: &str) -> String {
    let base = pro.trim_end_matches(".kicad_pro").trim_end_matches(".kicad_pcb").trim_end_matches(".kicad_sch").to_string();
    read_rev(Path::new(&format!("{}.kicad_sch", base)))
        .or_else(|| read_rev(Path::new(&format!("{}.kicad_pcb", base))))
        .unwrap_or_default()
}

// ================================================================== Git
fn git_exe() -> PathBuf {
    for var in ["ProgramW6432", "ProgramFiles"] {
        if let Some(p) = env::env_path(var) {
            let g = p.join("Git").join("cmd").join("git.exe");
            if g.is_file() {
                return g;
            }
        }
    }
    if let Some(p) = env::env_path("LOCALAPPDATA") {
        let g = p.join("Programs").join("Git").join("cmd").join("git.exe");
        if g.is_file() {
            return g;
        }
    }
    PathBuf::from("git.exe")
}

fn git(lib: &Path, args: &[&str]) -> Result<String, String> {
    let mut c = Command::new(git_exe());
    c.arg("-C").arg(lib).args(["-c", "core.quotepath=off"]).args(args);
    c.env("GIT_TERMINAL_PROMPT", "0");
    env::no_window(&mut c);
    let o = c.output().map_err(|e| format!("Git wurde nicht gefunden ({}). Bitte Git für Windows installieren.", e))?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&o.stdout).to_string())
}

#[derive(Serialize)]
pub struct Change {
    pub status: String,
    pub path: String,
}

pub fn git_changes(lib: &Path) -> Result<Vec<Change>, String> {
    let out = git(lib, &["status", "--porcelain=v1", "-uall"])?;
    let mut v = Vec::new();
    for line in out.lines() {
        if line.len() < 4 {
            continue;
        }
        let st = line[..2].to_string();
        let mut p = line[3..].trim().to_string();
        if let Some(i) = p.find(" -> ") {
            p = p[i + 4..].to_string();
        }
        v.push(Change { status: st, path: p.trim_matches('"').to_string() });
    }
    Ok(v)
}

#[derive(Serialize, Default)]
pub struct SymChange {
    pub symbol: String,
    pub fields: Vec<(String, String, String)>, // Feld, alt, neu
}

#[derive(Serialize, Default)]
pub struct SymDiff {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<SymChange>,
}

pub fn git_symbol_diff(lib: &Path, relpath: &str) -> Result<SymDiff, String> {
    let old = git(lib, &["show", &format!("HEAD:{}", relpath.replace('\\', "/"))]).unwrap_or_default();
    let new = fs::read_to_string(lib.join(relpath)).unwrap_or_default();
    let a = library::parse_symbols(&old, "");
    let b = library::parse_symbols(&new, "");
    let am: HashMap<&str, &library::Part> = a.iter().map(|p| (p.symbol.as_str(), p)).collect();
    let bm: HashMap<&str, &library::Part> = b.iter().map(|p| (p.symbol.as_str(), p)).collect();
    let mut d = SymDiff::default();
    for p in &b {
        match am.get(p.symbol.as_str()) {
            None => d.added.push(p.symbol.clone()),
            Some(o) => {
                let mut keys: Vec<&String> = o.props.keys().chain(p.props.keys()).collect();
                keys.sort();
                keys.dedup();
                let mut fields = Vec::new();
                for k in keys {
                    let x = o.props.get(k).cloned().unwrap_or_default();
                    let y = p.props.get(k).cloned().unwrap_or_default();
                    if x != y {
                        fields.push((k.clone(), x, y));
                    }
                }
                if !fields.is_empty() {
                    d.changed.push(SymChange { symbol: p.symbol.clone(), fields });
                }
            }
        }
    }
    for p in &a {
        if !bm.contains_key(p.symbol.as_str()) {
            d.removed.push(p.symbol.clone());
        }
    }
    Ok(d)
}

#[derive(Serialize, Default)]
pub struct RemoteInfo {
    pub branch: String,
    pub behind: u32,
    pub ahead: u32,
    pub remote_version: Option<String>,
    pub local_version: Option<String>,
}

fn json_version(t: &str) -> Option<String> {
    let j: serde_json::Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()?;
    j.get("version")?.as_str().map(|s| s.to_string())
}

// Neue Version auf GitHub? (git fetch, dann Version in tauri.conf.json auf origin vergleichen)
// Liegt der Quellcode nicht mehr in der Bibliothek (<Bibliothek>\.misc\app-tauri), gibt es dort keine Updates:
// das Programm steht dann allein in %LOCALAPPDATA%\Programs\KiCadEngineeringDesktop und wird dort neu gebaut.
pub fn git_remote_version(lib: &Path) -> Result<RemoteInfo, String> {
    let mut r = RemoteInfo::default();
    if !lib.join(".misc").join("app-tauri").join("src-tauri").is_dir() {
        return Ok(r);
    }
    r.branch = git(lib, &["rev-parse", "--abbrev-ref", "HEAD"])?.trim().to_string();
    git(lib, &["fetch", "--quiet", "origin"])?;
    let up = format!("origin/{}", r.branch);
    r.behind = git(lib, &["rev-list", "--count", &format!("HEAD..{}", up)]).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    r.ahead = git(lib, &["rev-list", "--count", &format!("{}..HEAD", up)]).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    let cfg = ".misc/app-tauri/src-tauri/tauri.conf.json";
    r.remote_version = git(lib, &["show", &format!("{}:{}", up, cfg)]).ok().and_then(|t| json_version(&t));
    r.local_version = fs::read_to_string(lib.join(cfg)).ok().and_then(|t| json_version(&t));
    Ok(r)
}

// ================================================================== Updates über GitHub-Releases
pub const DEFAULT_REPO: &str = "https://github.com/malutter/kicad-engineering-desktop";

// „https://github.com/<Besitzer>/<Repo>“ (auch mit .git oder weiterem Pfad) oder „<Besitzer>/<Repo>“ -> (Besitzer, Repo)
fn parse_repo(repo: &str) -> Result<(String, String), String> {
    let mut t = repo.trim();
    if t.is_empty() {
        t = DEFAULT_REPO;
    }
    for p in ["https://", "http://"] {
        if let Some(r) = t.strip_prefix(p) {
            t = r;
        }
    }
    if let Some(r) = t.strip_prefix("www.") {
        t = r;
    }
    if let Some(r) = t.strip_prefix("github.com/") {
        t = r;
    }
    let mut it = t.split('/').filter(|x| !x.is_empty());
    let owner = it.next().unwrap_or("").to_string();
    let name = it.next().unwrap_or("").trim_end_matches(".git").to_string();
    let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    if !ok(&owner) || !ok(&name) {
        return Err(format!("Ungültige Repository-Adresse: {} (erwartet: https://github.com/<Besitzer>/<Repository>)", repo.trim()));
    }
    Ok((owner, name))
}

pub fn latest_release(repo: &str) -> Result<String, String> {
    let (owner, name) = parse_repo(repo)?;
    let api = format!("https://api.github.com/repos/{}/{}/releases/latest", owner, name);
    let script = r#"
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
[Console]::OutputEncoding = [Text.Encoding]::UTF8
try {
    $r = Invoke-RestMethod -Uri $env:KED_URL -UserAgent 'KiCadEngineeringDesktop' -TimeoutSec 20 -Headers @{ Accept = 'application/vnd.github+json' }
} catch {
    if ($_.Exception.Response -and [int]$_.Exception.Response.StatusCode -eq 404) { [Console]::Error.Write('NORELEASE') }
    else { [Console]::Error.Write($_.Exception.Message) }
    exit 1
}
$a = @($r.assets | Where-Object { $_.name -like '*Setup*.exe' })[0]
[Console]::Out.Write((@{ tag = $r.tag_name; url = $r.html_url; asset = $a.browser_download_url; name = $a.name } | ConvertTo-Json -Compress))
"#;
    env::run_ps_capture(script, &[("KED_URL", api)]).map_err(|e| {
        if e.contains("NORELEASE") {
            "Auf GitHub wurde kein Release gefunden (Repository-Adresse prüfen; private Repositories werden nicht unterstützt).".to_string()
        } else {
            e
        }
    })
}

// Kennzeichen in der uninstall.exe (Kopie des Setups): sie kann ein Update selbst laden (ab 0.2.23, WEB_UPDATE in setup\src\main.rs)
const WEB_UPDATE: &[u8] = b"KED-SETUP-WEB-UPDATE-1";

// Update starten. Es gibt nur ein Fenster, das des Setups: die uninstall.exe im Programmordner ist eine Kopie des
// Setups; eine Kopie davon im Temp-Ordner zeigt das Fenster, lädt das neue Setup, wartet, bis dieses Programm beendet
// ist, lässt das neue Setup die Programmdateien ersetzen und startet das Programm wieder.
// Fehlt sie oder ist sie zu alt, wird das Setup hier geladen und zeigt dann selbst dasselbe Fenster.
pub fn install_release(url: &str, name: &str, version: &str, repo: &str, lang: &str) -> Result<(), String> {
    let (owner, rname) = parse_repo(repo)?;
    let prefix = format!("https://github.com/{}/{}/releases/download/", owner, rname).to_lowercase();
    if !url.to_lowercase().starts_with(&prefix)
        || name.is_empty()
        || name.contains(['\\', '/', ':'])
        || !name.to_lowercase().ends_with(".exe")
    {
        return Err("Unerwartete Download-Adresse.".into());
    }
    // echter Temp-Ordner des Benutzers (nicht der Programmordner, den das Setup ersetzt)
    let dir = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Temp");
    let _ = fs::create_dir_all(&dir);
    let helper = env::install_dir().join("uninstall.exe");
    if fs::read(&helper).map(|b| b.windows(WEB_UPDATE.len()).any(|w| w == WEB_UPDATE)).unwrap_or(false) {
        let file = dir.join(format!("KED_Update_{}.exe", std::process::id()));
        if fs::copy(&helper, &file).is_ok() {
            let version: String = version.chars().filter(|c| c.is_ascii_alphanumeric() || ".-".contains(*c)).collect();
            return start_update(&file, &dir, lang, &["--url", url, "--name", name, "--version", &version]);
        }
    }
    let file = dir.join(name);
    let script = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Invoke-WebRequest -Uri $env:KED_URL -OutFile $env:KED_FILE -UserAgent 'KiCadEngineeringDesktop' -UseBasicParsing -TimeoutSec 300
"#;
    env::run_ps_capture(script, &[("KED_URL", url.to_string()), ("KED_FILE", file.to_string_lossy().to_string())])?;
    start_update(&file, &dir, lang, &[])
}

// Setup (file) mit --update starten und warten, bis sein Fenster zu sehen ist
fn start_update(file: &Path, dir: &Path, lang: &str, extra: &[&str]) -> Result<(), String> {
    let mut c = std::process::Command::new(file);
    c.arg("--update")
        .arg("--dir")
        .arg(env::install_dir())
        .arg("--pid")
        .arg(std::process::id().to_string())
        .arg("--lang")
        .arg(if lang == "de" { "de" } else { "en" })
        .args(extra)
        .current_dir(dir);
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    wait_update_window(&mut child);
    // gleich wieder beendet: dieses Programm bleibt offen
    match child.try_wait() {
        Ok(Some(st)) if !st.success() => Err(format!("Setup: {}", st)),
        _ => Ok(()),
    }
}

// Dieses Programm bleibt offen, bis das Update-Fenster des Setups zu sehen ist (höchstens 10 s): so entsteht keine
// Lücke ohne Anzeige, und das Setup darf sein Fenster nach vorn holen.
#[cfg(windows)]
fn wait_update_window(child: &mut std::process::Child) {
    use std::ffi::c_void;
    #[link(name = "user32")]
    extern "system" {
        fn AllowSetForegroundWindow(pid: u32) -> i32;
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
        fn IsWindowVisible(h: *mut c_void) -> i32;
    }
    // Titel wie in update_window (setup\src\main.rs)
    let title: Vec<u16> = "KiCad Engineering Desktop – Update".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { AllowSetForegroundWindow(child.id()) };
    for _ in 0..100 {
        let h = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
        if (!h.is_null() && unsafe { IsWindowVisible(h) } != 0) || !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}
#[cfg(not(windows))]
fn wait_update_window(_: &mut std::process::Child) {}

// ================================================================== LCSC
// Produktdaten von LCSC (wie in Check_Prices.ps1), Rückgabe als JSON-Text. LCSC nennt in der Antwort keinen Zeichensatz,
// deshalb wird sie selbst als UTF-8 gelesen. Das Cookie muss in die Sitzung: Aus -Headers übernimmt Windows PowerShell 5.1
// es nicht, die Preise kämen dann in US-Dollar.
pub fn lcsc_lookup(code: &str) -> Result<String, String> {
    let c = code.trim().to_uppercase();
    if !c.starts_with('C') || c.len() < 2 || !c[1..].chars().all(|x| x.is_ascii_digit()) {
        return Err("Bitte eine LCSC-Nummer wie C25744 eingeben.".into());
    }
    let script = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$s = New-Object Microsoft.PowerShell.Commands.WebRequestSession
$s.Cookies.Add((New-Object Net.Cookie('currencyCode', 'EUR', '/', 'wmsc.lcsc.com')))
$url = 'https://wmsc.lcsc.com/ftps/wm/product/detail?productCode=' + $env:KED_CODE
$r = Invoke-WebRequest -Uri $url -WebSession $s -UserAgent 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)' -UseBasicParsing -TimeoutSec 30
[Console]::Out.Write([Text.Encoding]::UTF8.GetString($r.RawContentStream.ToArray()))
"#;
    let t = env::run_ps_capture(script, &[("KED_CODE", c.clone())])?;
    let mut v = lcsc_result(&t, &c)?;
    if lcsc_needs_rate(&v) {
        lcsc_to_eur(&mut v, usd_per_eur());
    }
    Ok(v.to_string())
}

fn lcsc_result(text: &str, code: &str) -> Result<serde_json::Value, String> {
    let mut v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| "Die Antwort von LCSC ist nicht lesbar.".to_string())?;
    let r = v["result"].take();
    if r.as_object().map(|o| o.is_empty()).unwrap_or(true) {
        return Err(format!("LCSC kennt die Nummer {} nicht.", code));
    }
    Ok(r)
}

fn lcsc_needs_rate(v: &serde_json::Value) -> bool {
    v["currencyType"].as_str() != Some("EUR") && v["productPriceList"].as_array().map(|a| !a.is_empty()).unwrap_or(false)
}

// Falls LCSC trotz Cookie US-Dollar liefert: mit dem Kurs der EZB umrechnen, wie in Check_Prices.ps1
fn lcsc_to_eur(v: &mut serde_json::Value, rate: Option<f64>) {
    let Some(rate) = rate.filter(|r| *r > 0.0) else { return };
    for x in v["productPriceList"].as_array_mut().into_iter().flatten() {
        let Some(usd) = x["usdPrice"].as_f64().or_else(|| x["usdPrice"].as_str().and_then(|s| s.trim().parse().ok())) else { return };
        x["currencyPrice"] = serde_json::json!(usd / rate);
    }
    v["currencyType"] = serde_json::json!("EUR");
}

// Kurs der EZB: US-Dollar je Euro
fn usd_per_eur() -> Option<f64> {
    let script = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$x = (Invoke-WebRequest -Uri 'https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml' -UseBasicParsing -TimeoutSec 20).Content
$m = [regex]::Match($x, "currency=['""]USD['""]\s+rate=['""]([0-9.]+)")
[Console]::Out.Write($m.Groups[1].Value)
"#;
    env::run_ps_capture(script, &[]).ok()?.trim().parse().ok()
}

#[cfg(test)]
mod lcsc_tests {
    use super::*;

    #[test]
    fn euro_price_and_text() {
        let t = r#"{"code":200,"result":{"productModel":"0402WGF1000TCE","productIntroEn":"100Ω ±1%","currencyType":"EUR","stockNumber":2730800,"productPriceList":[{"ladder":100,"usdPrice":0.0011,"currencyPrice":0.0010},{"ladder":1000,"usdPrice":0.0008,"currencyPrice":0.0007}]}}"#;
        let v = lcsc_result(t, "C25076").unwrap();
        assert!(!lcsc_needs_rate(&v));
        assert_eq!(v["productIntroEn"], "100Ω ±1%");
        assert_eq!(crate::aipart::lcsc_price(&v, 1), "0.0010 €");
        assert_eq!(crate::aipart::lcsc_price(&v, 5000), "0.0007 €");
        assert!(lcsc_result(r#"{"code":200,"result":null}"#, "C1").unwrap_err().contains("kennt die Nummer"));
    }

    #[test]
    fn dollar_is_converted() {
        let mut v = serde_json::json!({ "currencyType": "USD", "productPriceList": [{ "ladder": 1, "usdPrice": 1.4686, "currencyPrice": 1.4686 }] });
        assert!(lcsc_needs_rate(&v));
        lcsc_to_eur(&mut v, None);
        assert_eq!(crate::aipart::lcsc_price(&v, 1), "", "ohne Kurs kein Dollarbetrag als Euro");
        lcsc_to_eur(&mut v, Some(1.0695));
        assert_eq!(crate::aipart::lcsc_price(&v, 1), "1.3732 €");
    }
}

// ================================================================== Bauteilsuche nach Text
// Treffer einer Suche; nachgeschlagen wird das Teil danach über seine LCSC-Nummer
#[derive(Clone, Default)]
pub struct Part {
    pub lcsc: String,
    pub mpn: String,
    pub maker: String,
    pub package: String,
    pub description: String,
    pub stock: Option<i64>,
}

fn post_json(url: &str, body: serde_json::Value) -> Result<serde_json::Value, String> {
    let script = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$b = [Text.Encoding]::UTF8.GetBytes($env:KED_BODY)
$r = Invoke-WebRequest -Uri $env:KED_URL -Method Post -Body $b -ContentType 'application/json' -UserAgent 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)' -UseBasicParsing -TimeoutSec 30
[Console]::Out.Write([Text.Encoding]::UTF8.GetString($r.RawContentStream.ToArray()))
"#;
    let t = env::run_ps_capture(script, &[("KED_URL", url.to_string()), ("KED_BODY", body.to_string())])?;
    let v: serde_json::Value = serde_json::from_str(&t).map_err(|_| "Die Antwort der Bauteilsuche ist nicht lesbar.".to_string())?;
    // Fehler stehen im Inhalt, der HTTP-Status ist trotzdem 200
    if v["code"].as_i64() != Some(200) {
        return Err(format!("Die Bauteilsuche meldet: {}", v["msg"].as_str().or(v["message"].as_str()).unwrap_or("unbekannter Fehler")));
    }
    Ok(v)
}

fn part_list(list: &serde_json::Value, keys: [&str; 6]) -> Vec<Part> {
    let t = |x: &serde_json::Value, k: &str| x[k].as_str().unwrap_or("").trim().to_string();
    list.as_array()
        .into_iter()
        .flatten()
        .map(|x| Part { lcsc: t(x, keys[0]).to_uppercase(), mpn: t(x, keys[1]), maker: t(x, keys[2]), package: t(x, keys[3]), description: t(x, keys[4]), stock: x[keys[5]].as_i64() })
        .filter(|p| p.lcsc.len() > 1 && p.lcsc.starts_with('C') && p.lcsc[1..].bytes().all(|b| b.is_ascii_digit()))
        .collect()
}

// LCSC: liefert nur bei vollständiger Herstellernummer Treffer
pub fn lcsc_exact(text: &str) -> Result<Vec<Part>, String> {
    let v = post_json("https://wmsc.lcsc.com/ftps/wm/search/v3/global", serde_json::json!({ "keyword": text.trim() }))?;
    Ok(part_list(&v["result"]["exactMatchResult"], ["productCode", "productModel", "brandNameEn", "encapStandard", "productIntroEn", "stockNumber"]))
}

// JLCPCB: derselbe Katalog mit denselben Nummern, sucht auch nach Werten und Teilen der Herstellernummer
pub fn parts_search(text: &str) -> Result<Vec<Part>, String> {
    let v = post_json("https://jlcpcb.com/api/overseas-pcb-order/v1/shoppingCart/smtGood/selectSmtComponentList/v2", serde_json::json!({ "keyword": text.trim(), "currentPage": 1, "pageSize": 20 }))?;
    Ok(part_list(&v["data"]["componentPageInfo"]["list"], ["componentCode", "componentModelEn", "componentBrandEn", "componentSpecificationEn", "describe", "stockCount"]))
}

// ================================================================== neues Symbol aus Vorlage
// Bereiche der Symbole auf oberster Ebene: (Name, Start, Ende inklusive)
pub(crate) fn top_symbols(t: &str) -> Vec<(String, usize, usize)> {
    let b = t.as_bytes();
    let mut v = Vec::new();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut start = 0usize;
    let mut k = 0usize;
    while k < b.len() {
        let c = b[k];
        if in_str {
            if c == b'\\' {
                k += 1;
            } else if c == b'"' {
                in_str = false;
            }
        } else if c == b'"' {
            in_str = true;
        } else if c == b'(' {
            depth += 1;
            if depth == 2 {
                start = k;
            }
        } else if c == b')' {
            if depth == 2 {
                let blk = &t[start..=k];
                if let Some(rest) = blk.strip_prefix("(symbol \"") {
                    if let Some(j) = rest.find('"') {
                        v.push((rest[..j].to_string(), start, k));
                    }
                }
            }
            depth -= 1;
        }
        k += 1;
    }
    v
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

pub(crate) fn set_prop(block: &mut String, key: &str, value: &str) {
    let pat = format!("(property \"{}\" \"", esc(key));
    if let Some(i) = block.find(&pat) {
        let st = i + pat.len();
        let b = block.as_bytes();
        let mut k = st;
        while k < b.len() {
            if b[k] == b'\\' {
                k += 2;
                continue;
            }
            if b[k] == b'"' {
                break;
            }
            k += 1;
        }
        block.replace_range(st..k, &esc(value));
        return;
    }
    // neues, unsichtbares Feld vor den Untersymbolen einfügen
    let prop = format!(
        "\t\t(property \"{}\" \"{}\"\n\t\t\t(at 0 0 0)\n\t\t\t(effects\n\t\t\t\t(font\n\t\t\t\t\t(size 1.27 1.27)\n\t\t\t\t)\n\t\t\t\t(hide yes)\n\t\t\t)\n\t\t)\n",
        esc(key),
        esc(value)
    );
    let pos = block.find("\n\t\t(symbol \"").map(|i| i + 1).or_else(|| block.rfind("\n\t)").map(|i| i + 1)).unwrap_or(block.len());
    block.insert_str(pos, &prop);
}

// Feld entfernen (samt Unterausdrücken und der eigenen Zeile). Endet key auf ", ", gilt er als Anfang
// des Feldnamens (z. B. "Price 2 (EUR, " für jede Preisstaffel). Liefert true, wenn etwas entfernt wurde.
pub(crate) fn remove_prop(block: &mut String, key: &str) -> bool {
    let prefix = key.ends_with(", ");
    let pat = if prefix { format!("(property \"{}", esc(key)) } else { format!("(property \"{}\" \"", esc(key)) };
    let i = match block.find(&pat) {
        Some(i) => i,
        None => return false,
    };
    let b = block.as_bytes();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut k = i;
    let mut end = None;
    while k < b.len() {
        let c = b[k];
        if in_str {
            if c == b'\\' {
                k += 1;
            } else if c == b'"' {
                in_str = false;
            }
        } else if c == b'"' {
            in_str = true;
        } else if c == b'(' {
            depth += 1;
        } else if c == b')' {
            depth -= 1;
            if depth == 0 {
                end = Some(k + 1);
                break;
            }
        }
        k += 1;
    }
    let Some(mut e) = end else { return false };
    // ganze Zeile entfernen: Einrückung davor, Zeilenende danach
    let mut s = i;
    while s > 0 && (b[s - 1] == b'\t' || b[s - 1] == b' ') {
        s -= 1;
    }
    if e < b.len() && b[e] == b'\r' {
        e += 1;
    }
    if e < b.len() && b[e] == b'\n' {
        e += 1;
    }
    block.replace_range(s..e, "");
    true
}

pub fn create_symbol(lib: &Path, library: &str, template: &str, name: &str, props: &[(String, String)]) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || name.chars().any(|c| "\":/\\".contains(c)) {
        return Err("Ungültiger Symbolname (keine \" : / \\ verwenden).".into());
    }
    let file = lib.join("symbols").join(format!("{}.kicad_sym", library));
    let t = fs::read_to_string(&file).map_err(|e| format!("{}: {}", file.to_string_lossy(), e))?;
    let syms = top_symbols(&t);
    if syms.iter().any(|(n, _, _)| n == name) {
        return Err(format!("Das Symbol „{}“ gibt es in {} schon.", name, library));
    }
    let (_, s, e) = syms.iter().find(|(n, _, _)| n == template).ok_or_else(|| format!("Vorlage „{}“ nicht gefunden.", template))?;
    let mut block = t[*s..=*e].to_string();
    block = block.replacen(&format!("(symbol \"{}\"", template), &format!("(symbol \"{}\"", name), 1);
    block = block.replace(&format!("(symbol \"{}_", template), &format!("(symbol \"{}_", name));
    let (public, private) = lifecycle::split(props);
    for (k, v) in &public {
        set_prop(&mut block, k, v);
    }
    let mut status = lifecycle::copied(library, template, &private, &[]);
    for (k, v) in lifecycle::take(&mut block) {
        status.entry(k).or_insert(v);
    }
    let mut out = String::with_capacity(t.len() + block.len() + 2);
    out.push_str(&t[..=*e]);
    out.push_str("\n\t");
    out.push_str(&block);
    out.push_str(&t[*e + 1..]);
    fs::write(&file, out).map_err(|e| e.to_string())?;
    lifecycle::put(library, name, status)
}

// Felder vorhandener Symbole setzen (z. B. Bauteilstatus); items = (Bibliothek, Symbol), je Datei einmal schreiben
pub fn set_symbol_props(lib: &Path, items: &[(String, String)], props: &[(String, String)], remove: &[String]) -> Result<usize, String> {
    let mut by_lib: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (l, sname) in items {
        by_lib.entry(l.clone()).or_default().push(sname.clone());
    }
    // Herkunft des Bauteilstatus steht nicht im Symbol (siehe lifecycle.rs)
    let (props, private) = lifecycle::split(props);
    let mut n = 0usize;
    for (library, names) in by_lib {
        let file = lib.join("symbols").join(format!("{}.kicad_sym", library));
        let t = fs::read_to_string(&file).map_err(|e| format!("{}: {}", file.to_string_lossy(), e))?;
        let syms = top_symbols(&t);
        let mut out = String::with_capacity(t.len() + 512);
        let mut last = 0usize;
        for (name, s, e) in &syms {
            if !names.iter().any(|x| x == name) {
                continue;
            }
            let mut block = t[*s..=*e].to_string();
            for k in remove {
                while remove_prop(&mut block, k) {}
            }
            for (k, v) in &props {
                set_prop(&mut block, k, v);
            }
            out.push_str(&t[last..*s]);
            out.push_str(&block);
            last = *e + 1;
            n += 1;
        }
        out.push_str(&t[last..]);
        if out != t {
            let tmp = file.with_extension("kicad_sym.ked-neu");
            fs::write(&tmp, &out).map_err(|e| e.to_string())?;
            fs::rename(&tmp, &file).map_err(|e| e.to_string())?;
        }
    }
    lifecycle::set(items, &private, remove)?;
    Ok(n)
}

// ================================================================== Aufgabenplanung (Preise automatisch prüfen)
pub const TASK_NAME: &str = "KiCad Engineering Desktop - Preise pruefen";

fn schtasks(args: &[&str]) -> Result<String, String> {
    let mut c = Command::new("schtasks.exe");
    c.args(args);
    env::no_window(&mut c);
    let o = c.output().map_err(|e| e.to_string())?;
    let out = String::from_utf8_lossy(&o.stdout).to_string();
    if !o.status.success() {
        return Err(format!("{} {}", out.trim(), String::from_utf8_lossy(&o.stderr).trim()));
    }
    Ok(out)
}

pub fn schedule_prices(enable: bool, daily: bool, day: &str, time: &str, script: &str, lib: &str) -> Result<(), String> {
    if !enable {
        let _ = schtasks(&["/Delete", "/TN", TASK_NAME, "/F"]);
        return Ok(());
    }
    let days = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"];
    let d = if days.contains(&day) { day } else { "MON" };
    let tr = format!(
        "powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File \"{}\" -LibraryRoot \"{}\"",
        script, lib
    );
    if tr.len() > 261 {
        return Err("Der Pfad ist für die Windows-Aufgabenplanung zu lang.".into());
    }
    if daily {
        schtasks(&["/Create", "/F", "/SC", "DAILY", "/ST", time, "/TN", TASK_NAME, "/TR", &tr]).map(|_| ())
    } else {
        schtasks(&["/Create", "/F", "/SC", "WEEKLY", "/D", d, "/ST", time, "/TN", TASK_NAME, "/TR", &tr]).map(|_| ())
    }
}

pub fn schedule_exists() -> bool {
    schtasks(&["/Query", "/TN", TASK_NAME]).is_ok()
}

// ================================================================== alte Versionen, Neubau
#[derive(Serialize)]
pub struct VersionFile {
    pub version: String,
    pub path: String,
    pub size: u64,
}

// frühere Versionen: <Installationsordner>\versionen, dazu die bisherige Ablage <Quellcode>\build\versionen
pub fn list_versions(lib: Option<&Path>) -> Vec<VersionFile> {
    let mut dirs = vec![env::install_dir().join("versions"), env::exe_dir().join("build").join("versions")];
    if let Some(src) = env::source_dir(lib) {
        dirs.push(src.join("build").join("versions"));
    }
    let mut v: Vec<VersionFile> = Vec::new();
    for dir in dirs {
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            // KiCadEngineeringDesktop_<Version>.exe
            let Some(ver) = n.strip_prefix("KiCadEngineeringDesktop_").and_then(|x| x.strip_suffix(".exe")) else { continue };
            if v.iter().any(|x| x.version == ver) {
                continue;
            }
            v.push(VersionFile { version: ver.to_string(), path: e.path().to_string_lossy().to_string(), size: e.metadata().map(|m| m.len()).unwrap_or(0) });
        }
    }
    v.sort_by(|a, b| version_key(&b.version).cmp(&version_key(&a.version)));
    v
}

fn version_key(v: &str) -> Vec<u64> {
    v.split('.').map(|x| x.parse().unwrap_or(0)).collect()
}

// <Quellcode>\build\build.cmd in einem eigenen Konsolenfenster starten (installiert nach %LOCALAPPDATA%\Programs)
pub fn start_build(lib: Option<&Path>, restart: bool) -> Result<(), String> {
    let src = env::source_dir(lib).ok_or("Quellcode-Ordner mit build\\build.cmd nicht gefunden")?;
    let cmd = src.join("build").join("build.cmd");
    let mut c = Command::new("cmd.exe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // /warten: bis dieses Programm beendet ist, /neustart: danach die neue Version starten
        let args = if restart { " /warten /neustart" } else { "" };
        c.raw_arg(format!("/c start \"KiCad Engineering Desktop bauen\" \"{}\"{}", cmd.to_string_lossy(), args));
    }
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

// ================================================================== Projektstruktur <Projekt>\<01>\{cad-data, cam-data, production, documents, .misc}
// cad-data:   KiCad-Projekt (Projekt, Schaltpläne, Layout, Bibliothekstabellen, lokale Historie)
// cam-data:   Gerber- und Bohrdaten
// production: Bestückungsdaten, BOM, Fertigungspakete
// documents:  Hilfsdateien für das Design (spezielle Datenblätter, Guidelines, Application Notes …)
// .misc:      alles andere (Prüfberichte, PDFs, Sicherungen …)
pub(crate) const PROJECT_SUBDIRS: [&str; 5] = ["cad-data", "cam-data", "production", "documents", ".misc"];
pub(crate) const DOCS_DIR: &str = "documents";
pub(crate) const CAD_DIR: &str = "cad-data";

pub(crate) fn is_rev_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 3 && n.chars().all(|c| c.is_ascii_digit())
}

fn has_pro(dir: &Path) -> bool {
    first_file(dir, "kicad_pro").is_some()
}

fn name_of(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

// Ordner mit der .kicad_pro eines Revisionsordners (neu: <Rev>\cad-data, Übergang: <Rev>)
pub(crate) fn rev_pro_dir(rev: &Path) -> Option<PathBuf> {
    let c = rev.join(CAD_DIR);
    if has_pro(&c) {
        Some(c)
    } else if has_pro(rev) {
        Some(rev.to_path_buf())
    } else {
        None
    }
}

// Revision zu einem Projektdatei-Ordner (…\01\cad-data oder …\01)
fn rev_label(dir: &Path) -> Option<String> {
    let n = name_of(dir);
    if is_rev_name(&n) {
        return Some(n);
    }
    if n.eq_ignore_ascii_case(CAD_DIR) {
        let p = dir.parent()?;
        let r = name_of(p);
        if is_rev_name(&r) {
            return Some(r);
        }
    }
    None
}

// Klammerblock „(…)“ ab Position i: Index der schließenden Klammer
fn block_end(t: &str, i: usize) -> Option<usize> {
    let b = t.as_bytes();
    let (mut depth, mut in_str, mut k) = (0i32, false, i);
    while k < b.len() {
        let c = b[k];
        if in_str {
            if c == b'\\' {
                k += 1;
            } else if c == b'"' {
                in_str = false;
            }
        } else if c == b'"' {
            in_str = true;
        } else if c == b'(' {
            depth += 1;
        } else if c == b')' {
            depth -= 1;
            if depth == 0 {
                return Some(k);
            }
        }
        k += 1;
    }
    None
}

#[derive(Serialize)]
pub struct RevFolders {
    pub project_dir: String,
    pub name: String,
    pub revs: Vec<String>,
    pub latest: String,
    pub latest_dir: String,
    pub latest_pro_dir: String,
    pub next: String,
}

fn rev_folders(dir: &Path) -> Option<RevFolders> {
    let mut revs: Vec<String> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| is_rev_name(n) && rev_pro_dir(&dir.join(n)).is_some())
        .collect();
    if revs.is_empty() {
        return None;
    }
    revs.sort_by_key(|r| r.parse::<u32>().unwrap_or(0));
    let latest = revs.last().cloned().unwrap_or_default();
    let latest_dir = dir.join(&latest);
    let pro_dir = rev_pro_dir(&latest_dir).unwrap_or_else(|| latest_dir.clone());
    let name = first_file(&pro_dir, "kicad_pro").and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_string())).unwrap_or_default();
    let n = latest.parse::<u32>().unwrap_or(0) + 1;
    let width = latest.len().max(2);
    Some(RevFolders {
        project_dir: dir.to_string_lossy().to_string(),
        name,
        revs,
        latest_dir: latest_dir.to_string_lossy().to_string(),
        latest_pro_dir: pro_dir.to_string_lossy().to_string(),
        latest,
        next: format!("{:0width$}", n, width = width),
    })
}

// path = Projektordner, einer seiner Revisionsordner oder dessen cad-data
pub fn revision_info(path: &str) -> Option<RevFolders> {
    let p = Path::new(path);
    let n = name_of(p);
    if n.eq_ignore_ascii_case(CAD_DIR) {
        let rev = p.parent()?;
        if is_rev_name(&name_of(rev)) {
            return rev_folders(rev.parent()?);
        }
    }
    if is_rev_name(&n) && rev_pro_dir(p).is_some() {
        return rev_folders(p.parent()?);
    }
    rev_folders(p)
}

fn copy_dir(src: &Path, dst: &Path, count: &mut u32) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("{}: {}", dst.display(), e))?;
    for e in fs::read_dir(src).map_err(|e| format!("{}: {}", src.display(), e))?.flatten() {
        let p = e.path();
        let t = dst.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &t, count)?;
        } else {
            let name = e.file_name().to_string_lossy().to_lowercase();
            // Sperrdateien einer geöffneten KiCad-Sitzung nicht mitnehmen
            if name.ends_with(".lck") {
                continue;
            }
            fs::copy(&p, &t).map_err(|e| format!("{}: {}", p.display(), e))?;
            *count += 1;
        }
    }
    Ok(())
}

#[derive(Serialize)]
pub struct NewRev {
    pub from: String,
    pub to: String,
    pub dir: String,
    pub pro: String,
    pub files: u32,
    pub updated: Vec<String>,
}

// legt neben dem höchsten Revisionsordner den nächsten an und kopiert alles hinein;
// im Schriftfeld von Schaltplan(en) und Layout wird die Revision auf den neuen Ordnernamen gesetzt
pub fn new_revision_folder(path: &str, date: &str) -> Result<NewRev, String> {
    let info = revision_info(path).ok_or("Kein Projekt mit Revisionsordnern (01, 02, …) gefunden.")?;
    let pdir = PathBuf::from(&info.project_dir);
    let src = pdir.join(&info.latest);
    let dst = pdir.join(&info.next);
    if dst.exists() {
        return Err(format!("Der Ordner „{}“ existiert bereits.", info.next));
    }
    let mut files = 0u32;
    if let Err(e) = copy_dir(&src, &dst, &mut files) {
        let _ = fs::remove_dir_all(&dst);
        return Err(format!("Kopieren fehlgeschlagen, nichts angelegt:\n{}", e));
    }
    let pro_dir = rev_pro_dir(&dst).unwrap_or_else(|| dst.clone());
    let mut updated = Vec::new();
    let mut targets: Vec<PathBuf> = Vec::new();
    let mut dirs = vec![pro_dir.clone()];
    if let Ok(rd) = fs::read_dir(&pro_dir) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if e.path().is_dir() && !n.starts_with('.') {
                dirs.push(e.path()); // Unterblätter in Unterordnern
            }
        }
    }
    for d in dirs {
        if let Ok(rd) = fs::read_dir(&d) {
            for e in rd.flatten() {
                let p = e.path();
                let x = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
                if p.is_file() && (x == "kicad_sch" || (x == "kicad_pcb" && d == pro_dir)) {
                    targets.push(p);
                }
            }
        }
    }
    for p in targets {
        let has_block = fs::read_to_string(&p).ok().map(|t| title_block(&t).is_some()).unwrap_or(false);
        if has_block && write_rev(&p, &info.next, date).is_ok() {
            updated.push(name_of(&p));
        }
    }
    for sub in PROJECT_SUBDIRS {
        let _ = fs::create_dir_all(dst.join(sub));
    }
    let pro = first_file(&pro_dir, "kicad_pro").map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    Ok(NewRev { from: info.latest, to: info.next.clone(), dir: dst.to_string_lossy().to_string(), pro, files, updated })
}

// In allen Revisionsordnern (<Projekt>\<01>\ mit cad-data) unterhalb von root fehlende Ordner „documents“
// anlegen, damit auch bestehende Projekte die vollständige Struktur haben. Liefert die angelegten Ordner.
pub fn ensure_docs_dirs(root: &str) -> Vec<String> {
    fn walk(d: &Path, depth: u32, out: &mut Vec<String>) {
        if depth > 5 {
            return;
        }
        let rd = match fs::read_dir(d) {
            Ok(r) => r,
            Err(_) => return,
        };
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let n = name_of(&p);
            let l = n.to_lowercase();
            if is_rev_name(&n) && has_pro(&p.join(CAD_DIR)) {
                let docs = p.join(DOCS_DIR);
                if !docs.exists() && fs::create_dir(&docs).is_ok() {
                    out.push(docs.to_string_lossy().to_string());
                }
                continue;
            }
            if skip_dir(&n) || l == CAD_DIR || is_rev_name(&n) {
                continue;
            }
            walk(&p, depth + 1, out);
        }
    }
    let mut out = Vec::new();
    let r = Path::new(root);
    if r.is_dir() {
        walk(r, 0, &mut out);
    }
    out
}

// ------------------------------------------------------------------ Projekte umstellen
#[derive(Serialize)]
pub struct Restructure {
    pub dir: String,
    pub name: String,
    pub rev: String,
    pub moves: Vec<(String, String)>,
    pub done: bool,
}

fn ext_of(n: &str) -> String {
    Path::new(n).extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default()
}

// Ordner/Dateien, auf die das Projekt über ${KIPRJMOD}/… verweist (eigene Bibliotheken, 3D-Modelle):
// sie wandern mit nach cad-data, damit die Verweise stimmen
fn kiprjmod_refs(dir: &Path) -> Vec<String> {
    let mut v = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            let x = ext_of(&n);
            if !(x == "kicad_pro" || x == "kicad_pcb" || x == "kicad_sch" || n.ends_with("lib-table")) {
                continue;
            }
            if let Ok(t) = fs::read_to_string(e.path()) {
                for (i, _) in t.match_indices("${KIPRJMOD}") {
                    let rest = t[i + 11..].trim_start_matches(['/', '\\']);
                    let seg: String = rest.chars().take_while(|c| !matches!(c, '/' | '\\' | '"' | ')' | '\n' | '\r')).collect();
                    let seg = seg.to_lowercase();
                    if !seg.is_empty() && !v.contains(&seg) {
                        v.push(seg);
                    }
                }
            }
        }
    }
    v
}

const GERBER_EXT: [&str; 25] = [
    "gbr", "gbrjob", "drl", "gtl", "gbl", "gto", "gbo", "gts", "gbs", "gtp", "gbp", "gm1", "gko", "gml", "g1", "g2", "g3", "g4", "gp1", "gp2", "xln", "exc", "ncd", "gtd", "gbd",
];

fn is_cam_name(name: &str, is_dir: bool) -> bool {
    let l = name.to_lowercase();
    if is_dir {
        return l.starts_with("gerber");
    }
    GERBER_EXT.contains(&ext_of(&l).as_str()) || (ext_of(&l) == "zip" && l.contains("gerber"))
}

fn is_cad_file(name: &str) -> bool {
    let l = name.to_lowercase();
    matches!(ext_of(&l).as_str(), "kicad_pro" | "kicad_prl" | "kicad_pcb" | "kicad_sch" | "kicad_dru" | "kicad_wks" | "kicad_jobset" | "kicad_sym" | "kicad_mod" | "kicad_dbl" | "kicad_httplib")
        || l == "sym-lib-table"
        || l == "fp-lib-table"
        || l == "design-block-lib-table"
        || l == "fp-info-cache"
}

// Inhalt eines alten Fertigungsordners (fertigung\ oder production\) aufteilen
fn prod_child_target(name: &str, is_dir: bool) -> String {
    let l = name.to_lowercase();
    if is_cam_name(name, is_dir) {
        format!("cam-data/{}", name)
    } else if !is_dir && (l == "pruefung.json" || l.ends_with("_drc.json") || l.ends_with("_erc.json")) {
        format!(".misc/{}", name)
    } else {
        format!("production/{}", name)
    }
}

// Plan: (Quelle relativ zu src, Ziel relativ zum Revisionsordner)
fn restructure_plan(src: &Path, in_place: bool, keep: &[String]) -> Vec<(String, String)> {
    let mut moves: Vec<(String, String)> = Vec::new();
    let mut entries: Vec<(String, bool)> = fs::read_dir(src)
        .map(|rd| rd.flatten().map(|e| (e.file_name().to_string_lossy().to_string(), e.path().is_dir())).collect())
        .unwrap_or_default();
    entries.sort();
    let children = |d: &str| -> Vec<(String, bool)> {
        let mut v: Vec<(String, bool)> = fs::read_dir(src.join(d))
            .map(|rd| rd.flatten().map(|e| (e.file_name().to_string_lossy().to_string(), e.path().is_dir())).collect())
            .unwrap_or_default();
        v.sort();
        v
    };
    for (n, is_dir) in entries {
        let l = n.to_lowercase();
        if is_dir {
            match l.as_str() {
                "cad-data" | "cam-data" => continue,
                ".misc" | "documents" if in_place => continue,
                "fertigung" | "production" => {
                    for (c, cd) in children(&n) {
                        let t = prod_child_target(&c, cd);
                        let from = format!("{}/{}", n, c);
                        if !(in_place && t.eq_ignore_ascii_case(&from)) {
                            moves.push((from, t));
                        }
                    }
                    continue;
                }
                // ältere Ordnerstruktur (schematic\, layout\) und alte Ablagen nach .misc
                "schematic" | "layout" => {
                    for (c, _) in children(&n) {
                        moves.push((format!("{}/{}", n, c), format!(".misc/{}", c)));
                    }
                    continue;
                }
                _ => {}
            }
        }
        let t = if keep.contains(&l) || l == ".history" || (!is_dir && is_cad_file(&n)) {
            format!("{}/{}", CAD_DIR, n)
        } else if l == "bom" && is_dir {
            "production/bom".to_string()
        } else if is_cam_name(&n, is_dir) {
            format!("cam-data/{}", n)
        } else if (is_dir && (l.starts_with("paket_") || l == "bestueckung")) || (!is_dir && matches!(ext_of(&l).as_str(), "csv" | "xlsx" | "pos")) {
            format!("production/{}", n)
        } else if l == ".misc" {
            ".misc".to_string()
        } else if l == DOCS_DIR && is_dir {
            DOCS_DIR.to_string()
        } else {
            format!(".misc/{}", n)
        };
        moves.push((n, t));
    }
    // erst ganze Ordner auf oberster Ebene, dann Verschachteltes
    moves.sort_by_key(|(f, t)| (t.matches('/').count(), f.to_lowercase()));
    moves
}

// Projekt auf <Projekt>\<Rev>\{cad-data, cam-data, production, documents, .misc} umstellen.
// dir = Ordner mit der .kicad_pro: entweder der Projektordner (alte Ablage, alles direkt darin)
// oder ein Revisionsordner der älteren Struktur (<Projekt>\01\<Name>.kicad_pro). apply = false: nur Plan.
pub fn restructure_project(dir: &str, apply: bool, date: &str) -> Result<Restructure, String> {
    let d = PathBuf::from(dir);
    let dname = name_of(&d);
    if has_pro(&d.join(CAD_DIR)) {
        return Err("Dieses Projekt hat bereits die neue Struktur.".into());
    }
    let pros: Vec<PathBuf> = fs::read_dir(&d)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().map(|x| x.eq_ignore_ascii_case("kicad_pro")).unwrap_or(false))
        .collect();
    if pros.len() != 1 {
        return Err(if pros.is_empty() { "Keine Projektdatei (.kicad_pro) direkt in diesem Ordner.".into() } else { "Mehrere Projektdateien in diesem Ordner.".into() });
    }
    let name = pros[0].file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let in_place = is_rev_name(&dname);
    let (rev, rdir) = if in_place {
        (dname.clone(), d.clone())
    } else {
        // Revision aus dem Schriftfeld (Ziffern), sonst 01
        let old = read_revision(&pros[0].to_string_lossy());
        let o = old.trim().to_lowercase();
        let o = o.trim_start_matches("rev").trim_start_matches(['.', ' ', '_', '-']);
        let rev = match o.parse::<u32>() {
            Ok(n) if n > 0 && n < 1000 => format!("{:02}", n),
            _ => "01".to_string(),
        };
        let r = d.join(&rev);
        if r.exists() {
            return Err(format!("Der Ordner „{}“ existiert bereits.", rev));
        }
        (rev, r)
    };
    if let Ok(rd) = fs::read_dir(&d) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.to_lowercase().ends_with(".lck") {
                return Err(format!("„{}“ ist noch in KiCad geöffnet (Sperrdatei {}). Bitte KiCad schließen.", name, n));
            }
        }
    }
    let keep = kiprjmod_refs(&d);
    let moves = restructure_plan(&d, in_place, &keep);
    if !apply {
        return Ok(Restructure { dir: dir.into(), name, rev, moves, done: false });
    }
    fs::create_dir_all(&rdir).map_err(|e| e.to_string())?;
    for sub in PROJECT_SUBDIRS {
        let _ = fs::create_dir_all(rdir.join(sub));
    }
    let mut log = format!("Umstellung auf <Projekt>\\<Revision>\\{{cad-data, cam-data, production, documents, .misc}}  ({})\r\n\r\n", date);
    let mut emptied: Vec<PathBuf> = Vec::new();
    for (from, to) in &moves {
        let src = from.split('/').fold(d.clone(), |p, c| p.join(c));
        let mut dst = to.split('/').fold(rdir.clone(), |p, c| p.join(c));
        if dst.exists() {
            // schon vorhanden (z. B. .misc in .misc): Inhalt einzeln, sonst unter anderem Namen ablegen
            let base = name_of(&src);
            let mut k = 2;
            dst = rdir.join(".misc").join(&base);
            while dst.exists() {
                dst = rdir.join(".misc").join(format!("{}_{}", base, k));
                k += 1;
            }
        }
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::rename(&src, &dst).map_err(|e| {
            format!("„{}“ konnte nicht verschoben werden ({}).\nDie bis dahin verschobenen Dateien liegen schon in „{}“.", from, e, rev)
        })?;
        if let Some(p) = src.parent() {
            if p != d && !emptied.contains(&p.to_path_buf()) {
                emptied.push(p.to_path_buf());
            }
        }
        log.push_str(&format!("{}  ->  {}\r\n", from.replace('/', "\\"), dst.strip_prefix(&d).map(|p| p.to_string_lossy().to_string()).unwrap_or_default()));
    }
    // leer gewordene alte Ordner (fertigung, schematic, layout) entfernen
    for p in emptied {
        let _ = fs::remove_dir(&p);
    }
    for n in ["fertigung", "schematic", "layout"] {
        let _ = fs::remove_dir(d.join(n));
    }
    if !in_place {
        let _ = fs::remove_dir(d.join("production"));
    }
    let _ = fs::write(rdir.join(".misc").join("umstellung.txt"), log);
    Ok(Restructure { dir: dir.into(), name, rev, moves, done: true })
}

// alle Projekte unterhalb des Projektordners, die noch nicht die neue Struktur haben
// (Ordner mit der .kicad_pro, der nicht <Rev>\cad-data ist)
pub fn old_style_projects(root: &Path) -> Vec<String> {
    let mut v = Vec::new();
    let mut pros = Vec::new();
    walk_files(root, ".kicad_pro", 0, &mut pros);
    for p in pros {
        if let Some(d) = p.parent() {
            if d == root || (name_of(d).eq_ignore_ascii_case(CAD_DIR) && rev_label(d).is_some()) {
                continue;
            }
            let s = d.to_string_lossy().to_string();
            if !v.contains(&s) {
                v.push(s);
            }
        }
    }
    v.sort();
    v
}

// ================================================================== neues Layout zu einem Schaltplan
#[derive(serde::Deserialize, Default)]
pub struct LayoutOpts {
    pub layers: Option<u32>,
    pub thickness: Option<f64>,
    pub copper: Option<f64>,      // Außenkupfer in mm (0,035 = 1 oz)
    pub mask: Option<String>,     // Lötstopplack-Farbe (KiCad-Name)
    pub silk: Option<String>,     // Bestückungsdruck-Farbe
    pub finish: Option<String>,   // Oberfläche (KiCad-Name)
    pub width: Option<f64>,       // Platinenumriss in mm (optional)
    pub height: Option<f64>,
}

fn mm(v: f64) -> String {
    let s = format!("{:.4}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() { "0".into() } else { s.to_string() }
}

// legt <Schaltplan>.kicad_pcb an; Lagen, Dicke, Lagenaufbau, Farben, Oberfläche und Umriss nach opts,
// Blattgröße und Schriftfeld vom Schaltplan. Gibt den Pfad des Layouts zurück.
pub fn create_layout(sch: &str, o: &LayoutOpts) -> Result<String, String> {
    let sp = Path::new(sch);
    let base = sch.strip_suffix(".kicad_sch").ok_or("Erwartet wird eine .kicad_sch-Datei.")?;
    let pcb = PathBuf::from(format!("{}.kicad_pcb", base));
    if pcb.exists() {
        return Err(format!("„{}“ gibt es bereits.", name_of(&pcb)));
    }
    let t = fs::read_to_string(sp).map_err(|e| format!("{}: {}", sch, e))?;
    let paper = t
        .find("(paper \"")
        .and_then(|i| t[i + 8..].find('"').map(|j| t[i + 8..i + 8 + j].to_string()))
        .unwrap_or_else(|| "A4".into());
    let tb = title_block(&t).map(|(s, e)| format!("\t{}\n", &t[s..=e])).unwrap_or_default();

    let n = match o.layers.unwrap_or(2) {
        x if x >= 2 && x <= 32 && x % 2 == 0 => x,
        _ => 2,
    };
    let thick = o.thickness.filter(|v| *v > 0.2 && *v < 10.0).unwrap_or(1.6);
    let cu_out = o.copper.filter(|v| *v > 0.005 && *v < 0.5).unwrap_or(0.035);
    let cu_in = 0.0152;
    let q = |s: &str| s.replace('"', "");
    let mask = q(o.mask.as_deref().unwrap_or("Green"));
    let silk = q(o.silk.as_deref().unwrap_or("White"));
    let finish = q(o.finish.as_deref().unwrap_or("HAL lead-free"));

    // Kupferlagen: F.Cu, In1.Cu … In(n-2).Cu, B.Cu (Lagennummern ab KiCad 9: F.Cu 0, B.Cu 2, In1.Cu 4, In2.Cu 6 …)
    let mut cu: Vec<(u32, String)> = vec![(0, "F.Cu".into())];
    for k in 1..=(n - 2) {
        cu.push((2 + 2 * k, format!("In{}.Cu", k)));
    }
    cu.push((2, "B.Cu".into()));
    let mut layers = String::from("\t(layers\n");
    for (id, nm) in &cu {
        layers.push_str(&format!("\t\t({} \"{}\" signal)\n", id, nm));
    }
    for line in [
        "(9 \"F.Adhes\" user \"F.Adhesive\")", "(11 \"B.Adhes\" user \"B.Adhesive\")", "(13 \"F.Paste\" user)", "(15 \"B.Paste\" user)",
        "(5 \"F.SilkS\" user \"F.Silkscreen\")", "(7 \"B.SilkS\" user \"B.Silkscreen\")", "(1 \"F.Mask\" user)", "(3 \"B.Mask\" user)",
        "(17 \"Dwgs.User\" user \"User.Drawings\")", "(19 \"Cmts.User\" user \"User.Comments\")", "(21 \"Eco1.User\" user \"User.Eco1\")",
        "(23 \"Eco2.User\" user \"User.Eco2\")", "(25 \"Edge.Cuts\" user)", "(27 \"Margin\" user)", "(31 \"F.CrtYd\" user \"F.Courtyard\")",
        "(29 \"B.CrtYd\" user \"B.Courtyard\")", "(35 \"F.Fab\" user)", "(33 \"B.Fab\" user)",
    ] {
        layers.push_str(&format!("\t\t{}\n", line));
    }
    layers.push_str("\t)\n");

    // Lagenaufbau: Dielektrika zwischen den Kupferlagen (bei 4+ Lagen außen Prepreg, innen Kern)
    let cu_total = 2.0 * cu_out + (n - 2) as f64 * cu_in;
    let diel_n = (n - 1) as usize;
    let diel_total = (thick - cu_total - 0.02).max(0.1);
    let kinds: Vec<&str> = (0..diel_n).map(|i| if n == 2 || i % 2 == 1 { "core" } else { "prepreg" }).collect();
    let pre_n = kinds.iter().filter(|k| **k == "prepreg").count();
    let core_n = diel_n - pre_n;
    let pre_t = if pre_n > 0 { (diel_total * 0.12).min(0.21) } else { 0.0 };
    let core_t = (diel_total - pre_t * pre_n as f64) / core_n.max(1) as f64;
    let mut st = String::from("\t\t(stackup\n");
    st.push_str(&format!("\t\t\t(layer \"F.SilkS\"\n\t\t\t\t(type \"Top Silk Screen\")\n\t\t\t\t(color \"{}\")\n\t\t\t)\n", silk));
    st.push_str("\t\t\t(layer \"F.Paste\"\n\t\t\t\t(type \"Top Solder Paste\")\n\t\t\t)\n");
    st.push_str(&format!("\t\t\t(layer \"F.Mask\"\n\t\t\t\t(type \"Top Solder Mask\")\n\t\t\t\t(color \"{}\")\n\t\t\t\t(thickness 0.01)\n\t\t\t)\n", mask));
    for (i, (_, nm)) in cu.iter().enumerate() {
        let th = if i == 0 || i == cu.len() - 1 { cu_out } else { cu_in };
        st.push_str(&format!("\t\t\t(layer \"{}\"\n\t\t\t\t(type \"copper\")\n\t\t\t\t(thickness {})\n\t\t\t)\n", nm, mm(th)));
        if i < diel_n {
            let kind = kinds[i];
            let th = if kind == "prepreg" { pre_t } else { core_t };
            st.push_str(&format!(
                "\t\t\t(layer \"dielectric {}\"\n\t\t\t\t(type \"{}\")\n\t\t\t\t(thickness {})\n\t\t\t\t(material \"FR4\")\n\t\t\t\t(epsilon_r 4.5)\n\t\t\t\t(loss_tangent 0.02)\n\t\t\t)\n",
                i + 1, kind, mm(th)
            ));
        }
    }
    st.push_str(&format!("\t\t\t(layer \"B.Mask\"\n\t\t\t\t(type \"Bottom Solder Mask\")\n\t\t\t\t(color \"{}\")\n\t\t\t\t(thickness 0.01)\n\t\t\t)\n", mask));
    st.push_str("\t\t\t(layer \"B.Paste\"\n\t\t\t\t(type \"Bottom Solder Paste\")\n\t\t\t)\n");
    st.push_str(&format!("\t\t\t(layer \"B.SilkS\"\n\t\t\t\t(type \"Bottom Silk Screen\")\n\t\t\t\t(color \"{}\")\n\t\t\t)\n", silk));
    st.push_str(&format!("\t\t\t(copper_finish \"{}\")\n\t\t\t(dielectric_constraints no)\n\t\t)\n", finish));

    let mut out = String::new();
    out.push_str("(kicad_pcb\n\t(version 20241229)\n\t(generator \"pcbnew\")\n\t(generator_version \"9.0\")\n");
    out.push_str(&format!("\t(general\n\t\t(thickness {})\n\t\t(legacy_teardrops no)\n\t)\n", mm(thick)));
    out.push_str(&format!("\t(paper \"{}\")\n", paper.replace('"', "")));
    out.push_str(&tb);
    out.push_str(&layers);
    out.push_str("\t(setup\n");
    out.push_str(&st);
    out.push_str("\t\t(pad_to_mask_clearance 0)\n\t\t(allow_soldermask_bridges_in_footprints no)\n\t\t(tenting front back)\n\t)\n");
    out.push_str("\t(net 0 \"\")\n");
    if let (Some(w), Some(h)) = (o.width, o.height) {
        if w > 0.0 && h > 0.0 {
            // Umriss mit der linken oberen Ecke bei (100 mm, 80 mm)
            out.push_str(&format!(
                "\t(gr_rect\n\t\t(start 100 80)\n\t\t(end {} {})\n\t\t(stroke\n\t\t\t(width 0.1)\n\t\t\t(type solid)\n\t\t)\n\t\t(fill no)\n\t\t(layer \"Edge.Cuts\")\n\t\t(uuid \"{}\")\n\t)\n",
                mm(100.0 + w), mm(80.0 + h), crate::files::new_uuid()
            ));
        }
    }
    out.push_str("\t(embedded_fonts no)\n)\n");
    fs::write(&pcb, out).map_err(|e| e.to_string())?;
    Ok(pcb.to_string_lossy().to_string())
}

// ================================================================== alter Programmordner .misc\app (C#-Version)
#[derive(Serialize)]
pub struct LegacyInfo {
    pub exists: bool,
    pub dir: String,
    pub copied: Vec<String>,
}

// Berichte aus .misc\app\log nach %APPDATA%\KiCadEngineeringDesktop\log übernehmen (fehlende Dateien) und
// bei apply den alten Ordner in den Papierkorb verschieben
pub fn legacy_app(lib: &Path, apply: bool) -> Result<LegacyInfo, String> {
    let old = lib.join(".misc").join("app");
    if !old.is_dir() {
        return Ok(LegacyInfo { exists: false, dir: old.to_string_lossy().to_string(), copied: vec![] });
    }
    let mut copied = Vec::new();
    if apply {
        let src = old.join("log");
        let dst = env::app_data_dir().join("log");
        let _ = fs::create_dir_all(&dst);
        if let Ok(rd) = fs::read_dir(&src) {
            for e in rd.flatten() {
                let t = dst.join(e.file_name());
                if e.path().is_file() && !t.exists() {
                    fs::copy(e.path(), &t).map_err(|e| e.to_string())?;
                    copied.push(e.file_name().to_string_lossy().to_string());
                }
            }
        }
        trash::delete(&old).map_err(|e| format!("Der Ordner konnte nicht in den Papierkorb verschoben werden: {}", e))?;
    }
    Ok(LegacyInfo { exists: !apply, dir: old.to_string_lossy().to_string(), copied })
}

// ================================================================== Datenblätter aller Quellen eines Bauteils
// Legt temp\datasheets\<Symbol> neu an und sammelt darin die Datenblätter der Hauptquelle und der 2. / 3. Quelle:
// Dateien werden kopiert, Webadressen heruntergeladen. Ist eine heruntergeladene Datei keine PDF (z. B. eine
// Webseite) oder schlägt der Download fehl, liegt stattdessen eine Internetverknüpfung (.url) im Ordner.
#[derive(Serialize)]
pub struct DatasheetFolder {
    pub folder: String,
    pub errors: Vec<String>,
}

fn safe_name(s: &str) -> String {
    let t: String = s.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '_' } else { c }).collect();
    let t = t.trim().trim_end_matches('.').to_string();
    if t.is_empty() { "Datenblatt".to_string() } else { t }
}

fn write_url_shortcut(path: &Path, url: &str) -> std::io::Result<()> {
    fs::write(path.with_extension("url"), format!("[InternetShortcut]\r\nURL={}\r\n", url))
}

pub fn collect_datasheets(name: &str, items: &[(String, String)]) -> Result<DatasheetFolder, String> {
    let dir = env::work_dir().join("temp").join("datasheets").join(safe_name(name));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {}", dir.to_string_lossy(), e))?;
    let mut errors = Vec::new();
    let mut downloads: Vec<(String, PathBuf)> = Vec::new();
    for (file, src) in items {
        let mut fname = safe_name(file);
        let lower = src.to_lowercase();
        let is_url = lower.starts_with("http://") || lower.starts_with("https://");
        let ext = if is_url {
            ".pdf".to_string()
        } else {
            Path::new(src).extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_else(|| ".pdf".into())
        };
        if !fname.to_lowercase().ends_with(&ext.to_lowercase()) {
            fname.push_str(&ext);
        }
        let target = dir.join(fname);
        if is_url {
            downloads.push((src.clone(), target));
        } else if let Err(e) = fs::copy(src, &target) {
            errors.push(format!("{}: {}", src, e));
        }
    }
    if !downloads.is_empty() {
        let list = downloads.iter().map(|(u, f)| format!("{}\t{}", u, f.to_string_lossy())).collect::<Vec<_>>().join("\n");
        let script = r#"
$ErrorActionPreference = 'Continue'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
[Console]::OutputEncoding = [Text.Encoding]::UTF8
foreach ($l in ($env:KED_LIST -split "`n")) {
    $x = $l -split "`t", 2
    if ($x.Count -lt 2) { continue }
    try { Invoke-WebRequest -Uri $x[0] -OutFile $x[1] -UserAgent 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)' -UseBasicParsing -TimeoutSec 60 }
    catch { [Console]::Out.WriteLine('FEHLER ' + $x[0] + ': ' + $_.Exception.Message) }
}
"#;
        match env::run_ps_capture(script, &[("KED_LIST", list)]) {
            Ok(out) => {
                for l in out.lines() {
                    if let Some(e) = l.strip_prefix("FEHLER ") {
                        errors.push(e.to_string());
                    }
                }
            }
            Err(e) => errors.push(e),
        }
        // keine PDF (oder nicht geladen): Verknüpfung zur Webadresse statt einer kaputten Datei
        for (url, f) in &downloads {
            let ok = fs::read(f).map(|b| b.starts_with(b"%PDF")).unwrap_or(false);
            if !ok {
                let _ = fs::remove_file(f);
                let _ = write_url_shortcut(f, url);
            }
        }
    }
    Ok(DatasheetFolder { folder: dir.to_string_lossy().to_string(), errors })
}
