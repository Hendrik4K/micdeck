//! The window on Windows has no system title bar: the page draws its own
//! (TitleBar.svelte) with larger corners than Windows offers. Shadow, resize
//! borders and snapping still come from Windows.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use tauri::WebviewWindow;

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(hwnd: *mut c_void, attribute: u32, value: *const c_void, size: u32) -> i32;
    fn DwmFlush() -> i32;
    fn DwmExtendFrameIntoClientArea(hwnd: *mut c_void, margins: *const [i32; 4]) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
}

type SubclassProc = unsafe extern "system" fn(*mut c_void, u32, usize, isize, usize, usize) -> isize;

#[link(name = "comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(hwnd: *mut c_void, proc: SubclassProc, id: usize, data: usize) -> i32;
    fn DefSubclassProc(hwnd: *mut c_void, message: u32, wparam: usize, lparam: isize) -> isize;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn IsZoomed(hwnd: *mut c_void) -> i32;
    fn IsIconic(hwnd: *mut c_void) -> i32;
    fn GetWindowRect(hwnd: *mut c_void, rect: *mut [i32; 4]) -> i32;
    fn GetClientRect(hwnd: *mut c_void, rect: *mut [i32; 4]) -> i32;
    fn SendMessageW(hwnd: *mut c_void, message: u32, wparam: usize, lparam: isize) -> isize;
    fn SetWindowPos(hwnd: *mut c_void, after: *mut c_void, x: i32, y: i32, width: i32, height: i32, flags: u32) -> i32;
}

const WM_SIZE: u32 = 0x0005;

/// While this is set the web view keeps its size and the window alone moves.
/// Resizing both with every picture has the page laid out anew each time, and
/// it falls behind: the window's lower edge then shows nothing or cuts the
/// page off (measured: up to 100 px).
static GLIDING: AtomicBool = AtomicBool::new(false);
/// Counts glides; one that is no longer the latest ends.
static GLIDE: AtomicU64 = AtomicU64::new(0);

/// The windowing library keeps one pixel row above the page for Windows'
/// outline. That outline is off, so the row would stay as a black line: the
/// page gets it.
unsafe extern "system" fn frame_proc(
    hwnd: *mut c_void,
    message: u32,
    wparam: usize,
    lparam: isize,
    _id: usize,
    _data: usize,
) -> isize {
    const WM_NCCALCSIZE: u32 = 0x0083;
    // SAFETY: called by Windows on the window's own thread. For
    // WM_NCCALCSIZE `lparam` points to a RECT or to NCCALCSIZE_PARAMS, which
    // starts with one: left, top, right, bottom as i32.
    unsafe {
        if message == WM_SIZE && GLIDING.load(Ordering::SeqCst) {
            return 0;
        }
        if message != WM_NCCALCSIZE || lparam == 0 || IsZoomed(hwnd) != 0 {
            return DefSubclassProc(hwnd, message, wparam, lparam);
        }
        let top = (lparam as *mut i32).add(1);
        let outer = *top;
        let result = DefSubclassProc(hwnd, message, wparam, lparam);
        *top = outer;
        result
    }
}

fn hwnd(window: &WebviewWindow) -> Option<*mut c_void> {
    window.hwnd().ok().map(|h| h.0)
}

/// Windows' own thin outline would follow its smaller corners: off. The page
/// draws the outline along the larger ones. Windows 10 knows neither
/// attribute and ignores them.
pub fn prepare(window: &WebviewWindow) {
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWCP_ROUND: u32 = 2;
    const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;
    let Some(hwnd) = hwnd(window) else { return };
    for (attribute, value) in [(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND), (DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE)] {
        // SAFETY: `value` is a live u32 and the size says so; Windows only reads it.
        unsafe {
            DwmSetWindowAttribute(hwnd, attribute, std::ptr::from_ref(&value).cast(), size_of::<u32>() as u32);
        }
    }
    // SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED:
    // only asks for the page's area once more.
    const FRAME_CHANGED: u32 = 0x0001 | 0x0002 | 0x0004 | 0x0010 | 0x0020;
    // Left, right, top, bottom. Where the page is see-through (its corners),
    // Windows paints the first row black unless it belongs to the frame.
    let margins = [0, 0, 1, 0];
    // SAFETY: `margins` has the layout of MARGINS and outlives the call.
    unsafe {
        DwmExtendFrameIntoClientArea(hwnd, &margins);
    }
    // SAFETY: own window, on its thread (setup runs there); `frame_proc`
    // lives as long as the program.
    unsafe {
        SetWindowSubclass(hwnd, frame_proc, 1, 0);
        SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, 0, 0, FRAME_CHANGED);
    }
}

fn client_size(hwnd: *mut c_void) -> (i32, i32) {
    let mut rect = [0; 4];
    // SAFETY: `rect` has the layout of RECT; a stale handle leaves it empty.
    unsafe { GetClientRect(hwnd, &mut rect) };
    (rect[2], rect[3])
}

