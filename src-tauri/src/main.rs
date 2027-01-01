// KiCad Engineering Desktop – Tauri-Oberfläche
// Die Arbeit erledigen weiterhin die PowerShell-Skripte in .misc\app\scripts; dieses Programm stellt
// Dateizugriffe, KiCad-Erkennung, Bibliothek lesen und den Skriptstart für die HTML-Oberfläche (ui\) bereit.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod aiapi;
mod aichange;
mod aicheck;
mod aidraft;
mod aidraw;
mod aifind;
mod aiident;
mod aimd;
mod aiown;
mod aipart;
mod airef;
mod airules;
mod aisource;
mod aitemplate;
mod aiweb;
mod arrange;
mod board;
mod dates;
mod design;
mod env;
mod extra;
mod files;
mod gitpush;
mod hardware;
mod kicad;
mod kicadedit;
mod libedit;
mod libdiff;
mod library;
mod libmap;
mod libsync;
mod lifecycle;
mod ollama;
mod report;
mod route;
mod runner;
mod schdraw;
mod sexp;
mod sheets;
mod sidebuttons;

use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow, WindowEvent};

struct AppState {
    lib: Mutex<Option<PathBuf>>,
    scripts: Mutex<Option<(PathBuf, bool)>>,
    force_close: AtomicBool,
}

