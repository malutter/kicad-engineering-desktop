// KiCad Engineering Desktop – Setup
// Eine .exe für Installation und Deinstallation. Enthält KiCadEngineeringDesktop.exe (eingebettet beim Bauen,
// siehe build_setup.cmd).
//   ohne Argumente           Installation (Fenster)
//   --uninstall              Deinstallation (Fenster); so ruft Windows die uninstall.exe im Programmordner auf
//   --do-install / --do-uninstall / --do-update   ohne Fenster, für den Teil mit Administratorrechten (alle Benutzer)
//   --update --dir <Ordner> [--pid <PID>] [--lang de|en] [--url <Adresse> --name <Datei> --version <Version>]
//                            Update aus dem laufenden Programm: Fenster wie bei der Installation, ohne weitere Fragen.
//                            Mit --url (Kopie der uninstall.exe) wird das neue Setup im selben Fenster erst geladen
//                            und ersetzt dann ohne eigenes Fenster (--do-update) die Programmdateien.
//                            Wartet, bis das Programm beendet ist, aktualisiert im selben Ordner (Einstellungen,
//                            Lager, Bibliothek bleiben) und startet das Programm wieder
// Sprache beim Start: Anzeigesprache von Windows (Deutsch, sonst Englisch), im Fenster umschaltbar
//
// Nur für mich:      %LOCALAPPDATA%\Programs\KiCadEngineeringDesktop, Startmenü/Desktop des Benutzers, HKCU
// Für alle Benutzer: %ProgramFiles%\KiCadEngineeringDesktop, gemeinsames Startmenü/Desktop, HKLM (Administratorrechte)
// Die Daten jedes Benutzers (%APPDATA%\KiCadEngineeringDesktop) legt das Programm selbst an.
#![windows_subsystem = "windows"]

// Suche und Mindestversion von KiCad: dieselbe Datei wie im Programm
#[path = "../../src-tauri/src/kicad.rs"]
mod kicad;

use serde::Serialize;
use std::fs;
use std::io::BufRead;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

// Sprache der Meldungen: Deutsch oder Englisch, beim Start wie Windows, umschaltbar im Setup-Fenster
static GERMAN: AtomicBool = AtomicBool::new(false);
// Installation, Update oder Deinstallation läuft: Fenster nicht schließen (sonst bliebe die Installation halb fertig)
static BUSY: AtomicBool = AtomicBool::new(false);

// Update-Fenster: ließ sich nicht öffnen, also nicht darauf warten
static NO_WINDOW: AtomicBool = AtomicBool::new(false);
// Update-Fenster: seit wann der Ladebalken zu sehen ist (meldet die Seite mit work_shown)
static SHOWN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
// So lange ist der Ladebalken mindestens zu sehen, auch wenn die Arbeit früher fertig ist
// (bei Installation und Deinstallation im Fenster: MIN_WORK_MS in ui\index.html)
const MIN_WORK: std::time::Duration = std::time::Duration::from_millis(2000);

// Kennzeichen: dieses Setup kann ein Update selbst laden (--url); das Programm sucht es in der uninstall.exe
// (install_release in src-tauri\src\extra.rs)
static WEB_UPDATE: [u8; 22] = *b"KED-SETUP-WEB-UPDATE-1";
// Stand des Downloads für das Fenster (Bytes); LOADING: es wird noch geladen
static LOADING: AtomicBool = AtomicBool::new(false);
static LOAD_DONE: AtomicU64 = AtomicU64::new(0);
static LOAD_TOTAL: AtomicU64 = AtomicU64::new(0);

// setzt BUSY und nimmt es am Ende des Befehls in jedem Fall zurück
struct Busy;
impl Busy {
    fn start() -> Busy {
        BUSY.store(true, Ordering::SeqCst);
        Busy
    }
}
impl Drop for Busy {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst);
    }
}
// nach der Installation zu startendes Programm: erst beim Schließen des Setups starten
static LAUNCH: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);
fn tr(de: &str, en: &str) -> String {
    if GERMAN.load(Ordering::Relaxed) { de.to_string() } else { en.to_string() }
}

const APP_EXE: &[u8] = include_bytes!(env!("KED_APP_EXE"));
const VERSION: &str = env!("KED_APP_VERSION");
// Dokumentation des Programms, kommt als README.md in den Programmordner (Reiter Dokumentation)
const README: &[u8] = include_bytes!("../../README.md");
const EXE_NAME: &str = "KiCadEngineeringDesktop.exe";
const UNINSTALL_NAME: &str = "uninstall.exe";
const DISPLAY_NAME: &str = "KiCad Engineering Desktop";
const PUBLISHER: &str = "malutter";
const REG_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\KiCadEngineeringDesktop";
const DIR_NAME: &str = "KiCadEngineeringDesktop";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// ------------------------------------------------------------------ Hilfsfunktionen
// Ist Deutsch die Anzeigesprache von Windows (alle Länder)?
fn system_german() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // untere 10 Bit: Hauptsprache, 0x07 = LANG_GERMAN
    unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x07 }
}

// Neuinstallation: das Programm startet in der Sprache des Setups. Eine schon gespeicherte Sprache bleibt, ebenso
// alles nach einer früheren Benutzung (FirstRunDone).
fn store_language() {
    let dir = env_path("APPDATA").join(DIR_NAME);
    let f = dir.join("settings.txt");
    let old = fs::read_to_string(&f).unwrap_or_default();
    let has = |k: &str| {
        old.trim_start_matches('\u{feff}').lines().any(|l| l.split('=').next().map(|x| x.trim().eq_ignore_ascii_case(k)).unwrap_or(false))
    };
    if has("Language") || has("FirstRunDone") || fs::create_dir_all(&dir).is_err() {
        return;
    }
    let mut t = if old.is_empty() { String::from("\u{feff}") } else { old.clone() };
    if !old.is_empty() && !t.ends_with('\n') {
        t.push_str("\r\n");
    }
    t.push_str(if GERMAN.load(Ordering::Relaxed) { "Language=de\r\n" } else { "Language=en\r\n" });
    let _ = fs::write(&f, t);
}

fn env_path(k: &str) -> PathBuf {
    std::env::var_os(k).map(PathBuf::from).unwrap_or_default()
}

