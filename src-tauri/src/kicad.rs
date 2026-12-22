// KiCad-Installationen finden und die Mindestversion prüfen
// Gemeinsam genutzt vom Programm (src-tauri) und vom Setup (setup\src\main.rs bindet diese Datei per #[path] ein).
use serde::Serialize;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

// Älteste KiCad-Version, mit der alle Funktionen laufen: Der ODB++-Export (kicad-cli pcb export odb) kam mit
// KiCad 9.0, und neue Projekte, Symbolbibliotheken und Leiterplatten werden im Dateiformat von KiCad 9 angelegt,
// das ältere Versionen nicht öffnen.
pub const MIN_VERSION: &str = "9.0";
pub const DOWNLOAD_URL: &str = "https://www.kicad.org/download/windows/";

#[derive(Serialize, Clone)]
pub struct KiCadInstall {
    pub version: String,
    pub dir: String,
    pub kicad_exe: String,
    pub cli_exe: Option<String>,
}

// Ergebnis der Prüfung: ok = eine passende Version ist da; found = neueste gefundene Version (auch eine zu alte)
#[derive(Serialize, Clone)]
pub struct Check {
    pub ok: bool,
    pub found: Option<String>,
    pub min: String,
}

pub fn version_key(v: &str) -> Vec<u32> {
    v.split('.').map(|p| p.trim().parse::<u32>().unwrap_or(0)).collect()
}

fn supported(v: &str) -> bool {
    version_key(v) >= version_key(MIN_VERSION)
}

// "10.0", "9.0.2": Zahl.Zahl am Anfang
fn is_version(v: &str) -> bool {
    let p: Vec<&str> = v.split('.').collect();
    p.len() >= 2 && p[..2].iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit()))
}

pub fn check() -> Check {
    let list = find_kicad();
    Check {
        ok: list.iter().any(|k| supported(&k.version)),
        found: list.first().map(|k| k.version.clone()),
        min: MIN_VERSION.into(),
    }
}

// Alle Installationen, die neueste zuerst. Gesucht wird
//   1. in der Registry (Einträge „KiCad …“ unter „Apps“, für alle Benutzer und für diesen): findet jeden Ordner,
//      der im Setup von KiCad gewählt wurde
//   2. in den Standardordnern (Program Files\KiCad\<Version>, %LOCALAPPDATA%\Programs\KiCad\<Version>)
//   3. im Suchpfad (PATH)
// Es zählt nur ein Ordner, in dem bin\kicad.exe wirklich liegt.
pub fn find_kicad() -> Vec<KiCadInstall> {
    let mut cand: Vec<(PathBuf, Option<String>)> = registry::installs();
    let env_dir = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let mut bases: Vec<PathBuf> = ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(|v| env_dir(v)).collect();
    bases.extend(env_dir("LOCALAPPDATA").map(|p| p.join("Programs")));
    for b in bases {
        for e in fs::read_dir(b.join("KiCad")).into_iter().flatten().flatten() {
            cand.push((e.path(), None));
        }
    }
    if let Some(p) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&p) {
            // PATH enthält den Ordner bin; die Installation liegt darüber
            if d.file_name().map(|n| n.eq_ignore_ascii_case("bin")).unwrap_or(false) {
                if let Some(up) = d.parent() {
                    cand.push((up.to_path_buf(), None));
                }
            }
        }
    }
    let mut list: Vec<KiCadInstall> = Vec::new();
    for (d, reg_version) in cand {
        let exe = d.join("bin").join("kicad.exe");
        let dir = d.to_string_lossy().trim_end_matches(['\\', '/']).to_string();
        if !exe.is_file() || list.iter().any(|x| x.dir.eq_ignore_ascii_case(&dir)) {
            continue;
        }
        let cli = d.join("bin").join("kicad-cli.exe");
        let cli = if cli.is_file() { Some(cli) } else { None };
        list.push(KiCadInstall {
            version: folder_version(&d)
                .or(reg_version.filter(|v| is_version(v)))
                .or_else(|| cli.as_deref().and_then(cli_version))
                .unwrap_or_default(),
            dir,
            kicad_exe: exe.to_string_lossy().to_string(),
            cli_exe: cli.map(|c| c.to_string_lossy().to_string()),
        });
    }
    list.sort_by(|a, b| version_key(&b.version).cmp(&version_key(&a.version)));
    list
}