fn s(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

// ================================================================== Start, Einstellungen
#[derive(Serialize)]
struct InitInfo {
    library_root: Option<String>,
    projects_root: String,
    scripts_dir: Option<String>,
    scripts_embedded: bool,
    scripts_error: Option<String>,
    args: Vec<String>,
    version: String,
}

fn load_scripts(state: &AppState, lib: Option<&Path>) -> Result<(PathBuf, bool), String> {
    let r = runner::scripts_dir(lib);
    if let Ok(v) = &r {
        *state.scripts.lock().unwrap() = Some(v.clone());
    }
    r
}

#[tauri::command]
fn init(app: AppHandle, state: State<AppState>) -> InitInfo {
    ai::apply_defaults();
    let lib = env::find_library_root();
    *state.lib.lock().unwrap() = lib.clone();
    let sc = load_scripts(&state, lib.as_deref());
    InitInfo {
        library_root: lib.as_ref().map(|p| s(p)),
        projects_root: s(&env::find_projects_root(lib.as_deref())),
        scripts_dir: sc.as_ref().ok().map(|(p, _)| s(p)),
        scripts_embedded: sc.as_ref().map(|(_, e)| *e).unwrap_or(false),
        scripts_error: sc.err(),
        args: std::env::args().skip(1).filter(|a| a != "--restart").collect(),
        version: app.package_info().version.to_string(),
    }
}

#[tauri::command]
fn set_library_root(state: State<AppState>, path: String, create: Option<bool>) -> Result<InitInfo, String> {
    let p = PathBuf::from(&path);
    // create = true: fehlende Unterordner „symbols“ und „footprints“ anlegen
    if create.unwrap_or(false) {
        for sub in ["symbols", "footprints"] {
            fs::create_dir_all(p.join(sub)).map_err(|e| format!("{} {}: {}", "Ordner kann nicht angelegt werden:", p.join(sub).display(), e))?;
        }
    }
    if !env::is_library_root(&p) {
        return Err("NOLIB: Dieser Ordner enthält keine Unterordner „symbols“ und „footprints“.".into());
    }
    env::set_setting("LibraryRoot", &path);
    *state.lib.lock().unwrap() = Some(p.clone());
    let sc = load_scripts(&state, Some(&p));
    Ok(InitInfo {
        library_root: Some(path),
        projects_root: s(&env::find_projects_root(Some(&p))),
        scripts_dir: sc.as_ref().ok().map(|(p, _)| s(p)),
        scripts_embedded: sc.as_ref().map(|(_, e)| *e).unwrap_or(false),
        scripts_error: sc.err(),
        args: Vec::new(),
        version: String::new(),
    })
}

// Ersteinrichtung (erster Start nach der Installation): Bibliotheks- und Projektordner festlegen.
// Fehlende Ordner werden angelegt; ein neuer oder leerer Bibliotheksordner bekommt „symbols“ und „footprints“.
#[tauri::command]
fn first_run_setup(state: State<AppState>, lib: String, projects: String) -> Result<InitInfo, String> {
    let l = PathBuf::from(lib.trim());
    let p = PathBuf::from(projects.trim());
    for (x, what) in [(&l, "Bibliotheksordner"), (&p, "Projektordner")] {
        if !x.is_absolute() {
            return Err(format!("Bitte für den {} einen vollständigen Pfad angeben, z. B. C:\\Users\\…\\Documents\\KiCad\\…", what));
        }
    }
    if same_path_buf(&l, &p) {
        return Err("Bibliotheks- und Projektordner müssen verschiedene Ordner sein.".into());
    }
    if !env::is_library_root(&l) {
        let empty = !l.exists() || fs::read_dir(&l).map(|mut r| r.next().is_none()).unwrap_or(false);
        if !empty {
            return Err(format!(
                "Der Ordner {} ist kein Bibliotheksordner (es fehlen die Unterordner „symbols“ und „footprints“) und ist nicht leer.\n\nBitte einen vorhandenen Bibliotheksordner oder einen neuen bzw. leeren Ordner wählen.",
                l.display()
            ));
        }
        for sub in ["symbols", "footprints"] {
            fs::create_dir_all(l.join(sub)).map_err(|e| format!("{}: {}", l.join(sub).display(), e))?;
        }
    }
    fs::create_dir_all(&p).map_err(|e| format!("{}: {}", p.display(), e))?;
    env::set_setting("ProjectsRoot", &s(&p));
    let info = set_library_root(state, s(&l), None)?;
    env::set_setting("FirstRunDone", "1");
    Ok(info)
}

fn same_path_buf(a: &Path, b: &Path) -> bool {
    env::same_path(&s(a), &s(b))
}

// Skalierung der Oberfläche (wie der Zoom im Browser), 75 … 200 %
#[tauri::command]
fn set_zoom(window: WebviewWindow, factor: f64) -> Result<(), String> {
    let f = if factor.is_finite() { factor.clamp(0.75, 2.0) } else { 1.0 };
    window.set_zoom(f).map_err(|e| e.to_string())
}

// true: die Maustasten Zurück / Vor werden auf Windows-Ebene abgefangen (Ereignis „mouse-nav“)
#[tauri::command]
fn native_mouse_nav() -> bool {
    sidebuttons::active()
}

// Fenster beim ersten Start so vergrößern, dass die Seite ohne Scrollbalken passt (dw/dh: fehlende Breite/Höhe
// in logischen Pixeln). Passt es nicht auf den Bildschirm, wird das Fenster maximiert.
#[tauri::command]
fn fit_window(window: WebviewWindow, dw: f64, dh: f64) -> Result<(), String> {
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let inner = window.inner_size().map_err(|e| e.to_string())?.to_logical::<f64>(scale);
    let outer = window.outer_size().map_err(|e| e.to_string())?.to_logical::<f64>(scale);
    let Some(m) = window.current_monitor().map_err(|e| e.to_string())? else { return Ok(()) };
    let wa = m.work_area();
    let aw = wa.size.width as f64 / scale;
    let ah = wa.size.height as f64 / scale;
    let w = outer.width + dw.max(0.0) + 4.0;
    let h = outer.height + dh.max(0.0) + 4.0;
    if w > aw || h > ah {
        return window.maximize().map_err(|e| e.to_string());
    }
    window.set_size(tauri::LogicalSize::new(inner.width + dw.max(0.0) + 4.0, inner.height + dh.max(0.0) + 4.0)).map_err(|e| e.to_string())?;
    // Position beibehalten, nur so weit verschieben, dass das Fenster ganz auf dem Bildschirm liegt
    keep_on_screen(&window);
    Ok(())
}

// Fenster vollständig im Arbeitsbereich des Bildschirms halten (nur verschieben, wenn es hinausragt)
fn keep_on_screen(window: &WebviewWindow) {
    let (Ok(Some(m)), Ok(pos), Ok(size)) = (window.current_monitor(), window.outer_position(), window.outer_size()) else { return };
    let wa = m.work_area();
    let (l, t) = (wa.position.x, wa.position.y);
    let (r, b) = (l + wa.size.width as i32, t + wa.size.height as i32);
    let mut x = pos.x;
    let mut y = pos.y;
    if x + size.width as i32 > r {
        x = r - size.width as i32;
    }
    if y + size.height as i32 > b {
        y = b - size.height as i32;
    }
    x = x.max(l);
    y = y.max(t);
    if x != pos.x || y != pos.y {
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
}

// Eigenes Lager: Pfad der Datei im Programmordner (%APPDATA%\KiCadEngineeringDesktop\stock.json);
// legt sie an, falls sie fehlt (beim ersten Mal mit dem Inhalt aus <Bibliothek>\.misc\lager.json)
#[derive(Serialize)]
struct LagerInfo {
    path: String,
    migrated_from: Option<String>,
}

#[tauri::command]
fn lager_path(state: State<AppState>) -> Result<LagerInfo, String> {
    let lib = state.lib.lock().unwrap().clone();
    let (p, migrated) = env::ensure_lager_file(lib.as_deref())?;
    Ok(LagerInfo {
        path: s(&p),
        migrated_from: if migrated { lib.map(|l| s(&l.join(".misc"))) } else { None },
    })
}

// Ordner des Programms: Installation, Daten (AppData), Quellcode
#[derive(Serialize)]
struct AppPaths {
    exe: String,
    install_dir: String,
    installed_exe: String,
    data_dir: String,
    documents: String,
    source_dir: Option<String>,
}

#[tauri::command]
fn app_paths(state: State<AppState>) -> AppPaths {
    let lib = state.lib.lock().unwrap().clone();
    AppPaths {
        exe: std::env::current_exe().map(|p| s(&p)).unwrap_or_default(),
        install_dir: s(&env::install_dir()),
        installed_exe: s(&env::installed_exe()),
        data_dir: s(&env::app_data_dir()),
        documents: s(&env::documents_dir()),
        source_dir: env::source_dir(lib.as_deref()).map(|p| s(&p)),
    }
}

// README des Programms für den Reiter Dokumentation: <Programmordner>\README.md (legt das Setup bzw.
// build.cmd an); fehlt sie, gilt die beim Bauen eingebettete Fassung
const README: &str = include_str!("../../README.md");

#[derive(Serialize)]
struct Readme {
    path: String,
    exists: bool,
    text: String,
}

#[tauri::command]
fn readme() -> Readme {
    let p = env::install_dir().join("README.md");
    match fs::read_to_string(&p) {
        Ok(t) => Readme { path: s(&p), exists: true, text: t.trim_start_matches('\u{feff}').to_string() },
        Err(_) => Readme { path: s(&p), exists: false, text: README.to_string() },
    }
}

#[tauri::command]
fn system_language() -> String {
    env::system_language().into()
}

#[tauri::command]
fn get_setting(key: String) -> Option<String> {
    env::get_setting(&key)
}

#[tauri::command]
fn set_setting(key: String, value: String) {
    env::set_setting(&key, &value)
}

#[tauri::command]
async fn get_secret(key: String) -> Option<String> {
    env::get_secret(&key)
}

#[tauri::command]
async fn has_secret(key: String) -> bool {
    env::get_setting(&key).map(|v| !v.is_empty()).unwrap_or(false)
}

#[tauri::command]
async fn set_secret(key: String, value: String) -> Result<(), String> {
    env::set_secret(&key, &value)
}

// ================================================================== Übersicht
#[derive(Serialize)]
struct Overview {
    kicads: Vec<env::KiCadInstall>,
    cfg_version: String,
    kicad_library_var: Option<String>,
    older_cfg: Option<String>,
    projects_root: String,
    has_mouser_key: bool,
    last_report: Option<files::Entry>,
    git_branch: Option<String>,
    git_web: Option<String>,
    price_state: HashMap<String, String>,
}

fn read_kv(path: &Path) -> HashMap<String, String> {
    let mut d = HashMap::new();
    if let Ok(t) = fs::read_to_string(path) {
        for line in t.trim_start_matches('\u{feff}').lines() {
            if let Some(i) = line.find('=') {
                if i > 0 {
                    d.insert(line[..i].trim().to_string(), line[i + 1..].trim().to_string());
                }
            }
        }
    }
    d
}

// Berichte und Protokolle: %APPDATA%\KiCadEngineeringDesktop\log (früher <Bibliothek>\.misc\app-tauri\log)
fn reports_dir(_lib: &str) -> PathBuf {
    env::app_data_dir().join("log")
}

#[tauri::command]
async fn overview(lib: String, projects_root: Option<String>) -> Overview {
    let kicads = env::find_kicad();
    let cfg = kicads.first().map(|k| env::config_version(&k.version)).unwrap_or_else(|| "10.0".into());
    let libp = PathBuf::from(&lib);
    let reports = files::list_dir(&s(&reports_dir(&lib))).unwrap_or_default();
    let last = reports
        .into_iter()
        .filter(|e| {
            let n = e.name.to_lowercase();
            // Teilberichte (Abfrage einzelner Bauteile oder Gruppen) zählen nicht als Preisprüfung der Bibliothek
            (n.starts_with("prices_") || n.starts_with("preise_")) && n.ends_with(".html") && !n.contains("_partial")
        })
        .max_by(|a, b| a.mtime.partial_cmp(&b.mtime).unwrap_or(std::cmp::Ordering::Equal));
    let remote = env::git_remote_url(&libp);
    Overview {
        kicad_library_var: env::read_kicad_library_var(&cfg),
        older_cfg: env::older_kicad_config(&cfg),
        cfg_version: cfg,
        kicads,
        projects_root: projects_root
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| s(&env::find_projects_root(Some(&libp)))),
        has_mouser_key: env::get_setting("MouserApiKey").map(|v| !v.is_empty()).unwrap_or(false),
        last_report: last,
        git_branch: env::git_branch(&libp),
        git_web: remote.as_deref().and_then(env::git_web_url),
        price_state: read_kv(&reports_dir(&lib).join("last_query.txt")),
    }
}

#[tauri::command]
async fn scan_library(app: AppHandle, lib: String, now: String) -> library::ScanResult {
    let lib = Path::new(&lib);
    let mut errors = Vec::new();
    // nicht, während ein Werkzeug die Symboldateien schreibt
    if !runner::is_running(&app) {
        let dir = env::app_data_dir().join("backup").join("status");
        errors = libedit::repair(lib, &dir);
        errors.extend(lifecycle::migrate(lib, &dir));
        let (e, missing) = arrange::run(lib, &env::app_data_dir().join("backup").join("fields"));
        errors.extend(e);
        arrange::download_later(missing);
        if !libsync::importing() {
            errors.extend(dates::run(lib, &now, &env::app_data_dir().join("backup").join("dates")));
        }
    }
    let mut r = library::scan(lib);
    lifecycle::overlay(&mut r.parts);
    r.errors.extend(errors);
    r
}

#[tauri::command]
async fn price_state(lib: String) -> HashMap<String, String> {
    read_kv(&reports_dir(&lib).join("last_query.txt"))
}

#[tauri::command]
async fn reports(lib: String) -> Vec<files::Entry> {
    let mut v: Vec<files::Entry> = files::list_dir(&s(&reports_dir(&lib)))
        .unwrap_or_default()
        .into_iter()
        .filter(|e| !e.dir)
        .collect();
    v.sort_by(|a, b| b.mtime.partial_cmp(&a.mtime).unwrap_or(std::cmp::Ordering::Equal));
    v
}

#[tauri::command]
async fn read_text(path: String) -> Result<String, String> {
    fs::read_to_string(&path)
        .map(|t| t.trim_start_matches('\u{feff}').to_string())
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn write_text(path: String, text: String) -> Result<(), String> {
    let mut s = String::from("\u{feff}");
    s.push_str(&text.replace("\r\n", "\n").replace('\n', "\r\n"));
    fs::write(&path, s).map_err(|e| e.to_string())
}

// Datei neu schreiben, Änderungszeit aber behalten (Preisberichte nach geändertem Grenzwert neu einfärben:
// Datum und Reihenfolge der Berichte bleiben dadurch unverändert)
#[tauri::command]
async fn rewrite_text_keep_time(path: String, text: String) -> Result<(), String> {
    let t = fs::metadata(&path).and_then(|m| m.modified()).map_err(|e| e.to_string())?;
    let mut s = String::from("\u{feff}");
    s.push_str(&text.replace("\r\n", "\n").replace('\n', "\r\n"));
    fs::write(&path, s).map_err(|e| e.to_string())?;
    fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .and_then(|f| f.set_modified(t))
        .map_err(|e| e.to_string())
}

// ================================================================== Dateien
#[tauri::command]
async fn list_dir(path: String) -> Result<Vec<files::Entry>, String> {
    files::list_dir(&path)
}

#[tauri::command]
async fn list_subdirs(path: String) -> Vec<files::DirNode> {
    files::list_subdirs(&path)
}

#[tauri::command]
async fn dir_signature(path: String) -> String {
    files::dir_signature(&path)
}

#[derive(Serialize)]
struct PathInfo {
    exists: bool,
    dir: bool,
    project: bool,
}

#[tauri::command]
async fn path_info(path: String) -> PathInfo {
    let p = Path::new(&path);
    PathInfo { exists: p.exists(), dir: p.is_dir(), project: p.is_dir() && files::is_project_dir(p) }
}

#[tauri::command]
async fn find_files(dir: String, ext: String) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if let Ok(rd) = fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file() && p.extension().map(|x| x.to_string_lossy().eq_ignore_ascii_case(ext.trim_start_matches('.'))).unwrap_or(false) {
                v.push(s(&p));
            }
        }
    }
    v.sort();
    v
}

