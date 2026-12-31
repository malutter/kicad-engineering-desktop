// Arbeitsspeicher und Grafikkarten dieses PCs, für die Warnung bei lokalen KI-Modellen (ui/ai.js: AiPart.fit)
use serde::Serialize;
use std::ffi::c_void;
use windows::Win32::Foundation::LUID;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

const GB: f64 = 1024.0 * 1024.0 * 1024.0;
const VENDORS: [u32; 3] = [0x10de, 0x1002, 0x8086]; // NVIDIA, AMD, Intel; Grafik virtueller Maschinen kann nicht rechnen
// Angaben von Windows zum Adapter (D3DKMT_ADAPTERTYPE)
const RENDER: u32 = 1;
const INDIRECT: u32 = 1 << 6; // virtueller Bildschirm, zum Beispiel bei Remotedesktop
const COMPUTE: u32 = 1 << 11; // Rechenkarte ohne Bildausgabe
const MIN_VRAM: f64 = 1.9; // darunter: Grafik im Prozessor mit einem kleinen Anteil vom Arbeitsspeicher

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Gpu {
    name: String,
    vram: f64, // eigener Speicher in GB
    vendor: u32,
}

#[derive(Serialize, Debug)]
pub struct Hardware {
    ram: f64, // GB, 0 = nicht lesbar
    // Karten eines Herstellers, die Ollama zusammen nutzen kann; leer = keine geeignete
    gpus: Vec<Gpu>,
}

// geeignete Karten des Herstellers mit dem meisten Speicher
fn usable(all: Vec<Gpu>) -> Vec<Gpu> {
    let sum = |v: u32| all.iter().filter(|g| g.vendor == v && g.vram >= MIN_VRAM).map(|g| g.vram).sum::<f64>();
    let Some(best) = VENDORS.into_iter().filter(|v| sum(*v) > 0.0).max_by(|a, b| sum(*a).total_cmp(&sum(*b))) else { return Vec::new() };
    all.into_iter().filter(|g| g.vendor == best && g.vram >= MIN_VRAM).collect()
}

// Ein virtueller Bildschirm meldet sich mit Namen und Speicher der echten Karte, aber mit eigener Nummer. Lässt sich der Typ
// nicht abfragen, zählt der Adapter mit, damit keine echte Karte verschwindet.
fn real(kind: Option<u32>) -> bool {
    kind.is_none_or(|k| k & INDIRECT == 0 && k & (RENDER | COMPUTE) != 0)
}

#[repr(C)]
struct OpenAdapter {
    luid: LUID,
    adapter: u32,
}

#[repr(C)]
struct QueryAdapter {
    adapter: u32,
    what: i32,
    data: *mut c_void,
    size: u32,
}

#[link(name = "gdi32")]
extern "system" {
    fn D3DKMTOpenAdapterFromLuid(a: *mut OpenAdapter) -> i32;
    fn D3DKMTQueryAdapterInfo(q: *const QueryAdapter) -> i32;
    fn D3DKMTCloseAdapter(adapter: *const u32) -> i32;
}

fn kind(luid: LUID) -> Option<u32> {
    let mut a = OpenAdapter { luid, adapter: 0 };
    let mut v = 0u32;
    unsafe {
        if D3DKMTOpenAdapterFromLuid(&mut a) < 0 {
            return None;
        }
        // 15: KMTQAITYPE_ADAPTERTYPE
        let r = D3DKMTQueryAdapterInfo(&QueryAdapter { adapter: a.adapter, what: 15, data: (&mut v as *mut u32).cast(), size: 4 });
        D3DKMTCloseAdapter(&a.adapter);
        (r >= 0).then_some(v)
    }
}

fn adapters() -> windows::core::Result<Vec<Gpu>> {
    let mut out: Vec<(i64, Gpu)> = Vec::new();
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut i = 0;
        while let Ok(a) = f.EnumAdapters1(i) {
            i += 1;
            let Ok(d) = a.GetDesc1() else { continue };
            let id = (d.AdapterLuid.HighPart as i64) << 32 | d.AdapterLuid.LowPart as i64;
            if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 || out.iter().any(|x| x.0 == id) || !real(kind(d.AdapterLuid)) {
                continue;
            }
            let n = d.Description.iter().position(|c| *c == 0).unwrap_or(d.Description.len());
            out.push((id, Gpu { name: String::from_utf16_lossy(&d.Description[..n]).trim().to_string(), vram: d.DedicatedVideoMemory as f64 / GB, vendor: d.VendorId }));
        }
    }
    Ok(out.into_iter().map(|x| x.1).collect())
}

pub fn read() -> Hardware {
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let ram = unsafe { GlobalMemoryStatusEx(&mut m) }.map(|_| m.ullTotalPhys as f64 / GB).unwrap_or(0.0);
    Hardware { ram, gpus: usable(adapters().unwrap_or_default()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_cards_that_can_run_a_model_count() {
        let g = |vendor, vram| Gpu { name: String::new(), vram, vendor };
        assert_eq!(usable(vec![g(0x15ad, 8.0), g(0x8086, 0.1)]), vec![]);
        assert_eq!(usable(vec![g(0x8086, 0.1), g(0x10de, 7.8), g(0x1002, 2.0), g(0x10de, 11.7)]), vec![g(0x10de, 7.8), g(0x10de, 11.7)]);
    }

    // Remotedesktop: Dieselbe Karte steht ein zweites Mal als virtueller Bildschirm in der Liste
    #[test]
    fn virtual_displays_do_not_count() {
        assert!(real(Some(RENDER | 2))); // Karte mit Bildausgabe
        assert!(real(Some(COMPUTE)));
        assert!(!real(Some(RENDER | INDIRECT)));
        assert!(!real(Some(INDIRECT)));
        assert!(!real(Some(2))); // zeigt nur an
        assert!(real(None));
    }

    #[test]
    fn this_pc_has_memory() {
        let h = read();
        println!("{h:?}");
        assert!(h.ram > 0.5);
    }
}
