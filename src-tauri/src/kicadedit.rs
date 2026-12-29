// Symbol oder Footprint direkt im passenden Editor von KiCad öffnen.
//
// KiCad kennt dafür keinen Aufruf: „kicad.exe --frame“ öffnet keinen Symbol-Editor und importiert einen Footprint nur lose,
// ohne Bezug zur Bibliothek. Deshalb wie von Hand: Projektverwaltung suchen oder starten, den Editor über ihren
// Menüeintrag öffnen, „Bibliothek:Name“ in die Suche des Bibliotheksbaums eintragen und den Treffer mit der Eingabetaste
// öffnen.
// Beim ersten Öffnen lädt der Editor noch die Bibliotheken und ist so lange gesperrt. Deshalb wird gewartet, bis er wieder
// Eingaben annimmt, und so oft versucht, bis der Fenstertitel das Teil zeigt.
// Die Eingabetaste geht nur ab, wenn das Suchfeld nachweislich den Tastaturfokus hat, und gezielt an den Baum darunter: Sie
// landet nie in einem anderen Fenster, auch wenn der Benutzer inzwischen woanders arbeitet.
// Rückfragen von KiCad (z. B. ungespeicherte Änderungen) beantwortet immer der Benutzer.
use crate::env;
use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::thread::sleep;
use std::time::{Duration, Instant};

type Hwnd = *mut c_void;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct GuiThreadInfo {
    size: u32,
    flags: u32,
    active: Hwnd,
    focus: Hwnd,
    capture: Hwnd,
    menu_owner: Hwnd,
    move_size: Hwnd,
    caret: Hwnd,
    caret_rect: Rect,
}

type EnumProc = extern "system" fn(Hwnd, isize) -> i32;

#[link(name = "user32")]
extern "system" {
    fn EnumWindows(f: EnumProc, l: isize) -> i32;
    fn EnumChildWindows(h: Hwnd, f: EnumProc, l: isize) -> i32;
    fn IsWindowVisible(h: Hwnd) -> i32;
    fn IsWindowEnabled(h: Hwnd) -> i32;
    fn IsIconic(h: Hwnd) -> i32;
    fn ShowWindow(h: Hwnd, cmd: i32) -> i32;
    fn GetClassNameW(h: Hwnd, buf: *mut u16, n: i32) -> i32;
    fn GetWindowTextW(h: Hwnd, buf: *mut u16, n: i32) -> i32;
    fn GetWindowThreadProcessId(h: Hwnd, pid: *mut u32) -> u32;
    fn GetParent(h: Hwnd) -> Hwnd;
    fn GetMenu(h: Hwnd) -> *mut c_void;
    fn GetSubMenu(m: *mut c_void, pos: i32) -> *mut c_void;
    fn GetMenuItemCount(m: *mut c_void) -> i32;
    fn GetMenuItemID(m: *mut c_void, pos: i32) -> u32;
    fn GetMenuStringW(m: *mut c_void, item: u32, buf: *mut u16, n: i32, flags: u32) -> i32;
    fn PostMessageW(h: Hwnd, msg: u32, w: usize, l: isize) -> i32;
    fn SendMessageTimeoutW(h: Hwnd, msg: u32, w: usize, l: *const u16, flags: u32, ms: u32, out: *mut usize) -> isize;
    fn AttachThreadInput(a: u32, b: u32, on: i32) -> i32;
    fn SetForegroundWindow(h: Hwnd) -> i32;
    fn GetForegroundWindow() -> Hwnd;
    fn SetFocus(h: Hwnd) -> Hwnd;
    fn GetGUIThreadInfo(tid: u32, g: *mut GuiThreadInfo) -> i32;
    fn BringWindowToTop(h: Hwnd) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThreadId() -> u32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
    fn QueryFullProcessImageNameW(p: *mut c_void, flags: u32, buf: *mut u16, n: *mut u32) -> i32;
    fn CloseHandle(h: *mut c_void) -> i32;
}

