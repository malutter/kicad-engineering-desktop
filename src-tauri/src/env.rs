// Umgebung: Einstellungen, Geheimnisse (DPAPI), Bibliotheks- und Projektordner, KiCad-Installationen, Git
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const KICAD_PROCESSES: [&str; 7] = [
    "kicad", "eeschema", "pcbnew", "pl_editor", "gerbview", "bitmap2component", "pcb_calculator",
];

pub fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn documents_dir() -> PathBuf {
    env_path("USERPROFILE").unwrap_or_default().join("Documents")
}

pub fn no_window(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

// ------------------------------------------------------------------ Programmordner in AppData
// %APPDATA%\KiCadEngineeringDesktop: Einstellungen (settings.txt) und eigenes Lager (stock.json)
pub fn app_data_dir() -> PathBuf {
    env_path("APPDATA").unwrap_or_else(std::env::temp_dir).join("KiCadEngineeringDesktop")
}

// ------------------------------------------------------------------ Installationsordner und Quellcode
// Programm: der Ordner der laufenden .exe, je nach Setup
//   nur für mich:      %LOCALAPPDATA%\Programs\KiCadEngineeringDesktop (ohne Administratorrechte)
//   für alle Benutzer: %ProgramFiles%\KiCadEngineeringDesktop (schreibgeschützt)
//   KiCadEngineeringDesktop.exe, uninstall.exe, versions\ (frühere .exe), source.txt (Pfad des Quellcodes,
//   schreibt build.cmd; nur für „Neu bauen“)
// Arbeitsordner (scripts\, webview\ = WebView2-Cache, temp\): im Programmordner, wenn er beschreibbar ist,
//   sonst (Installation für alle Benutzer) im Datenordner %APPDATA%\KiCadEngineeringDesktop
// Quellcode: Dokumente\KiCad\kicad-engineering-desktop; Laufzeitdaten: %APPDATA%\KiCadEngineeringDesktop
pub const EXE_NAME: &str = "KiCadEngineeringDesktop.exe";

pub fn install_dir() -> PathBuf {
    exe_dir()
}

pub fn work_dir() -> PathBuf {
    static W: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    W.get_or_init(|| {
        let d = install_dir();
        let probe = d.join(format!(".write_test_{}", std::process::id()));
        if fs::write(&probe, b"").is_ok() {
            let _ = fs::remove_file(&probe);
            d
        } else {
            app_data_dir()
        }
    })
    .clone()
}

pub fn installed_exe() -> PathBuf {
    install_dir().join(EXE_NAME)
}

fn is_source_dir(d: &Path) -> bool {
    d.join("build").join("build.cmd").is_file() && d.join("src-tauri").join("Cargo.toml").is_file()
}

// Quellcode-Ordner (mit build\build.cmd): 1. neben der .exe, 2. source.txt im Installationsordner (schreibt build.cmd),
// 3. Einstellung SourceDir, 4. Dokumente\KiCad\kicad-engineering-desktop (Entwicklungsordner)
pub fn source_dir(_lib: Option<&Path>) -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = vec![exe_dir()];
    if let Ok(t) = fs::read_to_string(install_dir().join("source.txt")) {
        let t = t.trim_start_matches('\u{feff}').trim();
        if !t.is_empty() {
            c.push(PathBuf::from(t));
        }
    }
    if let Some(s) = get_setting("SourceDir") {
        c.push(PathBuf::from(s));
    }
    if let Some(h) = env_path("USERPROFILE") {
        c.push(h.join("Documents").join("KiCad").join("kicad-engineering-desktop"));
    }
    c.into_iter().find(|d| is_source_dir(d))
}

// ------------------------------------------------------------------ Einstellungen
// gleiche Datei wie die bisherige C#-App: %APPDATA%\KiCadEngineeringDesktop\settings.txt (Schlüssel=Wert)
// Anzeigesprache von Windows: "de" bei Deutsch (alle Länder), sonst "en"
pub fn system_language() -> &'static str {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        // untere 10 Bit: Hauptsprache, 0x07 = LANG_GERMAN
        if unsafe { GetUserDefaultUILanguage() } & 0x3ff == 0x07 {
            return "de";
        }
    }
    "en"
}

fn settings_file() -> PathBuf {
    app_data_dir().join("settings.txt")
}

