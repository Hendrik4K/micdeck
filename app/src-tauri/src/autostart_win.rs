//! "Start with Windows": the user's own Run key, which Windows works through
//! after signing in. The entry only exists while the switch is on. Task
//! Manager and the Windows settings keep their own mark next to it when
//! somebody switches it off there.

use std::ffi::c_void;
use std::io;
use std::path::{Path, PathBuf};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// The uninstaller removes both values under this name.
const NAME: &str = "MicDeck";

const HKEY_CURRENT_USER: *mut c_void = 0x8000_0001_u32 as i32 as isize as *mut c_void;
const REG_SZ: u32 = 1;
const RRF_RT_REG_SZ: u32 = 0x2;
const RRF_RT_REG_BINARY: u32 = 0x8;
const ERROR_FILE_NOT_FOUND: i32 = 2;

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegGetValueW(key: *mut c_void, sub: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, size: *mut u32) -> i32;
    fn RegSetKeyValueW(key: *mut c_void, sub: *const u16, name: *const u16, kind: u32, data: *const c_void, size: u32) -> i32;
    fn RegDeleteKeyValueW(key: *mut c_void, sub: *const u16, name: *const u16) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// The raw bytes of a value, `None` if there is none.
fn read(sub: &str, kind: u32) -> Option<Vec<u8>> {
    let mut data = vec![0u8; 4096];
    let mut size = data.len() as u32;
    // SAFETY: both names end with a zero; `size` is the length of `data`.
    let code = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, wide(sub).as_ptr(), wide(NAME).as_ptr(), kind, std::ptr::null_mut(), data.as_mut_ptr().cast(), &mut size)
    };
    data.truncate(size as usize);
    (code == 0).then_some(data)
}

fn read_text(sub: &str) -> Option<String> {
    let bytes = read(sub, RRF_RT_REG_SZ)?;
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16(&units).ok()
}

fn write_text(sub: &str, text: &str) -> io::Result<()> {
    let data = wide(text);
    // SAFETY: names and text end with a zero; the size is that of `data` in bytes.
    let code = unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, wide(sub).as_ptr(), wide(NAME).as_ptr(), REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32)
    };
    if code == 0 { Ok(()) } else { Err(io::Error::from_raw_os_error(code)) }
}

fn delete(sub: &str) -> io::Result<()> {
    // SAFETY: both names end with a zero.
    match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(sub).as_ptr(), wide(NAME).as_ptr()) } {
        0 | ERROR_FILE_NOT_FOUND => Ok(()),
        code => Err(io::Error::from_raw_os_error(code)),
    }
}

/// Starts in the background, with just the icon.
fn command(exe: &Path) -> String {
    format!("\"{}\" --hidden", exe.display())
}

/// The program such a command starts.
fn target(command: &str) -> Option<PathBuf> {
    Some(command.strip_prefix('"')?.split('"').next()?.into())
}

/// Task Manager's mark: an odd first byte means switched off there.
fn switched_off(mark: Option<&[u8]>) -> bool {
    mark.and_then(|m| m.first()).is_some_and(|b| b & 1 == 1)
}

pub fn enabled() -> bool {
    read_text(RUN).is_some() && !switched_off(read(APPROVED, RRF_RT_REG_BINARY).as_deref())
}

pub fn set(on: bool) -> io::Result<()> {
    if on {
        write_text(RUN, &command(&std::env::current_exe()?))?;
    } else {
        delete(RUN)?;
    }
    // An old mark would keep the new entry switched off.
    delete(APPROVED)
}

/// Points an existing entry at the program running now if the one it names
/// is gone (installed into another folder).
pub fn refresh() {
    let (Some(entry), Ok(exe)) = (read_text(RUN), std::env::current_exe()) else { return };
    if !target(&entry).is_some_and(|t| t.exists())
        && let Err(e) = write_text(RUN, &command(&exe))
    {
        log::warn!("cannot update autostart: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_names_the_program_and_starts_it_hidden() {
        let exe = Path::new(r"C:\Users\A B\AppData\Local\MicDeck\micdeck.exe");
        assert_eq!(command(exe), r#""C:\Users\A B\AppData\Local\MicDeck\micdeck.exe" --hidden"#);
        assert_eq!(target(&command(exe)).as_deref(), Some(exe));
        assert_eq!(target("micdeck.exe"), None);
    }

    #[test]
    fn task_managers_mark_counts() {
        assert!(!switched_off(None));
        assert!(!switched_off(Some(&[2, 0, 0, 0])));
        assert!(switched_off(Some(&[3, 0, 0, 0])));
    }

    /// The whole switch, with this process's HKEY_CURRENT_USER turned into a
    /// key of the test's own: the real Run key stays untouched.
    #[test]
    fn the_switch_writes_reads_and_removes_its_entry() {
        #[link(name = "advapi32")]
        unsafe extern "system" {
            fn RegCreateKeyW(key: *mut c_void, sub: *const u16, out: *mut *mut c_void) -> i32;
            fn RegOverridePredefKey(key: *mut c_void, new: *mut c_void) -> i32;
            fn RegDeleteTreeW(key: *mut c_void, sub: *const u16) -> i32;
            fn RegCloseKey(key: *mut c_void) -> i32;
        }
        let own = wide(&format!(r"Software\MicDeck-Test-{}", std::process::id()));
        let mut key = std::ptr::null_mut();
        // SAFETY: the name ends with a zero, `key` receives the open key.
        assert_eq!(unsafe { RegCreateKeyW(HKEY_CURRENT_USER, own.as_ptr(), &mut key) }, 0);
        // SAFETY: `key` is open. Without the redirection nothing below may run.
        assert_eq!(unsafe { RegOverridePredefKey(HKEY_CURRENT_USER, key) }, 0);
        let result = std::panic::catch_unwind(|| {
            assert!(!enabled(), "off until switched on");
            set(false).unwrap();
            set(true).unwrap();
            assert!(enabled());
            assert_eq!(read_text(RUN), Some(command(&std::env::current_exe().unwrap())));

            // Switched off in Task Manager, then on again here.
            let off = [3u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
            // SAFETY: names end with a zero, the size is that of `off`.
            let code = unsafe {
                RegSetKeyValueW(HKEY_CURRENT_USER, wide(APPROVED).as_ptr(), wide(NAME).as_ptr(), 3, off.as_ptr().cast(), off.len() as u32)
            };
            assert_eq!(code, 0);
            assert!(!enabled());
            set(true).unwrap();
            assert!(enabled());

            // The program it names is gone: `refresh` corrects it.
            write_text(RUN, r#""C:\gibt es nicht\micdeck.exe" --hidden"#).unwrap();
            refresh();
            assert_eq!(read_text(RUN), Some(command(&std::env::current_exe().unwrap())));

            set(false).unwrap();
            assert!(!enabled());
            refresh();
            assert_eq!(read_text(RUN), None, "refresh must not switch it on");
        });
        // SAFETY: ends the redirection, then removes this test's own key.
        unsafe {
            RegOverridePredefKey(HKEY_CURRENT_USER, std::ptr::null_mut());
            RegCloseKey(key);
            assert_eq!(RegDeleteTreeW(HKEY_CURRENT_USER, own.as_ptr()), 0);
        }
        if let Err(e) = result {
            std::panic::resume_unwind(e);
        }
    }
}
