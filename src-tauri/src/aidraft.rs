// Bauteil mit KI anlegen, Teil 11: Entwürfe aufheben und später weiterbearbeiten. Sie liegen nur in den Daten des Programms
// (%APPDATA%\KiCadEngineeringDesktop\drafts\<Nummer>\), nicht in der Library, und sind deshalb in KiCad nicht zu sehen.
//   draft.json: Angaben und alle Stände, files\: Zwischenordner mit Symbol, Footprint, 3D-Modell und Datenblatt
use crate::ai::{self, err, AiError, Open, Outcome};
#[cfg(not(test))]
use crate::env;
use crate::{aichange, aifind, aiown, aipart};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const FILE: &str = "draft.json";

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Stand {
    draft: aipart::Draft,
    from: Option<usize>,
    // Angaben, die die Oberfläche nicht bekommt
    block: String,
    files: Vec<(PathBuf, PathBuf)>,
    stage: PathBuf,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Stored {
    at: String, // TT.MM.JJJJ HH:MM
    work: PathBuf, // Zwischenordner und Library beim Speichern; beim Öffnen werden die Pfade umgestellt
    lib: PathBuf,
    stands: Vec<Stand>,
    current: usize,
    facts: aipart::Facts,
    slot: u8,
    target: (String, String),
    new_library: Option<String>,
    sheet: Option<PathBuf>,
    sheet_url: String,
    own: Vec<aiown::OwnFile>,
    stage: PathBuf,
    sheet_pages: usize,
    model: String,
    chosen: Option<String>,
    english: bool,
    usd: f64,
    seconds: u64,
}

// Zeile der Übersicht
#[derive(Serialize)]
pub struct Info {
    pub id: String,
    pub at: String,
    pub symbol: String,
    pub library: String,
    pub slot: u8,
    pub mpn: String,
    pub maker: String,
    pub lcsc: String,
    pub usd: f64,
    pub versions: usize,
}

fn root() -> PathBuf {
    #[cfg(test)]
    return std::env::temp_dir().join(format!("ked_drafts_{}", std::process::id()));
    #[cfg(not(test))]
    env::app_data_dir().join("drafts")
}

fn dir(id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Ungültiger Entwurf.".into());
    }
    Ok(root().join(id))
}

fn read(d: &Path) -> Result<Stored, String> {
    let f = d.join(FILE);
    let t = fs::read_to_string(&f).map_err(|e| format!("{}: {}", f.display(), e))?;
    let s: Stored = serde_json::from_str(&t).map_err(|e| format!("{}: {}", f.display(), e))?;
    if s.current >= s.stands.len() {
        return Err(format!("{}: Der Entwurf ist unvollständig.", f.display()));
    }
    Ok(s)
}

// neueste zuerst; unlesbare Ordner bleiben liegen und werden übergangen
pub fn list() -> Vec<Info> {
    let mut v: Vec<Info> = fs::read_dir(root())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().to_string();
            let s = read(&dir(&id).ok()?).ok()?;
            let d = &s.stands[s.current].draft;
            Some(Info { symbol: d.symbol.clone(), library: d.library.clone(), slot: d.slot, mpn: s.facts.model.clone(), maker: s.facts.maker.clone(), lcsc: s.facts.lcsc.clone(), usd: s.usd, versions: s.stands.len(), at: s.at.clone(), id })
        })
        .collect();
    v.sort_by(|a, b| b.id.cmp(&a.id));
    v
}