const WM_NULL: u32 = 0x0000;
const WM_SETTEXT: u32 = 0x000C;
const WM_GETTEXT: u32 = 0x000D;
const WM_KEYDOWN: u32 = 0x0100;
const WM_KEYUP: u32 = 0x0101;
const WM_COMMAND: u32 = 0x0111;
const SW_RESTORE: i32 = 9;
const MF_BYPOSITION: u32 = 0x400;
const SMTO_ABORTIFHUNG: u32 = 2;
const LIMIT: Duration = Duration::from_secs(60); // für den ganzen Ablauf
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Symbol,
    Footprint,
}

#[derive(Clone)]
struct Window {
    h: usize, // Fensterkennung als Zahl, damit sie zwischen Aufrufen wandern darf
    pid: u32,
    title: String,
}

extern "system" fn collect(h: Hwnd, l: isize) -> i32 {
    // Sicher: l zeigt für die Dauer der Aufzählung auf den Vektor des Aufrufers
    unsafe { (*(l as *mut Vec<usize>)).push(h as usize) };
    1
}

fn text(f: impl FnOnce(*mut u16, i32) -> i32) -> String {
    let mut b = [0u16; 1024];
    let n = f(b.as_mut_ptr(), b.len() as i32).max(0) as usize;
    String::from_utf16_lossy(&b[..n.min(b.len())])
}

fn title(h: usize) -> String {
    text(|b, n| unsafe { GetWindowTextW(h as Hwnd, b, n) })
}

fn class(h: usize) -> String {
    text(|b, n| unsafe { GetClassNameW(h as Hwnd, b, n) })
}

fn exe_name(pid: u32) -> String {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return String::new();
        }
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let ok = QueryFullProcessImageNameW(p, 0, b.as_mut_ptr(), &mut n);
        CloseHandle(p);
        if ok == 0 {
            return String::new();
        }
        let path = String::from_utf16_lossy(&b[..n as usize]);
        path.rsplit('\\').next().unwrap_or("").to_lowercase()
    }
}

// sichtbare Hauptfenster von kicad.exe, ohne Dialoge
fn windows() -> Vec<Window> {
    let mut all: Vec<usize> = Vec::new();
    unsafe { EnumWindows(collect, &mut all as *mut Vec<usize> as isize) };
    let mut names: Vec<(u32, bool)> = Vec::new();
    let mut out = Vec::new();
    for h in all {
        if unsafe { IsWindowVisible(h as Hwnd) } == 0 || !class(h).starts_with("wxWindow") {
            continue;
        }
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h as Hwnd, &mut pid) };
        let ours = match names.iter().find(|x| x.0 == pid) {
            Some(x) => x.1,
            None => {
                let k = exe_name(pid) == "kicad.exe";
                names.push((pid, k));
                k
            }
        };
        let t = title(h);
        if ours && !t.is_empty() {
            out.push(Window { h, pid, title: t });
        }
    }
    out
}

// sichtbare Hauptfenster aller anderen Programme, oberstes zuerst: Fensterkennung, Titel, Name der .exe (für report.rs)
pub fn other_windows() -> Vec<(usize, String, String)> {
    let mut all: Vec<usize> = Vec::new();
    unsafe { EnumWindows(collect, &mut all as *mut Vec<usize> as isize) };
    let mut out = Vec::new();
    for h in all {
        let t = title(h);
        if t.is_empty() || unsafe { IsWindowVisible(h as Hwnd) } == 0 {
            continue;
        }
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h as Hwnd, &mut pid) };
        if pid != std::process::id() {
            out.push((h, t, exe_name(pid)));
        }
    }
    out
}

// „Symbol Editor“, „Symboleditor“, „Footprint-Editor“ …
fn names_editor(t: &str, kind: Kind) -> bool {
    let t: String = t.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    t.contains("edit") && t.contains(if kind == Kind::Symbol { "symbol" } else { "footprint" })
}

// Titel: „Bibliothek:Name — Symbol Editor“, bei ungespeicherten Änderungen mit * davor
fn is_editor(t: &str, kind: Kind) -> bool {
    t.contains('—') && names_editor(t.rsplit('—').next().unwrap_or(""), kind)
}

