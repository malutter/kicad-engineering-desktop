// Hochladen wie „git push“, ohne git.exe: Die neuen Dateien, Ordner und der Commit gehen als ein Paket (Packfile) über
// das Git-Protokoll an GitHub. Die Schnittstelle api.github.com lehnt größere Dateien ab (etwa ab 40 MB), auf diesem Weg
// gilt nur die Grenze von 100 MB je Datei. Ein Paket darf höchstens 2 GB groß sein, mehr geht in Teilen über einen
// Hilfsbranch; der eigentliche Branch ändert sich erst ganz am Schluss.
use crate::libsync::{blob_sha, check_cancel, hex, net, say, Github, Report};
use base64::Engine;
use flate2::{write::ZlibEncoder, Compression};
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufWriter, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const NONE: &str = "0000000000000000000000000000000000000000";
const PART: u64 = 1 << 30; // so viel Inhalt höchstens je Paket
const STALLED: u64 = 120; // Sekunden ohne Fortschritt beim Senden
const ANSWER: u64 = 900; // so lange darf GitHub das Paket prüfen
const BLOCK: usize = 64 << 10;
pub const PACKING: &str = "Dateien werden gepackt";
pub const SENDING: &str = "Dateien werden übertragen";

// Eintrag im Baum eines Commits, Pfad vom obersten Ordner aus
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub mode: String,
    pub sha: String,
}

impl Entry {
    pub fn is_dir(&self) -> bool {
        self.mode.trim_start_matches('0') == "40000"
    }
}

pub enum Source {
    File(PathBuf, fn(&str, Vec<u8>) -> Vec<u8>), // Datei und wie ihr Inhalt im Repository steht
    Bytes(Vec<u8>),
}

pub struct New {
    pub path: String,
    pub sha: String,
    pub size: u64,
    pub source: Source,
}

pub struct Author {
    pub name: String,
    pub mail: String,
}

pub struct Target<'a> {
    pub repo: &'a str, // Besitzer/Name
    pub branch: &'a str,
    pub old: &'a str, // Commit, auf dem aufgebaut wird; leer: Repository ohne Commit
}

pub enum Failed {
    Moved,        // auf dem Branch liegt inzwischen ein anderer Commit
    Text(String), // Meldung für den Nutzer
}

impl From<String> for Failed {
    fn from(t: String) -> Failed {
        Failed::Text(t)
    }
}

fn io(e: std::io::Error) -> String {
    format!("Zwischendatei für das Hochladen: {}", e)
}

pub(crate) fn object_sha(kind: &str, b: &[u8]) -> String {
    let mut h = Sha1::new();
    h.update(format!("{} {}\0", kind, b.len()).as_bytes());
    h.update(b);
    hex(&h.finalize())
}

fn raw_sha(s: &str) -> Vec<u8> {
    (0..s.len() / 2).filter_map(|i| u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()).collect()
}

// ================================================================== Ordner und Commit
fn dir_of(p: &str) -> &str {
    p.rsplit_once('/').map(|x| x.0).unwrap_or("")
}

