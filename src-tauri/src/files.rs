// Dateien und Ordner: auflisten, anlegen, umbenennen, löschen (Papierkorb), duplizieren, ZIP, öffnen
use crate::env;
use serde::Serialize;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;

#[cfg(windows)]
use std::os::windows::fs::MetadataExt;
#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[derive(Serialize, Clone)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub dir: bool,
    pub project: bool,
    pub size: u64,
    pub mtime: f64,
}

#[derive(Serialize, Clone)]
pub struct DirNode {
    pub name: String,
    pub path: String,
    pub project: bool,
    pub children: bool,
}

fn hidden(meta: &fs::Metadata, name: &str, is_dir: bool) -> bool {
    if is_dir && name.starts_with('.') {
        return true;
    }
    attr_hidden(meta, is_dir)
}

#[cfg(windows)]
fn attr_hidden(meta: &fs::Metadata, is_dir: bool) -> bool {
    let a = meta.file_attributes();
    if is_dir {
        a & (0x2 | 0x4) != 0 // versteckt oder System
    } else {
        a & 0x2 != 0
    }
}

#[cfg(not(windows))]
fn attr_hidden(_meta: &fs::Metadata, _is_dir: bool) -> bool {
    false
}

fn mtime_ms(meta: &fs::Metadata) -> f64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0)
}