fn s(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

fn hidden(exe: &str) -> Command {
    let mut c = Command::new(exe);
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

fn ps_quote(x: &str) -> String {
    format!("'{}'", x.replace('\'', "''"))
}

fn powershell(script: &str) -> Result<String, String> {
    let o = hidden("powershell.exe")
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .output()
        .map_err(|e| format!("PowerShell: {}", e))?;
    let out = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if o.status.success() {
        Ok(out)
    } else {
        Err(format!("{} {}", out, String::from_utf8_lossy(&o.stderr).trim()).trim().to_string())
    }
}

fn default_user_dir() -> PathBuf {
    env_path("LOCALAPPDATA").join("Programs").join(DIR_NAME)
}

fn default_all_dir() -> PathBuf {
    let pf = std::env::var_os("ProgramW6432").or_else(|| std::env::var_os("ProgramFiles")).map(PathBuf::from);
    pf.unwrap_or_else(|| PathBuf::from(r"C:\Program Files")).join(DIR_NAME)
}

fn hive(all: bool) -> &'static str {
    if all {
        "HKLM"
    } else {
        "HKCU"
    }
}

// Installationsordner aus der Registry (Eintrag unter „Apps“), falls schon installiert
fn reg_install_location(all: bool) -> Option<PathBuf> {
    reg_value(all, "InstallLocation").map(PathBuf::from)
}

fn reg_value(all: bool, name: &str) -> Option<String> {
    let o = hidden("reg.exe")
        .args(["query", &format!(r"{}\{}", hive(all), REG_KEY), "/v", name, "/reg:64"])
        .output()
        .ok()?;
    if !o.status.success() {
        return None;
    }
    let t = String::from_utf8_lossy(&o.stdout).to_string();
    let line = t.lines().find(|l| l.trim_start().starts_with(name))?;
    let v = line.split("REG_SZ").nth(1)?.trim();
    if v.is_empty() {
        None
    } else {
        Some(v.to_string())
    }
}

// vorhandene Installation: Eintrag unter „Apps“ (alle Benutzer, dann dieser Benutzer), sonst eine .exe in einem
// der Standardordner (frühere Installation ohne Setup)
#[derive(Serialize, Clone)]
struct Existing {
    dir: String,
    all: bool,
    version: Option<String>,
}

fn existing_list() -> Vec<Existing> {
    let mut v: Vec<Existing> = Vec::new();
    for all in [true, false] {
        if let Some(d) = reg_install_location(all) {
            if d.join(EXE_NAME).is_file() || d.join(UNINSTALL_NAME).is_file() {
                v.push(Existing { dir: s(&d), all, version: reg_value(all, "DisplayVersion") });
            }
        }
    }
    for (d, all) in [(default_all_dir(), true), (default_user_dir(), false)] {
        if d.join(EXE_NAME).is_file()
            && !v.iter().any(|e| same_path(Path::new(&e.dir), &d))
        {
            v.push(Existing { dir: s(&d), all, version: None });
        }
    }
    v
}

fn existing() -> Option<Existing> {
    existing_list().into_iter().next()
}

fn is_all_users_dir(dir: &Path) -> bool {
    if reg_install_location(true).map(|d| same_path(&d, dir)).unwrap_or(false) {
        return true;
    }
    let pf = s(&default_all_dir().parent().map(|p| p.to_path_buf()).unwrap_or_default()).to_lowercase();
    !pf.is_empty() && s(dir).to_lowercase().starts_with(&pf)
}

fn is_admin() -> bool {
    hidden("net.exe").arg("session").output().map(|o| o.status.success()).unwrap_or(false)
}

fn app_running() -> bool {
    hidden("tasklist.exe")
        .args(["/FI", &format!("IMAGENAME eq {}", EXE_NAME), "/FO", "CSV", "/NH"])  // CSV: Name nicht abgeschnitten
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains(&EXE_NAME.to_lowercase()))
        .unwrap_or(false)
}

fn same_path(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| s(p).trim_end_matches('\\').to_lowercase();
    n(a) == n(b)
}

// ------------------------------------------------------------------ Verknüpfungen
// Ordner: Desktop/Programs (Benutzer) bzw. CommonDesktopDirectory/CommonPrograms (alle Benutzer)
fn shortcuts(all: bool, exe: Option<&Path>, desktop: bool, startmenu: bool) -> Result<(), String> {
    let (dk, sm) = if all { ("CommonDesktopDirectory", "CommonPrograms") } else { ("Desktop", "Programs") };
    let target = exe.map(s).unwrap_or_default();
    let script = format!(
        "$ErrorActionPreference='Stop'; $n='{name}.lnk'; $t={t}; $w=New-Object -ComObject WScript.Shell; \
         foreach ($e in @(@('{dk}',{d}),@('{sm}',{m}))) {{ \
           $f=Join-Path ([Environment]::GetFolderPath($e[0])) $n; \
           if ($e[1] -and $t) {{ $l=$w.CreateShortcut($f); $l.TargetPath=$t; $l.WorkingDirectory=(Split-Path $t); \
             $l.IconLocation=$t+',0'; $l.Description='{name}'; $l.Save() }} \
           elseif (Test-Path -LiteralPath $f) {{ Remove-Item -LiteralPath $f -Force }} }}",
        name = DISPLAY_NAME,
        t = ps_quote(&target),
        dk = dk,
        sm = sm,
        d = if desktop { "$true" } else { "$false" },
        m = if startmenu { "$true" } else { "$false" },
    );
    powershell(&script).map(|_| ())
}