#[tauri::command]
async fn create_dir(parent: String) -> Result<String, String> {
    files::create_dir(&parent)
}

#[tauri::command]
async fn rename_path(path: String, name: String) -> Result<String, String> {
    files::rename_path(&path, &name)
}

#[tauri::command]
async fn delete_paths(paths: Vec<String>) -> Vec<String> {
    files::delete_paths(&paths)
}

#[derive(Serialize)]
struct DupResult {
    made: Vec<String>,
    errors: Vec<String>,
}

#[tauri::command]
async fn duplicate_paths(paths: Vec<String>) -> DupResult {
    let (made, errors) = files::duplicate_paths(&paths);
    DupResult { made, errors }
}

#[tauri::command]
async fn zip_paths(paths: Vec<String>, out_dir: String, base_name: String) -> Result<files::ZipResult, String> {
    let _ = fs::create_dir_all(&out_dir);
    let dest = files::unique_path(Path::new(&out_dir), &base_name, ".zip");
    files::zip_paths(&paths, &s(&dest), None)
}

// ================================================================== Erweiterungen
#[tauri::command]
async fn library_files(lib: String) -> extra::LibFiles {
    extra::library_files(Path::new(&lib))
}

#[tauri::command]
async fn render_symbol(lib: String, library: String, symbol: String) -> Result<String, String> {
    extra::render_symbol(Path::new(&lib), &library, &symbol)
}

#[tauri::command]
async fn render_footprint(lib: String, fp: String) -> Result<String, String> {
    extra::render_footprint(Path::new(&lib), &fp)
}

#[tauri::command]
async fn render_board(pcb: String, side: String) -> Result<String, String> {
    extra::render_board(&pcb, &side)
}

#[tauri::command]
async fn find_projects(root: String) -> Vec<extra::ProjectInfo> {
    extra::find_projects(Path::new(&root))
}

#[tauri::command]
async fn symbol_usage(root: String) -> HashMap<String, Vec<extra::Use>> {
    extra::symbol_usage(Path::new(&root))
}

#[tauri::command]
async fn read_revision(pro: String) -> String {
    extra::read_revision(&pro)
}

#[tauri::command]
async fn bump_revision(pro: String, date: String) -> Result<extra::RevResult, String> {
    extra::bump_revision(&pro, &date)
}

// Sicherung eines Projektordners als ZIP unter <Projekt>\revisionen (ohne Sicherungen und Fertigungsdaten)
#[tauri::command]
async fn snapshot_project(dir: String, name: String) -> Result<files::ZipResult, String> {
    let out = Path::new(&dir).join("revisionen");
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let dest = files::unique_path(&out, &name, ".zip");
    files::zip_paths(&[dir.clone()], &s(&dest), Some(r"\\(revisionen|fertigung|[^\\]*-backups)\\"))
}

#[tauri::command]
async fn git_changes(lib: String) -> Result<Vec<extra::Change>, String> {
    extra::git_changes(Path::new(&lib))
}

#[tauri::command]
async fn git_symbol_diff(lib: String, path: String) -> Result<extra::SymDiff, String> {
    extra::git_symbol_diff(Path::new(&lib), &path)
}

// neuestes Release auf GitHub (JSON: tag, url, asset, name)
#[tauri::command]
async fn latest_release(repo: Option<String>) -> Result<String, String> {
    extra::latest_release(repo.as_deref().unwrap_or(""))
}

// Update starten: das Fenster des Setups lädt das Setup des Releases und installiert es
#[tauri::command]
async fn install_release(url: String, name: String, version: Option<String>, repo: Option<String>, lang: Option<String>) -> Result<(), String> {
    extra::install_release(&url, &name, version.as_deref().unwrap_or(""), repo.as_deref().unwrap_or(""), lang.as_deref().unwrap_or("en"))
}

#[tauri::command]
async fn git_remote_version(lib: String) -> Result<extra::RemoteInfo, String> {
    extra::git_remote_version(Path::new(&lib))
}

#[tauri::command]
async fn mouser_lookup(number: String) -> Result<String, String> {
    libedit::mouser_lookup(&number)
}

#[tauri::command]
async fn lcsc_lookup(code: String) -> Result<String, String> {
    extra::lcsc_lookup(&code)
}

// ================================================================== Bauteil mit KI anlegen
// now = Datum und Uhrzeit (TT.MM.JJJJ HH:MM) aus der Oberfläche. Der API-Schlüssel geht nur in eine Richtung:
// Die Oberfläche kann ihn setzen und erfährt, ob einer da ist, bekommt ihn aber nie zurück.
#[tauri::command]
async fn ai_status(now: String) -> ai::Status {
    ai::status(&now)
}