// geöffneten Entwurf aufheben; wurde er schon einmal aufgehoben, ersetzt der neue Stand den alten
pub(crate) fn store(o: &Open, work: &Path, at: &str) -> Result<String, String> {
    let id = o.saved.clone().unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0).to_string());
    let to = dir(&id)?;
    let c = &o.ctx;
    let s = Stored {
        at: at.into(),
        work: work.into(),
        lib: c.order.lib.clone(),
        stands: o.drafts.iter().map(|(d, from)| Stand { draft: d.clone(), from: *from, block: d.block.clone(), files: d.files.clone(), stage: d.stage.clone() }).collect(),
        current: o.current,
        facts: c.order.facts.clone(),
        slot: c.order.slot,
        target: c.order.target.clone(),
        new_library: c.order.new_library.clone(),
        sheet: c.order.sheet.clone(),
        sheet_url: c.order.sheet_url.clone(),
        own: c.order.own.clone(),
        stage: c.order.stage.clone(),
        sheet_pages: c.sheet_pages,
        model: c.model.id.into(),
        chosen: c.chosen.map(|m| m.id.into()),
        english: c.english,
        usd: c.usd,
        seconds: c.seconds,
    };
    // erst vollständig schreiben, dann austauschen
    let tmp = root().join(format!("{}_neu", id));
    let _ = fs::remove_dir_all(&tmp);
    let r = aichange::copy_dir(work, &tmp.join("files")).and_then(|_| {
        let t = serde_json::to_string(&s).map_err(|e| e.to_string())?;
        fs::write(tmp.join(FILE), t).map_err(|e| e.to_string())?;
        if to.is_dir() {
            fs::remove_dir_all(&to).map_err(|e| e.to_string())?;
        }
        fs::rename(&tmp, &to).map_err(|e| e.to_string())
    });
    if r.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    r.map(|_| id)
}

fn moved(p: &Path, pairs: &[(&Path, &Path)]) -> PathBuf {
    pairs.iter().find_map(|(from, to)| p.strip_prefix(from).ok().map(|r| to.join(r))).unwrap_or_else(|| p.to_path_buf())
}

// Entwurf wieder öffnen: Zwischenordner zurückkopieren und alle Pfade darauf umstellen
pub(crate) fn restore(id: &str, lib: &Path, work: &Path, job: u64) -> Result<Open, String> {
    let from = dir(id)?;
    let s = read(&from)?;
    aichange::copy_dir(&from.join("files"), work)?;
    let at = |p: &Path| moved(p, &[(&s.work, work), (&s.lib, lib)]);
    let model = |id: &str| ai::MODELS.iter().find(|m| m.id == id);
    let sheet = s.sheet.as_deref().map(at).filter(|p| p.is_file());
    let order = aipart::Order { lib: lib.into(), facts: s.facts.clone(), slot: s.slot, target: s.target.clone(), new_library: s.new_library.clone(), sheet_url: s.sheet_url.clone(), stage: at(&s.stage), own: aiown::restore(&s.own, at), sheet };
    let ctx = aichange::Context {
        texts: order.sheet.as_ref().map(|p| aifind::page_texts(p)).unwrap_or_default(),
        order,
        sheet_pages: s.sheet_pages,
        model: model(&s.model).unwrap_or(ai::NORMAL),
        chosen: s.chosen.as_deref().and_then(model),
        english: s.english,
        usd: s.usd,
        seconds: s.seconds,
    };
    let drafts = s
        .stands
        .iter()
        .map(|x| {
            let mut d = x.draft.clone();
            d.block = x.block.clone();
            d.files = x.files.iter().map(|(a, b)| (at(a), at(b))).collect();
            d.stage = at(&x.stage);
            (d, x.from)
        })
        .collect();
    Ok(Open { id: job, drafts, current: s.current, ctx, saved: Some(id.into()) })
}

pub fn delete(id: &str) -> Result<(), String> {
    let d = dir(id)?;
    if d.is_dir() {
        fs::remove_dir_all(&d).map_err(|e| format!("{}: {}", d.display(), e))?;
    }
    Ok(())
}

