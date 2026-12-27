// Bauteil mit KI anlegen, Teil 13: Ollama auf dem eigenen PC starten.
// Antwortet Ollama nicht, startet das Programm den Server unsichtbar („ollama.exe serve“, ohne Fenster und ohne Symbol neben der
// Uhr). Er läuft danach weiter, auch über das Ende dieses Programms hinaus, damit andere Programme ihn nutzen können. Öffnet der
// Nutzer später die Oberfläche von Ollama, ersetzt sie den Server durch ihren eigenen.
use crate::ai::{err, AiError};
use crate::env;
use serde_json::Value;
use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

pub(crate) const PORT: u16 = 11434;
const SERVER: &str = "ollama.exe";
const APP: &str = "ollama app.exe"; // Fenster und Symbol neben der Uhr; es startet einen beendeten Server neu
const START_MAX: Duration = Duration::from_secs(60);
const APP_WAIT: Duration = Duration::from_secs(10); // so lange darf ein schon laufendes „ollama app.exe“ seinen Server selbst starten

// nie zweimal gleichzeitig starten
static GATE: Mutex<()> = Mutex::new(());
// vom Programm gestarteter Server
static OWN: Mutex<Option<Child>> = Mutex::new(None);

fn own() -> MutexGuard<'static, Option<Child>> {
    OWN.lock().unwrap_or_else(|e| e.into_inner())
}

// Läuft der hier gestartete Server noch?
fn alive() -> bool {
    let mut g = own();
    let on = g.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None)));
    if !on {
        *g = None;
    }
    on
}

pub(crate) fn base(port: u16) -> String {
    format!("http://127.0.0.1:{}", port)
}

fn http(limit: Duration) -> Option<reqwest::Client> {
    reqwest::Client::builder().no_proxy().connect_timeout(Duration::from_secs(1)).timeout(limit).build().ok()
}

async fn get(port: u16, path: &str) -> Option<Value> {
    let r = http(Duration::from_secs(3))?.get(format!("{}{}", base(port), path)).send().await.ok()?;
    serde_json::from_str(&r.text().await.ok()?).ok()
}

async fn answers(port: u16) -> bool {
    get(port, "/api/version").await.is_some_and(|v| v["version"].is_string())
}