fn shows(t: &str, item: &str) -> bool {
    let t = t.trim_start_matches(['*', ' ']);
    t.strip_prefix(item).map(|r| !r.starts_with(|c: char| c.is_alphanumeric() || "_-.+%".contains(c))).unwrap_or(false)
}

// Menüeintrag des Editors: nach Beschriftung, sonst nach dem Tastenkürzel ab Werk
fn command(h: usize, kind: Kind) -> Option<u32> {
    fn walk(m: *mut c_void, depth: u32, out: &mut Vec<(u32, String)>) {
        if m.is_null() || depth > 3 {
            return;
        }
        for i in 0..unsafe { GetMenuItemCount(m) }.max(0) {
            let sub = unsafe { GetSubMenu(m, i) };
            if sub.is_null() {
                let t = text(|b, n| unsafe { GetMenuStringW(m, i as u32, b, n, MF_BYPOSITION) });
                out.push((unsafe { GetMenuItemID(m, i) }, t.replace('&', "")));
            } else {
                walk(sub, depth + 1, out);
            }
        }
    }
    let mut v = Vec::new();
    walk(unsafe { GetMenu(h as Hwnd) }, 0, &mut v);
    let key = if kind == Kind::Symbol { "+L" } else { "+F" };
    v.iter()
        .find(|(_, t)| names_editor(t.split('\t').next().unwrap_or(""), kind))
        .or_else(|| v.iter().find(|(_, t)| t.split_once('\t').map(|(_, k)| k.len() <= 7 && k.ends_with(key) && k.matches('+').count() == 1).unwrap_or(false)))
        .map(|x| x.0)
        .filter(|id| *id != 0 && *id != u32::MAX)
}

fn manager(kind: Kind) -> Option<(Window, u32)> {
    let w = windows();
    let main = |t: &str| t.rsplit('—').next().unwrap_or("").trim().to_lowercase().starts_with("kicad");
    w.into_iter().filter(|x| main(&x.title)).find_map(|x| command(x.h, kind).map(|id| (x, id)))
}

fn children(h: usize) -> Vec<usize> {
    let mut all: Vec<usize> = Vec::new();
    unsafe { EnumChildWindows(h as Hwnd, collect, &mut all as *mut Vec<usize> as isize) };
    all.retain(|c| unsafe { IsWindowVisible(*c as Hwnd) } != 0);
    all
}

// Suchfeld und Liste des Bibliotheksbaums. Beide liegen im selben Bereich; Eingabefelder anderer Bereiche
// (z. B. Eigenschaften) zählen nicht.
fn search_field(h: usize) -> Option<(usize, usize)> {
    let parent = |c: usize| unsafe { GetParent(c as Hwnd) as usize };
    let all = children(h);
    let edits: Vec<usize> = all.iter().copied().filter(|c| class(*c).eq_ignore_ascii_case("edit")).collect();
    all.iter().filter(|c| class(**c) == "wxDataView").find_map(|list| {
        let area = parent(parent(*list));
        edits.iter().find(|e| area != 0 && area != h && parent(parent(**e)) == area).map(|e| (*e, *list))
    })
}

fn wait<T>(end: Instant, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    loop {
        if let Some(x) = f() {
            return Some(x);
        }
        if Instant::now() >= end {
            return None;
        }
        sleep(Duration::from_millis(150));
    }
}

fn enabled(h: usize) -> bool {
    unsafe { IsWindowEnabled(h as Hwnd) != 0 }
}

// Das Fenster hat alles bisher Gesendete verarbeitet und nimmt wieder Nachrichten an
fn responds(h: usize) -> bool {
    let mut r = 0usize;
    unsafe { SendMessageTimeoutW(h as Hwnd, WM_NULL, 0, std::ptr::null(), SMTO_ABORTIFHUNG, 1000, &mut r) != 0 }
}

fn field_text(field: usize) -> String {
    text(|b, n| {
        let mut r = 0usize;
        unsafe { SendMessageTimeoutW(field as Hwnd, WM_GETTEXT, n as usize, b as *const u16, SMTO_ABORTIFHUNG, 1000, &mut r) };
        r as i32
    })
}

