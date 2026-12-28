// Library über GitHub laden und hochladen, ohne git.exe: Laden als ZIP eines Commits, Hochladen über die Git-Daten-API
// (ein Commit mit allen Änderungen). Verwaltet werden nur die Ordner in DIRS und die Dateien in ROOT_FILES; alles andere
// im Bibliotheksordner und im Repository bleibt unberührt, auch ein Ordner .git.
//   Laden:     erst vollständig herunterladen, prüfen und zusammenstellen, dann die Ordner tauschen. Der bisherige Stand
//              kommt in den Windows-Papierkorb.
//   Hochladen: erst ein Plan (neu, geändert, gelöscht), geschrieben wird nur dieser Plan und nur auf den Commit, gegen
//              den er berechnet wurde. Preise und Lagerbestände der Lieferanten werden nicht hochgeladen.
//   Anmeldung: im Browser über den Git Credential Manager (Git für Windows) oder mit einem Zugriffstoken, das wie die
//              anderen Schlüssel verschlüsselt gespeichert wird. Der Token geht nur an api.github.com.
use crate::{env, extra, libedit, library};
use base64::Engine;
use reqwest::{Method, StatusCode};
use serde::Serialize;
use serde_json::{json, Map, Value};
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const DIRS: [&str; 6] = ["symbols", "footprints", "3dmodels", "datasheets", "templates", "drawing_sheets"];
const ROOT_FILES: [&str; 2] = ["README.md", "LICENSE"];
const API: &str = "https://api.github.com";
const STAGE: &str = ".ked_github"; // Arbeitsordner im Bibliotheksordner, damit das Tauschen nur Umbenennen ist
const MAX_ZIP: u64 = 1 << 30;
const MAX_UNPACKED: u64 = 4 << 30;
const MAX_FILE: usize = 95 << 20; // GitHub nimmt höchstens 100 MB pro Datei
const TREE_CHUNK: usize = 2 << 20;
const CANCELLED: &str = "CANCELLED";

static BUSY: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
static IMPORT: AtomicBool = AtomicBool::new(false);

pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

// Wird die Library gerade ausgetauscht? Solange startet kein Werkzeug (Hochladen liest nur und stört nicht)
pub fn importing() -> bool {
    IMPORT.load(Ordering::SeqCst)
}

struct Running;

impl Running {
    fn start() -> Result<Running, String> {
        if BUSY.swap(true, Ordering::SeqCst) {
            return Err("Es läuft schon ein Abgleich mit GitHub.".into());
        }
        CANCEL.store(false, Ordering::SeqCst);
        Ok(Running)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        IMPORT.store(false, Ordering::SeqCst);
        BUSY.store(false, Ordering::SeqCst);
    }
}

fn check_cancel() -> Result<(), String> {
    if CANCEL.load(Ordering::SeqCst) { Err(CANCELLED.into()) } else { Ok(()) }
}

#[derive(Serialize, Clone, Default)]
pub struct Progress {
    pub text: String,
    pub done: u64,
    pub total: u64, // 0: unbekannt
}

pub type Report<'a> = &'a dyn Fn(Progress);

fn say(r: Report, text: &str, done: u64, total: u64) {
    r(Progress { text: text.into(), done, total });
}

// ================================================================== Adresse
#[derive(Clone, Debug, PartialEq)]
pub struct Repo {
    pub owner: String,
    pub name: String,
    pub branch: String, // leer: Standard-Branch
}

impl Repo {
    fn full(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }
}

// „https://github.com/<Besitzer>/<Repo>“, auch mit .git oder /tree/<Branch>, oder „<Besitzer>/<Repo>“
pub fn parse_url(url: &str) -> Result<Repo, String> {
    let t = url.trim().split(['?', '#']).next().unwrap_or("");
    let t = t.strip_prefix("https://").or_else(|| t.strip_prefix("http://")).unwrap_or(t);
    let t = t.strip_prefix("www.").unwrap_or(t);
    let web = t.strip_prefix("github.com/");
    let p: Vec<&str> = web.unwrap_or(t).split('/').filter(|x| !x.is_empty()).collect();
    let ok = |s: &str| !s.is_empty() && !s.starts_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    let name = p.get(1).map(|n| n.trim_end_matches(".git")).unwrap_or("");
    let bad = || format!("Ungültige Repository-Adresse: {} (erwartet: https://github.com/<Besitzer>/<Repository>)", url.trim());
    if p.len() < 2 || !ok(p[0]) || !ok(name) || web.is_none() && p.len() != 2 {
        return Err(bad());
    }
    let branch = match p.get(2) {
        None => String::new(),
        Some(&"tree") if p.len() > 3 => p[3..].join("/"),
        Some(_) => return Err(bad()),
    };
    if branch.chars().any(|c| c.is_control() || c.is_whitespace() || "?#%\\^~:*[".contains(c)) || branch.contains("..") {
        return Err(bad());
    }
    Ok(Repo { owner: p[0].into(), name: name.into(), branch })
}

// ================================================================== Verbindung
struct Github {
    http: reqwest::Client,
    rt: tokio::runtime::Runtime,
    base: String,
    token: Option<String>,
}

#[derive(Debug)]
struct Fail {
    status: u16, // 0: keine Antwort
    text: String,
}

impl From<Fail> for String {
    fn from(f: Fail) -> String {
        f.text
    }
}

fn net(e: reqwest::Error) -> Fail {
    let mut t = e.to_string();
    let mut s = std::error::Error::source(&e);
    while let Some(x) = s {
        t = x.to_string();
        s = x.source();
    }
    Fail { status: 0, text: format!("Keine Verbindung zu GitHub: {}", t) }
}

impl Github {
    fn new(base: &str, token: Option<String>) -> Result<Github, String> {
        let b = reqwest::Client::builder().user_agent("KiCadEngineeringDesktop").connect_timeout(Duration::from_secs(20)).read_timeout(Duration::from_secs(90));
        #[cfg(test)]
        let b = b.no_proxy();
        Ok(Github {
            http: b.build().map_err(|e| net(e).text)?,
            rt: tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?,
            base: base.trim_end_matches('/').into(),
            token,
        })
    }

    fn request(&self, m: Method, path: &str) -> reqwest::RequestBuilder {
        let q = self.http.request(m, format!("{}{}", self.base, path)).header("Accept", "application/vnd.github+json").header("X-GitHub-Api-Version", "2022-11-28");
        match &self.token {
            Some(t) => q.bearer_auth(t),
            None => q,
        }
    }

    // Eine Anfrage; bei einem kurzen Limit von GitHub wird gewartet und wiederholt
    fn call(&self, m: Method, path: &str, body: Option<&Value>, r: Report) -> Result<Value, Fail> {
        let text = |t: String| Fail { status: 0, text: t };
        for round in 0.. {
            check_cancel().map_err(text)?;
            let mut q = self.request(m.clone(), path);
            if let Some(b) = body {
                q = q.header("Content-Type", "application/json").body(b.to_string());
            }
            let sent = self.rt.block_on(async {
                let a = q.send().await?;
                let (s, h) = (a.status(), a.headers().clone());
                Ok::<_, reqwest::Error>((s, h, a.bytes().await?))
            });
            let (status, head, bytes) = match sent {
                Ok(x) => x,
                // nur Lesen ist ohne Risiko wiederholbar
                Err(e) if round < 2 && m == Method::GET => {
                    let _ = e;
                    std::thread::sleep(Duration::from_secs(1));
                    continue;
                }
                Err(e) => return Err(net(e)),
            };
            let v: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            if status.is_success() {
                return Ok(v);
            }
            let msg = v["message"].as_str().unwrap_or("").to_string();
            let num = |k: &str| head.get(k).and_then(|x| x.to_str().ok()).and_then(|x| x.parse::<u64>().ok());
            let limited = num("x-ratelimit-remaining") == Some(0) || num("retry-after").is_some() || msg.to_lowercase().contains("rate limit");
            if (status == StatusCode::FORBIDDEN || status == StatusCode::TOO_MANY_REQUESTS) && limited {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                let wait = num("retry-after").or_else(|| num("x-ratelimit-reset").filter(|_| num("x-ratelimit-remaining") == Some(0)).map(|t| t.saturating_sub(now) + 1)).unwrap_or(60);
                if wait > 900 || round >= 8 {
                    return Err(Fail { status: status.as_u16(), text: format!("Das Anfragelimit von GitHub ist erreicht. Bitte in {} Minuten erneut versuchen.", wait.div_ceil(60)) });
                }
                for left in (1..=wait).rev() {
                    say(r, &format!("GitHub begrenzt die Anfragen, weiter in {} s", left), 0, 0);
                    std::thread::sleep(Duration::from_secs(1));
                    check_cancel().map_err(text)?;
                }
                continue;
            }
            let t = match status.as_u16() {
                401 => "GitHub hat die Anmeldung abgelehnt. Bitte in den Einstellungen neu anmelden.".into(),
                403 => format!("Das Konto darf das auf GitHub nicht: {}", msg),
                404 => "Das Repository wurde auf GitHub nicht gefunden. Ist es privat, bitte zuerst anmelden.".into(),
                n => format!("GitHub meldet einen Fehler ({}): {}", n, msg),
            };
            return Err(Fail { status: status.as_u16(), text: t });
        }
        unreachable!()
    }

