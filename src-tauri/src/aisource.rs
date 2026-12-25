// Bauteil mit KI anlegen, Teil 9: Footprints aus dem Netz, wenn weder die Library noch das installierte KiCad etwas
// Passendes hat. Zuerst die KiCad-Bibliotheken auf GitLab, zuletzt EasyEDA/LCSC. Geladene Dateien liegen unter
// %APPDATA%\KiCadEngineeringDesktop\online und werden wie die mitgelieferten KiCad-Bibliotheken gelesen (aipart.rs).
use crate::aifind::Class;
use crate::env;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const EASYEDA: &str = "EasyEDA"; // Bibliotheksname der umgewandelten Footprints
const KEEP: Duration = Duration::from_secs(30 * 86_400); // so lange gelten geladene Verzeichnisse

pub fn dir() -> PathBuf {
    env::app_data_dir().join("online")
}

// Datei laden; Fehler nennt den HTTP-Status
fn fetch(url: &str, out: &Path) -> Result<(), String> {
    let script = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$ua = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)'
$curl = Get-Command curl.exe -ErrorAction SilentlyContinue
$code = 0
if ($curl) {
    $code = [int](& $curl.Source -L -s --proto '=https' --proto-redir '=https' --max-filesize 60000000 --connect-timeout 15 --max-time 90 -A $ua -o $env:KED_OUT -w '%{http_code}' $env:KED_URL)
} else {
    try { Invoke-WebRequest -Uri $env:KED_URL -OutFile $env:KED_OUT -UserAgent $ua -UseBasicParsing -TimeoutSec 90; $code = 200 }
    catch { if ($_.Exception.Response) { $code = [int]$_.Exception.Response.StatusCode } }
}
if ($code -ne 200) {
    if (Test-Path -LiteralPath $env:KED_OUT) { Remove-Item -Force -LiteralPath $env:KED_OUT }
    [Console]::Error.Write("HTTP $code"); exit 1
}
"#;
    if let Some(d) = out.parent() {
        fs::create_dir_all(d).map_err(|e| format!("{}: {}", d.display(), e))?;
    }
    let tmp = out.with_extension("neu");
    env::run_ps_capture(script, &[("KED_URL", url.to_string()), ("KED_OUT", tmp.to_string_lossy().to_string())]).map_err(|e| e.lines().find(|l| l.contains("HTTP")).unwrap_or("keine Verbindung").trim().to_string())?;
    let _ = fs::remove_file(out);
    fs::rename(&tmp, out).map_err(|e| format!("{}: {}", out.display(), e))
}

fn cached(url: &str, file: &Path) -> Result<String, String> {
    let fresh = fs::metadata(file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|a| a < KEEP).unwrap_or(false);
    if !fresh {
        fetch(url, file)?;
    }
    fs::read_to_string(file).map_err(|e| format!("{}: {}", file.display(), e))
}

// ================================================================== KiCad auf GitLab
const API: &str = "https://gitlab.com/api/v4/projects/kicad%2Flibraries%2Fkicad-footprints/repository";
const RAW: &str = "https://gitlab.com/kicad/libraries";

// neueste fertige Ausgabe zur installierten KiCad-Hauptversion; neuere Dateiformate könnte KiCad nicht lesen
fn tag() -> Result<String, String> {
    let major = env::find_kicad().first().and_then(|k| k.version.split('.').next().map(String::from)).filter(|m| !m.is_empty() && m.chars().all(|c| c.is_ascii_digit())).unwrap_or_else(|| "10".into());
    let t = cached(&format!("{}/tags?per_page=100&search=%5E{}.", API, major), &dir().join(format!("tags_{}.json", major)))?;
    let v: Value = serde_json::from_str(&t).map_err(|e| e.to_string())?;
    let num = |n: &str| -> Option<Vec<u32>> { n.split('.').map(|x| x.parse().ok()).collect() };
    let mut l: Vec<(Vec<u32>, String)> = v.as_array().into_iter().flatten().filter_map(|x| x["name"].as_str()).filter_map(|n| Some((num(n)?, n.to_string()))).filter(|x| x.0[0].to_string() == major).collect();
    l.sort();
    l.pop().map(|x| x.1).ok_or_else(|| "keine passende KiCad-Ausgabe gefunden".into())
}