/// Gives the page `height` physical px of room before the window glides
/// there. Main thread only. The window itself stays as it is.
pub fn hold_page(window: &WebviewWindow, height: i32) {
    let Some(hwnd) = hwnd(window) else { return };
    GLIDE.fetch_add(1, Ordering::SeqCst);
    let (width, now) = client_size(hwnd);
    let going = GLIDING.swap(true, Ordering::SeqCst);
    let height = height.max(now);
    let _ = window.with_webview(move |view| {
        use windows::Win32::Foundation::{HWND, RECT};
        let controller = view.controller();
        // Never smaller in the middle of a glide: the page would jump.
        // SAFETY: plain COM and window calls on the thread that owns both.
        unsafe {
            let mut bounds = RECT::default();
            let _ = controller.Bounds(&mut bounds);
            let height = if going { height.max(bounds.bottom) } else { height };
            let mut host = HWND::default();
            if controller.ParentWindow(&mut host).is_ok() {
                // SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
                SetWindowPos(host.0, std::ptr::null_mut(), 0, 0, width, height, 0x0002 | 0x0004 | 0x0010);
            }
            let _ = controller.SetBounds(RECT { left: 0, top: 0, right: width, bottom: height });
        }
    });
}

/// Changes only the window's height (page area, physical px).
fn set_page_height(hwnd: *mut c_void, height: i32) {
    let mut outer = [0; 4];
    let (_, now) = client_size(hwnd);
    if now == height {
        return;
    }
    // SAFETY: `outer` has the layout of RECT; own window.
    // SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
    unsafe {
        if GetWindowRect(hwnd, &mut outer) != 0 {
            let height = outer[3] - outer[1] + height - now;
            SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, outer[2] - outer[0], height, 0x0002 | 0x0004 | 0x0010);
        }
    }
}

/// The page keeps its room (see `hold_page`) and the window follows at once.
pub fn follow(window: &WebviewWindow, height: i32) {
    if let Some(hwnd) = hwnd(window).filter(|_| GLIDING.load(Ordering::SeqCst)) {
        GLIDE.fetch_add(1, Ordering::SeqCst);
        set_page_height(hwnd, height);
    }
}

/// Moves the window's lower edge to another page height, once per picture of
/// the screen. Ends with `release_page`.
pub fn glide(window: &WebviewWindow, to: f64, duration: std::time::Duration) {
    let Some(hwnd) = hwnd(window).map(|h| h as usize) else { return };
    let mine = GLIDE.fetch_add(1, Ordering::SeqCst) + 1;
    let from = f64::from(client_size(hwnd as *mut c_void).1);
    let began = std::time::Instant::now();
    std::thread::spawn(move || {
        let hwnd = hwnd as *mut c_void;
        loop {
            // SAFETY: waits for the next picture; the others only read.
            let interrupted = unsafe {
                if DwmFlush() != 0 {
                    std::thread::sleep(std::time::Duration::from_millis(8));
                }
                IsZoomed(hwnd) != 0 || IsIconic(hwnd) != 0
            };
            if GLIDE.load(Ordering::SeqCst) != mine {
                return;
            }
            if interrupted {
                return release_hwnd(hwnd);
            }
            let x = (began.elapsed().as_secs_f64() / duration.as_secs_f64()).min(1.0);
            set_page_height(hwnd, (from + (to - from) * ease(x)).round() as i32);
            if x >= 1.0 {
                return;
            }
        }
    });
}

/// The web view takes the window's size again.
pub fn release_page(window: &WebviewWindow) {
    if let Some(hwnd) = hwnd(window) {
        release_hwnd(hwnd);
    }
}

fn release_hwnd(hwnd: *mut c_void) {
    GLIDE.fetch_add(1, Ordering::SeqCst);
    if GLIDING.swap(false, Ordering::SeqCst) {
        let (width, height) = client_size(hwnd);
        // SAFETY: own window; tells it the size it already has.
        unsafe {
            if IsIconic(hwnd) == 0 {
                let kind = if IsZoomed(hwnd) != 0 { 2 } else { 0 };
                SendMessageW(hwnd, WM_SIZE, kind, ((height as isize) << 16) | (width as isize & 0xFFFF));
            }
        }
    }
}

/// `cubic-bezier(0.4, 0, 0.1, 1)`, the page's own curve (`EASING` in
/// App.svelte): how far along at the time `x`, both 0 to 1.
fn ease(x: f64) -> f64 {
    let bezier = |a: f64, b: f64, s: f64| {
        let r = 1.0 - s;
        3.0 * a * r * r * s + 3.0 * b * r * s * s + s * s * s
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..24 {
        let s = (low + high) / 2.0;
        if bezier(0.4, 0.1, s) < x { low = s } else { high = s }
    }
    bezier(0.0, 1.0, (low + high) / 2.0)
}

/// Snapped to a screen edge. `IsWindowArranged` has no import library entry (Microsoft asks to look it
/// up at run time); without it a snapped window simply keeps its corners.
pub fn is_snapped(window: &WebviewWindow) -> bool {
    let Some(hwnd) = hwnd(window) else { return false };
    let user32: Vec<u16> = "user32.dll\0".encode_utf16().collect();
    // SAFETY: both names are NUL-terminated and outlive the calls; the
    // signature is the documented `BOOL IsWindowArranged(HWND)`.
    unsafe {
        let module = GetModuleHandleW(user32.as_ptr());
        if module.is_null() {
            return false;
        }
        let address = GetProcAddress(module, c"IsWindowArranged".as_ptr().cast());
        if address.is_null() {
            return false;
        }
        let arranged: unsafe extern "system" fn(*mut c_void) -> i32 = std::mem::transmute(address);
        arranged(hwnd) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::ease;

    #[test]
    fn the_glide_starts_and_ends_gently_and_never_turns_back() {
        assert!(ease(0.0) < 0.001 && ease(1.0) > 0.999);
        assert!(ease(0.05) < 0.02 && ease(0.9) > 0.98);
        let steps: Vec<f64> = (0..=100).map(|i| ease(f64::from(i) / 100.0)).collect();
        assert!(steps.windows(2).all(|w| w[1] >= w[0]));
    }
}