// Vorhandene Verknüpfungen auf das Programm (Desktop, Startmenü, an die Taskleiste angeheftet) neu speichern,
// damit Windows das Symbol der neuen .exe übernimmt; legt keine neuen Verknüpfungen an.
fn refresh_shortcuts(exe: &Path) {
    let script = format!(
        "$t={t}; $w=New-Object -ComObject WScript.Shell; \
         $dirs=@(); foreach ($k in 'Desktop','CommonDesktopDirectory','Programs','CommonPrograms','StartMenu','CommonStartMenu') {{ $d=[Environment]::GetFolderPath($k); if ($d) {{ $dirs+=$d }} }}; \
         $dirs+=(Join-Path $env:APPDATA 'Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar'); \
         $dirs+=(Join-Path $env:APPDATA 'Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\StartMenu'); \
         foreach ($d in $dirs) {{ if (-not (Test-Path -LiteralPath $d)) {{ continue }}; \
           foreach ($f in Get-ChildItem -LiteralPath $d -Filter *.lnk -Recurse -Depth 1 -ErrorAction SilentlyContinue) {{ \
             try {{ $l=$w.CreateShortcut($f.FullName); if ($l.TargetPath -and ($l.TargetPath -ieq $t)) {{ $l.IconLocation=$t+',0'; $l.Save(); (Get-Item -LiteralPath $f.FullName).LastWriteTime=Get-Date }} }} catch {{}} }} }}",
        t = ps_quote(&s(exe)),
    );
    let _ = powershell(&script);
}

// Symbol-Cache von Windows auffrischen, damit Explorer, Startmenü und Taskleiste das neue Programmsymbol zeigen
fn refresh_icons() {
    #[link(name = "shell32")]
    extern "system" {
        fn SHChangeNotify(event: i32, flags: u32, a: *const std::ffi::c_void, b: *const std::ffi::c_void);
    }
    let _ = hidden("ie4uinit.exe").arg("-show").output();
    unsafe { SHChangeNotify(0x0800_0000, 0, std::ptr::null(), std::ptr::null()) }; // SHCNE_ASSOCCHANGED
}

// ------------------------------------------------------------------ Registry (Eintrag unter „Apps“)
fn reg_set(key: &str, name: &str, kind: &str, val: &str) -> Result<(), String> {
    let o = hidden("reg.exe")
        .args(["add", key, "/v", name, "/t", kind, "/d", val, "/f", "/reg:64"])
        .output()
        .map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err(format!("Registry {}: {}", name, String::from_utf8_lossy(&o.stderr).trim()))
    }
}

fn register(dir: &Path, all: bool) -> Result<(), String> {
    let key = format!(r"{}\{}", hive(all), REG_KEY);
    let exe = s(&dir.join(EXE_NAME));
    let un = s(&dir.join(UNINSTALL_NAME));
    let size_kb = (APP_EXE.len() * 2 / 1024).to_string();
    let today = {
        // JJJJMMTT über PowerShell (ohne Zusatzpaket)
        powershell("Get-Date -Format yyyyMMdd").unwrap_or_default()
    };
    reg_set(&key, "DisplayName", "REG_SZ", DISPLAY_NAME)?;
    reg_set(&key, "DisplayVersion", "REG_SZ", VERSION)?;
    reg_set(&key, "Publisher", "REG_SZ", PUBLISHER)?;
    reg_set(&key, "DisplayIcon", "REG_SZ", &format!("{},0", exe))?;
    reg_set(&key, "InstallLocation", "REG_SZ", &s(dir))?;
    reg_set(&key, "UninstallString", "REG_SZ", &format!("\"{}\" --uninstall", un))?;
    reg_set(&key, "EstimatedSize", "REG_DWORD", &size_kb)?;
    reg_set(&key, "NoModify", "REG_DWORD", "1")?;
    reg_set(&key, "NoRepair", "REG_DWORD", "1")?;
    if !today.is_empty() {
        reg_set(&key, "InstallDate", "REG_SZ", &today)?;
    }
    Ok(())
}

fn unregister(all: bool) {
    let _ = hidden("reg.exe").args(["delete", &format!(r"{}\{}", hive(all), REG_KEY), "/f", "/reg:64"]).output();
}

// ------------------------------------------------------------------ Installation und Deinstallation
fn do_install(dir: &Path, all: bool, desktop: bool, startmenu: bool) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("{} {}: {}", tr("Ordner kann nicht angelegt werden:", "Cannot create folder:"), dir.display(), e))?;
    let exe = dir.join(EXE_NAME);
    fs::write(&exe, APP_EXE).map_err(|e| format!("{} {}: {}", tr("Datei kann nicht geschrieben werden:", "Cannot write file:"), exe.display(), e))?;
    let rd = dir.join("README.md");
    fs::write(&rd, README).map_err(|e| format!("{} {}: {}", tr("Datei kann nicht geschrieben werden:", "Cannot write file:"), rd.display(), e))?;
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let un = dir.join(UNINSTALL_NAME);
    if !same_path(&me, &un) {
        fs::copy(&me, &un).map_err(|e| format!("{} {}: {}", tr("Datei kann nicht geschrieben werden:", "Cannot write file:"), un.display(), e))?;
    }
    shortcuts(all, Some(&exe), desktop, startmenu)?;
    refresh_shortcuts(&exe);
    register(dir, all)?;
    refresh_icons();
    Ok(())
}

// Update im selben Ordner: nur Programmdateien ersetzen, vorhandene Verknüpfungen behalten (nur Symbol auffrischen).
// Arbeits- und Benutzerdaten (scripts, webview, temp, versions, %APPDATA%) bleiben unberührt.
fn do_update(dir: &Path, all: bool) -> Result<(), String> {
    let exe = dir.join(EXE_NAME);
    // die alte .exe kann noch kurz gesperrt sein (Prozess gerade beendet): mehrere Versuche
    let mut last = String::new();
    let mut ok = false;
    for _ in 0..20 {
        match fs::write(&exe, APP_EXE) {
            Ok(()) => {
                ok = true;
                break;
            }
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    if !ok {
        return Err(format!("{} {}: {}", tr("Datei kann nicht geschrieben werden:", "Cannot write file:"), exe.display(), last));
    }
    let rd = dir.join("README.md");
    fs::write(&rd, README).map_err(|e| format!("{} {}: {}", tr("Datei kann nicht geschrieben werden:", "Cannot write file:"), rd.display(), e))?;
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let un = dir.join(UNINSTALL_NAME);
    if !same_path(&me, &un) {
        let _ = fs::copy(&me, &un);
    }
    refresh_shortcuts(&exe);
    register(dir, all)?;
    refresh_icons();
    Ok(())
}

// Meldung ohne Setup-Fenster (stilles Update)
fn message_box(text: &str, error: bool) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(h: *mut std::ffi::c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }
    let w = |x: &str| x.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (t, c) = (w(text), w(DISPLAY_NAME));
    unsafe { MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), if error { 0x10 } else { 0x40 } | 0x0005_0000) }; // MB_ICONERROR/INFO, MB_SETFOREGROUND, MB_TOPMOST (vor dem Update-Fenster)
}