    fn get(&self, path: &str, r: Report) -> Result<Value, Fail> {
        self.call(Method::GET, path, None, r)
    }

    fn download(&self, path: &str, r: Report) -> Result<Vec<u8>, String> {
        check_cancel()?;
        let text = "Library wird heruntergeladen";
        say(r, text, 0, 0);
        self.rt.block_on(async {
            // die Weiterleitung geht an einen anderen Host, dorthin schickt reqwest den Token nicht mit
            let mut a = self.request(Method::GET, path).send().await.map_err(|e| net(e).text)?;
            if !a.status().is_success() {
                return Err(format!("GitHub meldet einen Fehler ({}): {}", a.status().as_u16(), "ZIP"));
            }
            let total = a.content_length().unwrap_or(0);
            let (mut out, mut shown) = (Vec::new(), 0u64);
            while let Some(c) = a.chunk().await.map_err(|e| net(e).text)? {
                check_cancel()?;
                out.extend_from_slice(&c);
                let n = out.len() as u64;
                if n > MAX_ZIP {
                    return Err("Das Repository ist zu groß (mehr als 1 GB).".into());
                }
                if n - shown > 500_000 {
                    shown = n;
                    say(r, text, n, total);
                }
            }
            Ok(out)
        })
    }
}

// Repository und Stand seines Branches. sha ist leer, wenn das Repository noch leer ist
struct Head {
    repo: Repo,
    sha: String,
    private: bool,
}

fn head(g: &Github, repo: &Repo, r: Report) -> Result<Head, String> {
    let v = g.get(&format!("/repos/{}", repo.full()), r)?;
    let mut repo = repo.clone();
    // Schreibweise von GitHub und Ziel einer Umbenennung übernehmen
    if let Some((o, n)) = v["full_name"].as_str().and_then(|x| x.split_once('/')) {
        (repo.owner, repo.name) = (o.into(), n.into());
    }
    if repo.branch.is_empty() {
        repo.branch = v["default_branch"].as_str().unwrap_or("main").into();
    }
    let sha = match g.get(&format!("/repos/{}/git/ref/heads/{}", repo.full(), repo.branch), r) {
        Ok(x) => x["object"]["sha"].as_str().unwrap_or("").to_string(),
        Err(f) if f.status == 409 => String::new(),
        Err(f) if f.status == 404 => {
            // ohne einen einzigen Branch ist das Repository leer
            let b = g.get(&format!("/repos/{}/branches?per_page=1", repo.full()), r)?;
            if b.as_array().is_some_and(|a| !a.is_empty()) {
                return Err(format!("Den Branch „{}“ gibt es in {} nicht.", repo.branch, repo.full()));
            }
            String::new()
        }
        Err(f) => return Err(f.text),
    };
    Ok(Head { repo, sha, private: v["private"].as_bool().unwrap_or(false) })
}

// ================================================================== Anmeldung
#[derive(Serialize, Default)]
pub struct Account {
    pub user: String,   // leer: nicht angemeldet
    pub method: String, // browser oder token
    pub git: bool,      // Git für Windows ist da, die Anmeldung im Browser geht
}

pub fn account() -> Account {
    let get = |k: &str| env::get_setting(k).unwrap_or_default();
    let mut c = Command::new(extra::git_exe());
    c.arg("--version").stdin(Stdio::null());
    let git = env::no_window(&mut c).output().map(|o| o.status.success()).unwrap_or(false);
    Account { user: get("GitHubUser"), method: get("GitHubAuth"), git }
}

// git credential <action> mit dem Git Credential Manager. Beim Anmelden öffnet er den Browser; das kann dauern
fn credential(action: &str, input: &str, interactive: bool) -> Result<String, String> {
    let mut c = Command::new(extra::git_exe());
    c.args(["-c", "credential.helper=", "-c", "credential.helper=manager", "credential", action])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", "")
        .env("SSH_ASKPASS", "")
        .env("GCM_INTERACTIVE", if interactive { "1" } else { "0" })
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut p = env::no_window(&mut c).spawn().map_err(|_| "Git für Windows wurde nicht gefunden. Bitte installieren oder mit einem Zugriffstoken anmelden.".to_string())?;
    if let Some(mut i) = p.stdin.take() {
        let _ = i.write_all(input.as_bytes());
    }
    let until = std::time::Instant::now() + Duration::from_secs(if interactive { 300 } else { 30 });
    loop {
        match p.try_wait().map_err(|e| e.to_string())? {
            Some(st) => {
                let mut out = String::new();
                if let Some(mut o) = p.stdout.take() {
                    let _ = o.read_to_string(&mut out);
                }
                return if st.success() { Ok(out) } else { Err("Die Anmeldung im Browser wurde nicht abgeschlossen.".into()) };
            }
            None if CANCEL.load(Ordering::SeqCst) || std::time::Instant::now() > until => {
                let _ = p.kill();
                let _ = p.wait();
                check_cancel()?;
                return Err("Die Anmeldung im Browser wurde nicht abgeschlossen.".into());
            }
            None => std::thread::sleep(Duration::from_millis(150)),
        }
    }
}

