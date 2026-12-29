// Preisbericht, der schon im Browser offen ist, nach vorne holen, statt ihn in einem weiteren Tab zu öffnen
//
// Erkannt wird er am Titel der Seite (Check_Prices.ps1: „Preisbericht <Zeitpunkt>“). Zeigt ein Fenster gerade den Bericht, steht der
// Titel im Fenstertitel. Liegt er in einem anderen Tab, wird dieser über die Bedienungshilfen von Windows (UI Automation) gesucht
// und angewählt.
use std::collections::VecDeque;
use std::ffi::c_void;
use std::fs;
use std::io::Read;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationLegacyIAccessiblePattern, IUIAutomationSelectionItemPattern, UIA_DocumentControlTypeId, UIA_LegacyIAccessiblePatternId,
    UIA_SelectionItemPatternId, UIA_TabItemControlTypeId,
};

use crate::kicadedit;

// Browser, deren Tabs durchsucht werden
const BROWSERS: [&str; 12] = ["msedge", "chrome", "firefox", "brave", "opera", "vivaldi", "chromium", "arc", "librewolf", "waterfox", "zen", "thorium"];
const LIMIT: Duration = Duration::from_millis(2500); // für die Suche in allen Fenstern
const ELEMENTS: usize = 2000; // je Fenster

// Titel der HTML-Datei, er steht ganz am Anfang
fn html_title(path: &str) -> Option<String> {
    let mut b = Vec::new();
    fs::File::open(path).ok()?.take(4096).read_to_end(&mut b).ok()?;
    let t = String::from_utf8_lossy(&b);
    let t = &t[t.find("<title>")? + 7..];
    let t = t[..t.find("</title>")?].trim();
    (!t.is_empty()).then(|| t.to_string())
}

// Tab mit dem Titel suchen. any: es gab überhaupt lesbare Tabs. Der Seiteninhalt (Document) wird übersprungen.
fn find_tab(ui: &IUIAutomation, h: usize, title: &str, end: Instant, any: &mut bool) -> Option<IUIAutomationElement> {
    unsafe {
        let walker = ui.ControlViewWalker().ok()?;
        let mut open = VecDeque::from([ui.ElementFromHandle(HWND(h as *mut c_void)).ok()?]);
        let mut n = 0;
        while let Some(e) = open.pop_front() {
            let mut child = walker.GetFirstChildElement(&e).ok();
            while let Some(c) = child {
                n += 1;
                if n > ELEMENTS || Instant::now() > end {
                    return None;
                }
                let kind = c.CurrentControlType().unwrap_or_default();
                if kind == UIA_TabItemControlTypeId {
                    *any = true;
                    if c.CurrentName().map(|s| s.to_string().contains(title)).unwrap_or(false) {
                        return Some(c);
                    }
                }
                child = walker.GetNextSiblingElement(&c).ok();
                if kind != UIA_DocumentControlTypeId && kind != UIA_TabItemControlTypeId {
                    open.push_back(c);
                }
            }
        }
    }
    None
}

fn choose(tab: &IUIAutomationElement) {
    unsafe {
        let done = tab.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).and_then(|p| p.Select()).is_ok();
        if !done {
            let _ = tab.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId).and_then(|p| p.DoDefaultAction());
        }
    }
}

// true: Der Browser mit dem Bericht ist vorne. false: Der Bericht ist nicht mehr offen.
pub fn show(path: &str) -> bool {
    let Some(title) = html_title(path) else { return false };
    let windows = kicadedit::other_windows();
    if let Some(w) = windows.iter().find(|w| w.1.contains(&title)) {
        kicadedit::raise(w.0);
        return true;
    }
    let browsers: Vec<usize> = windows.iter().filter(|w| BROWSERS.contains(&w.2.trim_end_matches(".exe"))).map(|w| w.0).collect();
    if browsers.is_empty() {
        return false;
    }
    let mut any = false;
    let mut found = None;
    unsafe {
        let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        if let Ok(ui) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) {
            let end = Instant::now() + LIMIT;
            found = browsers.iter().find_map(|&h| find_tab(&ui, h, &title, end, &mut any).map(|t| (h, t)));
            if let Some((_, t)) = &found {
                choose(t);
            }
        }
        let h = found.map(|(h, _)| h);
        if com {
            CoUninitialize();
        }
        // Tabs nicht lesbar: Der Bericht wurde gerade geöffnet, also den obersten Browser nach vorne holen
        match h.or_else(|| (!any).then(|| browsers[0])) {
            Some(h) => {
                kicadedit::raise(h);
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_of_a_report() {
        let f = std::env::temp_dir().join(format!("ked-report-{}.html", std::process::id()));
        fs::write(&f, "\u{feff}<!DOCTYPE html><html lang=\"de\"><head><meta charset=\"utf-8\"><title>Preisbericht 2026-12-29_1139 (Teil 2)</title>\n<style>").unwrap();
        assert_eq!(html_title(&f.to_string_lossy()).as_deref(), Some("Preisbericht 2026-12-29_1139 (Teil 2)"));
        fs::write(&f, "<html>").unwrap();
        assert_eq!(html_title(&f.to_string_lossy()), None);
        fs::remove_file(&f).unwrap();
        assert!(!show(&f.to_string_lossy()));
    }

    // Mit einem echten Browser (KED_REPORT: Datei, die schon in einem Tab offen ist; KED_EXPECT: 1 = offen, 0 = nicht offen):
    // cargo test -- --ignored --nocapture open_report_comes_to_front
    #[test]
    #[ignore]
    fn open_report_comes_to_front() {
        let f = std::env::var("KED_REPORT").unwrap();
        let t = Instant::now();
        let r = show(&f);
        println!("gefunden: {r}, {} ms", t.elapsed().as_millis());
        assert_eq!(r, std::env::var("KED_EXPECT").as_deref() != Ok("0"));
        if r {
            std::thread::sleep(Duration::from_millis(500));
            let title = html_title(&f).unwrap();
            assert!(kicadedit::other_windows().iter().any(|w| w.1.contains(&title)), "der Tab ist nicht angewählt");
        }
    }
}