// Grund, warum nicht installiert werden darf (KiCad fehlt oder ist zu alt); None: alles in Ordnung
fn kicad_problem() -> Option<String> {
    let c = kicad::check();
    if c.ok {
        return None;
    }
    Some(match c.found {
        None => tr("KiCad ist auf diesem PC nicht installiert.", "KiCad is not installed on this PC."),
        Some(v) => format!("{} {}.", tr("Das installierte KiCad ist zu alt: Version", "The installed KiCad is too old: version"), v),
    } + &format!(" {} {} {}", tr("KiCad Engineering Desktop braucht KiCad", "KiCad Engineering Desktop needs KiCad"), c.min, tr("oder neuer.", "or newer.")))
}

// Update-Fenster: warten, bis der Ladebalken MIN_WORK lang zu sehen war. Das Fenster kann deutlich später als das
// Update erscheinen (erster Start von WebView2); kommt es gar nicht, wird nicht länger als 20 s gewartet.
fn wait_min_work() {
    let begin = std::time::Instant::now();
    while begin.elapsed() < std::time::Duration::from_secs(20) && !NO_WINDOW.load(Ordering::SeqCst) {
        if SHOWN.get().map(|t| t.elapsed() >= MIN_WORK).unwrap_or(false) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

fn arg_value(args: &[String], k: &str) -> Option<String> {
    args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned()
}

// Neues Setup von GitHub in den Temp-Ordner laden (gleiche Systemeinstellungen für Proxy und TLS wie das Programm).
// PowerShell meldet den Fortschritt zeilenweise als „<geladen> <gesamt>“.
fn download(url: &str, name: &str) -> Result<PathBuf, String> {
    let u = url.to_lowercase();
    if !u.starts_with("https://github.com/")
        || !u.contains("/releases/download/")
        || name.contains(['\\', '/', ':'])
        || !name.to_lowercase().ends_with(".exe")
    {
        return Err(tr("Unerwartete Download-Adresse.", "Unexpected download address."));
    }
    let file = std::env::temp_dir().join(name);
    let script = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $q = [Net.HttpWebRequest]::Create($env:KED_URL)
    $q.UserAgent = 'KiCadEngineeringDesktop'; $q.Timeout = 30000; $q.ReadWriteTimeout = 60000
    $r = $q.GetResponse()
    $total = $r.ContentLength; $done = [int64]0; $last = [DateTime]::MinValue
    $in = $r.GetResponseStream()
    $out = [IO.File]::Create($env:KED_FILE)
    try {
        $buf = New-Object byte[] 65536
        while (($n = $in.Read($buf, 0, $buf.Length)) -gt 0) {
            $out.Write($buf, 0, $n); $done += $n
            if (([DateTime]::UtcNow - $last).TotalMilliseconds -ge 100) { $last = [DateTime]::UtcNow; [Console]::Out.WriteLine("$done $total") }
        }
    } finally { $out.Dispose(); $r.Dispose() }
    [Console]::Out.WriteLine("$done $total")
    if ($total -gt 0 -and $done -ne $total) { throw 'Download unvollstaendig / incomplete download' }
} catch { [Console]::Error.Write($_.Exception.Message); exit 1 }
"#;
    let mut c = hidden("powershell.exe")
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .env("KED_URL", url)
        .env("KED_FILE", &file)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("PowerShell: {}", e))?;
    if let Some(o) = c.stdout.take() {
        for l in std::io::BufReader::new(o).lines().map_while(Result::ok) {
            let mut it = l.split_whitespace().map(|x| x.parse::<i64>().unwrap_or(0).max(0) as u64);
            if let (Some(d), Some(t)) = (it.next(), it.next()) {
                LOAD_TOTAL.store(t, Ordering::Relaxed);
                LOAD_DONE.store(d, Ordering::Relaxed);
            }
        }
    }
    let o = c.wait_with_output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        let _ = fs::remove_file(&file);
        return Err(format!("{} {}", tr("Das Update konnte nicht geladen werden.", "The update could not be downloaded."), String::from_utf8_lossy(&o.stderr).trim()));
    }
    Ok(file)
}

// Geladenes Setup die Programmdateien ersetzen lassen (--do-update, ohne Fenster)
fn run_new_setup(exe: &Path, dir: &Path, all: bool) -> Result<(), String> {
    let args: Vec<String> = vec!["--do-update".into(), s(dir), if all { "1".into() } else { "0".into() }];
    if all && !is_admin() {
        return run_elevated(exe, &args);
    }
    let result = std::env::temp_dir().join(format!("KED_Setup_{}.txt", std::process::id()));
    let _ = fs::remove_file(&result);
    let st = hidden(&s(exe))
        .args(&args)
        .args(["--lang", if GERMAN.load(Ordering::Relaxed) { "de" } else { "en" }, "--result"])
        .arg(&result)
        .status()
        .map_err(|e| e.to_string())?;
    let msg = fs::read_to_string(&result).unwrap_or_default();
    let _ = fs::remove_file(&result);
    if st.success() {
        Ok(())
    } else if msg.trim().is_empty() {
        Err(tr("Das Setup der neuen Version wurde mit einem Fehler beendet.", "The setup of the new version ended with an error."))
    } else {
        Err(msg)
    }
}