// Verzeichnisse, in denen das Gehäuse stehen kann, höchstens drei
fn folders(class: Option<Class>, package: &str, text: &str) -> Vec<&'static str> {
    let p = package.to_uppercase();
    let has = |w: &[&str]| w.iter().any(|w| p.contains(w));
    let t = |w: &[&str]| w.iter().any(|w| text.contains(w));
    let v: &[&'static str] = match class.map(|c| c.lib).unwrap_or("") {
        "Widerstand" | "Shunt" => &["Resistor_SMD"],
        "Kondensator" => &["Capacitor_SMD"],
        "ELKO" => &["Capacitor_SMD", "Capacitor_Tantalum_SMD", "Capacitor_THT"],
        "Ferrit" => &["Inductor_SMD"],
        "Sicherung" => &["Fuse"],
        "LED" => &["LED_SMD"],
        "Taktgeber" => &["Crystal", "Oscillator"],
        "Taster" => &["Button_Switch_SMD"],
        "Batterie" => &["Battery"],
        "Steckverbinder" if t(&["usb", "type-c"]) => &["Connector_USB"],
        "Steckverbinder" if t(&["hdmi", "displayport"]) => &["Connector_Video"],
        "Steckverbinder" => &[],
        "Diode" if has(&["SOD", "SMA", "SMB", "SMC", "DO-"]) => &["Diode_SMD"],
        _ if has(&["QFN", "DFN", "SON"]) => &["Package_DFN_QFN", "Package_SON"],
        _ if has(&["QFP"]) => &["Package_QFP"],
        _ if has(&["BGA", "CSP"]) => &["Package_BGA", "Package_CSP"],
        _ if has(&["LGA"]) => &["Package_LGA"],
        _ if has(&["SOT", "SC-", "TO-", "DPAK"]) => &["Package_TO_SOT_SMD"],
        _ if has(&["SO"]) => &["Package_SO"],
        _ => &[],
    };
    v.to_vec()
}

// Namen aller Footprints, die online in Frage kommen: (Bibliothek, Name)
pub fn kicad_list(class: Option<Class>, package: &str, text: &str) -> Result<Vec<(String, String)>, String> {
    let f = folders(class, package, text);
    if f.is_empty() {
        return Ok(Vec::new());
    }
    let tag = tag()?;
    let mut out = Vec::new();
    for l in f {
        for page in 1..=12 {
            let url = format!("{}/tree?per_page=100&ref={}&path={}.pretty&page={}", API, tag, l, page);
            let t = match cached(&url, &dir().join(&tag).join(format!("{}_{}.json", l, page))) {
                Ok(t) => t,
                Err(e) if e.contains("404") => break,
                Err(e) => return Err(e),
            };
            let v: Value = serde_json::from_str(&t).map_err(|e| e.to_string())?;
            let a = v.as_array().cloned().unwrap_or_default();
            out.extend(a.iter().filter_map(|x| x["name"].as_str()?.strip_suffix(".kicad_mod").map(|n| (l.to_string(), n.to_string()))));
            if a.len() < 100 {
                break;
            }
        }
    }
    Ok(out)
}

fn safe(n: &str) -> bool {
    !n.is_empty() && !n.contains("..") && n.chars().all(|c| c.is_ascii_alphanumeric() || "_-.,+() ".contains(c))
}

