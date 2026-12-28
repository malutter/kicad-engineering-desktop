// Bibliothek lesen: Symbole mit Feldern aus symbols\*.kicad_sym, Anzahl Footprints/3D-Modelle/Datenblätter
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

#[derive(Serialize, Clone, Default)]
pub struct Part {
    pub library: String,
    pub symbol: String,
    pub power: bool,
    pub props: HashMap<String, String>,
}

#[derive(Serialize, Clone, Default)]
pub struct LibStats {
    pub name: String,
    pub symbols: usize,
    pub parts: usize,
    pub footprints: usize,
    pub models: usize,
    pub datasheets: usize,
    pub sym_file: bool,
}

#[derive(Serialize, Default)]
pub struct ScanResult {
    pub parts: Vec<Part>,
    pub libs: Vec<LibStats>,
    pub errors: Vec<String>,
}

pub fn scan(root: &Path) -> ScanResult {
    let mut res = ScanResult::default();
    let mut stats: BTreeMap<String, LibStats> = BTreeMap::new();

    let sym_dir = root.join("symbols");
    if let Ok(rd) = fs::read_dir(&sym_dir) {
        let mut files: Vec<_> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().map(|x| x.eq_ignore_ascii_case("kicad_sym")).unwrap_or(false))
            .collect();
        files.sort();
        for f in files {
            let lib = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            match fs::read_to_string(&f) {
                Ok(text) => {
                    let parts = parse_symbols(&text, &lib);
                    let st = stats.entry(lib.to_lowercase()).or_insert_with(|| LibStats { name: lib.clone(), ..Default::default() });
                    st.symbols = parts.len();
                    st.sym_file = true;
                    st.parts = parts.iter().filter(|p| !p.power).count();
                    res.parts.extend(parts);
                }
                Err(e) => res.errors.push(format!("{}: {}", lib, e)),
            }
        }
    }
    crate::arrange::resolve(root, &mut res.parts);
    count_dirs(&root.join("footprints"), ".pretty", &["kicad_mod"], &mut stats, 0);
    count_dirs(&root.join("3dmodels"), ".3dshapes", &["step", "stp", "wrl"], &mut stats, 1);
    count_dirs(&root.join("datasheets"), "", &["pdf"], &mut stats, 2);
    res.libs = stats.into_values().collect();
    res
}

fn count_dirs(base: &Path, suffix: &str, exts: &[&str], stats: &mut BTreeMap<String, LibStats>, kind: u8) {
    let rd = match fs::read_dir(base) {
        Ok(r) => r,
        Err(_) => return,
    };
    for e in rd.flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        let mut n = e.file_name().to_string_lossy().to_string();
        if !suffix.is_empty() {
            if !n.to_lowercase().ends_with(suffix) {
                continue;
            }
            n.truncate(n.len() - suffix.len());
        }
        let c = fs::read_dir(&p)
            .map(|r| {
                r.flatten()
                    .filter(|f| {
                        f.path()
                            .extension()
                            .map(|x| exts.iter().any(|e| x.eq_ignore_ascii_case(e)))
                            .unwrap_or(false)
                    })
                    .count()
            })
            .unwrap_or(0);
        let st = stats.entry(n.to_lowercase()).or_insert_with(|| LibStats { name: n.clone(), ..Default::default() });
        match kind {
            0 => st.footprints = c,
            1 => st.models = c,
            _ => st.datasheets = c,
        }
    }
}

// ------------------------------------------------------------------ S-Ausdruck-Leser
struct Reader<'a> {
    s: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn skip_ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.s.get(self.i).copied()
    }

    // nächstes Atom oder Zeichenkette; None bei Klammer oder Dateiende
    fn atom(&mut self) -> Option<String> {
        self.skip_ws();
        let c = *self.s.get(self.i)?;
        if c == b'(' || c == b')' {
            return None;
        }
        if c == b'"' {
            self.i += 1;
            let mut out = Vec::new();
            while self.i < self.s.len() {
                let d = self.s[self.i];
                self.i += 1;
                if d == b'\\' && self.i < self.s.len() {
                    let e = self.s[self.i];
                    self.i += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b't' => out.push(b'\t'),
                        _ => out.push(e),
                    }
                } else if d == b'"' {
                    break;
                } else {
                    out.push(d);
                }
            }
            return Some(String::from_utf8_lossy(&out).into_owned());
        }
        let st = self.i;
        while self.i < self.s.len() {
            let d = self.s[self.i];
            if d.is_ascii_whitespace() || d == b'(' || d == b')' {
                break;
            }
            self.i += 1;
        }
        Some(String::from_utf8_lossy(&self.s[st..self.i]).into_owned())
    }
}

// alle Symbole der obersten Ebene mit ihren Feldern
pub fn parse_symbols(text: &str, lib: &str) -> Vec<Part> {
    let mut r = Reader { s: text.trim_start_matches('\u{feff}').as_bytes(), i: 0 };
    let mut list: Vec<Part> = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    let mut cur: Option<Part> = None;
    loop {
        let p = match r.peek() {
            Some(c) => c,
            None => break,
        };
        if p == b'(' {
            r.i += 1;
            let head = r.atom().unwrap_or_default();
            stack.push(head.clone());
            let depth = stack.len();
            if depth == 2 && head == "symbol" {
                cur = Some(Part { library: lib.to_string(), symbol: r.atom().unwrap_or_default(), ..Default::default() });
            } else if depth == 3 && head == "property" {
                if let Some(c) = cur.as_mut() {
                    if let Some(k) = r.atom() {
                        let v = r.atom().unwrap_or_default();
                        c.props.insert(k, v);
                    }
                }
            } else if depth == 3 && head == "power" {
                if let Some(c) = cur.as_mut() {
                    c.power = true;
                }
            }
        } else if p == b')' {
            r.i += 1;
            if stack.len() == 2 && stack[1] == "symbol" {
                if let Some(c) = cur.take() {
                    list.push(c);
                }
            }
            stack.pop();
        } else {
            r.atom();
        }
    }
    list
}