// Update aus dem laufenden Programm (Argument --update): wartet, bis das Programm beendet ist, aktualisiert es im
// selben Ordner und startet es wieder. Nur bei einem Fehler erscheint eine Meldung. Das Fenster mit der Animation
// zeigt update_window; diese Funktion läuft dabei im Hintergrund.
fn silent_update(args: &[String], window: bool) -> i32 {
    let arg = |k: &str| arg_value(args, k);
    let _ = std::env::set_current_dir(std::env::temp_dir());
    let me = std::env::current_exe().unwrap_or_default();
    // Zielordner: vom Programm übergeben, sonst die vorhandene Installation
    let mut dir = arg("--dir").map(PathBuf::from).filter(|d| d.join(EXE_NAME).is_file());
    if dir.is_none() {
        dir = existing().map(|e| PathBuf::from(e.dir));
    }
    let Some(dir) = dir else {
        message_box(&tr("Das Update konnte nicht installiert werden: Es wurde keine Installation von KiCad Engineering Desktop gefunden.", "The update could not be installed: no installation of KiCad Engineering Desktop was found."), true);
        return 1;
    };
    // neues Setup laden, während sich das Programm schließt; bei einem Fehler startet unten die bisherige Version wieder
    let mut loaded: Option<PathBuf> = None;
    let mut failed: Option<String> = None;
    if let Some(url) = arg("--url") {
        match download(&url, &arg("--name").unwrap_or_default()) {
            Ok(f) => loaded = Some(f),
            Err(e) => failed = Some(e),
        }
    }
    LOADING.store(false, Ordering::SeqCst);
    // warten, bis das Programm beendet ist (es schließt sich nach dem Start des Updates selbst), notfalls beenden
    for _ in 0..60 {
        if !app_running() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    if app_running() {
        let _ = hidden("taskkill.exe").args(["/F", "/T", "/IM", EXE_NAME]).output();
        std::thread::sleep(std::time::Duration::from_millis(1500));
    }
    let all = is_all_users_dir(&dir);
    // ohne passendes KiCad kein Update: die bisherige Version bleibt
    let r = if let Some(e) = failed {
        Err(e)
    } else if let Some(p) = kicad_problem() {
        Err(p)
    } else if let Some(f) = &loaded {
        run_new_setup(f, &dir, all)
    } else if all && !is_admin() {
        run_elevated(&me, &["--do-update".into(), s(&dir), "1".into()])
    } else {
        do_update(&dir, all)
    };
    if r.is_ok() {
        refresh_icons();
        if window {
            wait_min_work();
        }
    }
    let exe = dir.join(EXE_NAME);
    let code = match &r {
        Ok(()) => 0,
        Err(e) => {
            message_box(&format!("{}\n\n{}", tr("Das Update konnte nicht installiert werden:", "The update could not be installed:"), e), true);
            1
        }
    };
    // (neue oder bisherige) Version wieder starten, als normaler Benutzer
    if exe.is_file() {
        let _ = Command::new("explorer.exe").arg(&exe).spawn();
    }
    // Setup und geladenes neues Setup aus dem Temp-Ordner entfernen
    let mut old: Vec<PathBuf> = loaded.into_iter().collect();
    if me.parent().map(|p| same_path(p, &std::env::temp_dir()) || s(p).to_lowercase().ends_with("\\temp")).unwrap_or(false) {
        old.push(me);
    }
    delete_later(&old);
    code
}

// Programmordner löschen; uninstall.exe läuft aus dem Temp-Ordner (siehe main), der Ordner ist also frei
fn do_uninstall(dir: &Path, all: bool) -> Result<(), String> {
    let _ = shortcuts(all, None, false, false);
    unregister(all);
    if !dir.exists() {
        return Ok(());
    }
    // nicht im zu löschenden Ordner stehen (Arbeitsordner hält den Ordner fest)
    let _ = std::env::set_current_dir(std::env::temp_dir());
    // mehrere Versuche: WebView2-Prozesse des gerade beendeten Programms geben Dateien verzögert frei
    let mut last = String::new();
    for _ in 0..10 {
        match fs::remove_dir_all(dir) {
            Ok(()) => return Ok(()),
            Err(e) if !dir.exists() => {
                let _ = e;
                return Ok(());
            }
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(std::time::Duration::from_millis(700));
    }
    // leerer Rest (Ordner selbst noch belegt): nach dem Ende des Setups löschen
    if fs::read_dir(dir).map(|mut r| r.next().is_none()).unwrap_or(false) {
        delete_later(&[dir.to_path_buf()]);
        return Ok(());
    }
    Err(format!("{} {}: {}", tr("Ordner kann nicht vollständig gelöscht werden:", "Cannot delete the folder completely:"), dir.display(), last))
}

// Teil mit Administratorrechten: exe (dieses oder das geladene Setup) erhöht starten (Benutzerkontensteuerung) und auf das Ende warten
fn run_elevated(exe: &Path, args: &[String]) -> Result<(), String> {
    let result = std::env::temp_dir().join(format!("KED_Setup_{}.txt", std::process::id()));
    let _ = fs::remove_file(&result);
    let mut all_args: Vec<String> = args.to_vec();
    all_args.push("--lang".into());
    all_args.push(if GERMAN.load(Ordering::Relaxed) { "de".into() } else { "en".into() });
    all_args.push("--result".into());
    all_args.push(s(&result));
    let arglist = all_args.iter().map(|a| format!("\"{}\"", a)).collect::<Vec<_>>().join(" ");
    let script = format!(
        "try {{ $p = Start-Process -FilePath {} -ArgumentList {} -Verb RunAs -Wait -PassThru -ErrorAction Stop; exit $p.ExitCode }} catch {{ exit 1223 }}",
        ps_quote(&s(exe)),
        ps_quote(&arglist)
    );
    let st = hidden("powershell.exe")
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .status()
        .map_err(|e| e.to_string())?;
    let msg = fs::read_to_string(&result).unwrap_or_default();
    let _ = fs::remove_file(&result);
    match st.code() {
        Some(0) => Ok(()),
        Some(1223) => Err(tr("Die Administratorrechte wurden nicht erteilt. Für die Installation für alle Benutzer sind sie nötig.", "Administrator rights were not granted. They are required to install for all users.")),
        _ => Err(if msg.trim().is_empty() { tr("Der Schritt mit Administratorrechten ist fehlgeschlagen.", "The step with administrator rights failed.") } else { msg }),
    }
}

fn me() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| e.to_string())
}