#[tauri::command]
async fn ai_set_key(provider: String, key: String) -> Result<(), String> {
    ai::set_key(&provider, &key)
}

// eigener Thread: Die Aufrufe warten auf das Netz und bringen ihre eigene Laufzeitumgebung mit
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

// ================================================================== Library über GitHub (libsync.rs)
#[tauri::command]
async fn github_account() -> Result<libsync::Account, String> {
    blocking(libsync::account).await
}

// token leer: Anmeldung im Browser
#[tauri::command]
async fn github_login(token: String) -> Result<String, String> {
    blocking(move || libsync::login(&token)).await?
}

#[tauri::command]
fn github_logout() {
    libsync::logout()
}

#[tauri::command]
async fn github_repos() -> Result<Vec<libsync::RepoRow>, String> {
    blocking(libsync::repos).await?
}

#[tauri::command]
async fn github_create_repo(name: String, description: String, private: bool) -> Result<String, String> {
    blocking(move || libsync::create_repo(&name, &description, private)).await?
}

// Vorschlag für die Beschreibung eines neuen Repositories
#[tauri::command]
async fn library_describe(lib: String, lang: String) -> Result<String, String> {
    blocking(move || libsync::describe(Path::new(&lib), lang == "en")).await?
}

#[tauri::command]
async fn library_import(app: AppHandle, lib: String, url: String, merge: bool) -> Result<libsync::Imported, String> {
    if runner::is_running(&app) {
        return Err("Im Reiter Werkzeuge läuft gerade eine Aufgabe. Bitte warten, bis sie fertig ist.".into());
    }
    blocking(move || libsync::import(Path::new(&lib), &url, merge, &|p| { let _ = app.emit("library-sync", p); })).await?
}

#[tauri::command]
async fn library_upload_plan(app: AppHandle, lib: String, repo: String) -> Result<libsync::Plan, String> {
    blocking(move || libsync::plan(Path::new(&lib), &repo, &|p| { let _ = app.emit("library-sync", p); })).await?
}

// Unterschiede je Bauteil zwischen diesem PC und dem Repository
#[tauri::command]
async fn library_diff(app: AppHandle, lib: String, repo: String) -> Result<libdiff::Diff, String> {
    blocking(move || libdiff::diff(Path::new(&lib), &repo, &|p| { let _ = app.emit("library-sync", p); })).await?
}

#[tauri::command]
async fn library_upload(app: AppHandle, lib: String, repo: String, id: String, message: String) -> Result<libsync::Uploaded, String> {
    blocking(move || libsync::upload(Path::new(&lib), &repo, &id, &message, &|p| { let _ = app.emit("library-sync", p); })).await?
}

#[tauri::command]
fn library_sync_cancel() {
    libsync::cancel()
}

fn ai_failed(message: String) -> ai::AiError {
    ai::AiError { code: "api".into(), detail: message, ..Default::default() }
}

#[tauri::command]
async fn ai_test(app: AppHandle, now: String) -> Result<u64, ai::AiError> {
    let run = move || {
        ai::test(&now, None, &|event, data| {
            let _ = app.emit(event, data);
        })
    };
    blocking(run).await.map_err(ai_failed)?
}

#[tauri::command]
fn ai_test_cancel() {
    ai::cancel_test()
}

#[tauri::command]
async fn ai_start(app: AppHandle, req: ai::Request) -> Result<ai::Outcome, ai::AiError> {
    let run = move || {
        ai::run(req, None, &|event, data| {
            let _ = app.emit(event, data);
        })
    };
    blocking(run).await.map_err(ai_failed)?
}

// hinterlegte API-Schlüssel, ohne die Schlüssel selbst
#[tauri::command]
async fn ai_keys() -> Result<Vec<ai::KeyInfo>, String> {
    blocking(ai::keys).await
}

// eigene Dateien für die KI: Angaben zu jeder Datei und ob sie sich verwenden lässt
#[tauri::command]
async fn ai_files(paths: Vec<String>) -> Result<Vec<aiown::Info>, String> {
    blocking(move || paths.iter().map(|p| aiown::inspect(Path::new(p))).collect()).await
}

// Eingabe des Nutzers -> mögliche Bauteile, auszuwählen vor ai_start
#[tauri::command]
async fn ai_identify(app: AppHandle, req: aiident::Query) -> Result<aiident::Found, ai::AiError> {
    let run = move || {
        ai::identify(req, None, &|event, data| {
            let _ = app.emit(event, data);
        })
    };
    blocking(run).await.map_err(ai_failed)?
}

// Datenblatt zu einem Bauteil ohne LCSC: Webadresse oder Datei des Nutzers. Rückgabe: Anzahl der Seiten
#[tauri::command]
async fn ai_web_sheet(url: String, file: String) -> Result<usize, String> {
    blocking(move || aiweb::check_sheet(&url, &file)).await?
}

// vorhandenes Bauteil mit den Daten im Netz vergleichen
#[tauri::command]
async fn ai_check(app: AppHandle, req: aicheck::Query) -> Result<aicheck::Report, ai::AiError> {
    let run = move || {
        ai::check(req, None, &|event, data| {
            let _ = app.emit(event, data);
        })
    };
    blocking(run).await.map_err(ai_failed)?
}

// Entwürfe aufheben, auflisten, wieder öffnen und löschen (nur in den Daten des Programms)
#[tauri::command]
async fn ai_store_draft(id: u64, now: String) -> Result<(), String> {
    ai::store_draft(id, &now)
}

#[tauri::command]
async fn ai_drafts() -> Vec<aidraft::Info> {
    aidraft::list()
}

#[tauri::command]
async fn ai_open_draft(id: String, lib: String) -> Result<ai::Outcome, ai::AiError> {
    blocking(move || aidraft::open(&id, &lib)).await.map_err(ai_failed)?
}

#[tauri::command]
async fn ai_delete_draft(id: String) -> Result<(), String> {
    aidraft::delete(&id)
}

// Entwurf in der Vorschau nach einem Wunsch ändern
#[tauri::command]
async fn ai_change(app: AppHandle, id: u64, wish: String, now: String) -> Result<ai::Outcome, ai::AiError> {
    let run = move || {
        ai::change(id, &wish, &now, None, &|event, data| {
            let _ = app.emit(event, data);
        })
    };
    blocking(run).await.map_err(ai_failed)?
}

#[tauri::command]
async fn ai_select(id: u64, version: usize) -> Result<ai::Outcome, ai::AiError> {
    ai::select(id, version)
}

// vorhandenes Bauteil zum Ändern mit der KI öffnen
#[tauri::command]
async fn ai_open(lib: String, library: String, symbol: String, lang: String) -> Result<ai::Outcome, ai::AiError> {
    blocking(move || ai::open(&lib, &library, &symbol, lang == "en")).await.map_err(ai_failed)?
}

// ================================================================== PCB-Design (design.rs)
#[tauri::command]
async fn design_open(lib: String, pro: String, now: String) -> Result<design::View, String> {
    blocking(move || design::open(&lib, &pro, &now)).await?
}

#[tauri::command]
fn design_houses() -> Vec<design::House> {
    design::houses()
}

#[tauri::command]
async fn design_basis(lib: String, pro: String) -> Result<design::Basis, String> {
    blocking(move || design::basis(&lib, &pro)).await?
}

#[tauri::command]
async fn design_widths(pro: String) -> Result<Vec<board::Width>, String> {
    blocking(move || design::widths(&pro)).await?
}