pub fn open(id: &str, lib: &str) -> Result<Outcome, AiError> {
    ai::open_saved(|work, job| restore(id, Path::new(lib), work, job)).map_err(|e| err("open", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aipart::{Draft, Order, Row};

    #[test]
    fn draft_survives_and_can_be_saved_later() {
        let base = std::env::temp_dir().join(format!("ked_entwurf_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (lib, work, again) = (base.join("lib"), base.join("work"), base.join("again"));
        let stage = work.join("7").join("stage");
        let (st, dest) = (aipart::fp_path(&stage, "Widerstand", "R_0603"), aipart::fp_path(&lib, "Widerstand", "R_0603"));
        aipart::write_new(&st, b"(footprint \"R_0603\")").unwrap();
        aipart::write_new(&work.join("7").join("datasheet.pdf"), b"%PDF").unwrap();
        fs::create_dir_all(lib.join("symbols")).unwrap();
        let row = |n: &str, v: &str| Row { name: n.into(), value: v.into() };
        let d = Draft {
            slot: 1,
            library: "Widerstand".into(),
            new_library: true,
            symbol: "R_100R_0603".into(),
            fields: vec![row("Value", "100R"), row("LCSC", "C1"), row("Lifecycle", "Mass Production"), row("Lifecycle Source", "LCSC (25.12.2026)")],
            block: "(symbol \"R_100R_0603\"\n\t\t(property \"Value\" \"100R\"\n\t\t\t(at 0 0 0)\n\t\t)\n\t\t(property \"LCSC\" \"C1\"\n\t\t\t(at 0 0 0)\n\t\t)\n\t\t(property \"Lifecycle\" \"Mass Production\"\n\t\t\t(at 0 0 0)\n\t\t)\n\t)".into(),
            files: vec![(st.clone(), dest.clone())],
            stage: stage.clone(),
            ..Default::default()
        };
        fs::write(base.join("Notiz.txt"), "Pin 1 ist GND").unwrap();
        let own = aiown::take(&[base.join("Notiz.txt").to_string_lossy().to_string()], &work.join("7").join("own")).unwrap();
        let order = Order { lib: lib.clone(), facts: Default::default(), slot: 1, target: Default::default(), new_library: Some("Widerstand".into()), sheet: Some(work.join("7").join("datasheet.pdf")), sheet_url: "https://x".into(), stage, own };
        let ctx = aichange::Context { order, sheet_pages: 1, texts: Vec::new(), model: ai::NORMAL, chosen: None, english: false, usd: 0.25, seconds: 9 };
        let mut second = d.clone();
        second.changes.push(row("höher", "2,54 mm höher"));
        let o = Open { id: 7, drafts: vec![(d, None), (second, Some(0))], current: 1, ctx, saved: None };
        let id = store(&o, &work, "25.12.2026 23:50").unwrap();
        // in der Library ist nichts zu sehen
        assert!(aipart::libraries(&lib).is_empty() && !dest.exists());
        fs::remove_dir_all(&work).unwrap();

        let l = list();
        let i = l.iter().find(|x| x.id == id).unwrap();
        assert_eq!((i.symbol.as_str(), i.versions, i.usd), ("R_100R_0603", 2, 0.25));
        let r = restore(&id, &lib, &again, 8).unwrap();
        assert_eq!((r.id, r.current, r.drafts.len(), r.saved.as_deref()), (8, 1, 2, Some(id.as_str())));
        assert!(r.ctx.order.sheet.as_ref().unwrap().starts_with(&again));
        assert!(r.ctx.order.own[0].path.starts_with(&again) && r.ctx.order.own[0].texts[0].contains("GND"));
        assert_eq!(r.drafts[1].0.changes.len(), 1);
        // erneut aufheben ersetzt denselben Entwurf
        assert_eq!(store(&r, &again, "26.12.2026 08:00").unwrap(), id);
        assert_eq!(list().iter().filter(|x| x.symbol == "R_100R_0603").count(), 1);

        // Library ist inzwischen angelegt und leer, der Footprint liegt schon da
        crate::libedit::create_library(&lib, "Widerstand").unwrap();
        aipart::write_new(&dest, b"(footprint \"R_0603\")").unwrap();
        let s = aipart::commit(&lib, &r.drafts[1].0, &base.join("backup")).unwrap();
        assert!(s.files.is_empty(), "{:?}", s.files);
        let p = aipart::part_props(&lib, "Widerstand", "R_100R_0603").unwrap();
        assert_eq!(p["Lifecycle Source"], "LCSC (25.12.2026)");
        assert!(!fs::read_to_string(aipart::sym_path(&lib, "Widerstand")).unwrap().contains("Lifecycle Source"));
        delete(&id).unwrap();
        assert!(!list().iter().any(|x| x.id == id));
        assert!(delete("..").is_err());
        let _ = fs::remove_dir_all(base);
    }
}
