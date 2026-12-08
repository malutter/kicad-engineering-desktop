// KiCad Engineering Desktop – Tauri-Oberfläche
// Die Arbeit erledigen weiterhin die PowerShell-Skripte in .misc\app\scripts; dieses Programm stellt
// Dateizugriffe, KiCad-Erkennung, Bibliothek lesen und den Skriptstart für die HTML-Oberfläche (ui\) bereit.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod env;
mod extra;
mod files;
mod library;
mod runner;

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
    let lib = env::find_library_root();
    *state.lib.lock().unwrap() = lib.clone();
    let sc = load_scripts(&state, lib.as_deref());
    InitInfo {
        library_root: lib.as_ref().map(|p| s(p)),
        projects_root: s(&env::find_projects_root(lib.as_deref())),
        scripts_dir: sc.as_ref().ok().map(|(p, _)| s(p)),
        scripts_embedded: sc.as_ref().map(|(_, e)| *e).unwrap_or(false),
        scripts_error: sc.err(),
        args: std::env::args().skip(1).collect(),
        version: app.package_info().version.to_string(),
    }
}

#[tauri::command]
fn set_library_root(state: State<AppState>, path: String) -> Result<InitInfo, String> {
    let p = PathBuf::from(&path);
    if !env::is_library_root(&p) {
        return Err("Dieser Ordner enthält keine Unterordner „symbols“ und „footprints“.".into());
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

// Eigenes Lager: Pfad der Datei im Programmordner (%APPDATA%\KiCadEngineeringDesktop\lager.json);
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
        migrated_from: if migrated { lib.map(|l| s(&l.join(".misc").join("lager.json"))) } else { None },
    })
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

fn reports_dir(lib: &str) -> PathBuf {
    Path::new(lib).join(".misc").join("app-tauri").join("log")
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
            n.starts_with("preise_") && n.ends_with(".html")
        })
        .max_by(|a, b| a.mtime.partial_cmp(&b.mtime).unwrap_or(std::cmp::Ordering::Equal));
    let remote = env::git_remote_url(&libp);
    Overview {
        kicad_library_var: env::read_kicad_library_var(&cfg),
        cfg_version: cfg,
        kicads,
        projects_root: projects_root
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| s(&env::find_projects_root(Some(&libp)))),
        has_mouser_key: env::get_setting("MouserApiKey").map(|v| !v.is_empty()).unwrap_or(false),
        last_report: last,
        git_branch: env::git_branch(&libp),
        git_web: remote.as_deref().and_then(env::git_web_url),
        price_state: read_kv(&reports_dir(&lib).join("letzte_Abfrage.txt")),
    }
}

#[tauri::command]
async fn scan_library(lib: String) -> library::ScanResult {
    library::scan(Path::new(&lib))
}