// Version aus dem Ordnernamen, nur bei der üblichen Struktur KiCad\<Version>
fn folder_version(d: &Path) -> Option<String> {
    let parent = d.parent()?.file_name()?;
    let name = d.file_name()?.to_string_lossy().to_string();
    if parent.eq_ignore_ascii_case("KiCad") && is_version(&name) {
        Some(name)
    } else {
        None
    }
}

// Version von kicad-cli selbst (eigener Ordner ohne Registry-Eintrag)
fn cli_version(cli: &Path) -> Option<String> {
    let o = Command::new(cli).arg("version").creation_flags(0x0800_0000).output().ok()?; // CREATE_NO_WINDOW
    let v = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if is_version(&v) {
        Some(v)
    } else {
        None
    }
}

mod registry {
    use std::ffi::c_void;
    use std::path::PathBuf;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(key: isize, sub: *const u16, options: u32, access: u32, out: *mut isize) -> i32;
        fn RegEnumKeyExW(key: isize, index: u32, name: *mut u16, len: *mut u32, reserved: *mut u32, class: *mut u16, class_len: *mut u32, time: *mut c_void) -> i32;
        fn RegGetValueW(key: isize, sub: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, len: *mut u32) -> i32;
        fn RegCloseKey(key: isize) -> i32;
    }
    // vordefinierte Schlüssel: 32-Bit-Werte, mit Vorzeichen auf Zeigergröße erweitert
    const HKCU: isize = 0x8000_0001u32 as i32 as isize;
    const HKLM: isize = 0x8000_0002u32 as i32 as isize;
    const KEY_READ: u32 = 0x2_0019;
    const VIEW_64: u32 = 0x0100;
    const VIEW_32: u32 = 0x0200;
    const RRF_RT_REG_SZ: u32 = 2; // REG_EXPAND_SZ wird dabei aufgelöst

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn value(key: isize, sub: &[u16], name: &str) -> Option<String> {
        let mut buf = [0u16; 2048];
        let mut len = (buf.len() * 2) as u32;
        let n = w(name);
        let r = unsafe { RegGetValueW(key, sub.as_ptr(), n.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as *mut c_void, &mut len) };
        if r != 0 {
            return None;
        }
        let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        let v = String::from_utf16_lossy(&buf[..end]).trim().trim_matches('"').to_string();
        if v.is_empty() {
            None
        } else {
            Some(v)
        }
    }

    // Installationsordner und Version aller Einträge „KiCad …“ unter „Apps“
    pub fn installs() -> Vec<(PathBuf, Option<String>)> {
        let mut r = Vec::new();
        let path = w(r"Software\Microsoft\Windows\CurrentVersion\Uninstall");
        for (hive, view) in [(HKLM, VIEW_64), (HKLM, VIEW_32), (HKCU, VIEW_64)] {
            let mut key = 0isize;
            if unsafe { RegOpenKeyExW(hive, path.as_ptr(), 0, KEY_READ | view, &mut key) } != 0 {
                continue;
            }
            for i in 0.. {
                let mut name = [0u16; 256];
                let mut len = name.len() as u32;
                let nul = std::ptr::null_mut();
                if unsafe { RegEnumKeyExW(key, i, name.as_mut_ptr(), &mut len, nul, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) } != 0 {
                    break;
                }
                let sub = &name[..=(len as usize).min(name.len() - 1)];
                let title = String::from_utf16_lossy(&name[..len as usize]).to_lowercase();
                let shown = value(key, sub, "DisplayName").unwrap_or_default().to_lowercase();
                if !title.starts_with("kicad") && !shown.starts_with("kicad") {
                    continue;
                }
                let version = value(key, sub, "DisplayVersion");
                if let Some(d) = value(key, sub, "InstallLocation") {
                    r.push((PathBuf::from(d), version.clone()));
                }
                // ohne InstallLocation: Ordner des Programmsymbols bzw. des Deinstallationsprogramms
                for v in ["DisplayIcon", "UninstallString"] {
                    let Some(x) = value(key, sub, v) else { continue };
                    let Some(end) = x.to_lowercase().find(".exe") else { continue };
                    let exe = PathBuf::from(x[..end + 4].trim_matches('"'));
                    let Some(d) = exe.parent() else { continue };
                    let bin = d.file_name().map(|n| n.eq_ignore_ascii_case("bin")).unwrap_or(false);
                    if let Some(d) = if bin { d.parent() } else { Some(d) } {
                        r.push((d.to_path_buf(), version.clone()));
                    }
                }
            }
            unsafe { RegCloseKey(key) };
        }
        r
    }
}