// Neue Ordnerobjekte für die Änderungen; unveränderte Unterordner behalten ihre Nummer. Ergebnis: (Nummer des obersten
// Ordners, neue Objekte)
pub fn trees(old: &BTreeMap<String, Entry>, new: &[New], gone: &[String]) -> (String, Vec<(String, Vec<u8>)>) {
    let mut all = old.clone();
    let mut dirty: BTreeSet<String> = [String::new()].into();
    let mut touch = |p: &str| {
        let mut d = dir_of(p);
        while !d.is_empty() {
            dirty.insert(d.into());
            d = dir_of(d);
        }
    };
    for p in gone {
        all.remove(p);
        touch(p);
    }
    for n in new {
        all.insert(n.path.clone(), Entry { mode: old.get(&n.path).filter(|e| !e.is_dir()).map(|e| e.mode.clone()).unwrap_or_else(|| "100644".into()), sha: n.sha.clone() });
        touch(&n.path);
    }
    let mut kids: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for p in all.keys().filter(|p| !dirty.contains(*p)) {
        kids.entry(dir_of(p).into()).or_default().push(p.clone());
    }
    let mut out = Vec::new();
    // tiefste Ordner zuerst
    let mut order: Vec<&String> = dirty.iter().collect();
    order.sort_by_key(|d| std::cmp::Reverse(if d.is_empty() { 0 } else { d.matches('/').count() + 1 }));
    for d in order {
        let mut rows: Vec<(Vec<u8>, Vec<u8>)> = Vec::new(); // Git sortiert Ordner, als stünde ein „/“ am Ende
        for p in kids.get(d).into_iter().flatten() {
            let e = &all[p];
            let name = p.rsplit('/').next().unwrap_or(p).as_bytes();
            let mut key = name.to_vec();
            if e.is_dir() {
                key.push(b'/');
            }
            let mut row = format!("{} ", e.mode.trim_start_matches('0')).into_bytes();
            row.extend_from_slice(name);
            row.push(0);
            row.extend(raw_sha(&e.sha));
            rows.push((key, row));
        }
        if rows.is_empty() && !d.is_empty() {
            continue; // leere Ordner gibt es in Git nicht
        }
        rows.sort();
        let b: Vec<u8> = rows.into_iter().flat_map(|r| r.1).collect();
        let sha = object_sha("tree", &b);
        if !d.is_empty() {
            all.insert(d.clone(), Entry { mode: "040000".into(), sha: sha.clone() });
            kids.entry(dir_of(d).into()).or_default().push(d.clone());
        }
        out.push((sha, b));
    }
    (out.last().map(|x| x.0.clone()).unwrap_or_default(), out)
}

fn commit(tree: &str, parent: &str, who: &Author, message: &str) -> (String, Vec<u8>) {
    let clean = |t: &str| t.chars().filter(|c| !c.is_control() && !"<>".contains(*c)).collect::<String>();
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let who = format!("{} <{}> {} +0000", clean(&who.name), clean(&who.mail), secs);
    let parent = if parent.is_empty() { String::new() } else { format!("parent {}\n", parent) };
    let b = format!("tree {}\n{}author {}\ncommitter {}\n\n{}\n", tree, parent, who, who, message.trim().replace('\0', "")).into_bytes();
    (object_sha("commit", &b), b)
}

// ================================================================== Paket
struct Pack {
    file: PathBuf,
    len: u64,
}

impl Drop for Pack {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.file);
    }
}

struct Writer {
    out: BufWriter<fs::File>,
    hash: Sha1,
}

impl Write for Writer {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.out.write_all(b)?;
        self.hash.update(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.out.flush()
    }
}

impl Writer {
    fn object(&mut self, kind: u8, b: &[u8]) -> std::io::Result<()> {
        let mut n = b.len() as u64;
        let mut head = vec![kind << 4 | (n & 15) as u8];
        n >>= 4;
        while n > 0 {
            if let Some(x) = head.last_mut() {
                *x |= 128;
            }
            head.push((n & 127) as u8);
            n >>= 7;
        }
        self.write_all(&head)?;
        let mut z = ZlibEncoder::new(&mut *self, Compression::new(4));
        z.write_all(b)?;
        z.finish()?;
        Ok(())
    }
}

const BLOB: u8 = 3;
const TREE: u8 = 2;
const COMMIT: u8 = 1;

fn changed() -> String {
    "Die Library oder das Repository hat sich inzwischen geändert. Bitte die Änderungen neu ansehen.".into()
}