// ------------------------------------------------------------------ Eigenes Lager
// %APPDATA%\KiCadEngineeringDesktop\stock.json (LCSC-Nummer -> Stück). Fehlt die Datei, wird sie angelegt:
// einmalig mit dem Inhalt der früheren Ablagen (<Bibliothek>\.misc\app-tauri\lager.json bzw.
// <Bibliothek>\.misc\lager.json), sonst leer ({}). Die alten Dateien bleiben unverändert liegen.
pub fn lager_file() -> PathBuf {
    app_data_dir().join("stock.json")
}

pub fn ensure_lager_file(lib: Option<&Path>) -> Result<(PathBuf, bool), String> {
    let f = lager_file();
    if f.is_file() {
        return Ok((f, false));
    }
    fs::create_dir_all(app_data_dir()).map_err(|e| format!("{}: {}", app_data_dir().display(), e))?;
    // frühere Ablagen: <Bibliothek>\.misc\app-tauri\lager.json (hat Vorrang) und <Bibliothek>\.misc\lager.json
    let mut merged = serde_json::Map::new();
    let mut migrated = false;
    if let Some(l) = lib {
        for p in [app_data_dir().join("lager.json"), l.join(".misc").join("app-tauri").join("lager.json"), l.join(".misc").join("lager.json")] {
            let Ok(t) = fs::read_to_string(&p) else { continue };
            if let Ok(serde_json::Value::Object(m)) = serde_json::from_str(t.trim_start_matches('\u{feff}')) {
                for (k, v) in m {
                    merged.entry(k).or_insert(v);
                }
                migrated = true;
            }
        }
    }
    let body = serde_json::to_string_pretty(&serde_json::Value::Object(merged)).unwrap_or_else(|_| "{}".into()) + "\n";
    let mut s = String::from("\u{feff}");
    s.push_str(&body.replace("\r\n", "\n").replace('\n', "\r\n"));
    fs::write(&f, s).map_err(|e| format!("{}: {}", f.display(), e))?;
    Ok((f, migrated))
}

fn load_settings() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = Vec::new();
    if let Ok(t) = fs::read_to_string(settings_file()) {
        for line in t.trim_start_matches('\u{feff}').lines() {
            if let Some(i) = line.find('=') {
                if i == 0 {
                    continue;
                }
                let k = line[..i].trim().to_string();
                let val = line[i + 1..].trim().to_string();
                if let Some(e) = v.iter_mut().find(|(a, _)| a.eq_ignore_ascii_case(&k)) {
                    e.1 = val;
                } else {
                    v.push((k, val));
                }
            }
        }
    }
    v
}

pub fn get_setting(key: &str) -> Option<String> {
    load_settings().into_iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v)
}

pub fn set_setting(key: &str, value: &str) {
    let mut v = load_settings();
    let value = value.replace('\r', " ").replace('\n', " ");
    if let Some(e) = v.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(key)) {
        e.1 = value;
    } else {
        v.push((key.to_string(), value));
    }
    let mut s = String::from("\u{feff}");
    for (k, val) in &v {
        s.push_str(k);
        s.push('=');
        s.push_str(val);
        s.push_str("\r\n");
    }
    let f = settings_file();
    if let Some(d) = f.parent() {
        let _ = fs::create_dir_all(d);
    }
    let _ = fs::write(f, s);
}

// ------------------------------------------------------------------ PowerShell-Hilfen
pub fn powershell_exe() -> PathBuf {
    let p = env_path("SystemRoot")
        .unwrap_or_else(|| PathBuf::from("C:\\Windows"))
        .join("System32\\WindowsPowerShell\\v1.0\\powershell.exe");
    if p.exists() {
        p
    } else {
        PathBuf::from("powershell.exe")
    }
}

pub fn temp_script(text: &str) -> Result<PathBuf, String> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let p = std::env::temp_dir().join(format!("KED_{}_{}.ps1", std::process::id(), nanos));
    let mut s = String::from("\u{feff}");
    s.push_str(&text.replace("\r\n", "\n").replace('\n', "\r\n"));
    fs::write(&p, s).map_err(|e| e.to_string())?;
    Ok(p)
}

// kurzes PowerShell-Skript unsichtbar ausführen, Standardausgabe zurückgeben
pub fn run_ps_capture(script: &str, envs: &[(&str, String)]) -> Result<String, String> {
    let f = temp_script(script)?;
    let mut cmd = Command::new(powershell_exe());
    cmd.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]);
    cmd.arg(&f);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    no_window(&mut cmd);
    let out = cmd.output();
    let _ = fs::remove_file(&f);
    let out = out.map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() { stdout } else { err });
    }
    Ok(stdout)
}

