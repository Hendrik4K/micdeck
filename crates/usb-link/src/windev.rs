//! What Windows made of a USB device: its interfaces and the driver
//! (service) bound to each. Read from the device tree, never written.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use micdeck_core::UsbInterface;
use nusb::DeviceInfo;
use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_Child, CM_Get_DevNode_Registry_PropertyW, CM_Get_Device_IDW, CM_Get_Sibling, CM_Locate_DevNodeW,
    CM_DRP_SERVICE, CM_LOCATE_DEVNODE_NORMAL, CR_SUCCESS,
};

/// Interfaces (sorted by number) of `info`, with the Windows service bound
/// to each (`None`: no driver). Windows has no ALSA cards, so the second
/// list is always empty.
pub fn read_device(info: &DeviceInfo) -> (Vec<UsbInterface>, Vec<u32>) {
    let drivers = child_drivers(info.instance_id());
    let mut interfaces: Vec<UsbInterface> = info
        .interfaces()
        .map(|i| UsbInterface {
            number: i.interface_number(),
            class: i.class(),
            driver: drivers.iter().find(|(n, _)| *n == i.interface_number()).and_then(|(_, d)| d.clone()),
        })
        .collect();
    interfaces.sort_by_key(|i| i.number);
    interfaces.dedup_by_key(|i| i.number);
    (interfaces, Vec::new())
}

/// True if `interface` has the WinUSB driver MicDeck needs to talk to it.
pub fn has_winusb(interfaces: &[UsbInterface], interface: u8) -> bool {
    interfaces
        .iter()
        .any(|i| i.number == interface && i.driver.as_deref().is_some_and(|d| d.eq_ignore_ascii_case("winusb")))
}

/// `MI_xx` of a composite child's instance id, e.g. `USB\VID_2CA3&PID_4011&MI_06\…`.
fn interface_number(instance_id: &str) -> Option<u8> {
    let upper = instance_id.to_ascii_uppercase();
    let at = upper.find("&MI_")? + 4;
    u8::from_str_radix(upper.get(at..at + 2)?, 16).ok()
}

fn child_drivers(instance_id: &OsStr) -> Vec<(u8, Option<String>)> {
    let wide: Vec<u16> = instance_id.encode_wide().chain(std::iter::once(0)).collect();
    let mut out = Vec::new();
    unsafe {
        let mut parent = 0u32;
        if CM_Locate_DevNodeW(&mut parent, PCWSTR(wide.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS {
            return out;
        }
        let mut child = 0u32;
        if CM_Get_Child(&mut child, parent, 0) != CR_SUCCESS {
            return out;
        }
        loop {
            let mut id = [0u16; 512];
            if CM_Get_Device_IDW(child, &mut id, 0) == CR_SUCCESS {
                let len = id.iter().position(|&c| c == 0).unwrap_or(id.len());
                if let Some(n) = interface_number(&String::from_utf16_lossy(&id[..len])) {
                    out.push((n, service(child)));
                }
            }
            let mut next = 0u32;
            if CM_Get_Sibling(&mut next, child, 0) != CR_SUCCESS {
                break;
            }
            child = next;
        }
    }
    out
}

fn service(devnode: u32) -> Option<String> {
    let mut buf = [0u16; 128];
    let mut len = std::mem::size_of_val(&buf) as u32;
    let ok = unsafe {
        CM_Get_DevNode_Registry_PropertyW(devnode, CM_DRP_SERVICE, None, Some(buf.as_mut_ptr().cast()), &mut len, 0)
    } == CR_SUCCESS;
    if !ok {
        return None;
    }
    let chars = (len as usize / 2).min(buf.len());
    let end = buf[..chars].iter().position(|&c| c == 0).unwrap_or(chars);
    let name = String::from_utf16_lossy(&buf[..end]);
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_interface_number() {
        assert_eq!(interface_number(r"USB\VID_2CA3&PID_4011&MI_06\7&1A2B3C4D&0&0006"), Some(6));
        assert_eq!(interface_number(r"USB\VID_2CA3&PID_4011\SERIAL"), None);
    }

    #[test]
    fn winusb_check() {
        let i = |n, d: Option<&str>| UsbInterface { number: n, class: 0xff, driver: d.map(str::to_string) };
        assert!(has_winusb(&[i(6, Some("WinUSB"))], 6));
        assert!(!has_winusb(&[i(6, None), i(1, Some("usbaudio"))], 6));
    }
}