fn has_pro_file(dir: &Path) -> bool {
    fs::read_dir(dir)
        .map(|r| {
            r.flatten().any(|e| {
                e.path().extension().map(|x| x.eq_ignore_ascii_case("kicad_pro")).unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

// Projektordner: enthält eine .kicad_pro, ist ein Revisionsordner (…\01 mit cad-data) oder
// enthält Revisionsordner (01, 02, …) mit Projektdatei
pub fn is_project_dir(dir: &Path) -> bool {
    if has_pro_file(dir) || crate::extra::rev_pro_dir(dir).is_some() {
        return true;
    }
    fs::read_dir(dir)
        .map(|r| {
            r.flatten().any(|e| {
                let n = e.file_name().to_string_lossy().to_string();
                crate::extra::is_rev_name(&n) && e.path().is_dir() && crate::extra::rev_pro_dir(&e.path()).is_some()
            })
        })
        .unwrap_or(false)
}

fn has_sub_dirs(dir: &Path) -> bool {
    fs::read_dir(dir)
        .map(|r| {
            r.flatten().any(|e| {
                let n = e.file_name().to_string_lossy().to_string();
                match e.metadata() {
                    Ok(m) => m.is_dir() && !hidden(&m, &n, true),
                    Err(_) => false,
                }
            })
        })
        .unwrap_or(false)
}

fn rank(name: &str) -> u8 {
    let l = name.to_lowercase();
    if l.ends_with(".kicad_pro") {
        0
    } else if l.ends_with(".kicad_sch") {
        1
    } else if l.ends_with(".kicad_pcb") {
        2
    } else {
        3
    }
}

pub fn list_dir(path: &str) -> Result<Vec<Entry>, String> {
    let rd = fs::read_dir(path).map_err(|e| e.to_string())?;
    let mut dirs: Vec<Entry> = Vec::new();
    let mut files: Vec<Entry> = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let meta = match e.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let is_dir = meta.is_dir();
        if hidden(&meta, &name, is_dir) {
            continue;
        }
        let p = e.path();
        let entry = Entry {
            name: name.clone(),
            path: p.to_string_lossy().to_string(),
            dir: is_dir,
            project: is_dir && is_project_dir(&p),
            size: if is_dir { 0 } else { meta.len() },
            mtime: mtime_ms(&meta),
        };
        if is_dir {
            dirs.push(entry);
        } else {
            files.push(entry);
        }
    }
    dirs.sort_by_key(|a| a.name.to_lowercase());
    files.sort_by(|a, b| rank(&a.name).cmp(&rank(&b.name)).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    dirs.extend(files);
    Ok(dirs)
}

pub fn list_subdirs(path: &str) -> Vec<DirNode> {
    let mut v: Vec<DirNode> = Vec::new();
    if let Ok(rd) = fs::read_dir(path) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let meta = match e.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            if !meta.is_dir() || hidden(&meta, &name, true) {
                continue;
            }
            let p = e.path();
            v.push(DirNode {
                name,
                project: is_project_dir(&p),
                children: has_sub_dirs(&p),
                path: p.to_string_lossy().to_string(),
            });
        }
    }
    v.sort_by_key(|a| a.name.to_lowercase());
    v
}

// Kennung des Ordnerinhalts (für die automatische Aktualisierung)
pub fn dir_signature(path: &str) -> String {
    let mut h = DefaultHasher::new();
    match fs::read_dir(path) {
        Ok(rd) => {
            let mut items: Vec<(String, u64, u64)> = rd
                .flatten()
                .map(|e| {
                    let m = e.metadata().ok();
                    (
                        e.file_name().to_string_lossy().to_string(),
                        m.as_ref().map(|m| m.len()).unwrap_or(0),
                        m.as_ref().map(|m| mtime_ms(m) as u64).unwrap_or(0),
                    )
                })
                .collect();
            items.sort();
            items.hash(&mut h);
        }
        Err(_) => "missing".hash(&mut h),
    }
    format!("{:x}", h.finish())
}

fn bad_name(name: &str) -> bool {
    name.is_empty() || name.chars().any(|c| "\\/:*?\"<>|".contains(c) || (c as u32) < 32)
}

pub fn unique_path(dir: &Path, base: &str, ext: &str) -> PathBuf {
    let mut p = dir.join(format!("{}{}", base, ext));
    let mut i = 2;
    while p.exists() {
        p = dir.join(format!("{} ({}){}", base, i, ext));
        i += 1;
    }
    p
}

pub fn create_dir(parent: &str) -> Result<String, String> {
    let p = unique_path(Path::new(parent), "Neuer Ordner", "");
    fs::create_dir(&p).map_err(|e| e.to_string())?;
    Ok(p.to_string_lossy().to_string())
}

pub fn rename_path(path: &str, new_name: &str) -> Result<String, String> {
    let name = new_name.trim();
    if bad_name(name) {
        return Err("Der Name enthält unzulässige Zeichen ( \\ / : * ? \" < > | ).".into());
    }
    let src = Path::new(path.trim_end_matches('\\'));
    let parent = src.parent().ok_or("kein übergeordneter Ordner")?;
    let dest = parent.join(name);
    if dest.exists() && !env::same_path(&dest.to_string_lossy(), path) {
        return Err(format!("„{}“ gibt es in diesem Ordner schon.", name));
    }
    fs::rename(src, &dest).map_err(|e| e.to_string())?;
    Ok(dest.to_string_lossy().to_string())
}

// in den Papierkorb; liefert die Fehler (leer = alles gelöscht)
pub fn delete_paths(paths: &[String]) -> Vec<String> {
    let mut errors: Vec<String> = Vec::new();
    for p in paths {
        if let Err(e) = trash::delete(p) {
            errors.push(format!("{}: {}", p, e));
        }
    }
    errors
}

fn copy_recursive(src: &Path, dest: &Path) -> std::io::Result<()> {
    if src.is_dir() {
        fs::create_dir_all(dest)?;
        for e in fs::read_dir(src)? {
            let e = e?;
            copy_recursive(&e.path(), &dest.join(e.file_name()))?;
        }
    } else {
        fs::copy(src, dest)?;
    }
    Ok(())
}

// "Name - Kopie", "Name - Kopie (2)" … im selben Ordner
pub fn duplicate_paths(paths: &[String]) -> (Vec<String>, Vec<String>) {
    let mut made: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    for p in paths {
        let src = PathBuf::from(p.trim_end_matches('\\'));
        let dir = match src.parent() {
            Some(d) => d.to_path_buf(),
            None => continue,
        };
        let dest = if src.is_dir() {
            let n = src.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            unique_path(&dir, &format!("{} - Kopie", n), "")
        } else {
            let stem = src.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let ext = src.extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default();
            unique_path(&dir, &format!("{} - Kopie", stem), &ext)
        };
        match copy_recursive(&src, &dest) {
            Ok(_) => made.push(dest.to_string_lossy().to_string()),
            Err(e) => errors.push(format!("{}: {}", p, e)),
        }
    }
    (made, errors)
}

#[derive(Serialize)]
pub struct ZipResult {
    pub path: String,
    pub count: u32,
    pub skipped: Vec<String>,
}

// ZIP über das .NET Framework (in jedem Windows enthalten); gesperrte Dateien werden übersprungen
pub fn zip_paths(paths: &[String], dest: &str, exclude: Option<&str>) -> Result<ZipResult, String> {
    let script = r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$dest = $env:KED_DEST
$ex = $env:KED_EXCLUDE
$items = $env:KED_ITEMS -split "`n" | Where-Object { $_ }
$count = 0
$skipped = New-Object System.Collections.Generic.List[string]
$za = [System.IO.Compression.ZipFile]::Open($dest, [System.IO.Compression.ZipArchiveMode]::Create)
try {
  foreach ($p in $items) {
    $p = $p.TrimEnd('\')
    if (Test-Path -LiteralPath $p -PathType Container) {
      $top = Split-Path $p -Leaf
      foreach ($f in [IO.Directory]::GetFiles($p, '*', [IO.SearchOption]::AllDirectories)) {
        if ($f -ieq $dest -or $f.ToLower().EndsWith('.lck')) { continue }
        if ($ex -and $f -match $ex) { continue }
        $rel = $top + '/' + $f.Substring($p.Length + 1).Replace('\', '/')
        try { [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($za, $f, $rel, [System.IO.Compression.CompressionLevel]::Optimal); $count++ }
        catch { $skipped.Add($f) }
      }
    } elseif (Test-Path -LiteralPath $p -PathType Leaf) {
      try { [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($za, $p, (Split-Path $p -Leaf), [System.IO.Compression.CompressionLevel]::Optimal); $count++ }
      catch { $skipped.Add($p) }
    }
  }
} finally { $za.Dispose() }
[Console]::Out.Write("$count`n" + ($skipped -join "`n"))
"#;
    let out = env::run_ps_capture(
        script,
        &[("KED_DEST", dest.to_string()), ("KED_ITEMS", paths.join("\n")), ("KED_EXCLUDE", exclude.unwrap_or("").to_string())],
    );
    match out {
        Ok(text) => {
            let mut lines = text.lines();
            let count = lines.next().and_then(|l| l.trim().parse::<u32>().ok()).unwrap_or(0);
            let skipped = lines.filter(|l| !l.trim().is_empty()).map(|l| l.trim().to_string()).collect();
            Ok(ZipResult { path: dest.to_string(), count, skipped })
        }
        Err(e) => {
            let _ = fs::remove_file(dest);
            Err(e)
        }
    }
}

// ------------------------------------------------------------------ neues KiCad-Projekt
const FALLBACK_PRO: &str = "{\n  \"meta\": {\n    \"filename\": \"${NAME}.kicad_pro\",\n    \"version\": 3\n  },\n  \"pcbnew\": {\n    \"page_layout_descr_file\": \"${KICAD_LIBRARY}/drawing_sheets/Standard_Frame.kicad_wks\"\n  },\n  \"schematic\": {\n    \"page_layout_descr_file\": \"${KICAD_LIBRARY}/drawing_sheets/Standard_Frame.kicad_wks\"\n  },\n  \"sheets\": [],\n  \"text_variables\": {}\n}\n";
const FALLBACK_SCH: &str = "(kicad_sch\n\t(version 20250114)\n\t(generator \"eeschema\")\n\t(generator_version \"9.0\")\n\t(uuid \"00000000-0000-0000-0000-000000000000\")\n\t(paper \"A4\")\n\t(title_block\n\t\t(title \"Titel\")\n\t\t(date \"TT.MM.JJJJ\")\n\t\t(company \"Firma\")\n\t\t(comment 1 \"Gezeichnet (Name)\")\n\t\t(comment 2 \"Geprüft (Name)\")\n\t\t(comment 3 \"Freigegeben (Name)\")\n\t\t(comment 4 \"Kurzbeschreibung dieses Blatts\")\n\t\t(comment 5 \"Standard\")\n\t)\n\t(lib_symbols)\n\t(sheet_instances\n\t\t(path \"/\"\n\t\t\t(page \"1\")\n\t\t)\n\t)\n\t(embedded_fonts no)\n)\n";

// Zeichnungsrahmen, auf den neue Projekte verweisen; im Programm enthalten, falls er in der Bibliothek fehlt
const FRAME: &str = include_str!("../assets/Standard_Frame.kicad_wks");
const FRAME_REF: &str = "${KICAD_LIBRARY}/drawing_sheets/Standard_Frame.kicad_wks";

// fehlt der Rahmen in der Bibliothek, wird er angelegt (true); ein vorhandener bleibt unverändert
pub fn ensure_frame(lib: &Path) -> Result<bool, String> {
    if !lib.is_dir() {
        return Err(format!("Ordner nicht gefunden: {}", lib.to_string_lossy()));
    }
    let f = lib.join("drawing_sheets").join("Standard_Frame.kicad_wks");
    if f.exists() {
        return Ok(false);
    }
    fs::create_dir_all(lib.join("drawing_sheets")).map_err(|e| e.to_string())?;
    fs::write(&f, FRAME).map_err(|e| e.to_string())?;
    Ok(true)
}

// Vorlage ohne Rahmen für Schaltplan oder Leiterplatte: den Standardrahmen eintragen, einen anderen Rahmen behalten
fn with_frame(pro: &str) -> String {
    let mut j: serde_json::Value = match serde_json::from_str(pro) {
        Ok(j) => j,
        Err(_) => return pro.to_string(),
    };
    let mut changed = false;
    if let Some(root) = j.as_object_mut() {
        for k in ["schematic", "pcbnew"] {
            if let Some(o) = root.entry(k).or_insert_with(|| serde_json::json!({})).as_object_mut() {
                if o.get("page_layout_descr_file").and_then(|v| v.as_str()).unwrap_or("").trim().is_empty() {
                    o.insert("page_layout_descr_file".into(), FRAME_REF.into());
                    changed = true;
                }
            }
        }
    }
    if !changed {
        return pro.to_string();
    }
    serde_json::to_string_pretty(&j).map(|t| t + "\n").unwrap_or_else(|_| pro.to_string())
}

// einfache Zufalls-UUID (v4) ohne zusätzliche Bibliothek
pub(crate) fn new_uuid() -> String {
    let mut h = DefaultHasher::new();
    std::time::SystemTime::now().hash(&mut h);
    std::process::id().hash(&mut h);
    let a = h.finish();
    let mut h2 = DefaultHasher::new();
    a.hash(&mut h2);
    std::thread::current().id().hash(&mut h2);
    let b = h2.finish();
    let x = ((a as u128) << 64) | b as u128;
    let s = format!("{:032x}", x);
    format!(
        "{}-{}-4{}-{}{}-{}",
        &s[0..8],
        &s[8..12],
        &s[13..16],
        ["8", "9", "a", "b"][(b & 3) as usize],
        &s[17..20],
        &s[20..32]
    )
}

// alle (uuid "…") des Schaltplans auf eine neue UUID setzen (wie Regex.Replace in der C#-App)
fn replace_uuids(text: &str) -> String {
    let id = new_uuid();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let key = "(uuid \"";
    while let Some(i) = rest.find(key) {
        out.push_str(&rest[..i]);
        let after = &rest[i + key.len()..];
        if let Some(j) = after.find("\")") {
            let inner = &after[..j];
            if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
                out.push_str(key);
                out.push_str(&id);
                out.push_str("\")");
                rest = &after[j + 2..];
                continue;
            }
        }
        out.push_str(key);
        rest = after;
    }
    out.push_str(rest);
    out
}

pub fn new_project(parent: &str, name: &str, template_dir: Option<&str>, today: &str) -> Result<String, String> {
    let name = name.trim();
    if bad_name(name) {
        return Err("Der Name enthält unzulässige Zeichen ( \\ / : * ? \" < > | ).".into());
    }
    let pdir = Path::new(parent).join(name);
    if pdir.exists() {
        return Err(format!("Der Ordner „{}“ existiert bereits.", name));
    }
    // Struktur: <Projekt>\01\{cad-data (Projektdateien), cam-data, production, documents, .misc}
    let rev = pdir.join("01");
    for sub in crate::extra::PROJECT_SUBDIRS {
        fs::create_dir_all(rev.join(sub)).map_err(|e| e.to_string())?;
    }
    let dir = rev.join(crate::extra::CAD_DIR);
    let tpl = template_dir.map(PathBuf::from);
    let tpl_name = tpl
        .as_ref()
        .and_then(|t| t.file_name().map(|s| s.to_string_lossy().to_string()))
        .unwrap_or_default();
    let from_template = match &tpl {
        Some(t) => t.join(format!("{}.kicad_pro", tpl_name)).is_file() && t.join(format!("{}.kicad_sch", tpl_name)).is_file(),
        None => false,
    };
    for ext in [".kicad_pro", ".kicad_sch", ".kicad_prl"] {
        let mut text: Option<String> = None;
        if from_template {
            let src = tpl.as_ref().unwrap().join(format!("{}{}", tpl_name, ext));
            if src.is_file() {
                text = fs::read_to_string(&src).ok().map(|t| t.trim_start_matches('\u{feff}').to_string());
            }
        } else if ext == ".kicad_pro" {
            text = Some(FALLBACK_PRO.to_string());
        } else if ext == ".kicad_sch" {
            text = Some(FALLBACK_SCH.to_string());
        }
        let mut t = match text {
            Some(t) => t,
            None => continue,
        };
        if from_template {
            t = t
                .replace(&format!("{}.kicad_pro", tpl_name), &format!("{}.kicad_pro", name))
                .replace(&format!("{}.kicad_prl", tpl_name), &format!("{}.kicad_prl", name));
        }
        t = t.replace("${NAME}", name);
        if ext == ".kicad_pro" {
            t = with_frame(&t);
        }
        if ext == ".kicad_sch" {
            t = replace_uuids(&t);
            t = t.replace("(title \"Titel\")", &format!("(title \"{}\")", name.replace('"', "'")));
            t = t.replace("(date \"TT.MM.JJJJ\")", &format!("(date \"{}\")", today));
        }
        fs::write(dir.join(format!("{}{}", name, ext)), t).map_err(|e| e.to_string())?;
    }
    // Revision im Schriftfeld = Ordnername
    let sch = dir.join(format!("{}.kicad_sch", name));
    if fs::read_to_string(&sch).ok().map(|t| crate::extra::title_block(&t).is_some()).unwrap_or(false) {
        let _ = crate::extra::write_rev(&sch, "01", today);
    }
    Ok(dir.join(format!("{}.kicad_pro", name)).to_string_lossy().to_string())
}

// ------------------------------------------------------------------ öffnen
fn explorer() -> PathBuf {
    let p = env::env_path("SystemRoot").unwrap_or_else(|| PathBuf::from("C:\\Windows")).join("explorer.exe");
    if p.exists() {
        p
    } else {
        PathBuf::from("explorer.exe")
    }
}

// Datei oder Webadresse mit dem Standardprogramm öffnen
pub fn open_path(target: &str) -> Result<(), String> {
    let mut cmd = Command::new("rundll32.exe");
    #[cfg(windows)]
    {
        cmd.raw_arg(format!("url.dll,FileProtocolHandler {}", target));
    }
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

// Datei im Explorer markieren bzw. Ordner öffnen (fehlt der Pfad: nächster vorhandener Ordner darüber)
pub fn show_in_explorer(path: &str) -> Result<(), String> {
    let p = PathBuf::from(path);
    let mut cmd = Command::new(explorer());
    if p.is_file() {
        #[cfg(windows)]
        {
            cmd.raw_arg(format!("/select,\"{}\"", p.to_string_lossy()));
        }
    } else {
        let mut d = Some(p.as_path());
        while let Some(x) = d {
            if x.is_dir() {
                break;
            }
            d = x.parent();
        }
        let d = d.ok_or_else(|| format!("Pfad nicht gefunden: {}", path))?;
        #[cfg(windows)]
        {
            cmd.raw_arg(format!("\"{}\"", d.to_string_lossy()));
        }
    }
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

// KiCad-Programm (kicad, eeschema, pcbnew, gerbview, pl_editor) mit Dateien starten
pub fn run_kicad(tool: &str, files: &[String]) -> Result<(), String> {
    let ki = env::find_kicad();
    let ki = match ki.first() {
        Some(k) => k.clone(),
        None => {
            if files.len() == 1 {
                return open_path(&files[0]);
            }
            return Err("KiCad wurde nicht gefunden.".into());
        }
    };
    let mut exe = Path::new(&ki.dir).join("bin").join(format!("{}.exe", tool));
    if !exe.is_file() {
        exe = PathBuf::from(&ki.kicad_exe);
    }
    let mut cmd = Command::new(&exe);
    cmd.args(files);
    if let Some(f) = files.first() {
        if let Some(d) = Path::new(f).parent() {
            cmd.current_dir(d);
        }
    }
    cmd.spawn().map(|_| ()).map_err(|e| format!("KiCad konnte nicht gestartet werden:\n{}\n\n{}", exe.to_string_lossy(), e))
}

pub fn start_program(exe: &str) -> Result<(), String> {
    Command::new(exe).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ked_frame_{}_{}", name, new_uuid()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn frame_is_added_only_if_missing() {
        let d = temp("lib");
        let f = d.join("drawing_sheets").join("Standard_Frame.kicad_wks");
        assert_eq!(ensure_frame(&d), Ok(true));
        assert!(fs::read_to_string(&f).unwrap().contains("KiCad Engineering"));
        fs::write(&f, "eigener").unwrap();
        assert_eq!(ensure_frame(&d), Ok(false));
        assert_eq!(fs::read_to_string(&f).unwrap(), "eigener");
        assert!(ensure_frame(&d.join("fehlt")).is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn new_projects_use_the_frame() {
        let d = temp("pro");
        let frames = |p: &str| {
            let j: serde_json::Value = serde_json::from_str(&fs::read_to_string(p).unwrap()).unwrap();
            ["schematic", "pcbnew"].map(|k| j[k]["page_layout_descr_file"].as_str().unwrap_or("").to_string())
        };
        // ohne Vorlage
        let p = new_project(&d.to_string_lossy(), "A", None, "01.01.2027").unwrap();
        assert_eq!(frames(&p), [FRAME_REF, FRAME_REF]);
        // Vorlage: fehlender Eintrag wird ergänzt, ein eigener Rahmen bleibt
        let t = d.join("Standard");
        fs::create_dir_all(&t).unwrap();
        fs::write(t.join("Standard.kicad_sch"), FALLBACK_SCH).unwrap();
        fs::write(t.join("Standard.kicad_pro"), r#"{"schematic": {"page_layout_descr_file": "mein.kicad_wks"}, "sheets": []}"#).unwrap();
        let p = new_project(&d.to_string_lossy(), "B", Some(&t.to_string_lossy()), "01.01.2027").unwrap();
        assert_eq!(frames(&p), ["mein.kicad_wks", FRAME_REF]);
        let _ = fs::remove_dir_all(&d);
    }
}