fn to_hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02X}", x)).collect()
}

fn from_hex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

// Geheimnisse wie in der C#-App: DPAPI (CurrentUser) mit Entropie "KiCadEngineeringDesktop", Base64
pub fn get_secret(key: &str) -> Option<String> {
    let v = get_setting(key)?;
    if v.is_empty() {
        return None;
    }
    let script = r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Security
$b = [Convert]::FromBase64String($env:KED_IN)
$e = [Text.Encoding]::UTF8.GetBytes('KiCadEngineeringDesktop')
$p = [Security.Cryptography.ProtectedData]::Unprotect($b, $e, [Security.Cryptography.DataProtectionScope]::CurrentUser)
[Console]::Out.Write(([BitConverter]::ToString($p) -replace '-', ''))
"#;
    let hex = run_ps_capture(script, &[("KED_IN", v)]).ok()?;
    let bytes = from_hex(&hex)?;
    String::from_utf8(bytes).ok()
}

// mehrere Geheimnisse auf einmal, das spart je Schlüssel einen Start der PowerShell; nicht lesbare fehlen im Ergebnis
pub fn get_secrets(keys: &[&str]) -> std::collections::HashMap<String, String> {
    let set: Vec<(&str, String)> = keys.iter().filter_map(|k| get_setting(k).filter(|v| !v.is_empty()).map(|v| (*k, v))).collect();
    let open = unprotect(&set.iter().map(|x| x.1.as_str()).collect::<Vec<_>>());
    set.iter().zip(open).filter_map(|((k, _), v)| Some((k.to_string(), v?))).filter(|x| !x.1.trim().is_empty()).collect()
}

fn unprotect(values: &[&str]) -> Vec<Option<String>> {
    if values.is_empty() {
        return Vec::new();
    }
    let script = r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Security
$e = [Text.Encoding]::UTF8.GetBytes('KiCadEngineeringDesktop')
$out = foreach ($v in $env:KED_IN.Split('|')) {
  try {
    $p = [Security.Cryptography.ProtectedData]::Unprotect([Convert]::FromBase64String($v), $e, [Security.Cryptography.DataProtectionScope]::CurrentUser)
    [BitConverter]::ToString($p) -replace '-', ''
  } catch { '-' }
}
[Console]::Out.Write(($out -join '|'))
"#;
    let Ok(t) = run_ps_capture(script, &[("KED_IN", values.join("|"))]) else { return Vec::new() };
    t.trim().split('|').map(|h| if h == "-" { None } else { String::from_utf8(from_hex(h)?).ok() }).collect()
}

pub fn set_secret(key: &str, value: &str) -> Result<(), String> {
    if value.is_empty() {
        set_setting(key, "");
        return Ok(());
    }
    set_setting(key, &protect(value)?);
    Ok(())
}

fn protect(value: &str) -> Result<String, String> {
    let script = r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Security
$h = $env:KED_IN
$b = New-Object byte[] ($h.Length / 2)
for ($i = 0; $i -lt $b.Length; $i++) { $b[$i] = [Convert]::ToByte($h.Substring(2 * $i, 2), 16) }
$e = [Text.Encoding]::UTF8.GetBytes('KiCadEngineeringDesktop')
$p = [Security.Cryptography.ProtectedData]::Protect($b, $e, [Security.Cryptography.DataProtectionScope]::CurrentUser)
[Console]::Out.Write([Convert]::ToBase64String($p))
"#;
    let b64 = run_ps_capture(script, &[("KED_IN", to_hex(value.as_bytes()))])?;
    if b64.is_empty() {
        return Err("Verschlüsselung fehlgeschlagen".into());
    }
    Ok(b64)
}

// ------------------------------------------------------------------ Ordner
pub fn is_library_root(d: &Path) -> bool {
    d.join("symbols").is_dir() && d.join("footprints").is_dir()
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|x| x.to_path_buf()))
        .unwrap_or_default()
}

// 1. vom Programmordner aufwärts, 2. gespeicherte Einstellung, 3. Dokumente\KiCad\LIBRARY
pub fn find_library_root() -> Option<PathBuf> {
    let mut d = Some(exe_dir());
    while let Some(x) = d {
        if is_library_root(&x) {
            return Some(x);
        }
        d = x.parent().map(|p| p.to_path_buf());
    }
    if let Some(s) = get_setting("LibraryRoot") {
        let p = PathBuf::from(s);
        if is_library_root(&p) {
            return Some(p);
        }
    }
    let def = documents_dir().join("KiCad").join("LIBRARY");
    if is_library_root(&def) {
        return Some(def);
    }
    None
}