fn set_text(field: usize, s: &str) {
    let wide: Vec<u16> = std::ffi::OsStr::new(s).encode_wide().chain([0]).collect();
    let mut r = 0usize;
    unsafe { SendMessageTimeoutW(field as Hwnd, WM_SETTEXT, 0, wide.as_ptr(), SMTO_ABORTIFHUNG, 5000, &mut r) };
}

// KiCad zeigt gerade einen Fortschritt an („Symbolbibliotheken werden geladen“) und wartet nicht auf den Benutzer
fn loading(pid: u32) -> bool {
    let mut all: Vec<usize> = Vec::new();
    unsafe { EnumWindows(collect, &mut all as *mut Vec<usize> as isize) };
    all.into_iter()
        .filter(|h| {
            let mut p = 0;
            unsafe { GetWindowThreadProcessId(*h as Hwnd, &mut p) };
            p == pid && unsafe { IsWindowVisible(*h as Hwnd) } != 0
        })
        .any(|h| children(h).into_iter().any(|c| class(c) == "msctls_progress32"))
}

// Warten, bis das Fenster Eingaben annimmt. false: Ein Dialog von KiCad sperrt es, oder die Zeit ist um.
fn ready(w: &Window, end: Instant) -> bool {
    let mut locked: Option<Instant> = None;
    while Instant::now() < end {
        if !responds(w.h) || loading(w.pid) {
            locked = None;
        } else if enabled(w.h) {
            return true;
        } else if locked.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(2) {
            return false;
        }
        sleep(Duration::from_millis(150));
    }
    false
}

// f mit gekoppelter Eingabe ausführen: Nur so darf ein fremdes Fenster nach vorn geholt und sein Fokus gesetzt werden
fn attached<T>(win: usize, f: impl FnOnce(u32) -> T) -> T {
    unsafe {
        let mut pid = 0;
        let (me, theirs) = (GetCurrentThreadId(), GetWindowThreadProcessId(win as Hwnd, &mut pid));
        let front = GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        let attach = |on: i32| {
            AttachThreadInput(me, theirs, on);
            if front != 0 && front != theirs && front != me {
                AttachThreadInput(me, front, on);
            }
        };
        attach(1);
        let r = f(theirs);
        attach(0);
        r
    }
}

// Fenster nach vorn holen, auch aus der Taskleiste
pub fn raise(win: usize) {
    let w = win as Hwnd;
    unsafe {
        if IsIconic(w) != 0 {
            ShowWindow(w, SW_RESTORE);
        }
        for _ in 0..3 {
            if GetForegroundWindow() == w {
                return;
            }
            attached(win, |_| {
                BringWindowToTop(w);
                SetForegroundWindow(w);
            });
            sleep(Duration::from_millis(150));
        }
    }
}

// Eingabetaste an die Liste, nur wenn das Suchfeld wirklich den Fokus hat. Ans Suchfeld selbst geschickt bliebe sie ohne
// Wirkung: KiCad wertet sie dort nur als echten Tastendruck aus, und der träfe das gerade vordere Fenster.
fn press_enter(win: usize, field: usize, list: usize) -> bool {
    attached(win, |thread| unsafe {
        SetFocus(field as Hwnd);
        sleep(Duration::from_millis(100));
        let mut g: GuiThreadInfo = std::mem::zeroed();
        g.size = std::mem::size_of::<GuiThreadInfo>() as u32;
        if !enabled(win) || GetGUIThreadInfo(thread, &mut g) == 0 || g.focus != field as Hwnd {
            return false;
        }
        PostMessageW(list as Hwnd, WM_KEYDOWN, 0x0D, 0x001C_0001);
        PostMessageW(list as Hwnd, WM_KEYUP, 0x0D, 0xC01C_0001u32 as isize);
        true
    })
}

static BUSY: Mutex<()> = Mutex::new(());