// prefix: Befehle, die vor dem Paket in derselben Anfrage stehen
fn pack(prefix: &[u8], files: &[&New], trees: &[(String, Vec<u8>)], commit: &[u8], done: &mut u64, total: u64, r: Report) -> Result<Pack, String> {
    static N: AtomicU64 = AtomicU64::new(0);
    let file = std::env::temp_dir().join(format!("ked_push_{}_{}.pack", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let f = fs::File::create(&file).map_err(io)?;
    let mut p = Pack { file, len: 0 };
    let mut w = Writer { out: BufWriter::with_capacity(1 << 20, f), hash: Sha1::new() };
    w.out.write_all(prefix).map_err(io)?;
    w.write_all(b"PACK\0\0\0\x02").map_err(io)?;
    // derselbe Inhalt zählt nur einmal
    let mut seen = BTreeSet::new();
    let files: Vec<&&New> = files.iter().filter(|n| seen.insert(&n.sha)).collect();
    let trees: Vec<_> = trees.iter().filter(|t| seen.insert(&t.0)).collect();
    w.write_all(&((files.len() + trees.len() + 1) as u32).to_be_bytes()).map_err(io)?;
    for n in files {
        check_cancel()?;
        say(r, PACKING, *done, total);
        let b = match &n.source {
            Source::Bytes(b) => b.clone(),
            Source::File(f, read) => read(&n.path, fs::read(f).map_err(|e| format!("{}: {}", f.display(), e))?),
        };
        if blob_sha(&b) != n.sha {
            return Err(changed());
        }
        w.object(BLOB, &b).map_err(io)?;
        *done += b.len() as u64;
    }
    for t in trees {
        w.object(TREE, &t.1).map_err(io)?;
    }
    w.object(COMMIT, commit).map_err(io)?;
    let sum = w.hash.clone().finalize();
    w.out.write_all(&sum).map_err(io)?;
    w.out.flush().map_err(io)?;
    p.len = fs::metadata(&p.file).map_err(io)?.len();
    Ok(p)
}

// ================================================================== Übertragung
fn line(t: &str) -> Vec<u8> {
    format!("{:04x}{}", t.len() + 4, t).into_bytes()
}

// zerlegt in Zeilen mit vorangestellter Länge; 0000 trennt Abschnitte
fn lines(mut b: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    while let Some(n) = b.get(..4).and_then(|x| std::str::from_utf8(x).ok()).and_then(|x| usize::from_str_radix(x, 16).ok()) {
        if n < 4 {
            b = &b[4..];
            continue;
        }
        let Some(x) = b.get(4..n) else { break };
        out.push(x.to_vec());
        b = &b[n..];
    }
    out
}

struct Push<'a> {
    g: &'a Github,
    http: reqwest::Client,
    url: String,
}

impl Push<'_> {
    fn auth(&self, q: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.g.token {
            Some(t) => q.header("Authorization", format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("x-access-token:{}", t)))),
            None => q,
        }
    }

    fn refused(status: u16, text: &str) -> String {
        let t: String = text.trim().chars().take(300).collect();
        match status {
            401 => "GitHub hat die Anmeldung abgelehnt. Bitte in den Einstellungen neu anmelden.".into(),
            403 => format!("Das Konto darf das auf GitHub nicht: {}", t),
            404 => "Das Repository wurde auf GitHub nicht gefunden. Ist es privat, bitte zuerst anmelden.".into(),
            n => format!("GitHub meldet einen Fehler ({}): {}", n, if t.is_empty() || t.starts_with('<') { "git push" } else { &t }),
        }
    }

    // Branches des Repositories; prüft zugleich, ob das Konto schreiben darf, bevor viel übertragen wird
    fn refs(&self) -> Result<BTreeMap<String, String>, String> {
        let b = self.g.rt.block_on(async {
            let a = self.auth(self.http.get(format!("{}/info/refs?service=git-receive-pack", self.url))).timeout(Duration::from_secs(60)).send().await.map_err(|e| net(e).text)?;
            let s = a.status();
            let b = a.bytes().await.map_err(|e| net(e).text)?;
            if s.is_success() { Ok(b) } else { Err(Self::refused(s.as_u16(), &String::from_utf8_lossy(&b))) }
        })?;
        Ok(lines(&b).iter().filter_map(|l| {
            let t = String::from_utf8_lossy(l);
            let (sha, name) = t.split('\0').next()?.trim_end().split_once(' ')?;
            name.starts_with("refs/").then(|| (name.to_string(), sha.to_string()))
        }).collect())
    }

    // Anfrage aus Befehlen und Paket senden; Ergebnis: je Branch None oder der Grund der Ablehnung
    fn send(&self, p: &Pack, r: Report) -> Result<BTreeMap<String, Option<String>>, String> {
        let sent = Arc::new(AtomicU64::new(0));
        let file = fs::File::open(&p.file).map_err(io)?;
        let count = sent.clone();
        let body = futures_util::stream::unfold((file, count), |(mut f, count)| async move {
            let mut b = vec![0u8; BLOCK];
            match f.read(&mut b) {
                Ok(0) => None,
                Ok(n) => {
                    b.truncate(n);
                    count.fetch_add(n as u64, Ordering::SeqCst);
                    Some((Ok(b), (f, count)))
                }
                Err(e) => Some((Err(e), (f, count))),
            }
        });
        let q = self
            .auth(self.http.post(format!("{}/git-receive-pack", self.url)))
            .header("Content-Type", "application/x-git-receive-pack-request")
            .header("Accept", "application/x-git-receive-pack-result")
            .header("Content-Length", p.len)
            .body(reqwest::Body::wrap_stream(body));
        let watch = async {
            let (mut last, mut at) = (0, Instant::now());
            loop {
                if let Err(e) = check_cancel() {
                    return e;
                }
                let n = sent.load(Ordering::SeqCst);
                if n != last {
                    (last, at) = (n, Instant::now());
                }
                if n < p.len {
                    say(r, SENDING, n, p.len);
                } else {
                    say(r, "GitHub prüft die Dateien", 0, 0);
                }
                if at.elapsed().as_secs() > if n < p.len { STALLED } else { ANSWER } {
                    return "Keine Verbindung zu GitHub: Zeitüberschreitung".into();
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        };
        let answer = async {
            let a = q.send().await.map_err(|e| net(e).text)?;
            let s = a.status();
            let b = a.bytes().await.map_err(|e| net(e).text)?;
            if s.is_success() { Ok(b) } else { Err(Self::refused(s.as_u16(), &String::from_utf8_lossy(&b))) }
        };
        let b = self.g.rt.block_on(async {
            tokio::select! {
                x = answer => x,
                e = watch => Err(e),
            }
        })?;
        report(&b)
    }
}

// Antwort von GitHub: Kanal 1 das Ergebnis, Kanal 2 Meldungen, Kanal 3 Abbruch
fn report(b: &[u8]) -> Result<BTreeMap<String, Option<String>>, String> {
    let (mut data, mut notes) = (Vec::new(), String::new());
    for l in lines(b) {
        match l.first() {
            Some(1) => data.extend_from_slice(&l[1..]),
            Some(2) | Some(3) => notes.push_str(&String::from_utf8_lossy(&l[1..])),
            _ => {}
        }
    }
    // nur die Fehlerzeilen, der Rest ist Begleittext
    let notes: Vec<String> = notes.split(['\n', '\r']).map(|t| t.trim().trim_start_matches("remote:").trim().to_string()).filter(|t| !t.is_empty()).collect();
    let bad: Vec<String> = notes.iter().filter(|t| t.to_lowercase().starts_with("error") || t.to_lowercase().starts_with("fatal")).cloned().collect();
    let why = |t: &str| {
        let more = if bad.is_empty() { &notes } else { &bad };
        [t.to_string()].into_iter().chain(more.iter().take(6).cloned()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n")
    };
    let (mut out, mut unpacked) = (BTreeMap::new(), false);
    for l in lines(&data) {
        let t = String::from_utf8_lossy(&l).trim_end().to_string();
        if t == "unpack ok" {
            unpacked = true;
        } else if let Some(x) = t.strip_prefix("unpack ") {
            return Err(format!("GitHub hat die Dateien nicht angenommen: {}", why(x)));
        } else if let Some(x) = t.strip_prefix("ok ") {
            out.insert(x.to_string(), None);
        } else if let Some((name, x)) = t.strip_prefix("ng ").and_then(|x| x.split_once(' ')) {
            out.insert(name.to_string(), Some(why(x)));
        }
    }
    if !unpacked {
        return Err(format!("GitHub hat die Dateien nicht angenommen: {}", why("")));
    }
    Ok(out)
}

fn command(rows: &[(&str, &str, &str)]) -> Vec<u8> {
    let mut b = Vec::new();
    for (n, (old, new, name)) in rows.iter().enumerate() {
        b.extend(line(&format!("{} {} {}{}", old, new, name, if n == 0 { "\0 report-status side-band-64k agent=KiCadEngineeringDesktop" } else { "" })));
    }
    b.extend(b"0000");
    b
}

// Dateien auf Pakete verteilen
fn split(new: &[New], limit: u64) -> Vec<Vec<&New>> {
    let (mut out, mut size) = (vec![Vec::new()], 0);
    for n in new {
        if size > 0 && size + n.size > limit {
            out.push(Vec::new());
            size = 0;
        }
        size += n.size;
        if let Some(l) = out.last_mut() {
            l.push(n);
        }
    }
    out
}

// Alle Änderungen als ein Commit auf den Branch. Ergebnis: Nummer des Commits
pub fn push(g: &Github, to: &Target, old: &BTreeMap<String, Entry>, new: &[New], gone: &[String], who: &Author, message: &str, r: Report) -> Result<String, Failed> {
    push_parts(g, to, old, new, gone, who, message, r, PART)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn push_parts(g: &Github, to: &Target, old: &BTreeMap<String, Entry>, new: &[New], gone: &[String], who: &Author, message: &str, r: Report, limit: u64) -> Result<String, Failed> {
    let b = reqwest::Client::builder().user_agent("git/2.47.0 (KiCadEngineeringDesktop)").connect_timeout(Duration::from_secs(20)).redirect(reqwest::redirect::Policy::none());
    #[cfg(test)]
    let b = if g.web.starts_with("http://127.") { b.no_proxy() } else { b };
    let p = Push { g, http: b.build().map_err(|e| net(e).text)?, url: format!("{}/{}.git", g.web, to.repo) };
    let name = format!("refs/heads/{}", to.branch);
    let refs = p.refs()?;
    if refs.get(&name).map(String::as_str).unwrap_or("") != to.old {
        return Err(Failed::Moved);
    }
    let (tree, trees) = trees(old, new, gone);
    let (id, text) = commit(&tree, to.old, who, message);
    let parts = split(new, limit);
    let (mut done, total) = (0, new.iter().map(|n| n.size).sum());

    // große Mengen: alles bis auf den letzten Teil vorab auf einen Hilfsbranch
    let help = format!("refs/heads/ked-upload-{}", &id[..12]);
    let mut at = String::new();
    let result = (|| -> Result<(), Failed> {
        for (n, l) in parts[..parts.len() - 1].iter().enumerate() {
            let flat: Vec<New> = l.iter().enumerate().map(|(i, x)| New { path: format!("{:06}", i), sha: x.sha.clone(), size: 0, source: Source::Bytes(Vec::new()) }).collect();
            let (t, objects) = self::trees(&BTreeMap::new(), &flat, &[]);
            let (c, b) = commit(&t, &at, who, &format!("Upload part {} of {}", n + 1, parts.len()));
            let cmd = command(&[(if at.is_empty() { NONE } else { &at }, &c, &help)]);
            let res = p.send(&pack(&cmd, l, &objects, &b, &mut done, total, r)?, r)?;
            match res.get(&help) {
                Some(None) => at = c,
                x => return Err(Failed::Text(format!("GitHub hat die Dateien nicht angenommen: {}", x.cloned().flatten().unwrap_or_default()))),
            }
        }
        let last = parts.last().cloned().unwrap_or_default();
        let cmd = command(&[(if to.old.is_empty() { NONE } else { to.old }, &id, &name)]);
        let sent = pack(&cmd, &last, &trees, &text, &mut done, total, r).and_then(|x| p.send(&x, r));
        let now = || p.refs().ok().map(|x| x.get(&name).cloned().unwrap_or_default());
        match sent {
            Ok(res) => match res.get(&name) {
                Some(None) => Ok(()),
                _ if now().is_some_and(|s| s != to.old) => Err(Failed::Moved),
                x => Err(Failed::Text(format!("GitHub hat die Änderungen abgelehnt: {}", x.cloned().flatten().unwrap_or_default()))),
            },
            // Riss die Verbindung erst nach dem Eintragen ab, ist trotzdem alles angekommen
            Err(_) if now().as_deref() == Some(id.as_str()) => Ok(()),
            Err(e) => Err(Failed::Text(e)),
        }
    })();
    if !at.is_empty() {
        let _ = drop_branch(&p, &help, &at);
    }
    result.map(|_| id)
}

fn drop_branch(p: &Push, name: &str, at: &str) -> Result<(), String> {
    let b = command(&[(at, NONE, name)]);
    // auch nach „Abbrechen“ aufräumen
    p.g.rt.block_on(async {
        let q = p.auth(p.http.post(format!("{}/git-receive-pack", p.url))).header("Content-Type", "application/x-git-receive-pack-request").timeout(Duration::from_secs(60)).body(b);
        q.send().await.map(|_| ()).map_err(|e| net(e).text)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::libsync::Progress;
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    use std::sync::Mutex;

    fn git(dir: &std::path::Path, a: &[&str]) -> Option<String> {
        let o = Command::new("git").arg("-C").arg(dir).args(a).output().ok()?;
        assert!(o.status.success(), "{:?}: {}", a, String::from_utf8_lossy(&o.stderr));
        Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
    }

    // Server, der die Anfragen an das echte „git receive-pack“ gibt
    fn serve(dir: PathBuf, sizes: Arc<Mutex<Vec<usize>>>) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for s in l.incoming() {
                let mut s = s.unwrap();
                let mut r = BufReader::new(s.try_clone().unwrap());
                let (mut first, mut len, mut auth) = (String::new(), 0usize, false);
                r.read_line(&mut first).unwrap();
                loop {
                    let mut h = String::new();
                    r.read_line(&mut h).unwrap();
                    if h.trim().is_empty() {
                        break;
                    }
                    let l = h.to_lowercase();
                    if let Some(v) = l.strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap();
                    }
                    auth |= h.trim_end().ends_with(" eC1hY2Nlc3MtdG9rZW46Z2VoZWlt");
                }
                let mut b = vec![0; len];
                r.read_exact(&mut b).unwrap();
                let (code, out) = if !auth {
                    (401, b"nein".to_vec())
                } else {
                    let post = first.starts_with("POST ");
                    let mut c = Command::new("git");
                    c.arg("receive-pack").arg("--stateless-rpc");
                    if post {
                        sizes.lock().unwrap().push(len);
                    } else {
                        c.arg("--http-backend-info-refs");
                    }
                    let mut p = c.arg(&dir).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
                    let _ = p.stdin.take().unwrap().write_all(&b);
                    let o = p.wait_with_output().unwrap().stdout;
                    (200, if post { o } else { [b"001f# service=git-receive-pack\n0000".to_vec(), o].concat() })
                };
                let _ = s.write_all(format!("HTTP/1.1 {} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", code, out.len()).as_bytes());
                let _ = s.write_all(&out);
            }
        });
        base
    }

    fn new(path: &str, b: Vec<u8>) -> New {
        New { path: path.into(), sha: blob_sha(&b), size: b.len() as u64, source: Source::Bytes(b) }
    }

    fn noise(n: usize) -> Vec<u8> {
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        (0..n / 8).flat_map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x.to_le_bytes() }).collect()
    }

    // gegen das echte Git: große Dateien, Unterordner, Löschen, mehrere Pakete, fremder Stand
    #[test]
    fn real_git_accepts_the_push() {
        let _one = crate::libsync::test_guard();
        let dir = std::env::temp_dir().join(format!("ked_push_repo_{}.git", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        if git(&dir, &["init", "-q", "--bare", "-b", "main"]).is_none() {
            return; // kein Git auf diesem PC
        }
        git(&dir, &["config", "receive.fsckObjects", "true"]);
        let sizes = Arc::new(Mutex::new(Vec::new()));
        let mut g = Github::new("http://127.0.0.1:1", Some("geheim".into())).unwrap();
        g.web = serve(dir.clone(), sizes.clone());
        let who = Author { name: "Ki<m>\n".into(), mail: "7+kim@users.noreply.github.com".into() };
        let to = |old: &'static str| Target { repo: "o/r", branch: "main", old };
        let seen = Mutex::new(Vec::new());
        let r = |p: Progress| seen.lock().unwrap().push((p.text, p.done, p.total));
        let big = noise(60 << 20);
        let files = vec![new("a.b/x", b"1".to_vec()), new("a/tief/sehr tief/\u{fc}.txt", b"2\n".to_vec()), new("a/z", b"1".to_vec()), new("3dmodels/gro\u{df}.step", big.clone()), new("leer", Vec::new())];
        let first = push(&g, &to(""), &BTreeMap::new(), &files, &[], &who, " Erster Stand\n", &r).ok().unwrap();
        assert_eq!(git(&dir, &["rev-parse", "main"]).unwrap(), first);
        git(&dir, &["fsck", "--strict", "--full"]);
        assert_eq!(git(&dir, &["log", "-1", "--format=%an|%ae|%s"]).unwrap(), "Kim|7+kim@users.noreply.github.com|Erster Stand");
        assert_eq!(git(&dir, &["rev-parse", "main:3dmodels/gro\u{df}.step"]).unwrap(), blob_sha(&big));
        assert!(sizes.lock().unwrap()[0] > 60 << 20);
        let s = seen.lock().unwrap().clone();
        assert!(s.iter().any(|x| x.0 == SENDING && x.2 > 60 << 20) && s.windows(2).all(|w| w[0].0 != SENDING || w[1].0 != SENDING || w[0].1 <= w[1].1));

        // Stand wie von der Schnittstelle, dann ändern, löschen und dazulegen, auf mehrere Pakete verteilt
        let tree = |c: &str| -> BTreeMap<String, Entry> {
            git(&dir, &["-c", "core.quotepath=off", "ls-tree", "-r", "-t", c]).unwrap().lines().map(|l| { let (m, p) = l.split_once('\t').unwrap(); let w: Vec<&str> = m.split(' ').collect(); (p.to_string(), Entry { mode: w[0].into(), sha: w[2].into() }) }).collect()
        };
        let old = tree(&first);
        let gone = ["a/tief/sehr tief/\u{fc}.txt".to_string()];
        let more: Vec<New> = (0..5).map(|i| new(&format!("neu/{}.bin", i), noise(300_000 + i * 8))).chain([new("a/z", b"neu".to_vec())]).collect();
        let was: &'static str = Box::leak(first.clone().into_boxed_str());
        sizes.lock().unwrap().clear();
        let second = push_parts(&g, &to(was), &old, &more, &gone, &who, "Zweiter", &|_| {}, 650_000).ok().unwrap();
        assert!(sizes.lock().unwrap().iter().filter(|n| **n > 100_000).count() == 3);
        assert_eq!(git(&dir, &["rev-parse", "main", "main~1"]).unwrap(), format!("{}\n{}", second, first));
        assert_eq!(git(&dir, &["branch", "--format=%(refname:short)"]).unwrap(), "main"); // der Hilfsbranch ist wieder weg
        git(&dir, &["fsck", "--strict", "--full"]);
        let now = tree(&second);
        assert!(!now.keys().any(|k| k.starts_with("a/tief")) && now["a.b/x"] == old["a.b/x"] && now["3dmodels"] == old["3dmodels"] && now.contains_key("neu/4.bin"));

        // jemand anderes war schneller, und eine Ablehnung nennt den Grund
        assert!(matches!(push(&g, &to(was), &old, &more, &[], &who, "x", &|_| {}), Err(Failed::Moved)));
        let at: &'static str = Box::leak(second.into_boxed_str());
        let mut bad = new("b", b"b".to_vec());
        bad.path = ".git/b".into();
        let e = push(&g, &to(at), &now, &[bad], &[], &who, "x", &|_| {});
        assert!(matches!(&e, Err(Failed::Text(t)) if t.contains("nicht angenommen")), "{:?}", e.err().map(|e| match e { Failed::Moved => "neuer Stand".to_string(), Failed::Text(t) => t }));
        assert_eq!(git(&dir, &["rev-parse", "main"]).unwrap(), at);
        g.token = None;
        assert!(matches!(push(&g, &to(at), &now, &more, &[], &who, "x", &|_| {}), Err(Failed::Text(t)) if t.contains("neu anmelden")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn answers_of_github() {
        let l = |t: &str| format!("{:04x}{}", t.len() + 4, t);
        let b = |notes: &str, data: &str| format!("{}{}0000", l(&format!("\u{2}{}", notes)), l(&format!("\u{1}{}0000", data))).into_bytes();
        let r = report(&b("remote: Resolving deltas\nremote: error: File x.step is 120.00 MB; this exceeds GitHub's file size limit of 100.00 MB\n", &(l("unpack ok\n") + &l("ng refs/heads/main pre-receive hook declined\n")))).unwrap();
        let t = r["refs/heads/main"].clone().unwrap();
        assert!(t.starts_with("pre-receive hook declined\nerror: File x.step") && !t.contains("Resolving"), "{}", t);
        assert!(report(b"").is_err());
        assert_eq!(report(&b("", &(l("unpack ok\n") + &l("ok refs/heads/main\n")))).unwrap()["refs/heads/main"], None);
    }
}