pub fn find_projects_root(lib: Option<&Path>) -> PathBuf {
    if let Some(s) = get_setting("ProjectsRoot") {
        let p = PathBuf::from(s);
        if p.is_dir() {
            return p;
        }
    }
    if let Some(l) = lib {
        if let Some(parent) = l.parent() {
            let p = parent.join("Projekte");
            if p.is_dir() {
                return p;
            }
        }
    }
    documents_dir().join("KiCad").join("Projekte")
}

pub fn same_path(a: &str, b: &str) -> bool {
    let x = a.replace('/', "\\");
    let y = b.replace('/', "\\");
    x.trim_end_matches('\\').eq_ignore_ascii_case(y.trim_end_matches('\\'))
        || x.trim_end_matches('\\').to_lowercase() == y.trim_end_matches('\\').to_lowercase()
}

// ------------------------------------------------------------------ KiCad
// Suche der Installationen und Mindestversion: kicad.rs (auch vom Setup genutzt)
pub use crate::kicad::{find_kicad, KiCadInstall};

// "10.0.8" -> "10.0"
pub fn config_version(v: &str) -> String {
    let p: Vec<&str> = v.split('.').collect();
    if p.len() >= 2 {
        format!("{}.{}", p[0], p[1])
    } else if v.is_empty() {
        "10.0".into()
    } else {
        v.to_string()
    }
}

// KICAD_LIBRARY aus %APPDATA%\kicad\<ver>\kicad_common.json
pub fn read_kicad_library_var(cfg_ver: &str) -> Option<String> {
    let f = env_path("APPDATA")?.join("kicad").join(cfg_ver).join("kicad_common.json");
    let t = fs::read_to_string(f).ok()?;
    let j: serde_json::Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()?;
    j.get("environment")?.get("vars")?.get("KICAD_LIBRARY")?.as_str().map(|s| s.to_string())
}

// Bibliotheken (Symbole oder Footprints), die in den Bibliothekstabellen dieser KiCad-Version nicht eingetragen sind
pub fn libraries_not_in_kicad(lib: &Path, cfg_ver: &str) -> Vec<String> {
    let Some(cfg) = env_path("APPDATA").map(|p| p.join("kicad").join(cfg_ver)) else { return Vec::new() };
    let var = read_kicad_library_var(cfg_ver).unwrap_or_default();
    let read = |n: &str| fs::read_to_string(cfg.join(n)).unwrap_or_default();
    not_in_tables(lib, &var, &read("sym-lib-table"), &read("fp-lib-table"))
}

fn not_in_tables(lib: &Path, var: &str, sym: &str, fp: &str) -> Vec<String> {
    let norm = |p: &str| p.replace('\\', "/").trim_end_matches('/').to_lowercase();
    // Adressen der Tabelle: (uri "…") oder ohne Anführungszeichen
    let uris = |t: &str| -> std::collections::HashSet<String> {
        t.split("(uri ")
            .skip(1)
            .filter_map(|x| match x.trim_start().strip_prefix('"') {
                Some(q) => q.split('"').next(),
                None => x.split(')').next(),
            })
            .map(|u| norm(&u.replace("${KICAD_LIBRARY}", var)))
            .collect()
    };
    let mut out = std::collections::BTreeSet::new();
    for (dir, ext, table) in [("symbols", ".kicad_sym", uris(sym)), ("footprints", ".pretty", uris(fp))] {
        for e in fs::read_dir(lib.join(dir)).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.to_lowercase().ends_with(ext) && !table.contains(&norm(&e.path().to_string_lossy())) {
                out.insert(n[..n.len() - ext.len()].to_string());
            }
        }
    }
    out.into_iter().collect()
}

// Hat diese KiCad-Version noch keine Einstellungen (nie gestartet), eine ältere aber schon: deren Version (die neueste)
pub fn older_kicad_config(cfg_ver: &str) -> Option<String> {
    let root = env_path("APPDATA")?.join("kicad");
    if root.join(cfg_ver).join("kicad_common.json").is_file() {
        return None;
    }
    let key = crate::kicad::version_key;
    fs::read_dir(&root)
        .ok()?
        .flatten()
        .filter(|e| e.path().join("kicad_common.json").is_file())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|v| v.starts_with(|c: char| c.is_ascii_digit()) && key(v) < key(cfg_ver))
        .max_by_key(|v| key(v))
}