#[tauri::command]
async fn price_state(lib: String) -> HashMap<String, String> {
    read_kv(&reports_dir(&lib).join("letzte_Abfrage.txt"))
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

// ================================================================== Erweiterungen 2.1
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

#[tauri::command]
async fn git_remote_version(lib: String) -> Result<extra::RemoteInfo, String> {
    extra::git_remote_version(Path::new(&lib))
}

#[tauri::command]
async fn lcsc_lookup(code: String) -> Result<String, String> {
    extra::lcsc_lookup(&code)
}

#[tauri::command]
async fn create_symbol(lib: String, library: String, template: String, name: String, props: Vec<(String, String)>) -> Result<(), String> {
    extra::create_symbol(Path::new(&lib), &library, &template, &name, &props)
}

#[tauri::command]
async fn set_symbol_props(lib: String, items: Vec<(String, String)>, props: Vec<(String, String)>) -> Result<usize, String> {
    extra::set_symbol_props(Path::new(&lib), &items, &props)
}

#[tauri::command]
async fn schedule_prices(state: State<'_, AppState>, enable: bool, day: String, time: String, lib: String, daily: Option<bool>) -> Result<(), String> {
    let dir = state.scripts.lock().unwrap().clone().map(|(d, _)| d);
    let script = dir.unwrap_or_else(|| Path::new(&lib).join(".misc").join("app-tauri").join("scripts")).join("Preise_automatisch.ps1");
    extra::schedule_prices(enable, daily.unwrap_or(false), &day, &time, &s(&script), &lib)
}

#[tauri::command]
async fn schedule_exists() -> bool {
    extra::schedule_exists()
}

#[tauri::command]
async fn list_versions() -> Vec<extra::VersionFile> {
    extra::list_versions()
}

#[tauri::command]
fn start_build(app: AppHandle, state: State<AppState>, restart: Option<bool>) -> Result<(), String> {
    let restart = restart.unwrap_or(false);
    extra::start_build(restart)?;
    if restart {
        // Programm beenden, damit build.cmd die .exe ersetzen kann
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
async fn restructure_project(dir: String, apply: bool, date: String) -> Result<extra::Restructure, String> {
    extra::restructure_project(&dir, apply, &date)
}

#[tauri::command]
async fn old_style_projects(root: String) -> Vec<String> {
    extra::old_style_projects(Path::new(&root))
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
    state.force_close.store(true, Ordering::SeqCst);
    runner::stop(&app);
    app.exit(0);
}

// ================================================================== Fenstergröße merken
fn save_window(w: &tauri::Window) {
    let max = w.is_maximized().unwrap_or(false);
    let old = env::get_setting("TauriWindow").unwrap_or_default();
    let mut parts: Vec<String> = old.split(',').map(|x| x.to_string()).collect();
    if !max {
        if let (Ok(p), Ok(sz)) = (w.outer_position(), w.outer_size()) {
            parts = vec![p.x.to_string(), p.y.to_string(), sz.width.to_string(), sz.height.to_string()];
        }
    }
    if parts.len() >= 4 {
        env::set_setting("TauriWindow", &format!("{},{},{},{},{}", parts[0], parts[1], parts[2], parts[3], if max { 1 } else { 0 }));
    }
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
                let _ = w.set_size(PhysicalSize::new(p[2] as u32, p[3] as u32));
                let _ = w.set_position(PhysicalPosition::new(p[0] as i32, p[1] as i32));
            }
            if p.len() >= 5 && p[4] == 1 {
                let _ = w.maximize();
            }
        }
    }
    let _ = w.show();
    let _ = w.set_focus();
}

fn main() {
    tauri::Builder::default()
        .manage(AppState { lib: Mutex::new(None), scripts: Mutex::new(None), force_close: AtomicBool::new(false) })
        .manage(runner::Runner { pid: Mutex::new(None) })
        .setup(|app| {
            // vom Bau im laufenden Programm übrig gebliebene alte .exe entfernen
            let _ = fs::remove_file(env::exe_dir().join("KiCad Engineering Desktop.alt.exe"));
            if let Some(w) = app.get_webview_window("main") {
                restore_window(&w);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                save_window(window);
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
            init,
            set_library_root,
            get_setting,
            set_setting,
            lager_path,
            get_secret,
            has_secret,
            set_secret,
            overview,
            scan_library,
            price_state,
            reports,
            read_text,
            write_text,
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
            new_project,
            revision_info,
            create_layout,
            legacy_app,
            new_revision_folder,
            restructure_project,
            old_style_projects,
            open_path,
            show_in_explorer,
            run_kicad,
            start_program,
            running_kicad,
            pick_folder,
            pick_file,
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
            lcsc_lookup,
            create_symbol,
            set_symbol_props,
            schedule_prices,
            schedule_exists,
            list_versions,
            start_build,
            tool_running,
            quit_app
        ])
        .run(tauri::generate_context!())
        .expect("KiCad Engineering Desktop konnte nicht gestartet werden");
}
