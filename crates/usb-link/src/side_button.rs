//! The linking button on the side of the transmitter, as Windows sees it: a
//! short press reaches the PC as "volume up" on the receiver's own HID
//! channel. Only read, nothing is ever sent.
//!
//! Reading that one channel (instead of listening for the volume key) makes
//! sure keyboards and headphones never count. Three quick presses start
//! pairing on the device itself and send nothing.

use std::time::{Duration, Instant};

use windows::core::{GUID, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_Device_Interface_ListW, CM_Get_Device_Interface_List_SizeW, CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CR_SUCCESS,
};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

const HID_INTERFACES: GUID = GUID::from_u128(0x4d1e55b2_f16f_11cf_88cb_001111000030);
/// The receiver's consumer control channel, e.g.
/// `\\?\HID#VID_2CA3&PID_4011&MI_00&Col01#8&…#{4d1e55b2-…}`.
const CHANNEL: &str = r"\HID#VID_2CA3&PID_4011&MI_00&COL01#";
/// Report 6, first bit: consumer usage 0xE9, "volume increment".
const REPORT_ID: u8 = 6;
const VOLUME_UP: u8 = 1;
/// How often to look for the receiver while it is not there.
const RETRY: Duration = Duration::from_secs(3);

fn is_button_channel(path: &str) -> bool {
    path.to_ascii_uppercase().contains(CHANNEL)
}

/// Turns reports into presses. The device sends "down" and "up" 1 ms apart.
#[derive(Default)]
struct Button {
    down: bool,
}

impl Button {
    /// True when this report is the start of a press.
    fn report(&mut self, report: &[u8]) -> bool {
        let [REPORT_ID, keys, ..] = *report else { return false };
        let was = std::mem::replace(&mut self.down, keys & VOLUME_UP != 0);
        self.down && !was
    }
}

/// What the button's channel tells.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    /// The receiver is there and its button is heard.
    Listening,
    Pressed(Instant),
    /// The receiver was unplugged.
    Gone,
}

/// Calls `on_event` from a thread of its own, above all for every press.
/// Waits for the receiver while it is unplugged. Sleeps between presses.
pub fn spawn(on_event: impl Fn(Event) + Send + 'static) {
    let run = move || loop {
        if let Some(channel) = channel_path().and_then(|p| Channel::open(&p)) {
            log::info!("side button: listening");
            on_event(Event::Listening);
            let mut button = Button::default();
            let mut buf = [0u8; 64];
            while let Some(report) = channel.read(&mut buf) {
                if button.report(report) {
                    on_event(Event::Pressed(Instant::now()));
                }
            }
            log::info!("side button: receiver gone");
            on_event(Event::Gone);
        }
        std::thread::sleep(RETRY);
    };
    if let Err(e) = std::thread::Builder::new().name("side-button".into()).spawn(run) {
        log::warn!("side button not available: {e}");
    }
}

/// Path of the receiver's button channel, if it is plugged in.
fn channel_path() -> Option<String> {
    let mut len = 0u32;
    // SAFETY: the buffer is as long as the call is told.
    unsafe {
        if CM_Get_Device_Interface_List_SizeW(&mut len, &HID_INTERFACES, None, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return None;
        }
        let mut buf = vec![0u16; len as usize + 1024];
        if CM_Get_Device_Interface_ListW(&HID_INTERFACES, None, &mut buf, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return None;
        }
        buf.split(|&c| c == 0).take_while(|s| !s.is_empty()).map(String::from_utf16_lossy).find(|p| is_button_channel(p))
    }
}

struct Channel(HANDLE);

impl Channel {
    /// Opens for reading only and shared, so nobody else is kept out.
    fn open(path: &str) -> Option<Self> {
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: `wide` is NUL-terminated and outlives the call.
        let handle = unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                GENERIC_READ.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
        };
        handle.map(Self).map_err(|e| log::warn!("side button: cannot read: {e}")).ok()
    }

    /// Waits for the next report; `None` once the receiver is gone.
    fn read<'a>(&self, buf: &'a mut [u8]) -> Option<&'a [u8]> {
        let mut n = 0u32;
        // SAFETY: the handle is open, `buf` is writable for its length.
        unsafe { ReadFile(self.0, Some(&mut *buf), Some(&mut n), None) }.ok()?;
        Some(&buf[..n as usize])
    }
}

impl Drop for Channel {
    fn drop(&mut self) {
        // SAFETY: opened in `open`, closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_receivers_own_channel_counts() {
        let id = |s: &str| format!(r"\\?\{s}#8&1a2b3c4d&0&0000#{{4d1e55b2-f16f-11cf-88cb-001111000030}}");
        assert!(is_button_channel(&id("HID#VID_2CA3&PID_4011&MI_00&Col01")));
        assert!(is_button_channel(&id("hid#vid_2ca3&pid_4011&mi_00&col01")));
        // Its other channels, a keyboard, headphones, another DJI device.
        assert!(!is_button_channel(&id("HID#VID_2CA3&PID_4011&MI_00&Col02")));
        assert!(!is_button_channel(&id("HID#VID_046D&PID_C33A&MI_01&Col01")));
        assert!(!is_button_channel(&id("HID#VID_1B1C&PID_0A97&MI_03&Col01")));
        assert!(!is_button_channel(&id("HID#VID_2CA3&PID_0020&MI_00&Col01")));
    }

    /// The reports measured on the real button.
    #[test]
    fn one_press_per_tap() {
        let mut b = Button::default();
        let taps = [[6, 1, 0], [6, 0, 0], [6, 1, 0], [6, 0, 0]].iter().filter(|r| b.report(&r[..])).count();
        assert_eq!(taps, 2);
        // Held down (repeated reports) is still one press.
        let mut b = Button::default();
        assert_eq!([[6, 1, 0], [6, 1, 0], [6, 0, 0]].iter().filter(|r| b.report(&r[..])).count(), 1);
    }

    #[test]
    fn other_keys_and_reports_do_nothing() {
        let mut b = Button::default();
        assert!(!b.report(&[6, 2, 0]));
        assert!(!b.report(&[5, 1, 0]));
        assert!(!b.report(&[6]));
        assert!(!b.report(&[]));
    }
}