fn field(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

const ASK: &str = "protocol=https\nhost=github.com\n";

// gespeicherte Anmeldung; None: nicht angemeldet
fn token() -> Result<Option<String>, String> {
    let user = env::get_setting("GitHubUser").unwrap_or_default();
    if user.is_empty() {
        return Ok(None);
    }
    let lost = || "Die Anmeldung bei GitHub ist nicht mehr lesbar. Bitte in den Einstellungen neu anmelden.".to_string();
    if env::get_setting("GitHubAuth").as_deref() == Some("token") {
        return env::get_secret("GitHubToken").map(|t| Some(t.trim().to_string())).ok_or_else(lost);
    }
    let out = credential("fill", &format!("{}username={}\n\n", ASK, user), false).map_err(|e| if e == CANCELLED { e } else { lost() })?;
    field(&out, "password").map(Some).ok_or_else(lost)
}

fn need_token() -> Result<Option<String>, String> {
    match token()? {
        None => Err("Bitte zuerst bei GitHub anmelden.".into()),
        t => Ok(t),
    }
}

fn user_of(token: &str) -> Result<String, Fail> {
    let g = Github::new(API, Some(token.into())).map_err(|text| Fail { status: 0, text })?;
    let v = g.get("/user", &|_| {})?;
    v["login"].as_str().map(String::from).ok_or(Fail { status: 0, text: "GitHub nennt kein Konto zu dieser Anmeldung.".into() })
}

// given: Zugriffstoken; leer: Anmeldung im Browser
pub fn login(given: &str) -> Result<String, String> {
    let _run = Running::start()?;
    let given = given.trim();
    if !given.is_empty() {
        if !given.chars().all(|c| c.is_ascii_graphic()) {
            return Err("Der Zugriffstoken ist ungültig.".into());
        }
        let user = user_of(given).map_err(|f| if f.status == 401 { "Der Zugriffstoken ist ungültig.".to_string() } else { f.text })?;
        env::set_secret("GitHubToken", given)?;
        env::set_setting("GitHubAuth", "token");
        env::set_setting("GitHubUser", &user);
        return Ok(user);
    }
    for again in [false, true] {
        let out = credential("fill", &format!("{}\n", ASK), true)?;
        let pass = field(&out, "password").ok_or("Die Anmeldung im Browser wurde nicht abgeschlossen.")?;
        let whole = format!("{}\n\n", out.trim_end());
        match user_of(&pass) {
            Ok(user) => {
                // unter dem Namen des Kontos merken, damit die Anmeldung beim nächsten Mal ohne Fenster geht
                let _ = credential("approve", &format!("{}username={}\npassword={}\n\n", ASK, user, pass), false);
                env::set_secret("GitHubToken", "")?;
                env::set_setting("GitHubAuth", "browser");
                env::set_setting("GitHubUser", &user);
                return Ok(user);
            }
            // abgelaufene Anmeldung verwerfen und einmal neu fragen
            Err(f) if f.status == 401 && !again => {
                let _ = credential("reject", &whole, false);
            }
            Err(f) => return Err(f.text),
        }
    }
    Err("Die Anmeldung im Browser wurde nicht abgeschlossen.".into())
}

// vergisst nur die Anmeldung dieses Programms; Git auf diesem PC bleibt angemeldet
pub fn logout() {
    for k in ["GitHubToken", "GitHubAuth", "GitHubUser"] {
        env::set_setting(k, "");
    }
}

#[derive(Serialize)]
pub struct RepoRow {
    pub name: String,
    pub private: bool,
}

// Repositories, in die das Konto schreiben darf, zuletzt benutzte zuerst
pub fn repos() -> Result<Vec<RepoRow>, String> {
    list_repos(&Github::new(API, need_token()?)?)
}

fn list_repos(g: &Github) -> Result<Vec<RepoRow>, String> {
    let mut out = Vec::new();
    for page in 1..=10 {
        let v = g.get(&format!("/user/repos?per_page=100&sort=pushed&page={}", page), &|_| {})?;
        let a = v.as_array().cloned().unwrap_or_default();
        out.extend(a.iter().filter(|x| x["permissions"]["push"].as_bool() == Some(true) && x["archived"].as_bool() != Some(true)).filter_map(|x| Some(RepoRow { name: x["full_name"].as_str()?.into(), private: x["private"].as_bool().unwrap_or(false) })));
        if a.len() < 100 {
            break;
        }
    }
    Ok(out)
}

// ================================================================== Zuletzt abgeglichener Stand
// Einstellung GitHubSync: { "<Repository>#<Branch>|<Bibliotheksordner>": "<Commit>" }
fn sync_key(repo: &Repo, lib: &Path) -> String {
    format!("{}#{}|{}", repo.full().to_lowercase(), repo.branch, lib.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase())
}

// im Test nicht in den Einstellungen des angemeldeten Benutzers
#[cfg(test)]
static SYNC: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn sync_map() -> Map<String, Value> {
    #[cfg(test)]
    let t = Some(SYNC.lock().unwrap().clone());
    #[cfg(not(test))]
    let t = env::get_setting("GitHubSync");
    t.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn remember(repo: &Repo, lib: &Path, sha: &str) {
    let mut m = sync_map();
    m.insert(sync_key(repo, lib), sha.into());
    let t = Value::Object(m).to_string();
    #[cfg(test)]
    {
        *SYNC.lock().unwrap() = t;
    }
    #[cfg(not(test))]
    env::set_setting("GitHubSync", &t);
}

// ================================================================== Dateien der Library
// Sicherungs-, Sperr- und Zwischendateien von KiCad und diesem Programm gehören nicht zur Library
fn junk(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with('.') || n.starts_with("_autosave-") || n.ends_with(".bak") || n.ends_with("-bak") || n.ends_with('~') || n.ends_with(".lck") || n.ends_with("-backups") || n.ends_with(".ked-neu") || ["fp-info-cache", "thumbs.db", "desktop.ini"].contains(&n.as_str())
}

fn walk(dir: &Path, rel: &str, out: &mut BTreeMap<String, PathBuf>) -> Result<(), String> {
    for e in fs::read_dir(dir).map_err(|e| format!("{}: {}", dir.display(), e))? {
        let e = e.map_err(|e| format!("{}: {}", dir.display(), e))?;
        let name = e.file_name().to_string_lossy().to_string();
        if junk(&name) {
            continue;
        }
        let r = format!("{}/{}", rel, name);
        let t = e.file_type().map_err(|e| e.to_string())?;
        if t.is_dir() {
            walk(&e.path(), &r, out)?;
        } else if t.is_file() {
            out.insert(r, e.path());
        }
    }
    Ok(())
}

// alle Dateien der Library: Pfad mit „/“ -> Datei
fn local_files(lib: &Path) -> Result<BTreeMap<String, PathBuf>, String> {
    let mut m = BTreeMap::new();
    for d in DIRS {
        if lib.join(d).is_dir() {
            walk(&lib.join(d), d, &mut m)?;
        }
    }
    for f in ROOT_FILES {
        if lib.join(f).is_file() {
            m.insert(f.into(), lib.join(f));
        }
    }
    Ok(m)
}

fn is_binary(path: &str, b: &[u8]) -> bool {
    let p = path.to_lowercase();
    [".step", ".stp", ".wrl", ".pdf"].iter().any(|x| p.ends_with(x)) || b[..b.len().min(8000)].contains(&0)
}

fn lf(b: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(b.len());
    for (i, c) in b.iter().enumerate() {
        if *c != b'\r' || b.get(i + 1) != Some(&b'\n') {
            o.push(*c);
        }
    }
    o
}

// Werte der Felder Price… und Stock… leeren, die Felder bleiben (wie .gitfilters im Library-Repository)
fn strip_supplier(t: &str) -> String {
    t.split_inclusive('\n')
        .map(|l| {
            let s = l.trim_start_matches([' ', '\t']);
            if !["(property \"Price", "(property \"Stock"].iter().any(|k| s.starts_with(k)) {
                return l.to_string();
            }
            let base = l.len() - s.len() + "(property \"".len();
            let Some(a) = l[base..].find("\" \"").map(|i| base + i + 3) else { return l.to_string() };
            match l[a..].find('"') {
                Some(z) => format!("{}{}", &l[..a], &l[a + z..]),
                None => l.to_string(),
            }
        })
        .collect()
}

// Inhalt, wie er im Repository steht: Textdateien mit LF, Symbole ohne Preise und Lagerbestände
fn repo_bytes(path: &str, b: Vec<u8>) -> Vec<u8> {
    if is_binary(path, &b) {
        return b;
    }
    let b = lf(&b);
    if path.to_lowercase().ends_with(".kicad_sym") {
        if let Ok(t) = std::str::from_utf8(&b) {
            return strip_supplier(t).into_bytes();
        }
    }
    b
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

// Nummer, unter der Git diesen Inhalt führt
fn blob_sha(b: &[u8]) -> String {
    let mut h = Sha1::new();
    h.update(format!("blob {}\0", b.len()).as_bytes());
    h.update(b);
    hex(&h.finalize())
}

fn managed(path: &str) -> bool {
    ROOT_FILES.contains(&path) || path.split_once('/').is_some_and(|(d, rest)| DIRS.contains(&d) && !rest.split('/').any(junk))
}

// ================================================================== Hochladen
#[derive(Serialize, Default)]
pub struct Plan {
    pub repo: String,
    pub branch: String,
    pub head: String,
    pub private: bool,
    pub added: Vec<String>,
    pub changed: Vec<String>,
    pub deleted: Vec<String>,
    pub moved_on: bool, // auf GitHub liegt ein Commit, den dieser PC noch nicht geladen oder hochgeladen hat
    pub known: bool,    // mit diesem Repository wurde schon abgeglichen
    pub foreign: bool,  // das Repository hat Inhalt, aber noch keine Library
    pub id: String,     // Prüfsumme des Plans; hochgeladen wird nur, was der Nutzer gesehen hat
}

struct Item {
    path: String,
    file: Option<PathBuf>, // None: auf GitHub löschen
    sha: String,
}

fn make_plan(g: &Github, lib: &Path, repo: &Repo, r: Report) -> Result<(Plan, Vec<Item>), String> {
    if !env::is_library_root(lib) {
        return Err("Der Bibliotheksordner enthält keine Unterordner „symbols“ und „footprints“.".into());
    }
    say(r, "Stand auf GitHub wird abgefragt", 0, 0);
    let h = head(g, repo, r)?;
    let mut remote: BTreeMap<String, String> = BTreeMap::new();
    let mut any = false;
    if !h.sha.is_empty() {
        let v = g.get(&format!("/repos/{}/git/trees/{}?recursive=1", h.repo.full(), h.sha), r)?;
        if v["truncated"].as_bool() == Some(true) {
            return Err("Das Repository enthält zu viele Dateien.".into());
        }
        for x in v["tree"].as_array().into_iter().flatten().filter(|x| x["type"] == "blob") {
            any = true;
            let p = x["path"].as_str().unwrap_or("");
            if managed(p) {
                remote.insert(p.into(), x["sha"].as_str().unwrap_or("").into());
            }
        }
    }
    let files = local_files(lib)?;
    let (mut p, mut items) = (Plan::default(), Vec::new());
    let total = files.len() as u64;
    for (n, (path, file)) in files.iter().enumerate() {
        if n % 20 == 0 {
            check_cancel()?;
            say(r, "Dateien werden verglichen", n as u64, total);
        }
        let b = repo_bytes(path, fs::read(file).map_err(|e| format!("{}: {}", file.display(), e))?);
        if b.len() > MAX_FILE {
            return Err(format!("Die Datei {} ist zu groß für GitHub (mehr als 95 MB).", path));
        }
        let sha = blob_sha(&b);
        match remote.get(path) {
            Some(x) if *x == sha => continue,
            Some(_) => p.changed.push(path.clone()),
            None => p.added.push(path.clone()),
        }
        items.push(Item { path: path.clone(), file: Some(file.clone()), sha });
    }
    for path in remote.keys().filter(|x| !files.contains_key(*x)) {
        // README und LICENSE bleiben stehen; ebenso Ordner, die es hier gar nicht gibt (nie geladen)
        if path.split_once('/').is_some_and(|(d, _)| lib.join(d).is_dir()) {
            p.deleted.push(path.clone());
            items.push(Item { path: path.clone(), file: None, sha: String::new() });
        }
    }
    let mut d = Sha1::new();
    d.update(format!("{}#{}@{}\n", h.repo.full(), h.repo.branch, h.sha).as_bytes());
    for i in &items {
        d.update(format!("{} {}\n", i.sha, i.path).as_bytes());
    }
    let last = sync_map().get(&sync_key(&h.repo, lib)).and_then(|x| x.as_str()).unwrap_or("").to_string();
    p.known = !last.is_empty();
    p.moved_on = p.known && last != h.sha;
    p.foreign = any && !remote.keys().any(|x| x.starts_with("symbols/"));
    p.id = hex(&d.finalize());
    p.repo = h.repo.full();
    p.branch = h.repo.branch;
    p.head = h.sha;
    p.private = h.private;
    Ok((p, items))
}

pub fn plan(lib: &Path, repo: &str, r: Report) -> Result<Plan, String> {
    let _run = Running::start()?;
    let p = make_plan(&Github::new(API, need_token()?)?, lib, &parse_url(repo)?, r)?.0;
    Ok(p)
}

#[derive(Serialize, Default, Debug)]
pub struct Uploaded {
    pub url: String,
    pub files: usize,
}

// id: Plan, den der Nutzer bestätigt hat
pub fn upload(lib: &Path, repo: &str, id: &str, message: &str, r: Report) -> Result<Uploaded, String> {
    let _run = Running::start()?;
    upload_with(&Github::new(API, need_token()?)?, lib, &parse_url(repo)?, id, message, r)
}

fn upload_with(g: &Github, lib: &Path, repo: &Repo, id: &str, message: &str, r: Report) -> Result<Uploaded, String> {
    let (p, items) = make_plan(g, lib, repo, r)?;
    if p.id != id {
        return Err("Die Library oder das Repository hat sich inzwischen geändert. Bitte die Änderungen neu ansehen.".into());
    }
    let repo = Repo { branch: p.branch.clone(), ..parse_url(&p.repo)? };
    let at = format!("/repos/{}", repo.full());
    let mut parent = p.head.clone();
    if items.is_empty() {
        remember(&repo, lib, &parent);
        return Ok(Uploaded { url: format!("https://github.com/{}", repo.full()), files: 0 });
    }
    let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
    let post = |path: &str, body: Value| -> Result<Value, String> { Ok(g.call(Method::POST, &format!("{}{}", at, path), Some(&body), r)?) };
    let sha_of = |v: &Value| v["sha"].as_str().map(String::from).ok_or_else(|| "Unerwartete Antwort von GitHub.".to_string());
    if parent.is_empty() {
        // Ein leeres Repository nimmt nur eine einzelne Datei an, danach geht der normale Weg
        let text = fs::read(lib.join("README.md")).map(|b| lf(&b)).unwrap_or_else(|_| format!("# {}\n", repo.name).into_bytes());
        let v = g.call(Method::PUT, &format!("{}/contents/README.md", at), Some(&json!({ "message": "Initial commit", "content": b64(&text), "branch": repo.branch })), r)?;
        parent = sha_of(&v["commit"])?;
    }
    let base = g.get(&format!("{}/git/commits/{}", at, parent), r)?;
    let mut tree = sha_of(&base["tree"])?;

    // Text steht direkt im Baum, Binärdateien brauchen je eine Anfrage
    let total = items.len() as u64;
    let (mut rows, mut size) = (Vec::new(), 0usize);
    let send = |tree: &mut String, rows: &mut Vec<Value>| -> Result<(), String> {
        if !rows.is_empty() {
            *tree = sha_of(&post("/git/trees", json!({ "base_tree": *tree, "tree": std::mem::take(rows) }))?)?;
        }
        Ok(())
    };
    for (n, i) in items.iter().enumerate() {
        check_cancel()?;
        say(r, "Dateien werden hochgeladen", n as u64, total);
        let mut row = json!({ "path": i.path, "mode": "100644", "type": "blob" });
        match &i.file {
            None => row["sha"] = Value::Null,
            Some(f) => {
                let b = repo_bytes(&i.path, fs::read(f).map_err(|e| format!("{}: {}", f.display(), e))?);
                if blob_sha(&b) != i.sha {
                    return Err("Die Library oder das Repository hat sich inzwischen geändert. Bitte die Änderungen neu ansehen.".into());
                }
                match String::from_utf8(b) {
                    Ok(t) if !is_binary(&i.path, t.as_bytes()) && t.len() < TREE_CHUNK => {
                        size += t.len();
                        row["content"] = t.into();
                    }
                    x => {
                        let b = x.map(String::into_bytes).unwrap_or_else(|e| e.into_bytes());
                        let s = sha_of(&post("/git/blobs", json!({ "encoding": "base64", "content": b64(&b) }))?)?;
                        row["sha"] = s.into();
                    }
                }
            }
        }
        rows.push(row);
        if size > TREE_CHUNK || rows.len() >= 200 {
            send(&mut tree, &mut rows)?;
            size = 0;
        }
    }
    send(&mut tree, &mut rows)?;
    check_cancel()?;
    say(r, "Änderungen werden auf GitHub eingetragen", total, total);
    let commit = sha_of(&post("/git/commits", json!({ "message": message, "tree": tree, "parents": [parent] }))?)?;
    // ohne force: Ist inzwischen jemand anderes dazwischen gekommen, lehnt GitHub ab
    g.call(Method::PATCH, &format!("{}/git/refs/heads/{}", at, repo.branch), Some(&json!({ "sha": commit, "force": false })), r).map_err(|f| match f.status {
        409 | 422 => "Auf GitHub ist inzwischen ein neuer Stand. Bitte die Änderungen neu ansehen.".to_string(),
        _ => f.text,
    })?;
    remember(&repo, lib, &commit);
    Ok(Uploaded { url: format!("https://github.com/{}/commit/{}", repo.full(), commit), files: items.len() })
}

// ================================================================== Laden
#[derive(Serialize, Default, Debug)]
pub struct Imported {
    pub parts: usize,
    pub files: usize,
    pub kept_parts: usize,       // nur lokal vorhandene Bauteile, übernommen
    pub kept_files: usize,       // nur lokal vorhandene Dateien, übernommen
    pub replaced: usize,         // Dateien und Bauteile, bei denen der Stand von GitHub den lokalen ersetzt hat
    pub doubles: Vec<String>,    // übernommene Bauteile, deren LCSC-Nummer es in der geladenen Library schon gibt
    pub left: String,            // Ordner mit dem bisherigen Stand, falls er nicht in den Papierkorb ging
}

// merge: vorhandene Bauteile und Dateien behalten, die es auf GitHub nicht gibt; sonst wird alles ersetzt
pub fn import(lib: &Path, url: &str, merge: bool, r: Report) -> Result<Imported, String> {
    let _run = Running::start()?;
    IMPORT.store(true, Ordering::SeqCst);
    let repo = parse_url(url)?;
    // Öffentliche Repositories gehen ohne Anmeldung
    let g = Github::new(API, token().or_else(|e| if e == CANCELLED { Err(e) } else { Ok(None) })?)?;
    import_with(&g, lib, &repo, merge, r)
}

fn import_with(g: &Github, lib: &Path, repo: &Repo, merge: bool, r: Report) -> Result<Imported, String> {
    if !lib.is_dir() {
        return Err("Der Bibliotheksordner wurde nicht gefunden.".into());
    }
    say(r, "Stand auf GitHub wird abgefragt", 0, 0);
    let h = head(g, repo, r)?;
    if h.sha.is_empty() {
        return Err(format!("Das Repository {} ist leer.", h.repo.full()));
    }
    let zip = g.download(&format!("/repos/{}/zipball/{}", h.repo.full(), h.sha), r)?;
    let work = lib.join(STAGE);
    // Rest eines abgebrochenen Ladens; ein nicht zurückgetauschter Stand bliebe erhalten
    if work.join("alt").exists() {
        return Err(format!("Ein früheres Laden wurde unterbrochen. Der bisherige Stand liegt noch in {}. Bitte die Ordner zurückverschieben oder diesen Ordner löschen.", work.join("alt").display()));
    }
    clear(&work)?;
    let res = build_and_swap(lib, &work, &h.repo, &zip, merge, r);
    // „alt“ gibt es hier nur noch, wenn das Zurücktauschen scheiterte: dann bleibt der Ordner liegen
    if !work.join("alt").exists() {
        let _ = clear(&work);
    }
    let out = res?;
    remember(&h.repo, lib, &h.sha);
    Ok(out)
}

fn clear(d: &Path) -> Result<(), String> {
    if d.exists() { fs::remove_dir_all(d).map_err(|e| format!("{}: {}", d.display(), e)) } else { Ok(()) }
}

fn build_and_swap(lib: &Path, work: &Path, repo: &Repo, zip: &[u8], merge: bool, r: Report) -> Result<Imported, String> {
    let new = work.join("neu");
    fs::create_dir_all(&new).map_err(|e| format!("{}: {}", new.display(), e))?;
    unpack(zip, &new, r)?;
    check_library(&new, repo)?;
    let mut out = Imported::default();
    if merge {
        merge_into(&new, lib, &mut out, r)?;
    }
    for d in ["symbols", "footprints"] {
        fs::create_dir_all(new.join(d)).map_err(|e| e.to_string())?;
    }
    out.parts = library::scan(&new).parts.iter().filter(|p| !p.power).count();
    out.files = local_files(&new)?.len();
    check_cancel()?;
    say(r, "Library wird ausgetauscht", 0, 0);
    out.left = swap(lib, work, &new)?;
    Ok(out)
}

// Pfad im ZIP ohne den obersten Ordner; None: gehört nicht zur Library
fn zip_path(name: &str) -> Result<Option<String>, String> {
    let Some((_, p)) = name.split_once('/') else { return Ok(None) };
    if !managed(p) || p.ends_with('/') {
        return Ok(None);
    }
    let reserved = |c: &str| {
        let s = c.split('.').next().unwrap_or("").to_uppercase();
        ["CON", "PRN", "AUX", "NUL"].contains(&s.as_str()) || s.len() == 4 && (s.starts_with("COM") || s.starts_with("LPT")) && s.ends_with(|x: char| x.is_ascii_digit())
    };
    if p.split('/').any(|c| c.is_empty() || c == "." || c == ".." || c.ends_with(['.', ' ']) || reserved(c) || c.chars().any(|x| x.is_control() || "\\:<>\"|?*".contains(x))) {
        return Err(format!("Der Dateiname ist unter Windows nicht möglich: {}", p));
    }
    Ok(Some(p.into()))
}

fn unpack(zip: &[u8], to: &Path, r: Report) -> Result<(), String> {
    let bad = |e: &dyn std::fmt::Display| format!("Das ZIP von GitHub ist beschädigt: {}", e);
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|e| bad(&e))?;
    let (total, mut size) = (z.len() as u64, 0u64);
    let mut seen = BTreeSet::new();
    for i in 0..z.len() {
        if i % 20 == 0 {
            check_cancel()?;
            say(r, "Dateien werden entpackt", i as u64, total);
        }
        let f = z.by_index(i).map_err(|e| bad(&e))?;
        if !f.is_file() {
            continue;
        }
        let name = f.name().map_err(|e| bad(&e))?.to_string();
        let Some(p) = zip_path(&name)? else { continue };
        if !seen.insert(p.to_lowercase()) {
            return Err(format!("Zwei Dateien unterscheiden sich nur in Groß- und Kleinschreibung: {}", p));
        }
        let mut b = Vec::new();
        f.take(MAX_UNPACKED - size + 1).read_to_end(&mut b).map_err(|e| bad(&e))?;
        size += b.len() as u64;
        if size > MAX_UNPACKED {
            return Err("Das Repository ist zu groß (mehr als 4 GB).".into());
        }
        if b.starts_with(b"version https://git-lfs.github.com/spec/") {
            return Err(format!("Das Repository verwendet Git LFS, das unterstützt das Programm nicht: {}", p));
        }
        write_file(&to.join(&p), &p, &b)?;
    }
    Ok(())
}

// Dateien von KiCad mit CRLF schreiben, wie KiCad unter Windows
fn write_file(file: &Path, path: &str, b: &[u8]) -> Result<(), String> {
    let text = |e: std::io::Error| format!("{}: {}", file.display(), e);
    fs::create_dir_all(file.parent().unwrap_or(file)).map_err(text)?;
    if path.rsplit('.').next().is_some_and(|x| x.starts_with("kicad_")) && !is_binary(path, b) {
        let mut o = Vec::with_capacity(b.len() + b.len() / 30);
        for c in lf(b) {
            if c == b'\n' {
                o.push(b'\r');
            }
            o.push(c);
        }
        return fs::write(file, o).map_err(text);
    }
    fs::write(file, b).map_err(text)
}

fn read_lf(f: &Path) -> Result<String, String> {
    let b = fs::read(f).map_err(|e| format!("{}: {}", f.display(), e))?;
    String::from_utf8(lf(&b)).map(|t| t.trim_start_matches('\u{feff}').to_string()).map_err(|_| format!("Die Symbolbibliothek {} ist nicht lesbar.", f.display()))
}

// vollständig: Kopf einer Symbolbibliothek und alle Klammern geschlossen
fn sound(t: &str) -> bool {
    let (mut depth, mut text, mut skip) = (0i64, false, false);
    for c in t.bytes() {
        match c {
            _ if skip => skip = false,
            b'\\' if text => skip = true,
            b'"' => text = !text,
            b'(' if !text => depth += 1,
            b')' if !text => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return false;
        }
    }
    depth == 0 && !text && t.trim_start().starts_with("(kicad_symbol_lib")
}

fn sym_files(root: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    Ok(local_files(root)?.into_iter().filter(|(p, _)| p.starts_with("symbols/") && p.to_lowercase().ends_with(".kicad_sym")).collect())
}

fn check_library(new: &Path, repo: &Repo) -> Result<(), String> {
    let v = sym_files(new)?;
    if v.is_empty() {
        return Err(format!("{} enthält keine Library (im Ordner „symbols“ gibt es keine Symbolbibliothek).", repo.full()));
    }
    for (p, f) in v {
        if !sound(&read_lf(&f)?) {
            return Err(format!("Die Symbolbibliothek {} im Repository ist beschädigt. Es wurde nichts geändert.", p));
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ vorhandene Library in die geladene integrieren
fn merge_into(new: &Path, lib: &Path, out: &mut Imported, r: Report) -> Result<(), String> {
    let theirs: BTreeMap<String, (String, PathBuf)> = local_files(new)?.into_iter().map(|(p, f)| (p.to_lowercase(), (p, f))).collect();
    let numbers: BTreeSet<String> = library::scan(new).parts.iter().flat_map(lcsc).collect();
    let mine = local_files(lib)?;
    let total = mine.len() as u64;
    for (n, (path, file)) in mine.iter().enumerate() {
        if n % 20 == 0 {
            check_cancel()?;
            say(r, "Vorhandene Library wird integriert", n as u64, total);
        }
        let symbols = path.starts_with("symbols/") && path.to_lowercase().ends_with(".kicad_sym");
        let Some((p, their)) = theirs.get(&path.to_lowercase()) else {
            if symbols {
                let l = library::parse_symbols(&read_lf(file)?, stem(path));
                out.kept_parts += l.iter().filter(|p| !p.power).count();
                doubles(&l, &numbers, out);
            }
            let to = new.join(path);
            fs::create_dir_all(to.parent().unwrap_or(new)).map_err(|e| e.to_string())?;
            fs::copy(file, &to).map_err(|e| format!("{}: {}", file.display(), e))?;
            out.kept_files += 1;
            continue;
        };
        if symbols {
            let (old, new) = (read_lf(file)?, read_lf(their)?);
            if !sound(&old) {
                return Err(format!("Die Symbolbibliothek {} ist beschädigt. Es wurde nichts geändert.", path));
            }
            write_file(their, p, merge_symbols(&new, &old, stem(p), &numbers, out)?.as_bytes())?;
        } else {
            let read = |f: &Path| fs::read(f).map(|b| repo_bytes(path, b)).map_err(|e| format!("{}: {}", f.display(), e));
            if read(file)? != read(their)? {
                out.replaced += 1;
            }
        }
    }
    Ok(())
}

fn stem(path: &str) -> &str {
    let n = path.rsplit('/').next().unwrap_or(path);
    n.rsplit_once('.').map(|x| x.0).unwrap_or(n)
}

fn lcsc(p: &library::Part) -> Vec<String> {
    ["LCSC", "LCSC 2", "LCSC 3"].iter().filter_map(|k| p.props.get(*k)).map(|v| v.trim().to_uppercase()).filter(|v| v.len() > 1 && v.starts_with('C')).collect()
}

fn doubles(l: &[library::Part], numbers: &BTreeSet<String>, out: &mut Imported) {
    out.doubles.extend(l.iter().filter(|p| lcsc(p).iter().any(|c| numbers.contains(c))).map(|p| format!("{}:{}", p.library, p.symbol)));
}

fn version(t: &str) -> Option<(u64, usize, usize)> {
    let a = t[..t.len().min(400)].find("(version ")? + "(version ".len();
    let z = a + t[a..].find(')')?;
    Some((t[a..z].trim().parse().ok()?, a, z))
}

// Symbole derselben Bibliothek: der Stand von GitHub gilt, nur lokal vorhandene kommen dazu. Leere Preis- und
// Lagerfelder bekommen die bisherigen Werte, wenn es dasselbe Bauteil ist (GitHub enthält sie nicht).
fn merge_symbols(new: &str, old: &str, name: &str, numbers: &BTreeSet<String>, out: &mut Imported) -> Result<String, String> {
    let blocks = |t: &str| -> Vec<(String, String)> { extra::top_symbols(t).into_iter().map(|(n, a, z)| (n, t[a..=z].to_string())).collect() };
    let props = |t: &str| -> BTreeMap<String, library::Part> { library::parse_symbols(t, name).into_iter().map(|p| (p.symbol.clone(), p)).collect() };
    let (mine, my, their) = (blocks(old), props(old), props(new));
    let supplier = |k: &str| k.starts_with("Price") || k.starts_with("Stock");
    let mut text = new.to_string();
    let mut spots = extra::top_symbols(new);
    spots.reverse();
    for (n, a, z) in spots {
        let (Some(o), Some(t)) = (my.get(&n), their.get(&n)) else { continue };
        let same = |p: &library::Part| p.props.iter().filter(|(k, v)| !supplier(k) && !v.trim().is_empty()).map(|(k, v)| (k.clone(), v.trim().to_string())).collect::<BTreeMap<_, _>>();
        if same(o) != same(t) {
            out.replaced += 1;
        }
        if lcsc(o).first().is_none() || lcsc(o).first() != lcsc(t).first() {
            continue;
        }
        let mut b = text[a..=z].to_string();
        for (k, v) in t.props.iter().filter(|(k, v)| supplier(k) && v.trim().is_empty()) {
            if let Some(x) = o.props.get(k).filter(|x| !x.trim().is_empty()) {
                let _ = v;
                extra::set_prop(&mut b, k, x);
            }
        }
        text.replace_range(a..=z, &b);
    }
    let mut own = Vec::new();
    for (n, b) in mine.iter().filter(|x| !their.contains_key(&x.0)) {
        text = libedit::append_block(&text, b)?;
        own.extend(my.get(n).cloned());
    }
    out.kept_parts += own.iter().filter(|p| !p.power).count();
    doubles(&own, numbers, out);
    // die neuere Formatversion gilt, sonst liest KiCad die übernommenen Symbole nicht
    if let (Some(n), Some(o)) = (version(&text), version(old)) {
        if !own.is_empty() && o.0 > n.0 {
            text.replace_range(n.1..n.2, &o.0.to_string());
        }
    }
    if !sound(&text) {
        return Err(format!("Die Symbolbibliothek {} ließ sich nicht zusammenführen. Es wurde nichts geändert.", name));
    }
    Ok(text)
}

// ------------------------------------------------------------------ Austausch
// Windows sperrt Ordner kurz (Virenscanner, Vorschau), deshalb mehrere Versuche
fn rename(a: &Path, b: &Path) -> Result<(), String> {
    let mut n = 0;
    loop {
        match fs::rename(a, b) {
            Ok(()) => return Ok(()),
            Err(_) if n < 15 => {
                n += 1;
                std::thread::sleep(Duration::from_millis(200));
            }
            Err(e) => return Err(format!("{}: {}", a.display(), e)),
        }
    }
}

// Ordner der Library gegen die neuen tauschen. Klappt ein Schritt nicht, kommt der bisherige Stand zurück.
// Ergebnis: leer, oder der Ordner mit dem bisherigen Stand, wenn der Papierkorb nicht ging
fn swap(lib: &Path, work: &Path, new: &Path) -> Result<String, String> {
    let old = work.join("alt");
    fs::create_dir_all(&old).map_err(|e| format!("{}: {}", old.display(), e))?;
    let mut done: Vec<(PathBuf, PathBuf)> = Vec::new(); // (von, nach)
    let res = (|| -> Result<(), String> {
        let names = DIRS.iter().chain(ROOT_FILES.iter().filter(|f| new.join(f).exists()));
        for n in names {
            for (a, b) in [(lib.join(n), old.join(n)), (new.join(n), lib.join(n))] {
                if a.exists() {
                    rename(&a, &b)?;
                    done.push((a, b));
                }
            }
        }
        Ok(())
    })();
    if let Err(e) = res {
        let mut back = Vec::new();
        for (a, b) in done.iter().rev() {
            if let Err(x) = rename(b, a) {
                back.push(x);
            }
        }
        if back.is_empty() {
            let _ = fs::remove_dir_all(&old);
            return Err(format!("Eine Datei der Library ist gerade in Benutzung, es wurde nichts geändert. Bitte KiCad und geöffnete Datenblätter schließen und erneut versuchen.\n{}", e));
        }
        return Err(format!("Die Library konnte nicht ausgetauscht und nicht vollständig zurückgesetzt werden. Der bisherige Stand liegt in {}.\n{}", old.display(), back.join("\n")));
    }
    // unter einem sprechenden Namen in den Papierkorb
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let named = lib.join(format!("Library_vor_GitHub_{}", secs));
    let last = if rename(&old, &named).is_ok() { named } else { old };
    if fs::read_dir(&last).map(|mut d| d.next().is_none()).unwrap_or(false) {
        let _ = fs::remove_dir(&last);
        return Ok(String::new());
    }
    Ok(if discard(&last) { String::new() } else { last.to_string_lossy().to_string() })
}

#[cfg(not(test))]
fn discard(d: &Path) -> bool {
    trash::delete(d).is_ok()
}
#[cfg(test)]
fn discard(_: &Path) -> bool {
    false // im Test bleibt der bisherige Stand zum Vergleichen liegen
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::sync::{Arc, Mutex, MutexGuard};

    // Der Merker SYNC ist für alle Tests derselbe, deshalb laufen sie nacheinander
    static ONE: Mutex<()> = Mutex::new(());

    type Tree = BTreeMap<String, String>;

    // GitHub im Speicher: ein Repository o/r mit dem Branch main
    #[derive(Default)]
    struct Store {
        blobs: BTreeMap<String, Vec<u8>>,
        trees: BTreeMap<String, Tree>,
        commits: BTreeMap<String, (String, String)>, // Commit -> (Baum, Vorgänger)
        head: String,
        n: usize,
        limit: usize,   // so viele Anfragen zuerst mit „zu viele Anfragen“ ablehnen
        writes: usize,
    }

    impl Store {
        fn blob(&mut self, b: Vec<u8>) -> String {
            let s = blob_sha(&b);
            self.blobs.insert(s.clone(), b);
            s
        }
        fn next(&mut self, k: &str) -> String {
            self.n += 1;
            format!("{}{}", k, self.n)
        }
        fn commit(&mut self, t: Tree) -> String {
            let (a, c) = (self.next("t"), self.next("c"));
            self.trees.insert(a.clone(), t);
            self.commits.insert(c.clone(), (a, self.head.clone()));
            c
        }
        fn put(&mut self, files: &[(&str, &str)]) {
            let mut t = Tree::new();
            for (p, x) in files {
                t.insert(p.to_string(), self.blob(x.as_bytes().to_vec()));
            }
            self.head = self.commit(t);
        }
        fn now(&self) -> Tree {
            self.commits.get(&self.head).map(|c| self.trees[&c.0].clone()).unwrap_or_default()
        }
        fn text(&self, p: &str) -> String {
            String::from_utf8(self.blobs[&self.now()[p]].clone()).unwrap()
        }

        fn answer(&mut self, m: &str, path: &str, b: Value) -> (u16, Vec<u8>) {
            let ok = |v: Value| (200, v.to_string().into_bytes());
            let no = |n: u16| (n, json!({ "message": "nein" }).to_string().into_bytes());
            if self.limit > 0 {
                self.limit -= 1;
                return (429, b"{}".to_vec());
            }
            if m != "GET" {
                self.writes += 1;
            }
            let p = path.strip_prefix("/repos/o/r").unwrap_or(path);
            let last = p.split('?').next().unwrap().rsplit('/').next().unwrap().to_string();
            match (m, p) {
                ("GET", "") => ok(json!({ "full_name": "o/r", "default_branch": "main", "private": false })),
                ("GET", "/git/ref/heads/main") if self.head.is_empty() => no(409),
                ("GET", "/git/ref/heads/main") => ok(json!({ "object": { "sha": self.head } })),
                ("GET", x) if x.starts_with("/git/ref/") => no(404),
                ("GET", x) if x.starts_with("/branches") => ok(json!([{ "name": "main" }])),
                ("GET", x) if x.starts_with("/git/trees/") => {
                    let c = &self.commits[&last];
                    ok(json!({ "truncated": false, "tree": self.trees[&c.0].iter().map(|(p, s)| json!({ "path": p, "type": "blob", "sha": s })).collect::<Vec<_>>() }))
                }
                ("GET", x) if x.starts_with("/git/commits/") => ok(json!({ "sha": last, "tree": { "sha": self.commits[&last].0 } })),
                ("GET", x) if x.starts_with("/zipball/") => {
                    let t = self.trees[&self.commits[&last].0].clone();
                    let files: Vec<(String, Vec<u8>)> = t.iter().map(|(p, s)| (format!("o-r-1/{}", p), self.blobs[s].clone())).collect();
                    (200, zip_of(&files))
                }
                ("PUT", "/contents/README.md") => {
                    let x = base64::engine::general_purpose::STANDARD.decode(b["content"].as_str().unwrap()).unwrap();
                    let s = self.blob(x);
                    self.head = self.commit([("README.md".to_string(), s)].into());
                    ok(json!({ "commit": { "sha": self.head } }))
                }
                ("POST", "/git/blobs") => {
                    let s = self.blob(base64::engine::general_purpose::STANDARD.decode(b["content"].as_str().unwrap()).unwrap());
                    ok(json!({ "sha": s }))
                }
                ("POST", "/git/trees") => {
                    let mut t = self.trees[b["base_tree"].as_str().unwrap()].clone();
                    for x in b["tree"].as_array().unwrap() {
                        let p = x["path"].as_str().unwrap().to_string();
                        if let Some(c) = x["content"].as_str() {
                            let s = self.blob(c.as_bytes().to_vec());
                            t.insert(p, s);
                        } else if let Some(s) = x["sha"].as_str() {
                            assert!(self.blobs.contains_key(s));
                            t.insert(p, s.into());
                        } else {
                            assert!(t.remove(&p).is_some());
                        }
                    }
                    let a = self.next("t");
                    self.trees.insert(a.clone(), t);
                    ok(json!({ "sha": a }))
                }
                ("POST", "/git/commits") => {
                    let c = self.next("c");
                    self.commits.insert(c.clone(), (b["tree"].as_str().unwrap().into(), b["parents"][0].as_str().unwrap().into()));
                    ok(json!({ "sha": c }))
                }
                ("PATCH", "/git/refs/heads/main") => {
                    let c = b["sha"].as_str().unwrap().to_string();
                    assert_eq!(b["force"], false);
                    if self.commits[&c].1 != self.head {
                        return no(422);
                    }
                    self.head = c;
                    ok(json!({}))
                }
                x => panic!("unerwartet: {:?}", x),
            }
        }
    }

    fn zip_of(files: &[(String, Vec<u8>)]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (p, b) in files {
            z.start_file(p.as_str(), zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    struct Fake {
        g: Github,
        store: Arc<Mutex<Store>>,
        lib: PathBuf,
        repo: Repo,
        _one: MutexGuard<'static, ()>,
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.lib);
        }
    }

    fn fake(name: &str) -> Fake {
        let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        SYNC.lock().unwrap().clear();
        CANCEL.store(false, Ordering::SeqCst);
        let store = Arc::new(Mutex::new(Store::default()));
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let st = store.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let mut s = s.unwrap();
                let mut r = BufReader::new(s.try_clone().unwrap());
                let (mut first, mut len) = (String::new(), 0usize);
                r.read_line(&mut first).unwrap();
                loop {
                    let mut h = String::new();
                    r.read_line(&mut h).unwrap();
                    if h.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = h.to_lowercase().strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap();
                    }
                }
                let mut b = vec![0; len];
                r.read_exact(&mut b).unwrap();
                let w: Vec<&str> = first.split(' ').collect();
                let (code, out) = st.lock().unwrap().answer(w[0], w[1], serde_json::from_slice(&b).unwrap_or(Value::Null));
                let _ = s.write_all(format!("HTTP/1.1 {} X\r\nretry-after: 1\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", code, out.len()).as_bytes());
                let _ = s.write_all(&out);
            }
        });
        let lib = std::env::temp_dir().join(format!("ked_sync_{}_{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&lib);
        fs::create_dir_all(&lib).unwrap();
        Fake { g: Github::new(&base, None).unwrap(), store, lib, repo: parse_url("o/r").unwrap(), _one: one }
    }

    impl Fake {
        fn write(&self, p: &str, t: &str) {
            let f = self.lib.join(p);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, t).unwrap();
        }
        fn read(&self, p: &str) -> String {
            fs::read_to_string(self.lib.join(p)).unwrap()
        }
        fn import(&self, merge: bool) -> Result<Imported, String> {
            import_with(&self.g, &self.lib, &self.repo, merge, &|_| {})
        }
        fn plan(&self) -> Plan {
            make_plan(&self.g, &self.lib, &self.repo, &|_| {}).unwrap().0
        }
        fn upload(&self, id: &str) -> Result<Uploaded, String> {
            upload_with(&self.g, &self.lib, &self.repo, id, "Test", &|_| {})
        }
        fn state(&self) -> BTreeMap<String, Vec<u8>> {
            local_files(&self.lib).unwrap().into_iter().map(|(p, f)| (p, fs::read(f).unwrap())).collect()
        }
    }

    fn sym(name: &str, lcsc: &str, value: &str, price: &str) -> String {
        format!("\t(symbol \"{name}\"\n\t\t(property \"Value\" \"{value}\"\n\t\t)\n\t\t(property \"LCSC\" \"{lcsc}\"\n\t\t)\n\t\t(property \"Price LCSC (EUR, 100 pcs)\" \"{price}\"\n\t\t)\n\t\t(property \"Stock (LCSC)\" \"\"\n\t\t)\n\t)\n")
    }

    fn lib_text(version: u32, s: &[String]) -> String {
        format!("(kicad_symbol_lib\n\t(version {})\n{})\n", version, s.concat())
    }

    fn seed(f: &Fake) {
        let a = lib_text(20241209, &[sym("A", "C1", "neu", ""), sym("B", "C2", "b", "")]);
        f.store.lock().unwrap().put(&[
            ("README.md", "Library\n"), (".gitignore", "*.bak\n"), ("tools/x.txt", "x"), ("symbols/.gitkeep", ""),
            ("symbols/T.kicad_sym", &a), ("footprints/T.pretty/F.kicad_mod", "(footprint)\n"), ("datasheets/T/a.pdf", "%PDF \r\n neu"),
        ]);
    }

    #[test]
    fn addresses() {
        let r = |t: &str| parse_url(t).map(|r| (r.full(), r.branch)).ok();
        let k = Some(("malutter/kicad-component-library".to_string(), String::new()));
        for t in ["https://github.com/malutter/kicad-component-library", " https://github.com/malutter/kicad-component-library.git ", "http://www.github.com/malutter/kicad-component-library/", "malutter/kicad-component-library"] {
            assert_eq!(r(t), k, "{}", t);
        }
        assert_eq!(r("https://github.com/o/r/tree/dev/neu").unwrap().1, "dev/neu");
        for t in ["", "github.com", "https://github.com/o", "https://gitlab.com/o/r", "https://github.com/o/r/issues", "https://github.com/o/../x", "o/r/tree/a b", "https://evil.example/github.com/o/r"] {
            assert!(r(t).is_none(), "{}", t);
        }
    }

    #[test]
    fn names_in_the_zip() {
        assert_eq!(zip_path("r-1/symbols/T.kicad_sym").unwrap().as_deref(), Some("symbols/T.kicad_sym"));
        for t in ["r-1/", "r-1/.gitignore", "r-1/tools/x", "r-1/symbols/.gitkeep", "r-1/symbols/T.kicad_sym.bak", "r-1/../symbols/x"] {
            assert_eq!(zip_path(t).unwrap(), None, "{}", t);
        }
        for t in ["r-1/symbols/a//b", "r-1/symbols/C:x", "r-1/symbols/a\\..\\b", "r-1/symbols/CON.txt", "r-1/symbols/a. "] {
            assert!(zip_path(t).is_err(), "{}", t);
        }
        // „..“ beginnt mit einem Punkt und wird wie eine versteckte Datei übergangen
        assert_eq!(zip_path("r-1/symbols/../../x").unwrap(), None);
    }

    #[test]
    fn supplier_values_stay_local() {
        assert_eq!(blob_sha(b"hello\n"), "ce013625030ba8dba906f756967f9e9ca394464a");
        let t = lib_text(1, &[sym("A", "C1", "v", "0,12 €")]);
        assert_eq!(repo_bytes("symbols/T.kicad_sym", t.replace('\n', "\r\n").into_bytes()), lib_text(1, &[sym("A", "C1", "v", "")]).into_bytes());
        // Datenblätter und 3D-Modelle bleiben Byte für Byte gleich
        assert_eq!(repo_bytes("datasheets/a.pdf", b"a\r\nb".to_vec()), b"a\r\nb");
    }

    #[test]
    fn import_replaces_everything() {
        let f = fake("ersetzen");
        seed(&f);
        f.write("symbols/Alt.kicad_sym", &lib_text(1, &[sym("X", "C9", "x", "1")]));
        f.write("templates/alt.txt", "alt");
        f.write(".git/HEAD", "ref");
        f.write("eigenes.txt", "bleibt");
        let r = f.import(false).unwrap();
        assert_eq!((r.parts, r.files, r.kept_parts), (2, 4, 0));
        assert!(!f.lib.join("symbols/Alt.kicad_sym").exists() && !f.lib.join("templates").exists() && !f.lib.join(STAGE).exists() && !f.lib.join("tools").exists());
        assert_eq!((f.read(".git/HEAD").as_str(), f.read("eigenes.txt").as_str()), ("ref", "bleibt"));
        assert!(f.read("symbols/T.kicad_sym").contains("\r\n") && f.read("datasheets/T/a.pdf") == "%PDF \r\n neu");
        // der bisherige Stand ist vollständig erhalten
        assert!(Path::new(&r.left).join("symbols/Alt.kicad_sym").is_file() && Path::new(&r.left).join("templates/alt.txt").is_file());
        // gleich danach gibt es nichts hochzuladen
        let p = f.plan();
        assert!(p.added.is_empty() && p.changed.is_empty() && p.deleted.is_empty() && p.known && !p.moved_on, "{:?} {:?} {:?}", p.added, p.changed, p.deleted);
    }

    #[test]
    fn import_keeps_own_parts() {
        let f = fake("integrieren");
        seed(&f);
        f.write("symbols/T.kicad_sym", &lib_text(20251024, &[sym("A", "C1", "alt", "0,50 €"), sym("B", "C7", "b", "0,70 €"), sym("Eigen", "C5", "e", "0,90 €")]).replace('\n', "\r\n"));
        f.write("symbols/Mein.kicad_sym", &lib_text(1, &[sym("M", "C2", "m", "")]));
        f.write("footprints/t.pretty/F.kicad_mod", "(footprint alt)\r\n");
        f.write("footprints/T2.pretty/G.kicad_mod", "(footprint eigen)");
        let r = f.import(true).unwrap();
        let t = f.read("symbols/T.kicad_sym");
        let p: BTreeMap<_, _> = library::parse_symbols(&t, "T").into_iter().map(|p| (p.symbol.clone(), p.props)).collect();
        assert_eq!(p.len(), 3);
        let price = "Price LCSC (EUR, 100 pcs)";
        // GitHub gilt, der Preis bleibt nur beim selben Bauteil
        assert_eq!((p["A"]["Value"].as_str(), p["A"][price].as_str()), ("neu", "0,50 €"));
        assert_eq!((p["B"]["LCSC"].as_str(), p["B"][price].as_str()), ("C2", ""));
        assert_eq!(p["Eigen"][price], "0,90 €");
        assert!(t.contains("(version 20251024)") && !t.replace("\r\n", "").contains('\n'));
        assert_eq!((r.kept_parts, r.kept_files, r.parts), (2, 2, 4));
        assert_eq!(r.replaced, 3); // A, B und der Footprint
        assert_eq!(r.doubles, ["Mein:M"]);
        assert!(f.lib.join("footprints/T2.pretty/G.kicad_mod").is_file());
        assert_eq!(f.read("footprints/T.pretty/F.kicad_mod"), "(footprint)\r\n");
    }

    #[test]
    fn failed_import_changes_nothing() {
        let f = fake("fehler");
        f.write("symbols/T.kicad_sym", &lib_text(1, &[sym("X", "C9", "x", "1")]));
        f.write("footprints/T.pretty/F.kicad_mod", "(alt)");
        let before = f.state();
        let check = |files: &[(&str, &str)], what: &str| {
            f.store.lock().unwrap().put(files);
            for m in [false, true] {
                let e = f.import(m).unwrap_err();
                assert!(e.contains(what), "{}", e);
                assert_eq!(f.state(), before);
                assert!(!f.lib.join(STAGE).exists());
            }
        };
        check(&[("README.md", "x")], "enthält keine Library");
        check(&[("symbols/T.kicad_sym", "(kicad_symbol_lib (symbol \"A\")")], "beschädigt");
        check(&[("symbols/T.kicad_sym", "version https://git-lfs.github.com/spec/v1\n")], "Git LFS");
        check(&[("symbols/T.kicad_sym", "(kicad_symbol_lib)"), ("symbols/t.kicad_sym", "(kicad_symbol_lib)")], "Groß- und Kleinschreibung");
        seed(&f);
        CANCEL.store(true, Ordering::SeqCst);
        assert_eq!(f.import(false).unwrap_err(), CANCELLED);
        assert_eq!(f.state(), before);
    }

    #[test]
    fn swap_goes_back() {
        let f = fake("zurueck");
        f.write("symbols/a", "alt");
        f.write("footprints/a", "alt");
        let work = f.lib.join(STAGE);
        f.write(".ked_github/neu/symbols/a", "neu");
        f.write(".ked_github/neu/footprints/a", "neu");
        // ein nicht leerer Ordner am Ziel lässt das zweite Umbenennen scheitern
        f.write(".ked_github/alt/footprints/x", "im Weg");
        let e = swap(&f.lib, &work, &work.join("neu")).unwrap_err();
        assert!(e.contains("nichts geändert"), "{}", e);
        assert_eq!((f.read("symbols/a").as_str(), f.read("footprints/a").as_str()), ("alt", "alt"));
    }

    #[test]
    fn upload_is_one_commit() {
        let f = fake("hochladen");
        seed(&f);
        f.import(false).unwrap();
        f.write("symbols/T.kicad_sym", &lib_text(20241209, &[sym("A", "C1", "geändert", "0,50 €")]).replace('\n', "\r\n"));
        f.write("symbols/T.kicad_sym.bak", "x");
        f.write("datasheets/T/b.pdf", "%PDF \r\n b");
        fs::remove_file(f.lib.join("datasheets/T/a.pdf")).unwrap();
        fs::remove_file(f.lib.join("README.md")).unwrap();
        let p = f.plan();
        assert_eq!((p.added.as_slice(), p.changed.as_slice(), p.deleted.as_slice()), (&["datasheets/T/b.pdf".to_string()][..], &["symbols/T.kicad_sym".to_string()][..], &["datasheets/T/a.pdf".to_string()][..]));
        let before = f.store.lock().unwrap().head.clone();
        assert!(f.upload("falsch").unwrap_err().contains("inzwischen geändert"));
        assert_eq!(f.store.lock().unwrap().writes, 0);
        f.store.lock().unwrap().limit = 1; // GitHub bremst einmal
        let r = f.upload(&p.id).unwrap();
        assert_eq!(r.files, 3);
        {
            let s = f.store.lock().unwrap();
            assert_eq!(s.commits[&s.head].1, before);
            assert_eq!(s.text("symbols/T.kicad_sym"), lib_text(20241209, &[sym("A", "C1", "geändert", "")]));
            assert_eq!(s.text("datasheets/T/b.pdf"), "%PDF \r\n b");
            let t = s.now();
            assert!(!t.contains_key("datasheets/T/a.pdf") && ["README.md", ".gitignore", "tools/x.txt", "symbols/.gitkeep"].iter().all(|x| t.contains_key(*x)));
        }
        let p = f.plan();
        assert!(p.added.len() + p.changed.len() + p.deleted.len() == 0 && !p.moved_on);
        // ein Stand, den dieser PC nicht kennt
        seed(&f);
        assert!(f.plan().moved_on);
    }

    #[test]
    fn upload_to_new_repositories() {
        let f = fake("leer");
        f.write("symbols/T.kicad_sym", &lib_text(1, &[sym("A", "C1", "a", "")]));
        f.write("footprints/T.pretty/F.kicad_mod", "(footprint)");
        let p = f.plan();
        assert!(p.head.is_empty() && !p.foreign && !p.known && p.added.len() == 2);
        assert!(f.import(false).unwrap_err().contains("ist leer"));
        f.upload(&p.id).unwrap();
        assert_eq!(f.store.lock().unwrap().now().len(), 3);
        // Repository mit anderem Inhalt: Warnung, und Ordner, die es hier nicht gibt, werden nicht gelöscht
        f.store.lock().unwrap().put(&[("index.html", "x"), ("templates/x.txt", "x")]);
        let p = f.plan();
        assert!(p.foreign && p.deleted.is_empty());
        assert!(parse_url("o/r").and_then(|r| make_plan(&f.g, &f.lib, &Repo { branch: "fehlt".into(), ..r }, &|_| {})).err().unwrap().contains("fehlt"));
    }

    // echte Library aus einem ZIP von GitHub: KED_LIB_ZIP
    #[test]
    #[ignore]
    fn real_library() {
        let f = fake("echt");
        let z = fs::read(std::env::var("KED_LIB_ZIP").unwrap()).unwrap();
        let mut a = zip::ZipArchive::new(std::io::Cursor::new(&z)).unwrap();
        let mut t = Tree::new();
        for i in 0..a.len() {
            let mut x = a.by_index(i).unwrap();
            if x.is_file() {
                let mut b = Vec::new();
                x.read_to_end(&mut b).unwrap();
                let n = x.name().unwrap().split_once('/').unwrap().1.to_string();
                let s = f.store.lock().unwrap().blob(b);
                t.insert(n, s);
            }
        }
        {
            let mut s = f.store.lock().unwrap();
            s.head = s.commit(t);
        }
        for m in [false, true] {
            let r = f.import(m).unwrap();
            println!("{:?}", r);
            let p = f.plan();
            assert_eq!((p.added.len(), p.changed.len(), p.deleted.len(), r.replaced, r.kept_parts), (0, 0, 0, 0, 0));
        }
    }
}