// Footprint samt 3D-Modell laden
pub fn kicad_get(library: &str, name: &str) -> Result<(), String> {
    if !safe(library) || !safe(name) {
        return Err("Ungültiger Name.".into());
    }
    let tag = tag()?;
    let url = |s: &str| s.replace(' ', "%20").replace('+', "%2B").replace(',', "%2C");
    let to = dir().join("footprints").join(format!("{}.pretty", library)).join(format!("{}.kicad_mod", name));
    let text = cached(&format!("{}/kicad-footprints/-/raw/{}/{}.pretty/{}.kicad_mod", RAW, tag, url(library), url(name)), &to)?;
    if !text.trim_start().starts_with("(footprint ") {
        let _ = fs::remove_file(&to);
        return Err("Die geladene Datei ist kein Footprint.".into());
    }
    if let Some(rel) = text.split("3DMODEL_DIR}/").nth(1).and_then(|r| r.split('"').next()) {
        if rel.split('/').count() == 2 && rel.split('/').all(safe) {
            // ein fehlendes Modell ist kein Grund, auf den Footprint zu verzichten
            let _ = cached(&format!("{}/kicad-packages3D/-/raw/{}/{}", RAW, tag, url(rel)), &dir().join("3dmodels").join(rel));
        }
    }
    Ok(())
}

// ================================================================== EasyEDA/LCSC
// Footprint zur LCSC-Nummer laden und umwandeln. Ergebnis: Name in der Bibliothek „EasyEDA“
pub fn easyeda_get(code: &str) -> Result<String, String> {
    let file = dir().join("easyeda").join(format!("{}.json", code));
    let url = format!("https://easyeda.com/api/products/{}/components?version=6.4.19.5", code);
    let t = cached(&url, &file).map_err(|e| if e.contains("403") || e.contains("429") { "EasyEDA nimmt gerade keine weiteren Abfragen an (Sperre nach vielen Zugriffen).".to_string() } else { e })?;
    let r = serde_json::from_str::<Value>(&t).map_err(|_| "EasyEDA hat keine lesbaren Daten geliefert.".to_string()).and_then(|v| easyeda_convert(code, &v));
    match r {
        Ok((name, text)) => {
            let p = dir().join("footprints").join(format!("{}.pretty", EASYEDA));
            fs::create_dir_all(&p).map_err(|e| format!("{}: {}", p.display(), e))?;
            fs::write(p.join(format!("{}.kicad_mod", name)), text).map_err(|e| e.to_string())?;
            Ok(name)
        }
        Err(e) => {
            let _ = fs::remove_file(&file);
            Err(e)
        }
    }
}

type Pt = (f64, f64);

fn n4(v: f64) -> String {
    let t = format!("{:.4}", if v.abs() < 5e-5 { 0.0 } else { v });
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn floats(t: &str) -> Vec<f64> {
    t.split([' ', ',']).filter_map(|x| x.parse().ok()).collect()
}

// SVG-Pfad in Befehle mit Zahlen zerlegen; Buchstaben stehen mit und ohne Leerzeichen
fn path(t: &str) -> Vec<(char, Vec<f64>)> {
    let mut out: Vec<(char, String)> = Vec::new();
    for c in t.chars() {
        if c.is_ascii_alphabetic() && c != 'e' {
            out.push((c, String::new()));
        } else if let Some(l) = out.last_mut() {
            l.1.push(c);
        }
    }
    out.into_iter().map(|(c, s)| (c, floats(&s))).collect()
}

// Mittelpunkt eines SVG-Bogens auf dem Bogen (für fp_arc)
fn arc_mid(a: Pt, r: f64, large: bool, sweep: bool, b: Pt) -> Option<Pt> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let d = dx.hypot(dy);
    if d < 1e-9 {
        return None;
    }
    let r = r.max(d / 2.0);
    let h = (r * r - d * d / 4.0).max(0.0).sqrt();
    // Pfeilhöhe des Bogens auf der Seite, zu der er sich wölbt
    let s = if large { r + h } else { r - h };
    let k = if sweep { 1.0 } else { -1.0 };
    Some(((a.0 + b.0) / 2.0 + k * dy / d * s, (a.1 + b.1) / 2.0 - k * dx / d * s))
}