#[tauri::command]
async fn design_picture(lib: String, pro: String, what: String) -> Result<design::Picture, String> {
    blocking(move || design::picture(&lib, &pro, &what)).await?
}

// kind: propose | proposal (offenen Vorschlag ändern) | change | place | place_change
#[tauri::command]
async fn design_ai(app: AppHandle, kind: String, order: design::Order) -> Result<design::View, ai::AiError> {
    let run = move || {
        let emit = |event: &str, data| {
            let _ = app.emit(event, data);
        };
        match kind.as_str() {
            "change" => design::change(order, None, &emit),
            "place" | "place_change" => design::place(order, kind == "place_change", None, &emit),
            _ => design::propose(order, kind == "proposal", None, &emit),
        }
    };
    blocking(run).await.map_err(ai_failed)?
}

#[tauri::command]
async fn design_draw(app: AppHandle, lib: String, pro: String, now: String) -> Result<design::View, ai::AiError> {
    let run = move || {
        design::draw(&lib, &pro, &now, &|event, data| {
            let _ = app.emit(event, data);
        })
    };
    blocking(run).await.map_err(ai_failed)?
}

#[tauri::command]
async fn design_layout(app: AppHandle, lib: String, pro: String, now: String, step: design::Move) -> Result<design::View, ai::AiError> {
    let run = move || {
        design::layout(&lib, &pro, &now, step, &|event, data| {
            let _ = app.emit(event, data);
        })
    };
    blocking(run).await.map_err(ai_failed)?
}

// op: add | rename | remove
#[tauri::command]
async fn design_page(lib: String, pro: String, now: String, op: String, id: String, name: String) -> Result<design::View, String> {
    blocking(move || design::page(&lib, &pro, &now, &op, &id, &name)).await?
}

#[tauri::command]
async fn design_goto(lib: String, pro: String, pcb: bool, n: usize) -> Result<design::View, String> {
    blocking(move || design::goto(&lib, &pro, pcb, n)).await?
}

#[tauri::command]
async fn design_discard(lib: String, pro: String, what: String) -> Result<design::View, String> {
    blocking(move || design::discard(&lib, &pro, &what)).await?
}

#[tauri::command]
async fn design_adopt(lib: String, pro: String, pcb: bool, now: String) -> Result<design::Adopted, String> {
    blocking(move || design::adopt(&lib, &pro, pcb, &now)).await?
}

// gespeicherte Änderung zurücknehmen oder wiederholen
#[tauri::command]
async fn swap_part(lib: String, swap: aipart::Swap) -> Result<(), String> {
    aipart::swap(std::path::Path::new(&lib), &swap)
}

#[tauri::command]
fn ai_answer(id: u64, text: String) {
    ai::answer(id, &text)
}

#[tauri::command]
fn ai_cancel() {
    ai::cancel()
}

#[tauri::command]
async fn ai_commit(id: u64) -> Result<aipart::Saved, String> {
    ai::commit(id)
}

#[tauri::command]
async fn ai_discard() {
    ai::discard()
}

// kind: symbol | footprint
#[tauri::command]
async fn open_kicad_editor(kind: String, library: String, name: String) -> Result<String, String> {
    blocking(move || kicadedit::open(&kind, &library, &name)).await?
}

#[tauri::command]
async fn datasheet_folder(lib: String, library: String, symbol: String) -> Result<arrange::SheetFolder, String> {
    blocking(move || arrange::open_folder(Path::new(&lib), &library, &symbol)).await?
}

#[tauri::command]
async fn create_symbol(lib: String, library: String, template: String, name: String, props: Vec<(String, String)>) -> Result<(), String> {
    extra::create_symbol(Path::new(&lib), &library, &template, &name, &props)
}

#[tauri::command]
async fn set_symbol_props(lib: String, items: Vec<(String, String)>, props: Vec<(String, String)>, remove: Option<Vec<String>>) -> Result<usize, String> {
    extra::set_symbol_props(Path::new(&lib), &items, &props, &remove.unwrap_or_default())
}

#[tauri::command]
async fn delete_symbols(lib: String, items: Vec<(String, String)>) -> Result<Vec<libedit::Removed>, String> {
    libedit::delete_symbols(Path::new(&lib), &items)
}

#[tauri::command]
async fn restore_symbol(lib: String, library: String, block: String) -> Result<String, String> {
    libedit::restore_symbol(Path::new(&lib), &library, &block)
}

#[tauri::command]
async fn rename_symbol(lib: String, library: String, old: String, new: String) -> Result<(), String> {
    libedit::rename_symbol(Path::new(&lib), &library, &old, &new)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn copy_symbol(
    lib: String,
    from_library: String,
    symbol: String,
    to_library: String,
    new_name: String,
    props: Option<Vec<(String, String)>>,
    remove: Option<Vec<String>>,
    mv: Option<bool>,
) -> Result<(), String> {
    libedit::copy_symbol(
        Path::new(&lib),
        &from_library,
        &symbol,
        &to_library,
        &new_name,
        &props.unwrap_or_default(),
        &remove.unwrap_or_default(),
        mv.unwrap_or(false),
    )
}

#[tauri::command]
async fn create_library(lib: String, name: String) -> Result<String, String> {
    libedit::create_library(Path::new(&lib), &name)
}

#[tauri::command]
async fn query_part_status(lcsc: String, mpn: String, manufacturer: Option<String>, mouser: Option<String>) -> Result<String, String> {
    libedit::query_part_status(&lcsc, &mpn, &manufacturer.unwrap_or_default(), &mouser.unwrap_or_default())
}

#[tauri::command]
fn cancel_part_status() {
    libedit::cancel_part_status()
}

#[tauri::command]
async fn schedule_prices(state: State<'_, AppState>, enable: bool, day: String, time: String, lib: String, daily: Option<bool>) -> Result<(), String> {
    let dir = state.scripts.lock().unwrap().clone().map(|(d, _)| d);
    let script = dir.unwrap_or_else(|| env::exe_dir().join("scripts")).join("Preise_automatisch.ps1");
    extra::schedule_prices(enable, daily.unwrap_or(false), &day, &time, &s(&script), &lib)
}

#[tauri::command]
async fn schedule_exists() -> bool {
    extra::schedule_exists()
}

#[tauri::command]
async fn list_versions(state: State<'_, AppState>) -> Result<Vec<extra::VersionFile>, String> {
    let lib = state.lib.lock().unwrap().clone();
    Ok(extra::list_versions(lib.as_deref()))
}

#[tauri::command]
fn start_build(app: AppHandle, state: State<AppState>, restart: Option<bool>) -> Result<(), String> {
    let restart = restart.unwrap_or(false);
    let lib = state.lib.lock().unwrap().clone();
    extra::start_build(lib.as_deref(), restart)?;
    if restart {
        // Programm beenden, damit build.cmd die .exe ersetzen kann
        save_main_window(&app);
        state.force_close.store(true, Ordering::SeqCst);
        runner::stop(&app);
        let a = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(400));
            a.exit(0);
        });
    }
    Ok(())
}

#[tauri::command]
async fn create_layout(sch: String, opts: Option<extra::LayoutOpts>) -> Result<String, String> {
    extra::create_layout(&sch, &opts.unwrap_or_default())
}

#[tauri::command]
async fn legacy_app(lib: String, apply: bool) -> Result<extra::LegacyInfo, String> {
    extra::legacy_app(Path::new(&lib), apply)
}

#[tauri::command]
async fn revision_info(path: String) -> Option<extra::RevFolders> {
    extra::revision_info(&path)
}