// laufende KiCad-Programme (tasklist)
pub fn running_kicad() -> Vec<String> {
    let mut cmd = Command::new("tasklist.exe");
    cmd.args(["/FO", "CSV", "/NH"]);
    no_window(&mut cmd);
    let mut r: Vec<String> = Vec::new();
    if let Ok(out) = cmd.output() {
        let t = String::from_utf8_lossy(&out.stdout).to_lowercase();
        for line in t.lines() {
            let name = line.trim().trim_start_matches('"');
            let name = name.split('"').next().unwrap_or("");
            let name = name.trim_end_matches(".exe");
            if KICAD_PROCESSES.contains(&name) && !r.iter().any(|x| x == name) {
                r.push(name.to_string());
            }
        }
    }
    r
}

// ------------------------------------------------------------------ Git (ohne git.exe)
pub fn git_branch(repo: &Path) -> Option<String> {
    let head = fs::read_to_string(repo.join(".git").join("HEAD")).ok()?;
    let head = head.trim();
    if let Some(b) = head.strip_prefix("ref: refs/heads/") {
        Some(b.to_string())
    } else {
        Some(head.chars().take(7).collect())
    }
}

pub fn git_remote_url(repo: &Path) -> Option<String> {
    let cfg = fs::read_to_string(repo.join(".git").join("config")).ok()?;
    let mut in_origin = false;
    for line in cfg.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_origin = t.replace(' ', "") == "[remote\"origin\"]";
            continue;
        }
        if in_origin {
            if let Some(rest) = t.strip_prefix("url") {
                let rest = rest.trim_start();
                if let Some(v) = rest.strip_prefix('=') {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    None
}

// git@github.com:owner/repo.git -> https://github.com/owner/repo
pub fn git_web_url(remote: &str) -> Option<String> {
    let mut u = remote.trim().to_string();
    if u.is_empty() {
        return None;
    }
    if let Some(rest) = u.strip_prefix("git@") {
        if let Some(i) = rest.find(':') {
            u = format!("https://{}/{}", &rest[..i], &rest[i + 1..]);
        }
    }
    if let Some(rest) = u.strip_prefix("ssh://git@") {
        u = format!("https://{}", rest);
    }
    if let Some(rest) = u.strip_prefix("https://") {
        if let Some(at) = rest.find('@') {
            if !rest[..at].contains('/') {
                u = format!("https://{}", &rest[at + 1..]);
            }
        }
    }
    if let Some(x) = u.strip_suffix(".git") {
        u = x.to_string();
    }
    Some(u)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn libraries_missing_in_the_tables() {
        let p = std::env::temp_dir().join(format!("ked_tables_{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        for d in ["symbols", "footprints/A.pretty", "footprints/B.pretty"] {
            fs::create_dir_all(p.join(d)).unwrap();
        }
        for n in ["A", "B", "C"] {
            fs::write(p.join("symbols").join(format!("{}.kicad_sym", n)), "").unwrap();
        }
        let var = p.to_string_lossy().replace('\\', "/");
        let row = |n: &str, u: &str| format!("  (lib (name \"{}\")(type \"KiCad\")(uri \"{}\")(options \"\")(descr \"\"))\n", n, u);
        let sym = row("A", "${KICAD_LIBRARY}/symbols/A.kicad_sym") + &row("B", &format!("{}/symbols/B.kicad_sym", var));
        let fp = row("A", "${KICAD_LIBRARY}/footprints/A.pretty");
        assert_eq!(not_in_tables(&p, &var, &sym, &fp), ["B", "C"]);
        // KICAD_LIBRARY zeigt auf einen anderen Ordner
        assert_eq!(not_in_tables(&p, "C:/andere", &sym, &fp), ["A", "B", "C"]);
        let _ = fs::remove_dir_all(&p);
    }

    // Schreibt keine Einstellungen; Aufruf: cargo test -- --ignored reads_several_secrets
    #[test]
    #[ignore = "braucht die Windows PowerShell"]
    fn reads_several_secrets() {
        let (a, b) = (protect("erster-Schlüssel").unwrap(), protect("zweiter").unwrap());
        assert_eq!(unprotect(&[&a, "AAAA", &b]), [Some("erster-Schlüssel".to_string()), None, Some("zweiter".to_string())]);
        assert_eq!(unprotect(&[&b]), [Some("zweiter".to_string())]);
    }
}