fn esc(t: &str) -> String {
    t.replace('\\', "\\\\").replace('"', "\\\"").replace(['\r', '\n'], " ")
}

// Antwort von EasyEDA -> (Name, Text der .kicad_mod-Datei). Unbekannte Formen führen zum Abbruch, nie zu geratenen Pads.
pub fn easyeda_convert(code: &str, v: &Value) -> Result<(String, String), String> {
    let pk = &v["result"]["packageDetail"];
    let data = &pk["dataStr"];
    let head = &data["head"];
    let val = |x: &Value| x.as_f64().or_else(|| x.as_str().and_then(|s| s.trim().parse().ok()));
    let shapes: Vec<&str> = data["shape"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect();
    if shapes.is_empty() {
        return Err("EasyEDA hat zu dieser LCSC-Nummer keinen Footprint.".into());
    }
    let (ox, oy) = (val(&head["x"]).ok_or("Der Ursprung fehlt.")?, val(&head["y"]).ok_or("Der Ursprung fehlt.")?);
    let mm = |v: f64| v * 0.254; // Einheit 10 mil
    let at = |x: f64, y: f64| (mm(x - ox), mm(y - oy));
    let title = pk["title"].as_str().unwrap_or(code);
    let name: String = title.chars().map(|c| if c.is_ascii_alphanumeric() || "_-.+".contains(c) { c } else { '_' }).collect();
    let name = format!("EasyEDA_{}", name);

    let (mut pads, mut lines) = (String::new(), String::new());
    let (mut area, mut body): (Vec<Pt>, Vec<Pt>) = (Vec::new(), Vec::new());
    let (mut count, mut tht) = (0, false);
    let stroke = |w: f64| format!("(stroke (width {}) (type solid))", n4(w.max(0.05)));
    for s in shapes {
        let f: Vec<&str> = s.split('~').collect();
        let g = |i: usize| f.get(i).copied().unwrap_or("");
        let n = |i: usize| g(i).trim().parse::<f64>().ok();
        match f[0] {
            "PAD" => {
                let bad = || format!("Pad {} hat eine Form, die das Programm nicht umwandelt.", g(8));
                let (c, w, h) = (at(n(2).ok_or_else(bad)?, n(3).ok_or_else(bad)?), mm(n(4).ok_or_else(bad)?), mm(n(5).ok_or_else(bad)?));
                let form = match g(1) {
                    "RECT" => "rect",
                    "ELLIPSE" | "OVAL" if (w - h).abs() < 1e-6 => "circle",
                    "ELLIPSE" | "OVAL" => "oval",
                    _ => return Err(bad()),
                };
                let number = g(8).trim();
                if number.is_empty() || w <= 0.0 || h <= 0.0 {
                    return Err(bad());
                }
                // Drehsinn an den fertigen Eckpunkten prüfen, Breite und Höhe gelten vor der Drehung
                let rot = n(11).unwrap_or(0.0).rem_euclid(360.0);
                let mut angle = rot;
                let pts = floats(g(10));
                if rot % 90.0 != 0.0 {
                    if pts.len() < 4 {
                        return Err(bad());
                    }
                    let edge = (pts[3] - pts[1]).atan2(pts[2] - pts[0]).to_degrees();
                    // Winkel der Kanten in der y-nach-unten-Ebene; KiCad zählt gegen den Uhrzeigersinn
                    let near = |a: f64| { let d = (edge - a).rem_euclid(90.0); d.min(90.0 - d) };
                    angle = if near(rot) <= near(-rot) { (-rot).rem_euclid(360.0) } else { rot };
                }
                let (hole, slot) = (mm(n(9).unwrap_or(0.0)) * 2.0, mm(n(13).unwrap_or(0.0)));
                let (kind, layers) = match g(6) {
                    "1" if hole == 0.0 => ("smd", "\"F.Cu\" \"F.Mask\" \"F.Paste\""),
                    "11" if hole > 0.0 => ("thru_hole", "\"*.Cu\" \"*.Mask\""),
                    _ => return Err(bad()),
                };
                tht |= kind == "thru_hole";
                let drill = if kind == "smd" {
                    String::new()
                } else if slot > hole {
                    if w >= h { format!(" (drill oval {} {})", n4(slot), n4(hole)) } else { format!(" (drill oval {} {})", n4(hole), n4(slot)) }
                } else {
                    format!(" (drill {})", n4(hole))
                };
                let turn = if angle == 0.0 { String::new() } else { format!(" {}", n4(angle)) };
                pads.push_str(&format!("\t(pad \"{}\" {} {} (at {} {}{}) (size {} {}){} (layers {}))\n", esc(number), kind, form, n4(c.0), n4(c.1), turn, n4(w), n4(h), drill, layers));
                let (a, b) = (rot.to_radians().cos().abs(), rot.to_radians().sin().abs());
                let (rx, ry) = ((w * a + h * b) / 2.0, (w * b + h * a) / 2.0);
                area.extend([(c.0 - rx, c.1 - ry), (c.0 + rx, c.1 + ry)]);
                count += 1;
            }
            "HOLE" => {
                let (Some(x), Some(y), Some(r)) = (n(1), n(2), n(3)) else { return Err("Eine Bohrung ist nicht lesbar.".into()) };
                let (c, d) = (at(x, y), mm(r) * 2.0);
                pads.push_str(&format!("\t(pad \"\" np_thru_hole circle (at {} {}) (size {2} {2}) (drill {2}) (layers \"*.Cu\" \"*.Mask\"))\n", n4(c.0), n4(c.1), n4(d)));
                area.extend([(c.0 - d / 2.0, c.1 - d / 2.0), (c.0 + d / 2.0, c.1 + d / 2.0)]);
            }
            "TRACK" if g(2) == "3" => {
                let p = floats(g(4));
                let p: Vec<Pt> = p.chunks_exact(2).map(|c| at(c[0], c[1])).collect();
                for w in p.windows(2) {
                    lines.push_str(&format!("\t(fp_line (start {} {}) (end {} {}) {} (layer \"F.SilkS\"))\n", n4(w[0].0), n4(w[0].1), n4(w[1].0), n4(w[1].1), stroke(mm(n(1).unwrap_or(0.6)))));
                }
                area.extend(p);
            }
            "ARC" if g(2) == "3" => {
                let mut cur: Pt = (0.0, 0.0);
                for (c, v) in path(g(4)) {
                    match c {
                        'M' if v.len() >= 2 => cur = at(v[0], v[1]),
                        // mehrere Bögen dürfen ohne neues A folgen
                        'A' => {
                            for q in v.chunks_exact(7) {
                                let b = at(q[5], q[6]);
                                if let Some(m) = arc_mid(cur, mm(q[0]), q[3] != 0.0, q[4] != 0.0, b) {
                                    lines.push_str(&format!("\t(fp_arc (start {} {}) (mid {} {}) (end {} {}) {} (layer \"F.SilkS\"))\n", n4(cur.0), n4(cur.1), n4(m.0), n4(m.1), n4(b.0), n4(b.1), stroke(mm(n(1).unwrap_or(0.6)))));
                                    area.extend([cur, m, b]);
                                }
                                cur = b;
                            }
                        }
                        _ => {}
                    }
                }
            }
            "CIRCLE" if g(5) == "3" || g(5) == "101" => {
                if let (Some(x), Some(y), Some(r)) = (n(1), n(2), n(3)) {
                    let c = at(x, y);
                    lines.push_str(&format!("\t(fp_circle (center {} {}) (end {} {}) {} (fill no) (layer \"{}\"))\n", n4(c.0), n4(c.1), n4(c.0 + mm(r)), n4(c.1), stroke(mm(n(4).unwrap_or(0.6))), if g(5) == "3" { "F.SilkS" } else { "F.Fab" }));
                }
            }
            "SOLIDREGION" if matches!(g(1), "3" | "99") => {
                let v = path(g(3));
                let p: Vec<Pt> = v.iter().filter(|(c, _)| "ML".contains(*c)).flat_map(|(_, v)| v.chunks_exact(2).map(|c| at(c[0], c[1])).collect::<Vec<_>>()).collect();
                if g(1) == "99" {
                    body.extend(p);
                } else if g(4) == "solid" && p.len() >= 3 && v.iter().all(|(c, _)| "MLZ".contains(*c)) {
                    let t: Vec<String> = p.iter().map(|q| format!("(xy {} {})", n4(q.0), n4(q.1))).collect();
                    lines.push_str(&format!("\t(fp_poly (pts {}) (stroke (width 0) (type solid)) (fill yes) (layer \"F.SilkS\"))\n", t.join(" ")));
                    area.extend(p);
                }
            }
            _ => {}
        }
    }
    if count == 0 {
        return Err("EasyEDA hat zu dieser LCSC-Nummer keinen Footprint mit Pads.".into());
    }
    area.extend(body.iter().copied());
    let bounds = |v: &[Pt]| v.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
    let a = bounds(&area);
    let grid = |v: f64| if v < 0.0 { ((v - 0.25) * 100.0).floor() / 100.0 } else { ((v + 0.25) * 100.0).ceil() / 100.0 };
    lines.push_str(&format!("\t(fp_rect (start {} {}) (end {} {}) (stroke (width 0.05) (type solid)) (fill no) (layer \"F.CrtYd\"))\n", n4(grid(a[0])), n4(grid(a[1])), n4(grid(a[2])), n4(grid(a[3]))));
    if body.len() >= 2 {
        let b = bounds(&body);
        lines.push_str(&format!("\t(fp_rect (start {} {}) (end {} {}) (stroke (width 0.1) (type solid)) (fill no) (layer \"F.Fab\"))\n", n4(b[0]), n4(b[1]), n4(b[2]), n4(b[3])));
    }
    let text = |k: &str, v: &str, y: f64, layer: &str, hide: bool| format!("\t(property \"{}\" \"{}\" (at 0 {} 0) (layer \"{}\"){} (effects (font (size 1 1) (thickness 0.15))))\n", k, esc(v), n4(y), layer, if hide { " (hide yes)" } else { "" });
    // Vermerk von EasyEDA bleibt vollständig im Footprint
    let license = head["license"].as_str().map(String::from).unwrap_or_else(|| if head["license"].is_null() { String::new() } else { head["license"].to_string() });
    let mut out = format!("(footprint \"{}\"\n\t(version 20241229)\n\t(generator \"kicad_engineering_desktop\")\n\t(layer \"F.Cu\")\n", name);
    out.push_str(&format!("\t(descr \"{} for LCSC {}. Source: JLCEDA/EasyEDA Official Library, https://lceda.cn/ and https://easyeda.com\")\n\t(tags \"EasyEDA LCSC {}\")\n", esc(title), code, code));
    out.push_str(&text("Reference", "REF**", a[1] - 1.2, "F.SilkS", false));
    out.push_str(&text("Value", &name, a[3] + 1.2, "F.Fab", false));
    if !license.is_empty() {
        out.push_str(&text("EasyEDA License", &license, 0.0, "F.Fab", true));
    }
    out.push_str(&format!("\t(attr {})\n{}\t(fp_text user \"${{REFERENCE}}\" (at 0 0 0) (layer \"F.Fab\") (effects (font (size 0.5 0.5) (thickness 0.08))))\n{}\t(embedded_fonts no)\n)\n", if tht { "through_hole" } else { "smd" }, lines, pads));
    Ok((name, out))
}
