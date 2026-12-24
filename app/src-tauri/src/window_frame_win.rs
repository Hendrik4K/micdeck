//! The window on Windows has no system title bar: the page draws its own
//! (TitleBar.svelte) with larger corners than Windows offers. Shadow, resize
//! borders and snapping still come from Windows.

use std::ffi::c_void;

use tauri::WebviewWindow;

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(hwnd: *mut c_void, attribute: u32, value: *const c_void, size: u32) -> i32;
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
    fn SetWindowPos(hwnd: *mut c_void, after: *mut c_void, x: i32, y: i32, width: i32, height: i32, flags: u32) -> i32;
}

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