// Ordner nach dem Ende dieses Prozesses löschen (WebView-Daten, temporäre uninstall.exe)
fn delete_later(paths: &[PathBuf]) {
    if paths.is_empty() {
        return;
    }
    // kurze Wartezeit (ping als Pause), unsichtbar: CREATE_NO_WINDOW gilt auch für ping
    let mut c = String::from("ping -n 8 127.0.0.1 >nul");
    for p in paths {
        let q = s(p);
        if p.is_dir() {
            c.push_str(&format!(" & rmdir /s /q \"{}\"", q));
        } else {
            c.push_str(&format!(" & del /f /q \"{}\"", q));
        }
    }
    let _ = Command::new("cmd.exe").raw_arg(format!("/c {}", c)).creation_flags(CREATE_NO_WINDOW).spawn();
}

// ------------------------------------------------------------------ Befehle für die Oberfläche
#[derive(Serialize)]
struct Info {
    mode: String,
    lang: String,
    version: String,
    default_user: String,
    default_all: String,
    existing: Option<Existing>,
    others: Vec<String>,
    uninstall_dir: String,
    uninstall_all: bool,
    data_dir: String,
}

struct Mode {
    uninstall: bool,
    update: bool,
    version: String, // Version, die installiert wird
    dir: PathBuf,
}

// Update-Fenster: Stand des Downloads (loading = false: es wird installiert)
#[derive(Serialize)]
struct Load {
    loading: bool,
    done: u64,
    total: u64,
}

#[tauri::command]
fn load_state() -> Load {
    Load { loading: LOADING.load(Ordering::SeqCst), done: LOAD_DONE.load(Ordering::Relaxed), total: LOAD_TOTAL.load(Ordering::Relaxed) }
}

// Update-Fenster: der Ladebalken ist gezeichnet, ab jetzt zählt MIN_WORK
#[tauri::command]
fn work_shown() {
    let _ = SHOWN.set(std::time::Instant::now());
}

#[tauri::command]
fn info(mode: tauri::State<Mode>) -> Info {
    let all = is_all_users_dir(&mode.dir);
    Info {
        mode: if mode.update { "update".into() } else if mode.uninstall { "uninstall".into() } else { "install".into() },
        lang: if GERMAN.load(Ordering::Relaxed) { "de".into() } else { "en".into() },
        version: mode.version.clone(),
        default_user: s(&default_user_dir()),
        default_all: s(&default_all_dir()),
        existing: if mode.uninstall || mode.update { None } else { existing() },
        others: if mode.uninstall || mode.update { vec![] } else { existing_list().into_iter().skip(1).map(|e| e.dir).collect() },
        uninstall_dir: s(&mode.dir),
        uninstall_all: all,
        data_dir: s(&env_path("APPDATA").join(DIR_NAME)),
    }
}

#[tauri::command]
async fn pick_folder(window: tauri::WebviewWindow, start: Option<String>) -> Option<String> {
    let mut d = rfd::FileDialog::new().set_title(tr("Installationsordner wählen", "Choose installation folder")).set_parent(&window);
    // vorhandenen Elternordner als Start nehmen
    let mut st = start.map(PathBuf::from);
    while let Some(p) = st.clone() {
        if p.is_dir() {
            break;
        }
        st = p.parent().map(|x| x.to_path_buf());
    }
    if let Some(p) = st {
        d = d.set_directory(p);
    }
    // ausgewählter Ordner + KiCadEngineeringDesktop, falls nicht schon so benannt
    d.pick_folder().map(|p| {
        if p.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case(DIR_NAME)).unwrap_or(false) {
            s(&p)
        } else {
            s(&p.join(DIR_NAME))
        }
    })
}

// KiCad vorhanden und neu genug? (vor der Installation)
#[tauri::command]
async fn kicad_check() -> kicad::Check {
    kicad::check()
}

#[tauri::command]
fn open_kicad_download() {
    let _ = Command::new("rundll32.exe").raw_arg(format!("url.dll,FileProtocolHandler {}", kicad::DOWNLOAD_URL)).spawn();
}

#[tauri::command]
fn running() -> bool {
    app_running()
}

// Programm regulär schließen lassen (wie Klick auf das X; fragt bei laufendem Werkzeug im Programm nach)
#[tauri::command]
fn close_app() {
    let _ = hidden("taskkill.exe").args(["/IM", EXE_NAME]).output();
}

#[tauri::command]
async fn install(dir: String, all: bool, desktop: bool, startmenu: bool, launch: bool) -> Result<String, String> {
    let _busy = Busy::start();
    let dir = PathBuf::from(dir.trim());
    if !dir.is_absolute() {
        return Err(tr("Bitte einen vollständigen Pfad angeben, z. B. C:\\Program Files\\KiCadEngineeringDesktop.", "Please enter a full path, e.g. C:\\Program Files\\KiCadEngineeringDesktop."));
    }
    if app_running() {
        return Err(tr("KiCad Engineering Desktop läuft noch. Bitte zuerst schließen.", "KiCad Engineering Desktop is still running. Please close it first."));
    }
    if let Some(p) = kicad_problem() {
        return Err(p);
    }
    // nur eine Installation je PC: anderer Ordner nur nach Deinstallation der vorhandenen
    if let Some(e) = existing() {
        if !same_path(Path::new(&e.dir), &dir) {
            return Err(if GERMAN.load(Ordering::Relaxed) {
                format!("KiCad Engineering Desktop ist bereits in {} installiert. Bitte diese Installation zuerst entfernen.", e.dir)
            } else {
                format!("KiCad Engineering Desktop is already installed in {}. Please remove that installation first.", e.dir)
            });
        }
    }
    if all && !is_admin() {
        let b = |x: bool| if x { "1".to_string() } else { "0".to_string() };
        run_elevated(&me()?, &["--do-install".into(), s(&dir), "1".into(), b(desktop), b(startmenu)])?;
        refresh_icons(); // Symbol-Cache auch für diesen (nicht erhöhten) Benutzer
    } else {
        do_install(&dir, all, desktop, startmenu)?;
    }
    store_language();
    let exe = dir.join(EXE_NAME);
    // gestartet wird erst, wenn das Setup geschlossen wird (Schließen-Knopf oder Fenster-X)
    if let Ok(mut l) = LAUNCH.lock() {
        *l = if launch { Some(exe.clone()) } else { None };
    }
    Ok(s(&exe))
}