#[tauri::command]
async fn new_revision_folder(path: String, date: String) -> Result<extra::NewRev, String> {
    extra::new_revision_folder(&path, &date)
}

#[tauri::command]
async fn ensure_docs_dirs(root: String) -> Vec<String> {
    extra::ensure_docs_dirs(&root)
}

#[tauri::command]
async fn restructure_project(dir: String, apply: bool, date: String) -> Result<extra::Restructure, String> {
    extra::restructure_project(&dir, apply, &date)
}

#[tauri::command]
async fn old_style_projects(root: String) -> Vec<String> {
    extra::old_style_projects(Path::new(&root))
}

#[tauri::command]
async fn ensure_frame(lib: String) -> Result<bool, String> {
    files::ensure_frame(Path::new(&lib))
}

#[tauri::command]
async fn new_project(parent: String, name: String, lib: Option<String>, today: String) -> Result<String, String> {
    let tpl = lib.map(|l| s(&Path::new(&l).join("templates").join("Standard")));
    files::new_project(&parent, &name, tpl.as_deref(), &today)
}

#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    files::open_path(&path)
}

#[tauri::command]
async fn hardware_info() -> hardware::Hardware {
    hardware::read()
}

// Preisbericht im Browser nach vorne holen; false: dort nicht mehr offen
#[tauri::command]
async fn show_report(path: String) -> bool {
    tauri::async_runtime::spawn_blocking(move || report::show(&path)).await.unwrap_or(false)
}

#[tauri::command]
fn show_in_explorer(path: String) -> Result<(), String> {
    files::show_in_explorer(&path)
}

#[tauri::command]
fn run_kicad(tool: String, files: Vec<String>) -> Result<(), String> {
    files::run_kicad(&tool, &files)
}

#[tauri::command]
fn start_program(path: String) -> Result<(), String> {
    files::start_program(&path)
}

#[tauri::command]
async fn running_kicad() -> Vec<String> {
    env::running_kicad()
}

#[tauri::command]
async fn libraries_not_in_kicad(lib: String, version: String) -> Vec<String> {
    env::libraries_not_in_kicad(Path::new(&lib), &version)
}

// ================================================================== Auswahldialoge
#[tauri::command]
async fn pick_folder(window: WebviewWindow, title: String, start: Option<String>) -> Option<String> {
    // an das Hauptfenster gebunden: modal, das Hauptfenster ist gesperrt, solange es offen ist
    let mut d = rfd::FileDialog::new().set_title(&title).set_parent(&window);
    if let Some(st) = start.filter(|x| Path::new(x).is_dir()) {
        d = d.set_directory(st);
    }
    d.pick_folder().map(|p| s(&p))
}

#[tauri::command]
async fn pick_file(window: WebviewWindow, title: String, filter: String, exts: Vec<String>, start: Option<String>) -> Option<String> {
    let mut d = rfd::FileDialog::new().set_title(&title).set_parent(&window).add_filter(&filter, exts.as_slice());
    if let Some(st) = start.filter(|x| Path::new(x).is_dir()) {
        d = d.set_directory(st);
    }
    d.pick_file().map(|p| s(&p))
}

#[tauri::command]
async fn pick_files(window: WebviewWindow, title: String, filter: String, exts: Vec<String>) -> Vec<String> {
    let d = rfd::FileDialog::new().set_title(&title).set_parent(&window).add_filter(&filter, exts.as_slice());
    d.pick_files().unwrap_or_default().iter().map(|p| s(p)).collect()
}

#[tauri::command]
async fn pick_save(window: WebviewWindow, title: String, name: String, filter: String, exts: Vec<String>) -> Option<String> {
    rfd::FileDialog::new()
        .set_title(&title)
        .set_parent(&window)
        .set_file_name(&name)
        .add_filter(&filter, exts.as_slice())
        .save_file()
        .map(|p| s(&p))
}

// ================================================================== Werkzeuge
#[tauri::command]
fn run_tool(
    app: AppHandle,
    state: State<AppState>,
    script: String,
    args: Vec<Vec<String>>,
    envs: HashMap<String, String>,
) -> Result<(), String> {
    if libsync::importing() {
        return Err("Es läuft gerade ein Abgleich mit GitHub. Bitte warten, bis er fertig ist.".into());
    }
    let lib = state.lib.lock().unwrap().clone();
    let scripts = state.scripts.lock().unwrap().clone();
    let (dir, _) = match scripts {
        Some(v) => v,
        None => load_scripts(&state, lib.as_deref())?,
    };
    let wd = lib.map(|p| s(&p)).unwrap_or_default();
    runner::start(app, &dir, &script, &args, &envs, &wd)
}

#[tauri::command]
fn stop_tool(app: AppHandle) {
    runner::stop(&app)
}

#[tauri::command]
fn tool_running(app: AppHandle) -> bool {
    runner::is_running(&app)
}

// Fenster wirklich schließen (nach Rückfrage in der Oberfläche)
#[tauri::command]
fn quit_app(app: AppHandle, state: State<AppState>) {
    save_main_window(&app); // app.exit löst kein CloseRequested aus, auch nicht vor einem Update
    state.force_close.store(true, Ordering::SeqCst);
    runner::stop(&app);
    exit_watchdog(4000);
    app.exit(0);
}

// ================================================================== Fenstergröße merken
// Einstellung TauriWindow: x, y, Breite, Höhe (Außenmaß des nicht maximierten Fensters in Pixeln), maximiert (1/0)
fn save_main_window(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    let mut max = w.is_maximized().unwrap_or(false);
    let rect = if max || w.is_minimized().unwrap_or(false) {
        normal_rect(&w).map(|(r, restore_max)| {
            max |= restore_max;
            r
        })
    } else {
        match (w.outer_position(), w.outer_size()) {
            (Ok(p), Ok(s)) => Some([p.x, p.y, s.width as i32, s.height as i32]),
            _ => None,
        }
    };
    if let Some([x, y, b, h]) = rect {
        env::set_setting("TauriWindow", &format!("{},{},{},{},{}", x, y, b, h, if max { 1 } else { 0 }));
    }
}

// Lage und Größe, die ein maximiertes oder minimiertes Fenster beim Wiederherstellen bekommt, und ob es dann maximiert ist
fn normal_rect(w: &WebviewWindow) -> Option<([i32; 4], bool)> {
    #[repr(C)]
    #[derive(Default)]
    struct Placement {
        length: u32,
        flags: u32,
        show: u32,
        min: [i32; 2],
        max: [i32; 2],
        normal: [i32; 4], // links, oben, rechts, unten
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetWindowPlacement(h: *mut std::ffi::c_void, p: *mut Placement) -> i32;
    }
    let mut p = Placement { length: std::mem::size_of::<Placement>() as u32, ..Default::default() };
    let h = w.hwnd().ok()?;
    if unsafe { GetWindowPlacement(h.0 as *mut std::ffi::c_void, &mut p) } == 0 {
        return None;
    }
    // Die Werte zählen ab dem Arbeitsbereich (ohne Taskleiste), nicht ab der Bildschirmecke
    let (dx, dy) = w.current_monitor().ok().flatten().map(|m| (m.work_area().position.x - m.position().x, m.work_area().position.y - m.position().y)).unwrap_or((0, 0));
    let [l, t, r, b] = p.normal;
    (r > l && b > t).then_some(([l + dx, t + dy, r - l, b - t], p.flags & 2 != 0)) // WPF_RESTORETOMAXIMIZED
}