// Ergebnis: „open“ = im Editor geöffnet, „search“ = Editor offen, das Teil steht nur im Suchfeld
pub fn open(kind: &str, library: &str, name: &str) -> Result<String, String> {
    let _busy = BUSY.try_lock().map_err(|_| "KiCad wird gerade geöffnet. Bitte einen Moment warten.")?;
    let kind = if kind == "symbol" { Kind::Symbol } else { Kind::Footprint };
    let item = format!("{}:{}", library, name);
    if library.is_empty() || name.is_empty() || item.chars().any(char::is_control) {
        return Err("Zu diesem Bauteil gibt es keinen gültigen Namen.".into());
    }
    let blocked = || "KiCad wartet auf eine Eingabe. Bitte das offene Fenster in KiCad schließen und erneut versuchen.".to_string();

    let editor = |known: &[usize]| {
        let w = windows();
        // zuerst nach dem Titel, in anderen Sprachen das neu erschienene Fenster mit Suchfeld
        w.iter().find(|x| is_editor(&x.title, kind)).or_else(|| w.iter().find(|x| !known.is_empty() && !known.contains(&x.h) && x.title.contains('—') && search_field(x.h).is_some())).cloned()
    };
    let end = Instant::now() + LIMIT;
    let ed = match editor(&[]) {
        Some(e) => e,
        None => {
            let (m, id) = match manager(kind) {
                Some(x) => x,
                None => {
                    start()?;
                    wait(end, || manager(kind)).ok_or("KiCad ist gestartet, aber der Editor lässt sich nicht öffnen. Bitte den Editor in KiCad von Hand öffnen.")?
                }
            };
            if !ready(&m, end) {
                raise(m.h);
                return Err(blocked());
            }
            let known: Vec<usize> = windows().iter().map(|w| w.h).collect();
            unsafe { PostMessageW(m.h as Hwnd, WM_COMMAND, id as usize, 0) };
            wait(end, || editor(&known).filter(|e| e.pid == m.pid)).ok_or("Der Editor von KiCad hat sich nicht geöffnet.")?
        }
    };
    raise(ed.h);
    let mut tries = 0;
    let mut no_field = 0;
    // Ein Teil, das KiCad (noch) nicht kennt, bleibt auch nach mehreren Versuchen ohne Treffer
    while Instant::now() < end && tries < 4 {
        if shows(&title(ed.h), &item) {
            raise(ed.h);
            return Ok("open".into());
        }
        if !ready(&ed, end) {
            raise(ed.h);
            return if enabled(ed.h) { Ok("search".into()) } else { Err(blocked()) };
        }
        let Some((field, list)) = search_field(ed.h) else {
            // Bibliotheksbaum ausgeblendet
            no_field += 1;
            if no_field > 20 {
                break;
            }
            sleep(Duration::from_millis(250));
            continue;
        };
        // Suchtext setzen; nach mehreren Fehlversuchen neu, falls die Suche noch ohne die geladenen Bibliotheken lief
        if field_text(field) != item || tries % 3 == 2 {
            set_text(field, "");
            set_text(field, &item);
            // die Suche startet verzögert; danach muss KiCad damit fertig sein
            sleep(Duration::from_millis(600));
            if !responds(ed.h) || !enabled(ed.h) {
                continue;
            }
            sleep(Duration::from_millis(100));
        }
        tries += 1;
        if press_enter(ed.h, field, list) {
            // zeigt der Titel das Teil nicht, sperrt ein Dialog das Fenster oder die Bibliotheken fehlen noch
            wait(end.min(Instant::now() + Duration::from_secs(3)), || (shows(&title(ed.h), &item) || !enabled(ed.h)).then_some(()));
        } else {
            raise(ed.h);
            sleep(Duration::from_millis(300));
        }
    }
    raise(ed.h);
    Ok(if shows(&title(ed.h), &item) { "open" } else { "search" }.into())
}

// Projektverwaltung ohne das zuletzt geöffnete Projekt starten
fn start() -> Result<(), String> {
    let k = env::find_kicad().into_iter().next().ok_or("KiCad wurde nicht gefunden.")?;
    let exe = Path::new(&k.dir).join("bin").join("kicad.exe");
    let exe = if exe.is_file() { exe } else { Path::new(&k.kicad_exe).to_path_buf() };
    Command::new(&exe).arg("-n").spawn().map(|_| ()).map_err(|e| format!("KiCad konnte nicht gestartet werden:\n{}\n\n{}", exe.display(), e))
}
