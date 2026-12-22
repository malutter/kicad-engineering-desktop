// PowerShell-Skripte unsichtbar starten und die farbige Ausgabe (KED_Host.ps1) an die Oberfläche senden
use crate::env;
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

pub struct Runner {
    pub pid: Mutex<Option<u32>>,
}

#[derive(Serialize, Clone)]
pub struct Chunk {
    pub color: String,
    pub text: String,
}

// Die Skripte liegen im Quellcode (scripts) und werden in die .exe
// eingebettet; beim Start schreibt das Programm sie nach <Programmordner>\scripts (siehe scripts_dir).
const SCRIPTS: [(&str, &str); 11] = [
    ("KED_Host.ps1", include_str!("../../scripts/KED_Host.ps1")),
    ("Load_Library.ps1", include_str!("../../scripts/Load_Library.ps1")),
    ("Setup_KiCad.ps1", include_str!("../../scripts/Setup_KiCad.ps1")),
    ("Check_Prices.ps1", include_str!("../../scripts/Check_Prices.ps1")),
    ("Export_BOM.ps1", include_str!("../../scripts/Export_BOM.ps1")),
    ("Git.ps1", include_str!("../../scripts/Git.ps1")),
    ("Manufacturing.ps1", include_str!("../../scripts/Manufacturing.ps1")),
    ("Check_Project.ps1", include_str!("../../scripts/Check_Project.ps1")),
    ("Package.ps1", include_str!("../../scripts/Package.ps1")),
    ("Build.ps1", include_str!("../../scripts/Build.ps1")),
    ("KED_Status.ps1", include_str!("../../scripts/KED_Status.ps1")),
];

// Skripte immer aus <Arbeitsordner>\scripts (Programmordner bzw. bei Installation für alle Benutzer %APPDATA%\KiCadEngineeringDesktop): bei jedem Start werden die in die
// .exe eingebetteten Skripte dorthin geschrieben (nur geänderte bzw. fehlende Dateien), damit sie zur laufenden
// Version passen. Änderungen an den Skripten also im Quellcode (scripts\) machen und neu bauen.
pub fn scripts_dir(_lib: Option<&Path>) -> Result<(PathBuf, bool), String> {
    let dir = env::work_dir().join("scripts");
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    for (n, text) in SCRIPTS.iter() {
        let f = dir.join(n);
        if fs::read(&f).map(|b| b != text.as_bytes()).unwrap_or(true) {
            fs::write(&f, text).map_err(|e| format!("{}: {}", n, e))?;
        }
    }
    Ok((dir, true))
}

// PowerShell-Zeichenkette in einfachen Anführungszeichen
pub fn q(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

// eine Zeile in farbige Stücke zerlegen: <01>Farbe<02>Text
fn parse_line(line: &str, is_err: bool) -> Vec<Chunk> {
    let mut out: Vec<Chunk> = Vec::new();
    let line = line.replace('\r', "");
    if is_err {
        if !line.is_empty() {
            out.push(Chunk { color: "Error".into(), text: line });
        }
        return out;
    }
    let mut color = String::new();
    for (i, seg) in line.split('\u{1}').enumerate() {
        let text = if i == 0 {
            seg.to_string()
        } else if let Some(j) = seg.find('\u{2}') {
            color = seg[..j].to_string();
            seg[j + 1..].to_string()
        } else {
            seg.to_string()
        };
        if !text.is_empty() {
            out.push(Chunk { color: color.clone(), text });
        }
    }
    out
}

fn pump<R: Read + Send + 'static>(app: AppHandle, r: R, is_err: bool) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(r);
        let mut buf: Vec<u8> = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) => break,
                Ok(_) => {
                    let s = String::from_utf8_lossy(&buf).to_string();
                    let chunks = parse_line(&s, is_err);
                    if !chunks.is_empty() {
                        let _ = app.emit("tool-output", chunks);
                    }
                }
                Err(_) => break,
            }
        }
    })
}

pub fn start(
    app: AppHandle,
    scripts: &Path,
    script: &str,
    args: &[Vec<String>],
    envs: &HashMap<String, String>,
    workdir: &str,
) -> Result<(), String> {
    let state = app.state::<Runner>();
    {
        let pid = state.pid.lock().map_err(|e| e.to_string())?;
        if pid.is_some() {
            return Err("Es läuft bereits ein Werkzeug.".into());
        }
    }
    let host = scripts.join("KED_Host.ps1");
    let sp = scripts.join(script);
    if !sp.is_file() {
        return Err(format!("Skript nicht gefunden: {}", sp.to_string_lossy()));
    }
    // Parameter: ["-Name"] oder ["-Name", "Wert"]
    let mut a = String::new();
    for p in args {
        if p.is_empty() {
            continue;
        }
        let name = p[0].trim_start_matches('-');
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(format!("ungültiger Parameter: {}", p[0]));
        }
        a.push_str(" -");
        a.push_str(name);
        if p.len() > 1 {
            a.push(' ');
            a.push_str(&q(&p[1]));
        }
    }
    let cmd_text = format!(
        ". {}\n$global:LASTEXITCODE = 0\ntry {{ & {}{} }}\ncatch {{ Write-Host ('FEHLER: ' + $_.Exception.Message) -ForegroundColor Red; exit 1 }}\nif ($LASTEXITCODE) {{ exit $LASTEXITCODE }} else {{ exit 0 }}\n",
        q(&host.to_string_lossy()),
        q(&sp.to_string_lossy()),
        a
    );
    let launcher = env::temp_script(&cmd_text)?;

    let mut cmd = Command::new(env::powershell_exe());
    cmd.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]);
    cmd.arg(&launcher);
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    cmd.env("KED_HOST", "1");
    // kicad-cli der gefundenen Installation (auch außerhalb der Standardordner)
    if let Some(cli) = env::find_kicad().into_iter().find_map(|k| k.cli_exe) {
        cmd.env("KED_KICAD_CLI", cli);
    }
    for (k, v) in envs {
        cmd.env(k, v); // z. B. API-Keys (nicht in der Befehlszeile)
    }
    let wd = Path::new(workdir);
    cmd.current_dir(if wd.is_dir() { wd } else { scripts });
    env::no_window(&mut cmd);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = fs::remove_file(&launcher);
            return Err(e.to_string());
        }
    };
    {
        let mut pid = state.pid.lock().map_err(|e| e.to_string())?;
        *pid = Some(child.id());
    }
    let out = child.stdout.take();
    let err = child.stderr.take();
    let t_out = out.map(|o| pump(app.clone(), o, false));
    let t_err = err.map(|e| pump(app.clone(), e, true));
    let app2 = app.clone();
    std::thread::spawn(move || {
        if let Some(t) = t_out {
            let _ = t.join();
        }
        if let Some(t) = t_err {
            let _ = t.join();
        }
        let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
        let _ = fs::remove_file(&launcher);
        if let Ok(mut pid) = app2.state::<Runner>().pid.lock() {
            *pid = None;
        }
        let _ = app2.emit("tool-exit", code);
    });
    Ok(())
}

pub fn is_running(app: &AppHandle) -> bool {
    app.state::<Runner>().pid.lock().map(|p| p.is_some()).unwrap_or(false)
}

// Prozess samt Unterprozessen beenden
pub fn stop(app: &AppHandle) {
    let pid = app.state::<Runner>().pid.lock().ok().and_then(|p| *p);
    if let Some(pid) = pid {
        let mut cmd = Command::new("taskkill.exe");
        cmd.args(["/T", "/F", "/PID", &pid.to_string()]);
        env::no_window(&mut cmd);
        let _ = cmd.output();
    }
}