fn restore_window(w: &tauri::WebviewWindow) {
    if let Some(v) = env::get_setting("TauriWindow") {
        let p: Vec<i64> = v.split(',').filter_map(|x| x.trim().parse::<i64>().ok()).collect();
        if p.len() >= 4 && p[2] >= 800 && p[3] >= 500 {
            // nur übernehmen, wenn die Fenstermitte auf einem vorhandenen Bildschirm liegt
            let cx = p[0] + p[2] / 2;
            let cy = p[1] + p[3] / 2;
            let on_screen = w
                .available_monitors()
                .map(|ms| {
                    ms.iter().any(|m| {
                        let mp = m.position();
                        let ms = m.size();
                        cx >= mp.x as i64 && cy >= mp.y as i64 && cx < mp.x as i64 + ms.width as i64 && cy < mp.y as i64 + ms.height as i64
                    })
                })
                .unwrap_or(false);
            if on_screen {
                let at = PhysicalPosition::new(p[0] as i32, p[1] as i32);
                // zuerst auf den richtigen Bildschirm: Bei anderer Skalierung ändert Windows dabei die Größe
                let _ = w.set_position(at);
                // gespeichert ist das Außenmaß, set_size erwartet das Innenmaß (sonst wächst das Fenster bei jedem Start um den Rahmen)
                let frame = match (w.outer_size(), w.inner_size()) {
                    (Ok(o), Ok(i)) => (o.width.saturating_sub(i.width), o.height.saturating_sub(i.height)),
                    _ => (0, 0),
                };
                let _ = w.set_size(PhysicalSize::new((p[2] as u32).saturating_sub(frame.0), (p[3] as u32).saturating_sub(frame.1)));
                let _ = w.set_position(at);
            }
            if p.len() >= 5 && p[4] == 1 {
                let _ = w.maximize();
            }
        }
    }
    let _ = w.show();
    let _ = w.set_focus();
}

// Temporäre Dateien (Skripte, kicad-cli-Ausgaben, BOM-Zwischendateien) im Programmordner:
// TMP/TEMP gelten für dieses Programm und alle gestarteten Skripte und Programme.
// Beim Start werden Reste älter als einen Tag entfernt.
fn use_program_temp() {
    let t = env::work_dir().join("temp");
    if fs::create_dir_all(&t).is_err() {
        return;
    }
    let old = std::time::Duration::from_secs(24 * 3600);
    for e in fs::read_dir(&t).into_iter().flatten().flatten() {
        let stale = e.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).map(|a| a > old).unwrap_or(false);
        if stale {
            let p = e.path();
            let _ = if p.is_dir() { fs::remove_dir_all(&p) } else { fs::remove_file(&p) };
        }
    }
    std::env::set_var("TMP", &t);
    std::env::set_var("TEMP", &t);
    // Installationsordner für build.cmd und Build.ps1 („Neu bauen“)
    std::env::set_var("KED_INSTALL_DIR", env::install_dir());
}

// ------------------------------------------------------------------ nur eine Instanz
// Benannter Mutex je Windows-Sitzung. Läuft das Programm schon, wird dessen Fenster nach vorn geholt und diese
// Instanz beendet. Hat die laufende Instanz kein sichtbares Fenster mehr (beim Beenden hängen geblieben), wird
// kurz gewartet und sie dann beendet, damit das Programm trotzdem startet. Mit --restart (Neustart nach einem
// Update) wird bis zu 20 s gewartet, bis die alte Instanz beendet ist.
mod single {
    use std::ffi::c_void;
    use std::os::windows::process::CommandExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attr: *const c_void, owner: i32, name: *const u16) -> *mut c_void;
        fn GetLastError() -> u32;
        fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
        fn GetCurrentProcessId() -> u32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(cb: extern "system" fn(*mut c_void, isize) -> i32, lp: isize) -> i32;
        fn GetWindowThreadProcessId(h: *mut c_void, pid: *mut u32) -> u32;
        fn IsWindowVisible(h: *mut c_void) -> i32;
        fn GetWindowTextLengthW(h: *mut c_void) -> i32;
        fn ShowWindow(h: *mut c_void, cmd: i32) -> i32;
        fn SetForegroundWindow(h: *mut c_void) -> i32;
        fn IsIconic(h: *mut c_void) -> i32;
    }
    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
    const NO_WINDOW: u32 = 0x0800_0000;

    // Prozess-IDs der anderen Instanzen (gleicher Dateiname wie diese .exe)
    fn other_pids() -> Vec<u32> {
        let me = unsafe { GetCurrentProcessId() };
        let name = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .unwrap_or_else(|| "KiCadEngineeringDesktop.exe".into());
        let out = std::process::Command::new("tasklist.exe")
            .args(["/FI", &format!("IMAGENAME eq {}", name), "/FO", "CSV", "/NH"])
            .creation_flags(NO_WINDOW)
            .output();
        let Ok(o) = out else { return vec![] };
        String::from_utf8_lossy(&o.stdout)
            .lines()
            .filter_map(|l| l.split("\",\"").nth(1).and_then(|x| x.trim_matches('"').parse::<u32>().ok()))
            .filter(|p| *p != me)
            .collect()
    }

    struct Find {
        pids: Vec<u32>,
        hwnd: *mut c_void,
    }
    extern "system" fn enum_cb(h: *mut c_void, lp: isize) -> i32 {
        let f = unsafe { &mut *(lp as *mut Find) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(h, &mut pid) };
        if f.pids.contains(&pid) && unsafe { IsWindowVisible(h) } != 0 && unsafe { GetWindowTextLengthW(h) } > 0 {
            f.hwnd = h;
            return 0;
        }
        1
    }
    // sichtbares Hauptfenster einer anderen Instanz
    fn visible_window(pids: &[u32]) -> Option<*mut c_void> {
        if pids.is_empty() {
            return None;
        }
        let mut f = Find { pids: pids.to_vec(), hwnd: std::ptr::null_mut() };
        unsafe { EnumWindows(enum_cb, &mut f as *mut Find as isize) };
        if f.hwnd.is_null() {
            None
        } else {
            Some(f.hwnd)
        }
    }
    fn focus(h: *mut c_void) {
        unsafe {
            if IsIconic(h) != 0 {
                ShowWindow(h, 9); // SW_RESTORE
            }
            SetForegroundWindow(h);
        }
    }
    fn kill(pids: &[u32]) {
        for p in pids {
            let _ = std::process::Command::new("taskkill.exe")
                .args(["/F", "/T", "/PID", &p.to_string()])
                .creation_flags(NO_WINDOW)
                .output();
        }
    }

    // true: diese Instanz darf laufen (Mutex gehört ihr bis zum Prozessende)
    pub fn acquire(restart: bool) -> bool {
        let name = w(r"Local\KiCadEngineeringDesktop");
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
            if h.is_null() || GetLastError() != 183 {
                return true; // keine andere Instanz (oder im Zweifel starten)
            }
            // WAIT_OBJECT_0 (0) oder WAIT_ABANDONED (0x80): alte Instanz beendet, Mutex gehört jetzt dieser
            let got = |ms: u32| matches!(WaitForSingleObject(h, ms), 0 | 0x80);
            if restart && got(20_000) {
                return true;
            }
            // bis zu 5 s: sichtbares Fenster der anderen Instanz nach vorn holen (sie startet evtl. gerade noch)
            // oder warten, bis sie sich beendet hat
            for _ in 0..20 {
                if let Some(win) = visible_window(&other_pids()) {
                    if !restart {
                        focus(win);
                        return false;
                    }
                }
                if got(250) {
                    return true;
                }
            }
            // hängen gebliebene Instanz ohne Fenster: beenden und danach starten
            let pids = other_pids();
            if let Some(win) = visible_window(&pids) {
                focus(win);
                return false;
            }
            kill(&pids);
            got(5_000) || other_pids().is_empty()
        }
    }
}