// Server bereitstellen. Bricht der Nutzer ab, endet das Warten sofort; der Server startet weiter.
pub(crate) async fn ensure(port: u16, exe: Option<PathBuf>, log: &dyn Fn(String)) -> Result<(), AiError> {
    let _gate = loop {
        match GATE.try_lock() {
            Ok(g) => break g,
            Err(TryLockError::Poisoned(e)) => break e.into_inner(),
            Err(TryLockError::WouldBlock) => tokio::time::sleep(Duration::from_millis(100)).await,
        }
    };
    if answers(port).await {
        return Ok(());
    }
    if running(APP) {
        let start = Instant::now();
        while start.elapsed() < APP_WAIT {
            tokio::time::sleep(Duration::from_millis(500)).await;
            if answers(port).await {
                return Ok(());
            }
        }
    }
    let file = std::env::temp_dir().join("KED_ollama.log");
    // Nach einem Abbruch kann der eigene Server noch beim Starten sein
    if !alive() {
        let exe = exe.or_else(find).ok_or_else(|| err("local_missing", ""))?;
        log("Startet Ollama im Hintergrund".into());
        *own() = Some(start(port, &exe, &file).map_err(|e| err("local_off", e))?);
    }
    let begin = Instant::now();
    while begin.elapsed() < START_MAX {
        if answers(port).await {
            return Ok(());
        }
        if !alive() {
            // ein anderer Server war schneller
            if answers(port).await {
                return Ok(());
            }
            return Err(err("local_off", last_line(&file)));
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    Err(err("local_off", last_line(&file)))
}

fn start(port: u16, exe: &Path, file: &Path) -> Result<Child, String> {
    let out = fs::File::create(file).map_err(|e| format!("{}: {}", file.display(), e))?;
    let two = out.try_clone().map_err(|e| e.to_string())?;
    let mut cmd = Command::new(exe);
    cmd.arg("serve").env("OLLAMA_HOST", format!("127.0.0.1:{}", port)).stdin(Stdio::null()).stdout(out).stderr(two);
    if let Some(d) = exe.parent() {
        cmd.current_dir(d);
    }
    // Die Einstellungen von Ollama kennt nur dessen Oberfläche. Andere Programme sollen den Server so vorfinden, als hätte sie ihn gestartet
    let set = |name: &str| sqlite_text(&env::env_path("LOCALAPPDATA")?.join("Ollama").join("db.sqlite"), &format!("SELECT {} FROM settings", name)).filter(|v| v != "0");
    if let Some(d) = set("models").filter(|d| Path::new(d).is_dir()) {
        cmd.env("OLLAMA_MODELS", d);
    }
    if set("expose").is_some() {
        cmd.env("OLLAMA_HOST", format!("0.0.0.0:{}", port));
    }
    if set("browser").is_some() {
        cmd.env("OLLAMA_ORIGINS", "*");
    }
    if let Some(n) = set("context_length") {
        cmd.env("OLLAMA_CONTEXT_LENGTH", n);
    }
    env::no_window(&mut cmd).spawn().map_err(|e| format!("{}: {}", exe.display(), e))
}

fn last_line(file: &Path) -> String {
    let t = fs::read(file).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
    t.lines().rev().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(300).collect()
}

fn find() -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = [("LOCALAPPDATA", "Programs\\Ollama"), ("ProgramFiles", "Ollama")].into_iter().filter_map(|(v, d)| env::env_path(v).map(|p| p.join(d))).collect();
    dirs.extend(std::env::var_os("PATH").iter().flat_map(std::env::split_paths));
    dirs.into_iter().filter(|d| d.is_absolute()).map(|d| d.join(SERVER)).find(|p| p.is_file())
}

// ================================================================== Windows
type Handle = *mut c_void;

#[repr(C)]
struct Entry {
    size: u32,
    usage: u32,
    pid: u32,
    heap: usize,
    module: u32,
    threads: u32,
    parent: u32,
    priority: i32,
    flags: u32,
    name: [u16; 260],
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
    fn Process32FirstW(h: Handle, e: *mut Entry) -> i32;
    fn Process32NextW(h: Handle, e: *mut Entry) -> i32;
    fn CloseHandle(h: Handle) -> i32;
    fn LoadLibraryExW(name: *const u16, file: Handle, flags: u32) -> Handle;
    fn GetProcAddress(m: Handle, name: *const u8) -> *mut c_void;
}
// Läuft ein Programm mit diesem Namen?
fn running(name: &str) -> bool {
    let mut hit = false;
    unsafe {
        let h = CreateToolhelp32Snapshot(2, 0); // TH32CS_SNAPPROCESS
        if h as isize == -1 {
            return false;
        }
        let mut e: Entry = std::mem::zeroed();
        e.size = std::mem::size_of::<Entry>() as u32;
        let mut more = Process32FirstW(h, &mut e);
        while more != 0 && !hit {
            let n = e.name.iter().position(|c| *c == 0).unwrap_or(e.name.len());
            hit = String::from_utf16_lossy(&e.name[..n]).eq_ignore_ascii_case(name);
            more = Process32NextW(h, &mut e);
        }
        CloseHandle(h);
    }
    hit
}

// erster Wert einer Abfrage, gelesen mit dem SQLite von Windows; None: Datei, Tabelle oder Wert fehlt
fn sqlite_text(db: &Path, sql: &str) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    if !db.is_file() {
        return None;
    }
    type Db = *mut c_void;
    let wide: Vec<u16> = std::ffi::OsStr::new("winsqlite3.dll").encode_wide().chain([0]).collect();
    let (file, sql) = (std::ffi::CString::new(db.to_str()?).ok()?, std::ffi::CString::new(sql).ok()?);
    unsafe {
        let m = LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), 0x800); // nur aus dem Systemordner
        if m.is_null() {
            return None;
        }
        let f = |name: &str| Some(GetProcAddress(m, name.as_ptr())).filter(|p| !p.is_null());
        let open: extern "system" fn(*const i8, *mut Db, i32, *const i8) -> i32 = std::mem::transmute(f("sqlite3_open_v2\0")?);
        let prepare: extern "system" fn(Db, *const i8, i32, *mut Db, *mut *const i8) -> i32 = std::mem::transmute(f("sqlite3_prepare_v2\0")?);
        let step: extern "system" fn(Db) -> i32 = std::mem::transmute(f("sqlite3_step\0")?);
        let text: extern "system" fn(Db, i32) -> *const i8 = std::mem::transmute(f("sqlite3_column_text\0")?);
        let finalize: extern "system" fn(Db) -> i32 = std::mem::transmute(f("sqlite3_finalize\0")?);
        let close: extern "system" fn(Db) -> i32 = std::mem::transmute(f("sqlite3_close\0")?);
        let (mut c, mut q): (Db, Db) = (std::ptr::null_mut(), std::ptr::null_mut());
        let mut out = None;
        // SQLITE_OPEN_READONLY; SQLITE_ROW ist 100
        if open(file.as_ptr(), &mut c, 1, std::ptr::null()) == 0 && prepare(c, sql.as_ptr(), -1, &mut q, std::ptr::null_mut()) == 0 && step(q) == 100 {
            let t = text(q, 0);
            if !t.is_null() {
                out = Some(std::ffi::CStr::from_ptr(t).to_string_lossy().trim().to_string()).filter(|t| !t.is_empty());
            }
        }
        finalize(q);
        close(c);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    const FAKE: &str = "KED_FAKE_OLLAMA";

    // Kein eigener Test: Als „ollama.exe serve“ kopiert ist dieses Testprogramm der nachgestellte Server, denn „serve“ wählt
    // genau diese Funktion aus.
    #[test]
    fn fake_serve() {
        if std::env::var(FAKE).is_err() {
            return;
        }
        let l = std::net::TcpListener::bind(std::env::var("OLLAMA_HOST").unwrap()).unwrap();
        for s in l.incoming().take(500) {
            let Ok(mut s) = s else { continue };
            let _ = s.read(&mut [0u8; 4096]);
            let body = r#"{"version":"0.40.26"}"#;
            let _ = write!(s, "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}", body.len(), body);
        }
    }

    fn run<T>(f: impl std::future::Future<Output = T>) -> T {
        crate::ai::runtime().unwrap().block_on(f)
    }

    #[test]
    fn ollama_starts_in_the_background_and_keeps_running() {
        // Läuft auf diesem PC die Oberfläche von Ollama, wartet ensure() auf deren Server
        if running(APP) {
            return;
        }
        let dir = std::env::temp_dir().join(format!("ked_ollama_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join(SERVER);
        fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();

        // startet nicht: Das nachgestellte Programm endet sofort
        let e = run(ensure(port, Some(exe.clone()), &|_| {})).err().unwrap();
        assert_eq!(e.code, "local_off");

        std::env::set_var(FAKE, "1");
        // Abbruch während des Starts, danach kein zweiter Server
        let log = Mutex::new(0);
        let _ = run(async { tokio::time::timeout(Duration::from_millis(1), ensure(port, Some(exe.clone()), &|_| *log.lock().unwrap() += 1)).await });
        run(ensure(port, Some(exe.clone()), &|_| *log.lock().unwrap() += 1)).map_err(|e| e.detail).unwrap();
        assert_eq!(*log.lock().unwrap(), 1);
        std::env::remove_var(FAKE);
        assert!(alive() && run(answers(port)));
        // läuft schon: nichts zu tun
        run(ensure(port, Some(exe.clone()), &|_| panic!("startet doppelt"))).map_err(|e| e.detail).unwrap();
        // Der Server hängt nicht am Programm
        let mut c = own().take().unwrap();
        assert!(run(answers(port)));
        c.kill().unwrap();
        c.wait().unwrap();
        assert!(!run(answers(port)));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn models_folder_comes_from_the_settings_of_ollama() {
        assert_eq!(sqlite_text(Path::new("C:\\gibt es nicht\\db.sqlite"), "SELECT 1"), None);
        // kleinste Datenbank: settings(models) mit einem Eintrag
        let f = std::env::temp_dir().join(format!("ked_db_{}.sqlite", std::process::id()));
        fs::write(&f, include_bytes!("../testdata/ollama_settings.sqlite")).unwrap();
        let dll = env::env_path("SystemRoot").unwrap().join("System32\\winsqlite3.dll");
        if dll.is_file() {
            assert_eq!(sqlite_text(&f, "SELECT models FROM settings").as_deref(), Some("D:\\KI\\Modelle ä"));
            assert_eq!(sqlite_text(&f, "SELECT nichts FROM settings"), None);
        }
        let _ = fs::remove_file(f);
    }
}