#[tauri::command]
async fn uninstall(mode: tauri::State<'_, Mode>, dir: Option<String>, remove_data: bool) -> Result<(), String> {
    let _busy = Busy::start();
    if app_running() {
        return Err(tr("KiCad Engineering Desktop läuft noch. Bitte zuerst schließen.", "KiCad Engineering Desktop is still running. Please close it first."));
    }
    let dir = dir.map(PathBuf::from).unwrap_or_else(|| mode.dir.clone());
    let all = is_all_users_dir(&dir);
    if all && !is_admin() {
        run_elevated(&me()?, &["--do-uninstall".into(), s(&dir), "1".into()])?;
    } else {
        do_uninstall(&dir, all)?;
    }
    // Daten dieses Benutzers: Arbeitsdateien immer (bei Installation für alle Benutzer liegen sie hier),
    // Einstellungen, Lager und Berichte nur auf Wunsch
    let data = env_path("APPDATA").join(DIR_NAME);
    if remove_data {
        let _ = fs::remove_dir_all(&data);
    } else if all {
        for sub in ["scripts", "webview", "temp"] {
            let _ = fs::remove_dir_all(data.join(sub));
        }
    }
    Ok(())
}

#[tauri::command]
fn open_folder(path: String) {
    let _ = Command::new("explorer.exe").arg(path).spawn();
}

// Fensterhöhe an den Inhalt anpassen (h: benötigte Höhe des Inhalts in logischen Pixeln), damit nie ein
// Scrollbalken nötig ist. Das Fenster bleibt, wo es ist, und wird nur verschoben, wenn es sonst über den
// Bildschirmrand ragen würde.
#[tauri::command]
fn fit_height(window: tauri::WebviewWindow, h: f64) {
    use tauri::PhysicalPosition;
    let (Ok(scale), Ok(inner)) = (window.scale_factor(), window.inner_size()) else { return };
    let w = inner.to_logical::<f64>(scale).width;
    let mut h = h.max(300.0).ceil();
    if let Ok(Some(m)) = window.current_monitor() {
        let wa = m.work_area();
        // Rahmen und Titelleiste: Unterschied zwischen äußerer und innerer Höhe
        let frame = window.outer_size().map(|o| (o.height as f64 - inner.height as f64) / scale).unwrap_or(40.0);
        h = h.min(wa.size.height as f64 / scale - frame);
    }
    let _ = window.set_size(tauri::LogicalSize::new(w, h));
    if let (Ok(Some(m)), Ok(pos), Ok(size)) = (window.current_monitor(), window.outer_position(), window.outer_size()) {
        let wa = m.work_area();
        let bottom = wa.position.y + wa.size.height as i32;
        let mut y = pos.y;
        if y + size.height as i32 > bottom {
            y = bottom - size.height as i32;
        }
        y = y.max(wa.position.y);
        if y != pos.y {
            let _ = window.set_position(PhysicalPosition::new(pos.x, y));
        }
    }
}

// Sprache umschalten (Meldungen des Setups und Fenstertitel)
#[tauri::command]
fn set_lang(window: tauri::WebviewWindow, mode: tauri::State<Mode>, lang: String) {
    GERMAN.store(lang == "de", Ordering::Relaxed);
    if !mode.update {
        let _ = window.set_title(&window_title(mode.uninstall));
    }
}

fn window_title(uninstall: bool) -> String {
    if uninstall {
        tr("KiCad Engineering Desktop – Deinstallation", "KiCad Engineering Desktop – Uninstall")
    } else {
        "KiCad Engineering Desktop – Setup".into()
    }
}

#[tauri::command]
fn quit(app: tauri::AppHandle) {
    app.exit(0);
}

// ------------------------------------------------------------------ nur ein Setup-Fenster gleichzeitig
// Benannter Mutex für Setup und Deinstallation gemeinsam; läuft schon eines, wird dessen Fenster nach vorn geholt.
mod single {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attr: *const c_void, owner: i32, name: *const u16) -> *mut c_void;
        fn GetLastError() -> u32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
        fn ShowWindow(h: *mut c_void, cmd: i32) -> i32;
        fn SetForegroundWindow(h: *mut c_void) -> i32;
    }
    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
    // true: dieses Setup ist das einzige (Mutex bleibt bis zum Prozessende bestehen)
    pub fn acquire() -> bool {
        let name = w(r"Local\KiCadEngineeringDesktop_Setup");
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            !(h.is_null() || GetLastError() == 183)
        }
    }
    pub fn focus_other() {
        for title in ["KiCad Engineering Desktop – Setup", "KiCad Engineering Desktop – Deinstallation", "KiCad Engineering Desktop – Uninstall"] {
            let t = w(title);
            unsafe {
                let h = FindWindowW(std::ptr::null(), t.as_ptr());
                if !h.is_null() {
                    ShowWindow(h, 9); // SW_RESTORE
                    SetForegroundWindow(h);
                    return;
                }
            }
        }
    }
}

// Fenster wie bei der Installation, während das Update im Hintergrund geladen und installiert wird. Lässt sich das Fenster nicht öffnen, läuft das
// Update trotzdem (dann ohne Anzeige).
fn update_window(args: Vec<String>) -> i32 {
    if let Some(i) = args.iter().position(|a| a == "--lang") {
        GERMAN.store(args.get(i + 1).map(|l| l == "de").unwrap_or(false), Ordering::Relaxed);
    }
    BUSY.store(true, Ordering::SeqCst);
    LOADING.store(arg_value(&args, "--url").is_some(), Ordering::SeqCst);
    let version = arg_value(&args, "--version").filter(|v| !v.is_empty()).unwrap_or_else(|| VERSION.into());
    let _ = std::env::set_current_dir(std::env::temp_dir());
    let webview = std::env::temp_dir().join(format!("KED_Setup_webview_{}", std::process::id()));
    let data = webview.clone();
    let worker = args.clone();
    let app = tauri::Builder::default()
        .manage(Mode { uninstall: false, update: true, version, dir: PathBuf::new() })
        .setup(move |app| {
            // das Update zuerst starten: es darf nicht vom Fenster abhängen
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let code = silent_update(&worker, true);
                // Fenster stehen lassen, bis das neu gestartete Programm zu sehen ist
                if code == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                }
                BUSY.store(false, Ordering::SeqCst);
                handle.exit(code);
                // Sicherheitsnetz, falls das Fenster hängt
                std::thread::sleep(std::time::Duration::from_secs(5));
                std::process::exit(code);
            });
            if let Some(mut cfg) = app.config().app.windows.iter().find(|w| w.label == "main").cloned() {
                cfg.title = "KiCad Engineering Desktop – Update".into();
                cfg.height = 411.0; // Breite wie bei der Installation, die Höhe passt die Seite an
                // immer im Vordergrund: das Programm schließt sich gerade, Windows holt dann ein anderes Fenster nach
                // vorn und würde dieses sonst dahinter öffnen
                cfg.always_on_top = true;
                let w = tauri::WebviewWindowBuilder::from_config(app.handle(), &cfg).and_then(|b| b.data_directory(data.clone()).build());
                match w {
                    Ok(w) => {
                        let _ = w.set_focus();
                    }
                    Err(_) => NO_WINDOW.store(true, Ordering::SeqCst),
                }
            } else {
                NO_WINDOW.store(true, Ordering::SeqCst);
            }
            Ok(())
        })
        .on_window_event(keep_open)
        .invoke_handler(tauri::generate_handler![info, load_state, work_shown, fit_height, set_lang])
        .build(tauri::generate_context!());
    match app {
        Ok(app) => {
            app.run(move |_, e| {
                if let tauri::RunEvent::Exit = e {
                    delete_later(&[webview.clone()]);
                }
            });
            0
        }
        Err(_) => silent_update(&args, false),
    }
}