// Neustart (nach einem Update): neue Instanz mit --restart starten, diese beenden
#[tauri::command]
fn restart_app(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let exe = env::installed_exe();
    let exe = if exe.is_file() { exe } else { std::env::current_exe().map_err(|e| e.to_string())? };
    std::process::Command::new(&exe).arg("--restart").spawn().map_err(|e| e.to_string())?;
    save_main_window(&app);
    state.force_close.store(true, Ordering::SeqCst);
    runner::stop(&app);
    app.exit(0);
    Ok(())
}

// Start nur mit passendem KiCad: fehlt es oder ist es zu alt, erklärt ein Fenster den Grund und schlägt die
// Downloadseite von KiCad vor. Das Programm startet dann nicht.
fn kicad_present() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(h: *mut std::ffi::c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }
    let c = kicad::check();
    if c.ok {
        return true;
    }
    let german = env::get_setting("Language").filter(|l| !l.is_empty()).map(|l| l == "de").unwrap_or_else(|| env::system_language() == "de");
    let reason = match (&c.found, german) {
        (None, true) => "KiCad ist auf diesem PC nicht installiert.".to_string(),
        (None, false) => "KiCad is not installed on this PC.".to_string(),
        (Some(v), true) => format!("Das installierte KiCad {} ist zu alt.", v),
        (Some(v), false) => format!("The installed KiCad {} is too old.", v),
    };
    let text = if german {
        format!("{}\n\nKiCad Engineering Desktop braucht KiCad {} oder neuer und kann ohne nicht starten.\n\nSoll die Downloadseite von KiCad geöffnet werden?", reason, c.min)
    } else {
        format!("{}\n\nKiCad Engineering Desktop needs KiCad {} or newer and cannot start without it.\n\nOpen the KiCad download page?", reason, c.min)
    };
    let w = |x: &str| x.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (t, cap) = (w(&text), w("KiCad Engineering Desktop"));
    // MB_YESNO, MB_ICONWARNING, MB_SETFOREGROUND; Antwort 6 = Ja
    if unsafe { MessageBoxW(std::ptr::null_mut(), t.as_ptr(), cap.as_ptr(), 0x4 | 0x30 | 0x0001_0000) } == 6 {
        let _ = files::open_path(kicad::DOWNLOAD_URL);
    }
    false
}

fn main() {
    let restart = std::env::args().any(|a| a == "--restart");
    if !single::acquire(restart) {
        return;
    }
    if !kicad_present() {
        return;
    }
    use_program_temp();
    tauri::Builder::default()
        .manage(AppState { lib: Mutex::new(None), scripts: Mutex::new(None), force_close: AtomicBool::new(false) })
        .manage(runner::Runner { pid: Mutex::new(None) })
        .setup(|app| {
            // vom Bau im laufenden Programm übrig gebliebene alte .exe entfernen
            let _ = fs::remove_file(env::exe_dir().join("KiCadEngineeringDesktop.alt.exe"));
            // Hauptfenster selbst erzeugen (in tauri.conf.json "create": false), damit der Datenordner von
            // WebView2 (Cache usw.) im Arbeitsordner liegt: <Programmordner>\webview
            if let Some(cfg) = app.config().app.windows.iter().find(|w| w.label == "main").cloned() {
                let dir = env::work_dir().join("webview");
                let w = tauri::WebviewWindowBuilder::from_config(app.handle(), &cfg)?.data_directory(dir).build()?;
                restore_window(&w);
                // Maustasten Zurück / Vor auf Windows-Ebene abfangen
                if let Ok(h) = w.hwnd() {
                    sidebuttons::start(app.handle().clone(), h.0 as isize);
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Hauptfenster zu: Prozess sicher beenden, auch wenn beim Aufräumen etwas hängt (sonst bliebe die
            // .exe im Hintergrund und ein neuer Start täte nichts)
            if let WindowEvent::Destroyed = event {
                runner::stop(window.app_handle());
                exit_watchdog(4000);
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                save_main_window(window.app_handle());
                let app = window.app_handle();
                let force = app.state::<AppState>().force_close.load(Ordering::SeqCst);
                if !force && runner::is_running(app) {
                    // läuft noch ein Werkzeug: erst in der Oberfläche nachfragen
                    api.prevent_close();
                    let _ = window.emit("close-requested", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            design_open, design_houses, design_basis, design_widths, design_picture, design_ai, design_draw, design_layout, design_page, design_goto, design_discard, design_adopt,
            github_account,
            github_login,
            github_logout,
            github_create_repo, library_describe, github_repos,
            library_import,
            library_upload_plan,
            library_diff,
            library_upload,
            library_sync_cancel,
            system_language,
            init,
            readme,
            set_library_root,
            get_setting,
            set_setting,
            lager_path,
            app_paths,
            get_secret,
            has_secret,
            set_secret,
            overview,
            scan_library,
            price_state,
            reports,
            read_text,
            write_text,
            rewrite_text_keep_time,
            list_dir,
            list_subdirs,
            dir_signature,
            path_info,
            find_files,
            create_dir,
            rename_path,
            delete_paths,
            duplicate_paths,
            zip_paths,
            ensure_frame,
            new_project,
            revision_info,
            create_layout,
            legacy_app,
            new_revision_folder,
            restructure_project,
            ensure_docs_dirs,
            old_style_projects,
            open_path,
            show_report,
            hardware_info,
            show_in_explorer,
            run_kicad,
            start_program,
            running_kicad,
            libraries_not_in_kicad,
            pick_folder,
            pick_file,
            pick_files,
            pick_save,
            run_tool,
            stop_tool,
            library_files,
            render_symbol,
            render_footprint,
            render_board,
            find_projects,
            symbol_usage,
            read_revision,
            bump_revision,
            snapshot_project,
            git_changes,
            git_symbol_diff,
            git_remote_version,
            latest_release,
            install_release,
            lcsc_lookup,
            ai_status,
            ai_set_key,
            ai_test,
            ai_test_cancel,
            ai_start,
            ai_files,
            ai_keys,
            ai_identify,
            ai_web_sheet,
            ai_change,
            ai_check,
            ai_store_draft,
            ai_drafts,
            ai_open_draft,
            ai_delete_draft,
            ai_select,
            ai_open,
            swap_part,
            ai_answer,
            open_kicad_editor,
            ai_cancel,
            ai_commit,
            ai_discard,
            datasheet_folder,
            mouser_lookup,
            create_symbol,
            set_symbol_props,
            delete_symbols,
            restore_symbol,
            rename_symbol,
            copy_symbol,
            create_library,
            query_part_status,
            cancel_part_status,
            schedule_prices,
            schedule_exists,
            list_versions,
            start_build,
            tool_running,
            restart_app,
            first_run_setup,
            fit_window,
            set_zoom,
            native_mouse_nav,
            quit_app
        ])
        .build(tauri::generate_context!())
        .expect("KiCad Engineering Desktop konnte nicht gestartet werden")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                runner::stop(app);
                exit_watchdog(2000);
                ai::quit(std::time::Duration::from_millis(1500));
            }
        });
}

// Prozess nach spätestens ms Millisekunden hart beenden (Schutz gegen ein hängendes Beenden)
fn exit_watchdog(ms: u64) {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        std::process::exit(0);
    });
}
