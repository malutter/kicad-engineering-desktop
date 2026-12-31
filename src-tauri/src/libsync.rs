// Library über GitHub laden und hochladen, ohne git.exe: Laden als ZIP eines Commits, Hochladen wie „git push“
// (ein Commit mit allen Änderungen, siehe gitpush.rs). Verwaltet werden nur die Ordner in DIRS und die Dateien in ROOT_FILES; alles andere
// im Bibliotheksordner und im Repository bleibt unberührt, auch ein Ordner .git.
//   Laden:     erst vollständig herunterladen, prüfen und zusammenstellen, dann die Ordner tauschen. Der bisherige Stand
//              kommt in den Windows-Papierkorb.
//   Hochladen: erst ein Plan (neu, geändert, gelöscht), geschrieben wird nur dieser Plan und nur auf den Commit, gegen
//              den er berechnet wurde. Preise und Lagerbestände der Lieferanten werden nicht hochgeladen.
//   Anmeldung: im Browser über den Git Credential Manager (Git für Windows) oder mit einem Zugriffstoken, das wie die
//              anderen Schlüssel verschlüsselt gespeichert wird. Der Token geht nur an api.github.com und github.com.
use crate::gitpush::{self, Entry, New, Source};
use crate::{env, extra, libedit, libmap, library};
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
const WEB: &str = "https://github.com";
const STAGE: &str = ".ked_github"; // Arbeitsordner im Bibliotheksordner, damit das Tauschen nur Umbenennen ist
const MAX_ZIP: u64 = 1 << 30;
const MAX_UNPACKED: u64 = 4 << 30;
const MAX_FILE: usize = 100 << 20; // größere Dateien nimmt GitHub nicht an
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

pub(crate) fn check_cancel() -> Result<(), String> {
    if CANCEL.load(Ordering::SeqCst) { Err(CANCELLED.into()) } else { Ok(()) }
}

#[derive(Serialize, Clone, Default)]
pub struct Progress {
    pub text: String,
    pub done: u64,
    pub total: u64, // 0: unbekannt
}

pub type Report<'a> = &'a dyn Fn(Progress);