// Schließen (X, Alt+F4) wird ignoriert, solange Dateien geschrieben oder gelöscht werden
fn keep_open(_: &tauri::Window, e: &tauri::WindowEvent) {
    if let tauri::WindowEvent::CloseRequested { api, .. } = e {
        if BUSY.load(Ordering::SeqCst) {
            api.prevent_close();
        }
    }
}

// ------------------------------------------------------------------ Start
fn arg_flag(v: &str) -> bool {
    v == "1"
}

fn headless(args: &[String]) -> Option<i32> {
    if let Some(i) = args.iter().position(|a| a == "--lang") {
        GERMAN.store(args.get(i + 1).map(|l| l == "de").unwrap_or(false), Ordering::Relaxed);
    }
    let pos = args.iter().position(|a| a == "--result");
    let result = pos.and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let r = match args.get(1).map(|x| x.as_str()) {
        Some("--do-install") if args.len() >= 6 => {
            do_install(Path::new(&args[2]), arg_flag(&args[3]), arg_flag(&args[4]), arg_flag(&args[5]))
        }
        Some("--do-uninstall") if args.len() >= 4 => do_uninstall(Path::new(&args[2]), arg_flag(&args[3])),
        Some("--do-update") if args.len() >= 4 => do_update(Path::new(&args[2]), arg_flag(&args[3])),
        _ => return None,
    };
    Some(match r {
        Ok(()) => 0,
        Err(e) => {
            if let Some(f) = result {
                let _ = fs::write(f, e);
            }
            1
        }
    })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = headless(&args) {
        std::process::exit(code);
    }
    // Kennzeichen in der .exe behalten (black_box: sonst entfernt es der Compiler als unbenutzt)
    std::hint::black_box(&WEB_UPDATE);
    if args.iter().any(|a| a == "--update") {
        std::process::exit(update_window(args));
    }
    GERMAN.store(system_german(), Ordering::Relaxed);
    let me = std::env::current_exe().unwrap_or_default();
    // Arbeitsordner nie im Programmordner (sonst lässt er sich beim Deinstallieren nicht löschen)
    let _ = std::env::set_current_dir(std::env::temp_dir());
    let mut cleanup: Vec<PathBuf> = Vec::new();
    // Deinstallation: Argument --uninstall (Eintrag unter „Apps“) oder direkt als uninstall.exe gestartet
    let un_mode = args.iter().any(|a| a == "--uninstall")
        || me.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case(UNINSTALL_NAME)).unwrap_or(false);
    let mut dir = me.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    if un_mode {
        // --uninstall --dir <Ordner>: läuft bereits als Kopie im Temp-Ordner
        if let Some(i) = args.iter().position(|a| a == "--dir") {
            dir = args.get(i + 1).map(PathBuf::from).unwrap_or(dir);
            cleanup.push(me.clone());
        } else {
            // aus dem Programmordner gestartet: Kopie im Temp-Ordner starten, damit der Ordner gelöscht werden kann
            let tmp = std::env::temp_dir().join(format!("KED_uninstall_{}.exe", std::process::id()));
            if fs::copy(&me, &tmp).is_ok()
                && Command::new(&tmp)
                    .arg("--uninstall")
                    .arg("--dir")
                    .arg(&dir)
                    .current_dir(std::env::temp_dir())
                    .spawn()
                    .is_ok()
            {
                return;
            }
        }
    }
    if !single::acquire() {
        single::focus_other();
        return;
    }
    let webview = std::env::temp_dir().join(format!("KED_Setup_webview_{}", std::process::id()));
    cleanup.insert(0, webview.clone());
    tauri::Builder::default()
        .manage(Mode { uninstall: un_mode, update: false, version: VERSION.into(), dir })
        .setup(move |app| {
            if let Some(cfg) = app.config().app.windows.iter().find(|w| w.label == "main").cloned() {
                let mut cfg = cfg;
                if un_mode {
                    cfg.title = window_title(true);
                }
                tauri::WebviewWindowBuilder::from_config(app.handle(), &cfg)?.data_directory(webview.clone()).build()?;
            }
            Ok(())
        })
        .on_window_event(keep_open)
        .invoke_handler(tauri::generate_handler![info, kicad_check, open_kicad_download, pick_folder, running, close_app, install, uninstall, open_folder, fit_height, set_lang, quit])
        .build(tauri::generate_context!())
        .expect("Setup konnte nicht gestartet werden")
        .run(move |_, e| {
            if let tauri::RunEvent::Exit = e {
                // als normaler Benutzer starten (nicht mit den Administratorrechten des Setups)
                if let Some(exe) = LAUNCH.lock().ok().and_then(|mut l| l.take()) {
                    let _ = Command::new("explorer.exe").arg(&exe).spawn();
                }
                delete_later(&cleanup);
            }
        });
}
