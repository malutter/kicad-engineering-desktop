// Maustasten „Zurück“ / „Vor“ (XButton1 / XButton2) und die Tasten „Browser zurück / vor“
//
// WebView2 reicht die Seitentasten der Maus je nach Version und Maustreiber nicht zuverlässig an die Seite weiter:
// manche Treiber senden statt der Maustaste die Taste VK_BROWSER_BACK, andere Versionen verschlucken XButton ganz.
// Deshalb werden beide auf Windows-Ebene abgefangen (Low-Level-Hooks in einem eigenen Thread mit Nachrichten-
// schleife). Liegt der Mauszeiger über dem Programmfenster (bzw. ist es bei Tasten im Vordergrund), geht das
// Ereignis als „mouse-nav“ (back / forward) an die Oberfläche und wird nicht an die WebView weitergegeben.
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter};

#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
struct MsLlHook {
    pt: Point,
    mouse_data: u32,
    flags: u32,
    time: u32,
    extra: usize,
}
#[repr(C)]
struct KbdLlHook {
    vk: u32,
    scan: u32,
    flags: u32,
    time: u32,
    extra: usize,
}
#[repr(C)]
struct Msg {
    hwnd: *mut c_void,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: Point,
    private: u32,
}

type HookProc = extern "system" fn(i32, usize, isize) -> isize;

#[link(name = "user32")]
extern "system" {
    fn SetWindowsHookExW(id: i32, f: HookProc, hmod: *mut c_void, tid: u32) -> *mut c_void;
    fn CallNextHookEx(h: *mut c_void, code: i32, w: usize, l: isize) -> isize;
    fn GetMessageW(msg: *mut Msg, h: *mut c_void, min: u32, max: u32) -> i32;
    fn WindowFromPoint(pt: Point) -> *mut c_void;
    fn GetAncestor(h: *mut c_void, flags: u32) -> *mut c_void;
    fn GetForegroundWindow() -> *mut c_void;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
}

const WH_KEYBOARD_LL: i32 = 13;
const WH_MOUSE_LL: i32 = 14;
const WM_KEYDOWN: usize = 0x0100;
const WM_KEYUP: usize = 0x0101;
const WM_SYSKEYDOWN: usize = 0x0104;
const WM_SYSKEYUP: usize = 0x0105;
const WM_XBUTTONDOWN: usize = 0x020B;
const WM_XBUTTONUP: usize = 0x020C;
const WM_XBUTTONDBLCLK: usize = 0x020D;
const VK_BROWSER_BACK: u32 = 0xA6;
const VK_BROWSER_FORWARD: u32 = 0xA7;
const GA_ROOT: u32 = 2;

static MAIN: AtomicIsize = AtomicIsize::new(0);
static TX: OnceLock<Mutex<Sender<&'static str>>> = OnceLock::new();

fn send(dir: &'static str) {
    if let Some(tx) = TX.get() {
        if let Ok(tx) = tx.lock() {
            let _ = tx.send(dir);
        }
    }
}

fn root(h: *mut c_void) -> isize {
    if h.is_null() {
        return 0;
    }
    unsafe { GetAncestor(h, GA_ROOT) as isize }
}

extern "system" fn mouse_proc(code: i32, w: usize, l: isize) -> isize {
    if code >= 0 && matches!(w, WM_XBUTTONDOWN | WM_XBUTTONUP | WM_XBUTTONDBLCLK) && l != 0 {
        let main = MAIN.load(Ordering::Relaxed);
        let m = unsafe { &*(l as *const MsLlHook) };
        if main != 0 && root(unsafe { WindowFromPoint(m.pt) }) == main {
            let btn = (m.mouse_data >> 16) & 0xFFFF;
            if w == WM_XBUTTONUP {
                match btn {
                    1 => send("back"),
                    2 => send("forward"),
                    _ => {}
                }
            }
            if btn == 1 || btn == 2 {
                return 1; // nicht an die WebView weitergeben
            }
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, w, l) }
}

extern "system" fn key_proc(code: i32, w: usize, l: isize) -> isize {
    if code >= 0 && l != 0 && matches!(w, WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP) {
        let k = unsafe { &*(l as *const KbdLlHook) };
        if k.vk == VK_BROWSER_BACK || k.vk == VK_BROWSER_FORWARD {
            let main = MAIN.load(Ordering::Relaxed);
            if main != 0 && root(unsafe { GetForegroundWindow() }) == main {
                if matches!(w, WM_KEYDOWN | WM_SYSKEYDOWN) {
                    send(if k.vk == VK_BROWSER_BACK { "back" } else { "forward" });
                }
                return 1;
            }
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, w, l) }
}

// hwnd: Hauptfenster des Programms
pub fn start(app: AppHandle, hwnd: isize) {
    if hwnd == 0 || MAIN.swap(hwnd, Ordering::SeqCst) != 0 {
        return;
    }
    let (tx, rx) = channel::<&'static str>();
    let _ = TX.set(Mutex::new(tx));
    // Weitergabe an die Oberfläche außerhalb der Hooks (die Hooks müssen sofort zurückkehren)
    std::thread::spawn(move || {
        for dir in rx {
            let _ = app.emit("mouse-nav", dir);
        }
    });
    std::thread::spawn(|| unsafe {
        let hmod = GetModuleHandleW(std::ptr::null());
        let m = SetWindowsHookExW(WH_MOUSE_LL, mouse_proc, hmod, 0);
        let k = SetWindowsHookExW(WH_KEYBOARD_LL, key_proc, hmod, 0);
        if m.is_null() && k.is_null() {
            MAIN.store(0, Ordering::SeqCst);
            return;
        }
        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
    });
}

pub fn active() -> bool {
    MAIN.load(Ordering::SeqCst) != 0
}