pub(crate) fn say(r: Report, text: &str, done: u64, total: u64) {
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
pub(crate) struct Github {
    http: reqwest::Client,
    pub(crate) rt: tokio::runtime::Runtime,
    base: String,
    pub(crate) web: String, // Adresse der Repositories für „git push“
    pub(crate) token: Option<String>,
}

#[derive(Debug)]
pub(crate) struct Fail {
    status: u16, // 0: keine Antwort
    pub(crate) text: String,
}

impl From<Fail> for String {
    fn from(f: Fail) -> String {
        f.text
    }
}

pub(crate) fn net(e: reqwest::Error) -> Fail {
    let mut t = e.to_string();
    let mut s = std::error::Error::source(&e);
    while let Some(x) = s {
        t = x.to_string();
        s = x.source();
    }
    Fail { status: 0, text: format!("Keine Verbindung zu GitHub: {}", t) }
}

impl Github {
    pub(crate) fn new(base: &str, token: Option<String>) -> Result<Github, String> {
        let b = reqwest::Client::builder().user_agent("KiCadEngineeringDesktop").connect_timeout(Duration::from_secs(20)).read_timeout(Duration::from_secs(90));
        #[cfg(test)]
        let b = b.no_proxy();
        Ok(Github {
            http: b.build().map_err(|e| net(e).text)?,
            rt: tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?,
            base: base.trim_end_matches('/').into(),
            web: if base == API { WEB } else { base }.trim_end_matches('/').into(),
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

    // Inhalt einer Datei zu ihrer Nummer, bis 100 MB
    fn blob(&self, repo: &str, sha: &str) -> Result<Vec<u8>, String> {
        let mut round = 0;
        loop {
            check_cancel()?;
            let raw = [(reqwest::header::ACCEPT, reqwest::header::HeaderValue::from_static("application/vnd.github.raw+json"))].into_iter().collect();
            let got = self.rt.block_on(async {
                let a = self.request(Method::GET, &format!("/repos/{}/git/blobs/{}", repo, sha)).headers(raw).send().await?;
                Ok::<_, reqwest::Error>((a.status(), a.bytes().await?))
            });
            match got {
                Ok((s, b)) if s.is_success() => return Ok(b.to_vec()),
                Ok((s, _)) if round >= 2 || s.is_client_error() => return Err(format!("GitHub meldet einen Fehler ({}): {}", s.as_u16(), "blob")),
                Err(e) if round >= 2 => return Err(net(e).text),
                _ => std::thread::sleep(Duration::from_secs(1)),
            }
            round += 1;
        }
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
    about: String,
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
    Ok(Head { repo, sha, private: v["private"].as_bool().unwrap_or(false), about: v["description"].as_str().unwrap_or("").into() })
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

// Neues, leeres Repository im angemeldeten Konto; Ergebnis: „Besitzer/Name“
pub fn create_repo(name: &str, description: &str, private: bool) -> Result<String, String> {
    let _run = Running::start()?;
    create_repo_with(&Github::new(API, need_token()?)?, name, description, private)
}

fn create_repo_with(g: &Github, name: &str, description: &str, private: bool) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.len() > 100 || name.starts_with('.') || name.to_lowercase().ends_with(".git") || !name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) {
        return Err("Der Name darf nur Buchstaben ohne Umlaute, Ziffern, „-“, „_“ und „.“ enthalten.".into());
    }
    let text: String = description.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(350).collect();
    let v = g.call(Method::POST, "/user/repos", Some(&json!({ "name": name, "description": text, "private": private, "auto_init": false })), &|_| {}).map_err(|f| match f.status {
        422 => format!("Ein Repository „{}“ gibt es in diesem Konto schon.", name),
        403 | 404 => "Die Anmeldung erlaubt das Anlegen von Repositories nicht. Bitte im Browser anmelden oder dem Zugriffstoken bei „Administration“ die Stufe „Read and write“ geben.".to_string(),
        _ => f.text,
    })?;
    v["full_name"].as_str().map(String::from).ok_or_else(|| "Unerwartete Antwort von GitHub.".into())
}

// Beschreibung für ein neues Repository aus dem Inhalt der Library: Anzahl, häufigste Arten von Bauteilen, Dateien
pub fn describe(lib: &Path, english: bool) -> Result<String, String> {
    let scan = library::scan(lib);
    let parts: Vec<&library::Part> = scan.parts.iter().filter(|p| !p.power).collect();
    let sum = |f: fn(&library::LibStats) -> usize| scan.libs.iter().map(f).sum::<usize>();
    Ok(description(&parts, [sum(|l| l.footprints), sum(|l| l.models), sum(|l| l.datasheets)], english))
}

const KINDS: [(&str, &str, &str); 22] = [
    ("R", "Widerstände", "resistors"), ("C", "Kondensatoren", "capacitors"), ("L", "Induktivitäten", "inductors"), ("D", "Dioden und LEDs", "diodes and LEDs"),
    ("LED", "Dioden und LEDs", "diodes and LEDs"), ("Q", "Transistoren", "transistors"), ("T", "Transformatoren", "transformers"), ("U", "ICs", "ICs"), ("IC", "ICs", "ICs"),
    ("J", "Steckverbinder", "connectors"), ("P", "Steckverbinder", "connectors"), ("X", "Quarze und Oszillatoren", "crystals and oscillators"), ("Y", "Quarze und Oszillatoren", "crystals and oscillators"),
    ("F", "Sicherungen", "fuses"), ("FB", "Ferrite", "ferrite beads"), ("SW", "Schalter", "switches"), ("S", "Schalter", "switches"), ("K", "Relais", "relays"), ("RL", "Relais", "relays"),
    ("BT", "Batterien", "batteries"), ("RV", "Potentiometer", "potentiometers"), ("RN", "Widerstandsnetzwerke", "resistor networks"),
];

fn description(parts: &[&library::Part], files: [usize; 3], english: bool) -> String {
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for p in parts {
        let r = p.props.get("Reference").map(|x| x.trim_end_matches(|c: char| c.is_ascii_digit() || c == '?' || c == '*').to_uppercase()).unwrap_or_default();
        if let Some(k) = KINDS.iter().find(|k| k.0 == r) {
            *kinds.entry(if english { k.2 } else { k.1 }).or_default() += 1;
        }
    }
    let mut v: Vec<(&str, usize)> = kinds.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let join = |v: Vec<String>, and: &str| match v.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} {} {}", rest.join(", "), and, last),
        Some((last, _)) => last.clone(),
        None => String::new(),
    };
    let and = if english { "and" } else { "und" };
    let more = v.len() > 6;
    let mut names: Vec<String> = v.iter().take(6).map(|x| x.0.to_string()).collect();
    if more {
        names.push(if english { "more" } else { "mehr" }.into());
    }
    let one = |n: usize, s: &str, m: &str| if n == 1 { format!("1 {}", s) } else { format!("{} {}", n, m) };
    let count = if english { one(parts.len(), "part", "parts") } else { one(parts.len(), "Bauteil", "Bauteilen") };
    let words = if english { [("footprint", "footprints"), ("3D model", "3D models"), ("datasheet", "datasheets")] } else { [("Footprint", "Footprints"), ("3D-Modell", "3D-Modelle"), ("Datenblatt", "Datenblätter")] };
    let extra: Vec<String> = files.iter().zip(words).filter(|(n, _)| **n > 0).map(|(n, w)| one(*n, w.0, w.1)).collect();
    let mut t = if english { format!("KiCad library with {}", count) } else { format!("KiCad-Library mit {}", count) };
    if !names.is_empty() {
        t += &format!(": {}", join(names, and));
    }
    t += ".";
    if !extra.is_empty() {
        t += &if english { format!(" Includes {}.", join(extra, and)) } else { format!(" Dazu {}.", join(extra, and)) };
    }
    t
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
pub(crate) fn junk(name: &str) -> bool {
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

pub(crate) fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

// Nummer, unter der Git diesen Inhalt führt
pub(crate) fn blob_sha(b: &[u8]) -> String {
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
    pub too_big: Vec<String>, // zu groß für GitHub, bleiben nur auf diesem PC
    #[serde(skip)]
    about: String,      // Beschreibung des Repositories
    pub id: String,     // Prüfsumme des Plans; hochgeladen wird nur, was der Nutzer gesehen hat
}

pub(crate) struct Item {
    pub path: String,
    file: Option<PathBuf>, // None: auf GitHub löschen
    pub sha: String,
    size: u64,
}

// Alle Dateien und Ordner eines Commits
fn tree_of(g: &Github, repo: &Repo, sha: &str, r: Report) -> Result<BTreeMap<String, Entry>, String> {
    let mut out = BTreeMap::new();
    let mut todo = vec![(String::new(), sha.to_string())];
    while let Some((dir, sha)) = todo.pop() {
        let at = format!("/repos/{}/git/trees/{}", repo.full(), sha);
        let mut v = g.get(&format!("{}?recursive=1", at), r)?;
        // Sehr viele Dateien kürzt GitHub, dann Ordner für Ordner
        let cut = v["truncated"].as_bool() == Some(true);
        if cut {
            v = g.get(&at, r)?;
            if v["truncated"].as_bool() == Some(true) {
                return Err("Das Repository enthält zu viele Dateien.".into());
            }
        }
        for x in v["tree"].as_array().into_iter().flatten() {
            let (Some(p), Some(s), Some(m)) = (x["path"].as_str(), x["sha"].as_str(), x["mode"].as_str()) else { return Err("Unerwartete Antwort von GitHub.".into()) };
            let path = if dir.is_empty() { p.to_string() } else { format!("{}/{}", dir, p) };
            let e = Entry { mode: m.into(), sha: s.into() };
            if cut && e.is_dir() {
                todo.push((path.clone(), s.into()));
            }
            out.insert(path, e);
        }
    }
    Ok(out)
}

pub(crate) struct Compared {
    pub plan: Plan,
    pub items: Vec<Item>,
    pub tree: BTreeMap<String, Entry>, // Stand auf GitHub
}

pub(crate) fn make_plan(g: &Github, lib: &Path, repo: &Repo, r: Report) -> Result<Compared, String> {
    if !env::is_library_root(lib) {
        return Err("Der Bibliotheksordner enthält keine Unterordner „symbols“ und „footprints“.".into());
    }
    say(r, "Stand auf GitHub wird abgefragt", 0, 0);
    let h = head(g, repo, r)?;
    let tree = if h.sha.is_empty() { BTreeMap::new() } else { tree_of(g, &h.repo, &h.sha, r)? };
    let any = tree.values().any(|e| !e.is_dir());
    let remote: BTreeMap<&String, &String> = tree.iter().filter(|(p, e)| !e.is_dir() && managed(p)).map(|(p, e)| (p, &e.sha)).collect();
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
            p.too_big.push(path.clone());
            continue;
        }
        let sha = blob_sha(&b);
        match remote.get(path) {
            Some(x) if **x == sha => continue,
            Some(_) => p.changed.push(path.clone()),
            None => p.added.push(path.clone()),
        }
        items.push(Item { path: path.clone(), file: Some(file.clone()), sha, size: b.len() as u64 });
    }
    for path in remote.keys().filter(|x| !files.contains_key(**x)) {
        // README und LICENSE bleiben stehen; ebenso Ordner, die es hier gar nicht gibt (nie geladen)
        if path.split_once('/').is_some_and(|(d, _)| lib.join(d).is_dir()) {
            p.deleted.push(path.to_string());
            items.push(Item { path: path.to_string(), file: None, sha: String::new(), size: 0 });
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
    p.about = h.about;
    Ok(Compared { plan: p, items, tree })
}

pub fn plan(lib: &Path, repo: &str, r: Report) -> Result<Plan, String> {
    let _run = Running::start()?;
    let p = make_plan(&Github::new(API, need_token()?)?, lib, &parse_url(repo)?, r)?.plan;
    Ok(p)
}

// Vergleich mit dem Repository; f bekommt ihn zusammen mit dem Zugriff auf die Inhalte dort
pub(crate) fn compare<T>(lib: &Path, repo: &str, r: Report, f: impl FnOnce(Compared, &dyn Fn(&str) -> Result<Vec<u8>, String>) -> Result<T, String>) -> Result<T, String> {
    let _run = Running::start()?;
    let g = Github::new(API, need_token()?)?;
    let c = make_plan(&g, lib, &parse_url(repo)?, r)?;
    let name = c.plan.repo.clone();
    f(c, &|sha| g.blob(&name, sha))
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
    let Compared { plan: p, items, tree } = make_plan(g, lib, repo, r)?;
    if p.id != id {
        return Err("Die Library oder das Repository hat sich inzwischen geändert. Bitte die Änderungen neu ansehen.".into());
    }
    let repo = Repo { branch: p.branch.clone(), ..parse_url(&p.repo)? };
    if items.is_empty() {
        remember(&repo, lib, &p.head);
        return Ok(Uploaded { url: format!("https://github.com/{}", repo.full()), files: 0 });
    }
    let files = items.len();
    let (mut new, mut gone) = (Vec::new(), Vec::new());
    for i in items {
        match i.file {
            Some(f) => new.push(New { path: i.path, sha: i.sha, size: i.size, source: Source::File(f, repo_bytes) }),
            None => gone.push(i.path),
        }
    }
    if p.head.is_empty() && !new.iter().any(|n| n.path == "README.md") {
        let text = if p.about.is_empty() { format!("# {}\n", repo.name) } else { format!("# {}\n\n{}\n", repo.name, p.about) }.into_bytes();
        new.push(New { path: "README.md".into(), sha: blob_sha(&text), size: text.len() as u64, source: Source::Bytes(text) });
    }
    let who = author(g, r)?;
    let to = gitpush::Target { repo: &repo.full(), branch: &repo.branch, old: &p.head };
    let commit = gitpush::push(g, &to, &tree, &new, &gone, &who, message, r).map_err(|f| match f {
        gitpush::Failed::Moved => "Auf GitHub ist inzwischen ein neuer Stand. Bitte die Änderungen neu ansehen.".to_string(),
        gitpush::Failed::Text(t) => t,
    })?;
    remember(&repo, lib, &commit);
    Ok(Uploaded { url: format!("https://github.com/{}/commit/{}", repo.full(), commit), files })
}

// Das angemeldete Konto steht am Commit, mit der Adresse, unter der GitHub es ohne echte E-Mail kennt
fn author(g: &Github, r: Report) -> Result<gitpush::Author, String> {
    let v = g.get("/user", r)?;
    let login = v["login"].as_str().ok_or("GitHub nennt kein Konto zu dieser Anmeldung.")?;
    let id = v["id"].as_u64().map(|n| format!("{}+", n)).unwrap_or_default();
    Ok(gitpush::Author { name: v["name"].as_str().filter(|n| !n.trim().is_empty()).unwrap_or(login).into(), mail: format!("{}{}@users.noreply.github.com", id, login) })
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
    pub linked: usize,           // zugeordnete Footprints, Datenblätter und 3D-Modelle
    pub prices: usize,           // Bauteile, die ihre bisherigen Preise und Lagerbestände behalten haben
    pub database: usize,         // Bauteile aus einer Datenbank-Bibliothek
    pub converted: usize,        // Bibliotheken aus älteren oder fremden Formaten
    pub skipped: Vec<String>,    // nicht übernommen, mit Grund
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
    let mut found = libmap::Found::default();
    let own = libmap::own_layout(zip_names(zip)?.iter().map(|x| x.as_str()));
    if own {
        unpack(zip, &new, r)?;
        check_library(&new, repo)?;
        for (_, f) in sym_files(&new)? {
            let _ = libmap::upgrade_symbols(&f, &cli);
        }
    } else {
        let raw = unpack_all(zip, &work.join("roh"), r)?;
        libmap::arrange(&raw, &repo.name, &new, work, &cli, &mut found, r)?;
        drop(raw);
        let _ = clear(&work.join("roh"));
        let (s, f) = (!sym_files(&new)?.is_empty(), new.join("footprints").is_dir());
        if !s && !f {
            return Err(format!("In {} wurden keine Symbole und keine Footprints für KiCad gefunden.", repo.full()));
        }
        if !s && !merge {
            return Err(format!("{} enthält Footprints, aber keine Symbole. Es lässt sich nur integrieren, nicht als Ersatz laden.", repo.full()));
        }
        // die Lizenz der eigenen Library bleibt beim Integrieren stehen
        if merge && lib.join("LICENSE").is_file() {
            let _ = fs::remove_file(new.join("LICENSE"));
        }
    }
    libmap::link(&new, !own, &mut found, r)?;
    let mut out = Imported { linked: found.linked, database: found.database, converted: found.converted, skipped: found.skipped, ..Default::default() };
    if merge {
        merge_into(&new, lib, &mut out, r)?;
    }
    out.prices = keep_supplier(&new, lib)?;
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

#[cfg(not(test))]
fn cli(a: &[&str]) -> Result<(), String> {
    extra::run_cli(a)
}
// im Test nur mit angegebenem kicad-cli
#[cfg(test)]
fn cli(a: &[&str]) -> Result<(), String> {
    let c = std::env::var("KED_TEST_CLI").map_err(|e| e.to_string())?;
    let o = Command::new(c).args(a).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).to_string()) }
}

fn broken(e: &dyn std::fmt::Display) -> String {
    format!("Das ZIP von GitHub ist beschädigt: {}", e)
}

// Dateinamen im ZIP ohne den obersten Ordner
fn zip_names(zip: &[u8]) -> Result<Vec<String>, String> {
    let z = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|e| broken(&e))?;
    let v = z.file_names().filter_map(|n| n.ok()).filter_map(|n| n.split_once('/').map(|x| x.1.to_string())).filter(|n| !n.is_empty() && !n.ends_with('/')).collect();
    Ok(v)
}

// Repository mit fremdem Aufbau: alles, was zu einer Library gehören kann, unter laufenden Nummern ablegen
fn unpack_all(zip: &[u8], to: &Path, r: Report) -> Result<Vec<libmap::Raw>, String> {
    fs::create_dir_all(to).map_err(|e| format!("{}: {}", to.display(), e))?;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|e| broken(&e))?;
    let (total, mut size) = (z.len() as u64, 0u64);
    let mut out = Vec::new();
    for i in 0..z.len() {
        if i % 20 == 0 {
            check_cancel()?;
            say(r, "Dateien werden entpackt", i as u64, total);
        }
        let f = z.by_index(i).map_err(|e| broken(&e))?;
        let Some(path) = f.name().ok().and_then(|n| n.split_once('/').map(|x| x.1.to_string())).filter(|p| f.is_file() && libmap::wanted(p)) else { continue };
        let mut b = Vec::new();
        f.take(MAX_UNPACKED - size + 1).read_to_end(&mut b).map_err(|e| broken(&e))?;
        size += b.len() as u64;
        if size > MAX_UNPACKED {
            return Err("Das Repository ist zu groß (mehr als 4 GB).".into());
        }
        if b.starts_with(b"version https://git-lfs.github.com/spec/") {
            // ohne 3D-Modelle und Datenblätter ist die Library trotzdem brauchbar
            if path.to_lowercase().ends_with(".kicad_sym") || path.to_lowercase().ends_with(".kicad_mod") {
                return Err(format!("Das Repository verwendet Git LFS, das unterstützt das Programm nicht: {}", path));
            }
            continue;
        }
        let file = to.join(i.to_string());
        fs::write(&file, &b).map_err(|e| format!("{}: {}", file.display(), e))?;
        out.push(libmap::Raw { path, file });
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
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
    let bad = broken;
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
pub(crate) fn write_file(file: &Path, path: &str, b: &[u8]) -> Result<(), String> {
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

pub(crate) fn read_lf(f: &Path) -> Result<String, String> {
    let b = fs::read(f).map_err(|e| format!("{}: {}", f.display(), e))?;
    String::from_utf8(lf(&b)).map(|t| t.trim_start_matches('\u{feff}').to_string()).map_err(|_| format!("Die Symbolbibliothek {} ist nicht lesbar.", f.display()))
}

// vollständig: Kopf einer Symbolbibliothek und alle Klammern geschlossen
pub(crate) fn sound(t: &str) -> bool {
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

pub(crate) fn stem(path: &str) -> &str {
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

// ------------------------------------------------------------------ Preise und Lagerbestände behalten
// GitHub enthält sie nicht. Jede Quelle eines geladenen Bauteils bekommt deshalb die bisherigen Werte dieses PCs, beim
// Integrieren und beim Ersetzen. Es zählt die Bestellnummer, nicht der Name: So bleiben die Werte auch, wenn ein Bauteil auf
// GitHub umbenannt oder verschoben wurde oder dort eine andere Quelle an erster Stelle steht.

// Preis- oder Lagerfeld -> (Mouser, Nummer der Quelle, Preisstaffel); ohne Staffel ist es das Lager
fn supplier_field(k: &str) -> Option<(bool, usize, Option<String>)> {
    let source = |t: &str| match t.split_once(' ') {
        Some(("2", r)) => (2, r.to_string()),
        Some(("3", r)) => (3, r.to_string()),
        _ => (1, t.to_string()),
    };
    if let Some(r) = k.strip_prefix("Stock ") {
        let (n, r) = source(r);
        return match r.as_str() {
            "(LCSC)" => Some((false, n, None)),
            "(Mouser)" => Some((true, n, None)),
            _ => None,
        };
    }
    let r = k.strip_prefix("Price ")?;
    // bis 0.3.8 hießen die Felder von LCSC „Price (EUR, …“
    let (mouser, r) = r.strip_prefix("Mouser ").map(|r| (true, r)).unwrap_or((false, r.strip_prefix("LCSC ").unwrap_or(r)));
    let (n, tier) = source(r);
    tier.starts_with("(EUR, ").then_some((mouser, n, Some(tier)))
}

fn supplier_name(mouser: bool, n: usize, tier: Option<&str>) -> String {
    let s = if mouser { "Mouser" } else { "LCSC" };
    let n = if n > 1 { format!(" {}", n) } else { String::new() };
    match tier {
        Some(t) => format!("Price {}{} {}", s, n, t),
        None => format!("Stock{} ({})", n, s),
    }
}

// Bestellnummer, MPN und Hersteller einer Quelle, für den Vergleich in Großbuchstaben
fn source_ids(p: &library::Part, mouser: bool, n: usize) -> [String; 3] {
    [if mouser { "Mouser" } else { "LCSC" }, "MPN", "Manufacturer"].map(|k| {
        let k = if n > 1 { format!("{} {}", k, n) } else { k.to_string() };
        p.props.get(&k).map(|v| v.trim().to_uppercase()).unwrap_or_default()
    })
}

// bisherige Werte einer Quelle bei einem Lieferanten
struct Known {
    ids: [String; 3],
    values: Vec<(Option<String>, String)>, // (Preisstaffel, Wert)
}

// Ergebnis: Zahl der Bauteile, die Werte behalten haben
fn keep_supplier(new: &Path, lib: &Path) -> Result<usize, String> {
    let mut known: Vec<Known> = Vec::new();
    let (mut by_number, mut by_mpn) = (BTreeMap::new(), BTreeMap::new());
    for (path, f) in sym_files(lib)? {
        // eine unlesbare Datei hält das Ersetzen nicht auf
        let Ok(t) = read_lf(&f) else { continue };
        for p in library::parse_symbols(&t, stem(&path)) {
            for (mouser, n) in SOURCES {
                let mut values: Vec<_> = p.props.iter().filter(|(_, v)| !v.trim().is_empty()).filter_map(|(k, v)| supplier_field(k).filter(|x| (x.0, x.1) == (mouser, n)).map(|x| (x.2, v.clone()))).collect();
                if values.is_empty() {
                    continue;
                }
                values.sort();
                let ids = source_ids(&p, mouser, n);
                let i = known.len();
                if !ids[0].is_empty() {
                    by_number.entry((mouser, ids[0].clone())).or_insert(i);
                }
                if !ids[1].is_empty() {
                    by_mpn.entry((mouser, ids[1].clone())).or_insert_with(Vec::new).push(i);
                }
                known.push(Known { ids, values });
            }
        }
    }
    if known.is_empty() {
        return Ok(0);
    }
    let mut count = 0;
    for (path, f) in sym_files(new)? {
        let old = read_lf(&f)?;
        let parts: BTreeMap<String, library::Part> = library::parse_symbols(&old, stem(&path)).into_iter().map(|p| (p.symbol.clone(), p)).collect();
        let mut text = old.clone();
        let mut spots = extra::top_symbols(&old);
        spots.reverse();
        for (name, a, z) in spots {
            let Some(p) = parts.get(&name) else { continue };
            let mut b = text[a..=z].to_string();
            let mut kept = false;
            for (mouser, n) in SOURCES {
                let ids = source_ids(p, mouser, n);
                // Ohne gemeinsame Bestellnummer genügt die MPN, solange sich Nummer und Hersteller nicht widersprechen
                let fits = |o: &[String; 3]| [0, 2].iter().all(|i| o[*i].is_empty() || ids[*i].is_empty() || o[*i] == ids[*i]);
                let hit = by_number.get(&(mouser, ids[0].clone())).copied().or_else(|| by_mpn.get(&(mouser, ids[1].clone())).and_then(|v| v.iter().copied().find(|i| fits(&known[*i].ids))));
                let Some(k) = hit.map(|i| &known[i]) else { continue };
                // Felder dieser Quelle, die es bisher nicht gab, gehören zu einer anderen Preisstaffel
                let price = k.values.iter().any(|v| v.0.is_some());
                for field in p.props.keys() {
                    if let Some((m, i, Some(t))) = supplier_field(field) {
                        if price && (m, i) == (mouser, n) && (!k.values.iter().any(|v| v.0.as_ref() == Some(&t)) || *field != supplier_name(m, i, Some(&t))) {
                            extra::remove_prop(&mut b, field);
                        }
                    }
                }
                for (tier, v) in &k.values {
                    extra::set_prop(&mut b, &supplier_name(mouser, n, tier.as_deref()), v);
                }
                kept = true;
            }
            if kept {
                count += 1;
                text.replace_range(a..=z, &b);
            }
        }
        if text != old {
            if !sound(&text) {
                return Err(format!("Die Preise und Lagerbestände ließen sich nicht in {} übernehmen. Es wurde nichts geändert.", path));
            }
            write_file(&f, &path, text.as_bytes())?;
        }
    }
    Ok(count)
}

const SOURCES: [(bool, usize); 6] = [(false, 1), (false, 2), (false, 3), (true, 1), (true, 2), (true, 3)];

// Symbole derselben Bibliothek: der Stand von GitHub gilt, nur lokal vorhandene kommen dazu
fn merge_symbols(new: &str, old: &str, name: &str, numbers: &BTreeSet<String>, out: &mut Imported) -> Result<String, String> {
    let blocks = |t: &str| -> Vec<(String, String)> { extra::top_symbols(t).into_iter().map(|(n, a, z)| (n, t[a..=z].to_string())).collect() };
    let props = |t: &str| -> BTreeMap<String, library::Part> { library::parse_symbols(t, name).into_iter().map(|p| (p.symbol.clone(), p)).collect() };
    let (mine, my, their) = (blocks(old), props(old), props(new));
    let supplier = |k: &str| k.starts_with("Price") || k.starts_with("Stock");
    let mut text = new.to_string();
    for (n, _, _) in extra::top_symbols(new) {
        let (Some(o), Some(t)) = (my.get(&n), their.get(&n)) else { continue };
        let same = |p: &library::Part| p.props.iter().filter(|(k, v)| !supplier(k) && !v.trim().is_empty()).map(|(k, v)| (k.clone(), v.trim().to_string())).collect::<BTreeMap<_, _>>();
        if same(o) != same(t) {
            out.replaced += 1;
        }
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

// Tests, die „Abbrechen“ auslösen oder davon betroffen wären, laufen nacheinander
#[cfg(test)]
pub(crate) fn test_guard() -> std::sync::MutexGuard<'static, ()> {
    let one = tests::ONE.lock().unwrap_or_else(|e| e.into_inner());
    CANCEL.store(false, Ordering::SeqCst);
    one
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::sync::{Arc, Mutex, MutexGuard};

    // Der Merker SYNC ist für alle Tests derselbe, deshalb laufen sie nacheinander
    pub(super) static ONE: Mutex<()> = Mutex::new(());

    type Tree = BTreeMap<String, String>;

    // GitHub im Speicher: ein Repository o/r mit dem Branch main
    #[derive(Default)]
    struct Store {
        blobs: BTreeMap<String, Vec<u8>>,
        trees: BTreeMap<String, Vec<(String, String, String)>>, // (Art, Name, Nummer) wie in Git
        commits: BTreeMap<String, (String, String)>, // Commit -> (Baum, Vorgänger)
        head: String,
        about: String,
        n: usize,
        limit: usize,   // so viele Anfragen zuerst mit „zu viele Anfragen“ ablehnen
        writes: usize,
        cut: usize,     // ab so vielen Einträgen ist die Liste der Dateien gekürzt
    }

    impl Store {
        fn blob(&mut self, b: Vec<u8>) -> String {
            let s = blob_sha(&b);
            self.blobs.insert(s.clone(), b);
            s
        }
        fn tree(&mut self, sha: String, b: &[u8]) {
            assert_eq!(gitpush::object_sha("tree", b), sha);
            let (mut rows, mut b) = (Vec::new(), b);
            while !b.is_empty() {
                let z = b.iter().position(|c| *c == 0).unwrap();
                let (mode, name) = std::str::from_utf8(&b[..z]).unwrap().split_once(' ').unwrap();
                rows.push((mode.to_string(), name.to_string(), hex(&b[z + 1..z + 21])));
                b = &b[z + 21..];
            }
            self.trees.insert(sha, rows);
        }
        fn commit(&mut self, t: Tree) -> String {
            let new: Vec<New> = t.into_iter().map(|(path, sha)| New { path, sha, size: 0, source: Source::Bytes(Vec::new()) }).collect();
            let (top, all) = gitpush::trees(&BTreeMap::new(), &new, &[]);
            for (s, b) in all {
                self.tree(s, &b);
            }
            self.n += 1;
            let c = blob_sha(format!("Commit {}", self.n).as_bytes());
            self.commits.insert(c.clone(), (top, self.head.clone()));
            c
        }
        // alle Einträge samt Ordnern; was ein Baum nennt, muss es auch geben
        fn rows(&self, tree: &str, dir: &str) -> Vec<(String, String, String)> {
            let mut out = Vec::new();
            for (m, n, s) in &self.trees[tree] {
                let p = format!("{}{}", dir, n);
                out.push((m.clone(), p.clone(), s.clone()));
                if m == "40000" {
                    out.extend(self.rows(s, &format!("{}/", p)));
                } else {
                    assert!(self.blobs.contains_key(s), "{}", p);
                }
            }
            out
        }
        // Paket von „git push“ annehmen, wie git-receive-pack
        fn receive(&mut self, body: &[u8]) -> Vec<u8> {
            let z = body.windows(8).position(|w| w == b"0000PACK").unwrap();
            let cmd = String::from_utf8(body[4..z].to_vec()).unwrap();
            let w: Vec<&str> = cmd.split(['\0', ' ']).collect();
            let (old, new) = (w[0], w[1].to_string());
            assert_eq!(w[2], "refs/heads/main");
            let pack = &body[z + 4..];
            let mut h = Sha1::new();
            h.update(&pack[..pack.len() - 20]);
            assert_eq!(h.finalize().to_vec(), pack[pack.len() - 20..]);
            let mut at = 12;
            for _ in 0..u32::from_be_bytes(pack[8..12].try_into().unwrap()) {
                let kind = pack[at] >> 4 & 7;
                while pack[at] & 128 > 0 {
                    at += 1;
                }
                at += 1;
                let mut d = flate2::bufread::ZlibDecoder::new(&pack[at..]);
                let mut b = Vec::new();
                d.read_to_end(&mut b).unwrap();
                at += d.total_in() as usize;
                match kind {
                    3 => drop(self.blob(b)),
                    2 => self.tree(gitpush::object_sha("tree", &b), &b),
                    _ => {
                        let t = String::from_utf8(b.clone()).unwrap();
                        let get = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").to_string();
                        assert!(get("author ").starts_with("Kim <7+kim@users.noreply.github.com> "));
                        self.commits.insert(gitpush::object_sha("commit", &b), (get("tree "), get("parent ")));
                    }
                }
            }
            assert_eq!(at, pack.len() - 20);
            assert!(!self.rows(&self.commits[&new].0, "").is_empty());
            self.writes += 1;
            let have = if self.head.is_empty() { gitpush::NONE } else { &self.head };
            let line = |t: &str| format!("{:04x}{}", t.len() + 4, t);
            let text = if old == have && self.commits[&new].1 == self.head {
                self.head = new;
                line("ok refs/heads/main\n")
            } else {
                line("ng refs/heads/main fetch first\n")
            };
            let data = format!("{}{}0000", line("unpack ok\n"), text);
            format!("{}{}0000", line("\u{2}Resolving\n"), line(&format!("\u{1}{}", data))).into_bytes()
        }
        fn put(&mut self, files: &[(&str, &str)]) {
            let mut t = Tree::new();
            for (p, x) in files {
                t.insert(p.to_string(), self.blob(x.as_bytes().to_vec()));
            }
            self.head = self.commit(t);
        }
        fn now(&self) -> Tree {
            self.commits.get(&self.head).map(|c| self.rows(&c.0, "").into_iter().filter(|x| x.0 != "40000").map(|x| (x.1, x.2)).collect()).unwrap_or_default()
        }
        fn text(&self, p: &str) -> String {
            String::from_utf8(self.blobs[&self.now()[p]].clone()).unwrap()
        }

        fn answer(&mut self, m: &str, path: &str, body: &[u8]) -> (u16, Vec<u8>) {
            let b: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
            let ok = |v: Value| (200, v.to_string().into_bytes());
            let no = |n: u16| (n, json!({ "message": "nein" }).to_string().into_bytes());
            if self.limit > 0 {
                self.limit -= 1;
                return (429, b"{}".to_vec());
            }
            let p = path.strip_prefix("/repos/o/r").unwrap_or(path);
            let last = p.split('?').next().unwrap().rsplit('/').next().unwrap().to_string();
            match (m, p) {
                ("GET", "/user") => ok(json!({ "login": "kim", "id": 7, "name": "Kim" })),
                ("GET", "/o/r.git/info/refs?service=git-receive-pack") => {
                    let t = format!("{} {}\0report-status\n", if self.head.is_empty() { gitpush::NONE } else { &self.head }, if self.head.is_empty() { "capabilities^{}" } else { "refs/heads/main" });
                    (200, format!("001f# service=git-receive-pack\n0000{:04x}{}0000", t.len() + 4, t).into_bytes())
                }
                ("POST", "/o/r.git/git-receive-pack") => (200, self.receive(body)),
                ("GET", "") => ok(json!({ "full_name": "o/r", "default_branch": "main", "private": false, "description": self.about })),
                ("POST", "/user/repos") if b["name"] == "gibtes" => no(422),
                ("POST", "/user/repos") => {
                    assert_eq!((b["private"].as_bool(), b["auto_init"].as_bool()), (Some(true), Some(false)));
                    self.about = b["description"].as_str().unwrap().into();
                    ok(json!({ "full_name": "o/r" }))
                }
                ("GET", "/git/ref/heads/main") if self.head.is_empty() => no(409),
                ("GET", "/git/ref/heads/main") => ok(json!({ "object": { "sha": self.head } })),
                ("GET", x) if x.starts_with("/git/ref/") => no(404),
                ("GET", x) if x.starts_with("/branches") => ok(json!([{ "name": "main" }])),
                ("GET", x) if x.starts_with("/git/trees/") => {
                    let top = self.commits.get(&last).map(|c| c.0.clone()).unwrap_or(last);
                    // lange Listen kürzt GitHub
                    let (all, one) = (self.rows(&top, ""), self.trees[&top].clone());
                    let cut = x.contains("recursive") && all.len() > self.cut;
                    let rows = if x.contains("recursive") { all } else { one };
                    ok(json!({ "truncated": cut, "tree": rows.iter().map(|(m, p, s)| json!({ "path": p, "mode": format!("{:0>6}", m), "type": if m == "40000" { "tree" } else { "blob" }, "sha": s })).collect::<Vec<_>>() }))
                }
                ("GET", x) if x.starts_with("/git/blobs/") => (200, self.blobs[&last].clone()),
                ("GET", x) if x.starts_with("/zipball/") => {
                    let t = self.rows(&self.commits[&last].0, "");
                    let files: Vec<(String, Vec<u8>)> = t.iter().filter(|x| x.0 != "40000").map(|(_, p, s)| (format!("o-r-1/{}", p), self.blobs[s].clone())).collect();
                    (200, zip_of(&files))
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
        let store = Arc::new(Mutex::new(Store { cut: 1000, ..Default::default() }));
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
                let (code, out) = st.lock().unwrap().answer(w[0], w[1], &b);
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
            make_plan(&self.g, &self.lib, &self.repo, &|_| {}).unwrap().plan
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
    fn import_keeps_prices_and_stock() {
        let part = |name: &str, props: &[(&str, &str)]| format!("\t(symbol \"{name}\"\n{}\t)\n", props.iter().map(|(k, v)| format!("\t\t(property \"{k}\" \"{v}\"\n\t\t)\n")).collect::<String>());
        let (l100, l500, m2) = ("Price LCSC (EUR, 100 pcs)", "Price LCSC (EUR, 500 pcs)", "Price Mouser 2 (EUR, 500 pcs)");
        for merge in [false, true] {
            let f = fake(if merge { "preise_integrieren" } else { "preise_ersetzen" });
            let git = lib_text(20241209, &[
                part("Neuer Name", &[("LCSC", "C1"), (l100, ""), ("Stock (LCSC)", ""), ("MPN 2", "M-2"), ("Manufacturer 2", "Foo"), ("Mouser 2", "")]),
                part("Ohne", &[("MPN", "nope-1"), ("Manufacturer", "Foo")]),
                part("Anders", &[("LCSC", "C8"), ("MPN", "M-3"), (l100, "")]),
                part("Fremd", &[("MPN", "M-4"), ("Manufacturer", "Bar")]),
            ]);
            f.store.lock().unwrap().put(&[("symbols/T.kicad_sym", &git), ("footprints/T.pretty/F.kicad_mod", "(footprint)\n")]);
            f.write("symbols/Alt.kicad_sym", &lib_text(1, &[
                part("Alter Name", &[("LCSC", "C1"), (l500, "0,10 €"), ("Stock (LCSC)", "1234"), ("MPN 2", "M-2"), ("Manufacturer 2", "Foo"), ("Mouser 2", "99-M2"), (m2, "0,20 €"), ("Stock 2 (Mouser)", "77")]),
                part("Ohne", &[("MPN", "NOPE-1"), ("Manufacturer", "Foo"), ("Price Mouser (EUR, 500 pcs)", "3 €"), ("Stock (Mouser)", "5")]),
                part("Anders", &[("LCSC", "C7"), ("MPN", "M-3"), (l500, "9 €")]),
                part("Fremd", &[("MPN", "M-4"), ("Manufacturer", "Foo"), ("Stock (Mouser)", "8")]),
            ]));
            let r = f.import(merge).unwrap();
            let t = f.read("symbols/T.kicad_sym");
            let p: BTreeMap<_, _> = library::parse_symbols(&t, "T").into_iter().map(|p| (p.symbol.clone(), p.props)).collect();
            let a = &p["Neuer Name"];
            assert_eq!((a[l500].as_str(), a["Stock (LCSC)"].as_str(), a[m2].as_str(), a["Stock 2 (Mouser)"].as_str()), ("0,10 €", "1234", "0,20 €", "77"));
            assert!(!a.contains_key(l100)); // die Preisstaffel dieses PCs gilt
            assert_eq!((p["Ohne"]["Price Mouser (EUR, 500 pcs)"].as_str(), p["Ohne"]["Stock (Mouser)"].as_str()), ("3 €", "5"));
            // andere Bestellnummer oder anderer Hersteller: anderes Bauteil
            assert_eq!((p["Anders"][l100].as_str(), p["Anders"].contains_key(l500), p["Fremd"].contains_key("Stock (Mouser)")), ("", false, false));
            assert!(!t.replace("\r\n", "").contains('\n'));
            // beim Integrieren kommen die vier Bauteile dieses PCs dazu
            assert_eq!(r.prices, if merge { 6 } else { 2 });
            assert_eq!(f.lib.join("symbols/Alt.kicad_sym").exists(), merge);
        }
        assert_eq!(supplier_field("Price 2 (EUR, 100 pcs)"), Some((false, 2, Some("(EUR, 100 pcs)".into()))));
        assert_eq!(supplier_field("Stock 3 (LCSC)"), Some((false, 3, None)));
        assert_eq!(supplier_field("Stock Code"), None);
    }

    #[test]
    fn new_repository_with_description() {
        let f = fake("anlegen");
        let part = |r: &str| library::Part { props: [("Reference".to_string(), r.to_string())].into(), ..Default::default() };
        let l = [part("R"), part("R?"), part("C"), part("XYZ")];
        let l: Vec<&library::Part> = l.iter().collect();
        assert_eq!(description(&l, [3, 0, 1], true), "KiCad library with 4 parts: resistors and capacitors. Includes 3 footprints and 1 datasheet.");
        assert_eq!(description(&l, [3, 2, 1], false), "KiCad-Library mit 4 Bauteilen: Widerstände und Kondensatoren. Dazu 3 Footprints, 2 3D-Modelle und 1 Datenblatt.");
        assert_eq!(description(&[], [0, 0, 0], true), "KiCad library with 0 parts.");
        assert!(create_repo_with(&f.g, "mit leer", "", true).unwrap_err().contains("Der Name darf"));
        assert!(create_repo_with(&f.g, "gibtes", "", true).unwrap_err().contains("gibt es in diesem Konto schon"));
        assert_eq!(create_repo_with(&f.g, "r", "Meine\n Library", true).unwrap(), "o/r");
        f.write("symbols/T.kicad_sym", &lib_text(20241209, &[sym("A", "C1", "a", "")]));
        f.write("footprints/T.pretty/F.kicad_mod", "(footprint)");
        let p = f.plan();
        f.upload(&p.id).unwrap();
        assert_eq!(f.store.lock().unwrap().text("README.md"), "# r\n\nMeine Library\n");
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
        check(&[("README.md", "x")], "keine Symbole und keine Footprints");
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
        f.store.lock().unwrap().cut = 4; // sehr großes Repository: Ordner für Ordner lesen
        assert_eq!(f.plan().id, p.id);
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

    // 20.000 Bauteile auf beiden Seiten: neue, umbenannte und verschwundene
    #[test]
    fn differences_of_large_libraries() {
        let f = fake("gross");
        let all = |what: &str, r: std::ops::Range<usize>| lib_text(1, &r.map(|n| format!("\t(symbol \"{what}{n}\"\n\t\t(property \"LCSC\" \"C{n}\"\n\t\t)\n\t)\n")).collect::<Vec<_>>());
        f.store.lock().unwrap().put(&[("symbols/L.kicad_sym", &all("Alt", 0..20_000))]);
        f.write("symbols/L.kicad_sym", &all("Neu", 10_000..30_000));
        f.write("footprints/F.pretty/x.kicad_mod", "(footprint)");
        let d = crate::libdiff::build(&f.lib, make_plan(&f.g, &f.lib, &f.repo, &|_| {}).unwrap(), &|sha| f.g.blob("o/r", sha), &|_| {}).unwrap();
        let n = |k: &str| d.rows.iter().filter(|r| r.kind == k).count();
        assert_eq!((n("new"), n("missing"), n("changed")), (10_000, 10_000, 10_000));
        assert!(d.rows.iter().filter(|r| r.kind == "changed").all(|r| r.from == r.symbol.replace("Neu", "L:Alt")));
    }

    // Fenster „Unterschiede“: was ist neu, was fehlt, was hat sich an welchem Bauteil geändert
    #[test]
    fn differences_per_part() {
        let f = fake("vergleich");
        let s = |n: &str, more: &[(&str, &str)]| format!("\t(symbol \"{n}\"\n{}\t\t(symbol \"{n}_0_1\"\n\t\t\t(pin 1)\n\t\t)\n\t)\n", more.iter().map(|(k, v)| format!("\t\t(property \"{k}\" \"{v}\"\n\t\t)\n")).collect::<String>());
        let same = s("Gleich", &[("Value", "1")]);
        f.store.lock().unwrap().put(&[
            ("symbols/A.kicad_sym", &lib_text(1, &[same.clone(), s("Weg", &[("Value", "w"), ("LCSC", "C1")]), s("Wert", &[("Value", "1k"), ("Lifecycle", "Active"), ("Footprint", "F:eins"), ("Price LCSC", "")]), s("Alt", &[("MPN", "M-7"), ("Value", "m")]), s("Zeit", &[("Value", "z")]), s("Bild", &[("Value", "b")])])),
            ("symbols/Format.kicad_sym", &lib_text(1, &[same.clone()])),
            ("footprints/F.pretty/eins.kicad_mod", "(footprint)"), ("datasheets/alt.pdf", "%PDF"),
        ]);
        f.write("symbols/A.kicad_sym", &lib_text(1, &[same.clone(), s("Wert", &[("Value", "2k"), ("Lifecycle", "NRND"), ("Footprint", "F:eins"), ("Price LCSC", "0,5"), ("Neu", "x")]), s("Zeit", &[("Value", "z"), ("Created", "2026-01-01 10:00")]), s("Bild", &[("Value", "b")]).replace("pin 1", "pin 2"), s("Dazu", &[("Value", "d"), ("Footprint", "F:zwei")])]));
        f.write("symbols/B.kicad_sym", &lib_text(1, &[s("Umbenannt", &[("MPN", "M-7"), ("Value", "m")])]));
        f.write("symbols/Format.kicad_sym", &lib_text(2, &[same]));
        f.write("footprints/F.pretty/eins.kicad_mod", "(footprint neu (model \"${KICAD_LIBRARY}/3dmodels/m.step\"))");
        f.write("footprints/F.pretty/zwei.kicad_mod", "(footprint)");
        f.write("3dmodels/m.step", "ISO");
        f.write("datasheets/neu.pdf", "%PDF");
        let c = make_plan(&f.g, &f.lib, &f.repo, &|_| {}).unwrap();
        let d = crate::libdiff::build(&f.lib, c, &|sha| f.g.blob("o/r", sha), &|_| {}).unwrap();
        let names: Vec<String> = d.rows.iter().map(|r| format!("{} {}:{}{}", r.kind, r.library, r.symbol, if r.from.is_empty() { String::new() } else { format!(" < {}", r.from) })).collect();
        assert_eq!(names, ["new A:Dazu", "missing A:Weg", "changed A:Bild", "changed A:Wert", "changed B:Umbenannt < A:Alt"]);
        assert_eq!(d.dates_only, 1);
        let w = &d.rows[3];
        let v: Vec<String> = w.fields.iter().map(|x| format!("{}: {} > {}", x.name, x.old, x.new)).collect();
        assert_eq!((v, w.drawing), (vec!["Lifecycle: Active > NRND".to_string(), "Neu:  > x".into(), "Value: 1k > 2k".into()], false));
        assert_eq!(w.files.iter().map(|x| format!("{} {}", x.kind, x.what)).collect::<Vec<_>>(), ["new model", "changed footprint"]);
        assert!(d.rows[2].drawing && d.rows[2].fields.is_empty() && d.rows[0].files[0].path.ends_with("zwei.kicad_mod"));
        let rest: Vec<String> = d.files.iter().map(|x| format!("{} {}", x.kind, x.path)).collect();
        assert_eq!(rest, ["new datasheets/neu.pdf", "changed symbols/Format.kicad_sym", "missing datasheets/alt.pdf"]);
    }

    // GitHub nimmt keine Datei über 100 MB: sie bleibt hier, der Rest geht hoch
    #[test]
    fn files_too_big_for_github_stay_here() {
        let f = fake("gross");
        f.write("symbols/T.kicad_sym", &lib_text(1, &[sym("A", "C1", "a", "")]));
        f.write("footprints/T.pretty/F.kicad_mod", "(footprint)");
        f.write("3dmodels/x.step", "");
        fs::File::create(f.lib.join("3dmodels/x.step")).unwrap().set_len(MAX_FILE as u64 + 1).unwrap();
        let p = f.plan();
        assert_eq!((p.too_big.as_slice(), p.added.len()), (&["3dmodels/x.step".to_string()][..], 2));
        f.upload(&p.id).unwrap();
        assert!(!f.store.lock().unwrap().now().contains_key("3dmodels/x.step"));
        assert!(f.plan().added.is_empty());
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

    // Repository mit fremdem Aufbau: Ordnernamen, Tabellen, kaputte Verweise, Felder mit anderem Namen, Datenbank
    #[test]
    fn foreign_layout() {
        let f = fake("fremd");
        let s = |name: &str, fp: &str, more: &str| format!("\t(symbol \"{name}\"\n\t\t(property \"Reference\" \"R\"\n\t\t)\n\t\t(property \"Value\" \"{name}\"\n\t\t)\n\t\t(property \"Footprint\" \"{fp}\"\n\t\t)\n{more}\t)\n");
        let p = |k: &str, v: &str| format!("\t\t(property \"{k}\" \"{v}\"\n\t\t)\n");
        let a = lib_text(20241209, &[
            s("R1", "Alt:R0402", &(p("Manufacturer Part Number", "RC0402") + &p("LCSC Part", "C123") + &p("Datasheet", "${X}/docs/r1.pdf"))),
            s("J 5/2", "", ""), s("Basis", "", ""),
        ]);
        let db = std::env::temp_dir().join(format!("ked_db_{}", std::process::id()));
        let _ = fs::remove_file(&db);
        let c = rusqlite::Connection::open(&db).unwrap();
        c.execute_batch("CREATE TABLE \"T 1\" (PN, Sym, Fp, Val, \"Manufacturer Part Number\", Author);
            INSERT INTO \"T 1\" VALUES ('R_10K:1','Res:Basis','Chip SMD:R0402','10k \"x\"','AC10','ich');
            INSERT INTO \"T 1\" VALUES ('Basis','Res:Basis','Chip SMD:R0402','b',NULL,NULL);
            INSERT INTO \"T 1\" VALUES ('Weg','Res:Fehlt','Chip SMD:R0402','b',NULL,NULL);").unwrap();
        drop(c);
        let cfg = json!({ "source": { "connection_string": "Driver={SQLite3};Database=${CWD}/teile.sqlite;" }, "libraries": [{ "table": "T 1", "key": "PN", "symbols": "Sym", "footprints": "Fp",
            "fields": [{ "column": "Val", "name": "Value" }, { "column": "Manufacturer Part Number", "name": "Manufacturer Part Number" }, { "column": "Author", "name": "Author" }] }] }).to_string();
        {
            let mut st = f.store.lock().unwrap();
            st.put(&[
                ("README.md", "fremd"), ("LICENSE.txt", "frei"), ("SchLib/Teile A.kicad_sym", &a), ("demo/x-cache.kicad_sym", &a),
                ("sym-lib-table", "(sym_lib_table\n  (lib (name \"Res\")(type \"KiCad\")(uri \"${Y}/SchLib/Teile A.kicad_sym\")(options \"\")(descr \"\"))\n)"),
                ("PcbLib/Chip SMD.pretty/R0402.kicad_mod", "(footprint \"R0402\"\n\t(model \"${Z}/r0402.step\"\n\t)\n)\n"),
                ("PcbLib/Stecker/J 5_2.kicad_mod", "(module J (model C:/x/fehlt.wrl))\n"),
                ("mech/r0402.STEP", "ISO"), ("mech/platine.step", "ISO"), ("docs/r1.pdf", "%PDF"), ("docs/anleitung.pdf", "%PDF"), ("db/teile.kicad_dbl", &cfg),
            ]);
            let s = st.blob(fs::read(&db).unwrap());
            let mut t = st.now();
            t.insert("db/teile.sqlite".into(), s);
            st.head = st.commit(t);
        }
        let _ = fs::remove_file(&db);
        f.write("LICENSE", "meine");
        f.write("symbols/Eigen.kicad_sym", &lib_text(20241209, &[sym("E", "C9", "e", "")]));
        let r = f.import(true).unwrap();
        assert_eq!((r.database, r.kept_parts, r.parts), (2, 1, 5));
        assert_eq!(r.skipped, ["1 Einträge der Datenbank ohne passendes Symbol"]);
        assert_eq!(f.state().keys().cloned().collect::<Vec<_>>(), [
            "3dmodels/mech.3dshapes/r0402.STEP", "LICENSE", "datasheets/docs/r1.pdf", "footprints/Chip SMD.pretty/R0402.kicad_mod",
            "footprints/Stecker.pretty/J 5_2.kicad_mod", "symbols/Eigen.kicad_sym", "symbols/Res.kicad_sym",
        ]);
        assert_eq!(f.read("LICENSE"), "meine");
        assert!(f.read("footprints/Chip SMD.pretty/R0402.kicad_mod").contains("(model \"${KICAD_LIBRARY}/3dmodels/mech.3dshapes/r0402.STEP\""));
        let parts = library::scan(&f.lib).parts;
        let get = |s: &str, k: &str| parts.iter().find(|p| p.symbol == s).unwrap_or_else(|| panic!("{}", s)).props.get(k).cloned().unwrap_or_default();
        assert_eq!([get("R1", "Footprint"), get("R1", "MPN"), get("R1", "LCSC"), get("R1", "Datasheet")], ["Chip SMD:R0402", "RC0402", "C123", "${KICAD_LIBRARY}/datasheets/docs/r1.pdf"]);
        assert_eq!(get("J 5/2", "Footprint"), "Stecker:J 5_2");
        assert_eq!([get("R_10K_1", "Footprint"), get("R_10K_1", "MPN"), get("R_10K_1", "Value"), get("R_10K_1", "Reference"), get("R_10K_1", "Author")], ["Chip SMD:R0402", "AC10", "10k \"x\"", "R", ""]);
        assert_eq!([get("Basis", "Footprint"), get("Basis", "Value")], ["Chip SMD:R0402", "b"]);
        assert!(f.read("symbols/Res.kicad_sym").contains("(extends \"Basis\")"));

        // ohne Symbole nur integrieren, ganz ohne Library bleibt alles, wie es ist
        f.store.lock().unwrap().put(&[("x/A.pretty/A.kicad_mod", "(footprint \"A\")\n")]);
        let before = f.state();
        assert!(f.import(false).unwrap_err().contains("nur integrieren"));
        f.store.lock().unwrap().put(&[("main.c", "int main;"), ("x.lib", "* spice")]);
        assert!(f.import(true).unwrap_err().contains("keine Symbole"));
        assert_eq!(f.state(), before);
    }

    // beliebiges Repository als ZIP: KED_FOREIGN_ZIP, Ergebnis bleibt in KED_FOREIGN_OUT; KED_TEST_CLI: kicad-cli
    #[test]
    #[ignore]
    fn foreign_library() {
        let out = PathBuf::from(std::env::var("KED_FOREIGN_OUT").unwrap());
        let _ = fs::remove_dir_all(&out);
        fs::create_dir_all(&out).unwrap();
        let zip = fs::read(std::env::var("KED_FOREIGN_ZIP").unwrap()).unwrap();
        let t = std::time::Instant::now();
        let r = build_and_swap(&out, &out.join(STAGE), &parse_url("o/fremd").unwrap(), &zip, false, &|_| {}).unwrap();
        println!("{:?} {:#?}", t.elapsed(), r);
        let t = std::time::Instant::now();
        println!("{} Bauteile, gelesen in {:?}", library::scan(&out).parts.len(), t.elapsed());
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
