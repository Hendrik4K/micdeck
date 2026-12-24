//! Binds Windows' own WinUSB driver to the receiver's control interface, and
//! takes it off again.
//!
//! Only the driver that ships with Windows (`%windir%\INF\winusb.inf`, signed
//! by Microsoft) is used: no driver file of our own, no certificate, no test
//! mode. It goes on exactly one device node, interface 6 of a DJI receiver
//! ([`is_control_interface`]). The receiver as a whole and its sound
//! interface are separate nodes with other ids and are never selected.
//!
//! [`check`] only reads. [`install`] and [`remove`] need administrator
//! rights and are only called after the user asked for them.

use windows::core::{BOOL, HRESULT, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Foundation::{CloseHandle, HWND, WIN32_ERROR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegSetValueExW, HKEY, KEY_SET_VALUE, REG_MULTI_SZ,
};
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

/// Interface GUID MicDeck registers for the control interface. Programs find
/// a WinUSB device through it; without one it cannot be opened.
const INTERFACE_GUID: &str = "{057C9F07-A4EA-4C84-B30C-636B52BC2EB4}";
/// Install section of `winusb.inf` behind "WinUsb Device" (its name may be
/// translated, the section is not).
const INF_SECTION: &str = "WINUSB";
const PARENT_DRIVER: &str = "usbccgp";
const PREFIX: &str = r"USB\VID_2CA3&PID_4011&MI_06\";
const HARDWARE_ID: &str = r"USB\VID_2CA3&PID_4011&MI_06";
const COMPATIBLE_ID: &str = r"USB\Class_FF&SubClass_F0&Prot_00";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No receiver with a control interface is plugged in.
    NotFound,
    /// More than one; MicDeck does not guess.
    Ambiguous,
    /// The interface has a driver that is neither missing nor WinUSB.
    ForeignDriver(String),
    /// `winusb.inf` has no plain WinUSB entry.
    NoInboxDriver,
    /// The driver call went through, but the interface does not show it.
    NotBound,
    /// Sound or buttons were not as before afterwards; taken back.
    OthersChanged,
    /// Something went wrong and taking it back failed too.
    NotUndone,
    /// A Windows call failed, with its error code.
    Windows(u32),
}

/// Codes of our own have bit 29 set, which Windows reserves for programs.
const OWN: u32 = 0x2000_0000;
/// Success, but Windows wants a restart (ERROR_SUCCESS_REBOOT_REQUIRED).
const EXIT_REBOOT: u32 = 3010;
/// The user said no in the administrator prompt (ERROR_CANCELLED).
pub const CANCELLED: u32 = 1223;

/// Argument of the elevated helper process, e.g. `--winusb=install`.
const ARG: &str = "--winusb=";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Install,
    Remove,
}

impl Action {
    fn name(self) -> &'static str {
        match self {
            Action::Install => "install",
            Action::Remove => "remove",
        }
    }

    /// The action this process was started for, if it is the helper.
    pub fn from_args(mut args: impl Iterator<Item = String>) -> Option<Self> {
        args.find_map(|a| match a.strip_prefix(ARG)? {
            "install" => Some(Action::Install),
            "remove" => Some(Action::Remove),
            _ => None,
        })
    }

    /// Does the work in this process (which needs administrator rights) and
    /// returns its exit code.
    pub fn run(self) -> u32 {
        let result = match self {
            Action::Install => install(),
            Action::Remove => remove(),
        };
        match result {
            Ok(false) => 0,
            Ok(true) => EXIT_REBOOT,
            Err(e) => {
                log::error!("winusb {}: {e:?}", self.name());
                e.exit_code()
            }
        }
    }

    /// Starts this program again as administrator to do the work, and waits
    /// for it. Windows asks the user first. `Ok(true)`: restart needed.
    pub fn run_elevated(self) -> Result<bool, Error> {
        // Fails early, without a prompt, when there is nothing to do.
        check()?;
        let exe = std::env::current_exe().map_err(|e| Error::Windows(e.raw_os_error().unwrap_or(2) as u32))?;
        let (verb, file, args) = (wide("runas"), wide(&exe.to_string_lossy()), wide(&format!("{ARG}{}", self.name())));
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS,
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(args.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        let mut code = 0u32;
        // SAFETY: the strings outlive the call; the process handle is ours
        // (SEE_MASK_NOCLOSEPROCESS) and closed once.
        unsafe {
            ShellExecuteExW(&mut info)?;
            WaitForSingleObject(info.hProcess, INFINITE);
            let result = GetExitCodeProcess(info.hProcess, &mut code);
            let _ = CloseHandle(info.hProcess);
            result?;
        }
        match code {
            0 => Ok(false),
            EXIT_REBOOT => Ok(true),
            code => Err(Error::from_exit_code(code)),
        }
    }
}

impl Error {
    /// Exit code of the elevated helper process.
    pub fn exit_code(&self) -> u32 {
        match self {
            Error::NotFound => OWN | 1,
            Error::Ambiguous => OWN | 2,
            Error::ForeignDriver(_) => OWN | 3,
            Error::NoInboxDriver => OWN | 4,
            Error::NotBound => OWN | 5,
            Error::OthersChanged => OWN | 6,
            Error::NotUndone => OWN | 7,
            Error::Windows(code) => *code,
        }
    }

    pub fn from_exit_code(code: u32) -> Self {
        match code ^ OWN {
            1 => Error::NotFound,
            2 => Error::Ambiguous,
            3 => Error::ForeignDriver(String::new()),
            4 => Error::NoInboxDriver,
            5 => Error::NotBound,
            6 => Error::OthersChanged,
            7 => Error::NotUndone,
            _ => Error::Windows(code),
        }
    }
}

impl From<windows::core::Error> for Error {
    fn from(e: windows::core::Error) -> Self {
        let HRESULT(code) = e.code();
        let code = code as u32;
        // Unwrap HRESULT_FROM_WIN32, so 5 stays 5.
        Error::Windows(if code & 0xFFFF_0000 == 0x8007_0000 { code & 0xFFFF } else { code })
    }
}

/// The one device node MicDeck works on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub instance_id: String,
    pub hardware_ids: Vec<String>,
    /// Windows service bound to it; `None`: no driver.
    pub driver: Option<String>,
    devnode: u32,
    parent: u32,
}

/// True only for interface 6 of a DJI Mic Mini receiver: exact ids, its own
/// vendor class, and a child of Windows' composite driver.
fn is_control_interface(instance_id: &str, hardware: &[String], compatible: &[String], parent_driver: Option<&str>) -> bool {
    let has = |list: &[String], id: &str| list.iter().any(|h| h.eq_ignore_ascii_case(id));
    instance_id.get(..PREFIX.len()).is_some_and(|p| p.eq_ignore_ascii_case(PREFIX))
        && has(hardware, HARDWARE_ID)
        && has(compatible, COMPATIBLE_ID)
        && parent_driver.is_some_and(|d| d.eq_ignore_ascii_case(PARENT_DRIVER))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|&c| c == 0).unwrap_or(s.len())])
}

fn cm(result: CONFIGRET) -> Result<(), Error> {
    // SAFETY: plain conversion call.
    let code = || unsafe { CM_MapCrToWin32Err(result, 31 /* ERROR_GEN_FAILURE */) };
    if result == CR_SUCCESS { Ok(()) } else { Err(Error::Windows(code())) }
}

/// A registry property as strings (REG_SZ or REG_MULTI_SZ); empty if absent.
fn property(devnode: u32, which: u32) -> Vec<String> {
    let mut buf = [0u16; 2048];
    let mut len = std::mem::size_of_val(&buf) as u32;
    // SAFETY: `buf` is `len` bytes long.
    let r = unsafe { CM_Get_DevNode_Registry_PropertyW(devnode, which, None, Some(buf.as_mut_ptr().cast()), &mut len, 0) };
    if r != CR_SUCCESS {
        return Vec::new();
    }
    let chars = (len as usize / 2).min(buf.len());
    buf[..chars].split(|&c| c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
}

/// Instance ids of the USB devices that are plugged in right now.
fn present_usb_devices() -> Result<Vec<String>, Error> {
    const FLAGS: u32 = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    let filter = wide("USB");
    let filter = PCWSTR(filter.as_ptr());
    let mut len = 0u32;
    // SAFETY: `filter` is NUL-terminated and outlives both calls.
    cm(unsafe { CM_Get_Device_ID_List_SizeW(&mut len, filter, FLAGS) })?;
    let mut buf = vec![0u16; len as usize + 1024];
    cm(unsafe { CM_Get_Device_ID_ListW(filter, &mut buf, FLAGS) })?;
    Ok(buf.split(|&c| c == 0).take_while(|s| !s.is_empty()).map(String::from_utf16_lossy).collect())
}

fn find() -> Result<Target, Error> {
    let mut found = Vec::new();
    for id in present_usb_devices()? {
        let name = wide(&id);
        let (mut devnode, mut parent) = (0u32, 0u32);
        // SAFETY: `name` is NUL-terminated, the outputs are plain integers.
        unsafe {
            if CM_Locate_DevNodeW(&mut devnode, PCWSTR(name.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS
                || CM_Get_Parent(&mut parent, devnode, 0) != CR_SUCCESS
            {
                continue;
            }
        }
        let hardware_ids = property(devnode, CM_DRP_HARDWAREID);
        let compatible = property(devnode, CM_DRP_COMPATIBLEIDS);
        let parent_driver = property(parent, CM_DRP_SERVICE);
        if is_control_interface(&id, &hardware_ids, &compatible, parent_driver.first().map(String::as_str)) {
            let driver = property(devnode, CM_DRP_SERVICE).into_iter().next();
            found.push(Target { instance_id: id, hardware_ids, driver, devnode, parent });
        }
    }
    let target = found.pop().ok_or(Error::NotFound)?;
    if !found.is_empty() {
        return Err(Error::Ambiguous);
    }
    match &target.driver {
        Some(d) if !d.eq_ignore_ascii_case("winusb") => Err(Error::ForeignDriver(d.clone())),
        _ => Ok(target),
    }
}

/// A SetupAPI device list holding only the target. Freed on drop.
struct DeviceSet {
    set: HDEVINFO,
    device: SP_DEVINFO_DATA,
}

impl Drop for DeviceSet {
    fn drop(&mut self) {
        // SAFETY: created by `open`, freed once.
        let _ = unsafe { SetupDiDestroyDeviceInfoList(self.set) };
    }
}

impl DeviceSet {
    fn open(target: &Target) -> Result<Self, Error> {
        let id = wide(&target.instance_id);
        // SAFETY: `id` is NUL-terminated; the list is freed on drop.
        let set = unsafe { SetupDiCreateDeviceInfoList(None, None) }?;
        let device = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
        let mut this = Self { set, device };
        unsafe { SetupDiOpenDeviceInfoW(this.set, PCWSTR(id.as_ptr()), None, 0, Some(&mut this.device)) }?;
        Ok(this)
    }

    /// Finds "WinUsb Device" in Windows' own `winusb.inf`. Changes nothing:
    /// the list lives in this process only.
    fn inbox_winusb(&mut self) -> Result<SP_DRVINFO_DATA_V2_W, Error> {
        let inf = inbox_inf();
        let mut params = SP_DEVINSTALL_PARAMS_W { cbSize: size_of::<SP_DEVINSTALL_PARAMS_W>() as u32, ..Default::default() };
        // SAFETY (all calls): structs carry their size, the list is alive.
        unsafe { SetupDiGetDeviceInstallParamsW(self.set, Some(&self.device), &mut params) }?;
        params.Flags |= DI_ENUMSINGLEINF;
        params.FlagsEx |= DI_FLAGSEX_ALLOWEXCLUDEDDRVS;
        let path = wide(&inf);
        params.DriverPath[..path.len()].copy_from_slice(&path);
        unsafe { SetupDiSetDeviceInstallParamsW(self.set, Some(&self.device), &params) }?;
        unsafe { SetupDiBuildDriverInfoList(self.set, Some(&mut self.device), SPDIT_CLASSDRIVER) }?;
        for index in 0.. {
            let mut driver = SP_DRVINFO_DATA_V2_W { cbSize: size_of::<SP_DRVINFO_DATA_V2_W>() as u32, ..Default::default() };
            if unsafe { SetupDiEnumDriverInfoW(self.set, Some(&self.device), SPDIT_CLASSDRIVER, index, &mut driver) }.is_err() {
                break;
            }
            let mut detail =
                SP_DRVINFO_DETAIL_DATA_W { cbSize: size_of::<SP_DRVINFO_DETAIL_DATA_W>() as u32, ..Default::default() };
            // Fails with "buffer too small" because the id list does not
            // fit; the fixed part, all that is needed, is filled in anyway.
            let _ = unsafe {
                SetupDiGetDriverInfoDetailW(
                    self.set,
                    Some(&self.device),
                    &driver,
                    Some(&mut detail),
                    size_of::<SP_DRVINFO_DETAIL_DATA_W>() as u32,
                    None,
                )
            };
            log::debug!("inf entry {:?} in {:?}", from_wide(&detail.SectionName), from_wide(&detail.InfFileName));
            if from_wide(&detail.SectionName).eq_ignore_ascii_case(INF_SECTION)
                && from_wide(&detail.InfFileName).eq_ignore_ascii_case(&inf)
            {
                return Ok(driver);
            }
        }
        Err(Error::NoInboxDriver)
    }
}

fn inbox_inf() -> String {
    let windir = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    format!(r"{windir}\INF\winusb.inf")
}

/// What [`check`] found, for people to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub target: Target,
    /// Name and provider of the driver that would be used.
    pub driver_name: String,
    pub provider: String,
}

/// Looks for the control interface and Windows' WinUSB driver. Read-only,
/// needs no administrator rights.
pub fn check() -> Result<Report, Error> {
    let target = find()?;
    let driver = DeviceSet::open(&target)?.inbox_winusb()?;
    Ok(Report { target, driver_name: from_wide(&driver.Description), provider: from_wide(&driver.ProviderName) })
}

/// Id, driver and problem code (0: working) of a device node.
type NodeState = (String, Option<String>, u32);

fn node_state(devnode: u32) -> NodeState {
    let mut id = [0u16; 256];
    let (mut status, mut problem) = (CM_DEVNODE_STATUS_FLAGS(0), CM_PROB(0));
    // SAFETY: outputs are plain values and a buffer of known length.
    unsafe {
        let _ = CM_Get_Device_IDW(devnode, &mut id, 0);
        // Fails for a node that is gone: then it counts as not working.
        if CM_Get_DevNode_Status(&mut status, &mut problem, devnode, 0) != CR_SUCCESS {
            problem = CM_PROB(u32::MAX);
        }
    }
    (from_wide(&id).to_ascii_uppercase(), property(devnode, CM_DRP_SERVICE).into_iter().next(), problem.0)
}

/// The receiver as a whole and its other interfaces (sound, buttons).
fn others(target: &Target) -> Vec<NodeState> {
    let mut list = vec![node_state(target.parent)];
    let mut node = 0u32;
    // SAFETY: outputs are plain integers.
    let mut more = unsafe { CM_Get_Child(&mut node, target.parent, 0) } == CR_SUCCESS;
    while more {
        let state = node_state(node);
        if !state.0.eq_ignore_ascii_case(&target.instance_id) {
            list.push(state);
        }
        let current = node;
        more = unsafe { CM_Get_Sibling(&mut node, current, 0) } == CR_SUCCESS;
    }
    list.sort();
    list
}

/// Writes the interface GUID next to the device's other parameters. WinUSB
/// reads it when it starts, so this comes before the driver.
fn write_interface_guid(target: &Target) -> Result<(), Error> {
    let mut key = HKEY::default();
    // SAFETY: `key` receives an open key, closed below.
    cm(unsafe {
        CM_Open_DevNode_Key(target.devnode, KEY_SET_VALUE.0, 0, RegDisposition_OpenAlways, &mut key, CM_REGISTRY_HARDWARE)
    })?;
    let bytes: Vec<u8> = INTERFACE_GUID.encode_utf16().chain([0, 0]).flat_map(u16::to_le_bytes).collect();
    let name = wide("DeviceInterfaceGUIDs");
    let result = unsafe { RegSetValueExW(key, PCWSTR(name.as_ptr()), None, REG_MULTI_SZ, Some(&bytes)) };
    let _ = unsafe { RegCloseKey(key) };
    if result == WIN32_ERROR(0) { Ok(()) } else { Err(Error::Windows(result.0)) }
}

fn delete_interface_guid(target: &Target) -> Result<(), Error> {
    let mut key = HKEY::default();
    // SAFETY: `key` receives an open key, closed below.
    cm(unsafe {
        CM_Open_DevNode_Key(target.devnode, KEY_SET_VALUE.0, 0, RegDisposition_OpenExisting, &mut key, CM_REGISTRY_HARDWARE)
    })?;
    let name = wide("DeviceInterfaceGUIDs");
    let result = unsafe { RegDeleteValueW(key, PCWSTR(name.as_ptr())) };
    let _ = unsafe { RegCloseKey(key) };
    if result == WIN32_ERROR(0) { Ok(()) } else { Err(Error::Windows(result.0)) }
}

/// Puts WinUSB on the control interface. `Ok(true)`: Windows wants a restart.
/// If it does not work out, or sound and buttons are not as before, it is
/// taken back right away, still with the rights the user gave for this.
pub fn install() -> Result<bool, Error> {
    let target = find()?;
    let before = others(&target);
    let error = match bind() {
        Ok(reboot) => {
            // Windows may need a moment to settle.
            for _ in 0..20 {
                if others(&target) == before {
                    return Ok(reboot);
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            Error::OthersChanged
        }
        Err(e) => e,
    };
    log::error!("winusb install: {error:?}, taking it back");
    let undone = match find() {
        Ok(t) if t.driver.is_some() => remove().map(|_| ()),
        // Only the GUID was written, or not even that (file not found).
        Ok(t) => delete_interface_guid(&t).or_else(|e| if e == Error::Windows(2) { Ok(()) } else { Err(e) }),
        Err(e) => Err(e),
    };
    match undone {
        Ok(()) => Err(error),
        Err(e) => {
            log::error!("winusb install: not taken back: {e:?}");
            Err(Error::NotUndone)
        }
    }
}

fn bind() -> Result<bool, Error> {
    let target = find()?;
    let mut set = DeviceSet::open(&target)?;
    // Everything that can go wrong without changing anything comes first.
    let driver = set.inbox_winusb()?;
    write_interface_guid(&target)?;
    let mut reboot = BOOL(0);
    // SAFETY: list, device and driver entry belong together and are alive.
    unsafe {
        DiInstallDevice(None, set.set, &set.device, Some(&driver), DIINSTALLDEVICE_FLAGS(0), Some(&mut reboot))
    }?;
    let bound = find()?.driver.is_some();
    if bound || reboot.as_bool() { Ok(reboot.as_bool()) } else { Err(Error::NotBound) }
}

/// Removes the control interface's node together with its driver binding and
/// parameters, then lets Windows find the interface again, without a driver
/// as before. The driver file itself is part of Windows and stays.
/// MicDeck must not have the interface open, or Windows asks for a restart.
pub fn remove() -> Result<bool, Error> {
    let target = find()?;
    let set = DeviceSet::open(&target)?;
    let mut reboot = BOOL(0);
    // SAFETY: as above.
    unsafe { DiUninstallDevice(HWND::default(), set.set, &set.device, 0, Some(&mut reboot)) }?;
    drop(set);
    cm(unsafe { CM_Reenumerate_DevNode(target.parent, CM_REENUMERATE_SYNCHRONOUS) })?;
    Ok(reboot.as_bool())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    /// The ids Windows reports for a receiver, with made-up instance numbers.
    #[test]
    fn picks_only_the_control_interface() {
        let vendor = list(&[r"USB\COMPAT_VID_2ca3&Class_ff&SubClass_f0&Prot_00", r"USB\Class_ff&SubClass_f0&Prot_00", r"USB\Class_ff"]);
        let audio = list(&[r"USB\Class_01&SubClass_01&Prot_00", r"USB\Class_01"]);
        let hid = list(&[r"USB\Class_03&SubClass_00&Prot_00", r"USB\Class_03"]);
        let composite = list(&[r"USB\DevClass_00&SubClass_00&Prot_00", r"USB\COMPOSITE"]);
        let mi = |n: &str| list(&[&format!(r"USB\VID_2CA3&PID_4011&REV_0000&MI_{n}"), &format!(r"USB\VID_2CA3&PID_4011&MI_{n}")]);
        let parent = Some("usbccgp");

        assert!(is_control_interface(r"USB\VID_2CA3&PID_4011&MI_06\7&1A2B3C4D&0&0006", &mi("06"), &vendor, parent));
        // Sound, buttons, and the receiver as a whole.
        assert!(!is_control_interface(r"USB\VID_2CA3&PID_4011&MI_01\7&1A2B3C4D&0&0001", &mi("01"), &audio, parent));
        assert!(!is_control_interface(r"USB\VID_2CA3&PID_4011&MI_00\7&1A2B3C4D&0&0000", &mi("00"), &hid, parent));
        let whole = list(&[r"USB\VID_2CA3&PID_4011&REV_0000", r"USB\VID_2CA3&PID_4011"]);
        assert!(!is_control_interface(r"USB\VID_2CA3&PID_4011\SERIAL", &whole, &composite, Some("USBHUB3")));
        // The receiver's other mode: one vendor device without interfaces.
        assert!(!is_control_interface(r"USB\VID_2CA3&PID_4011\OTHERSERIAL", &whole, &vendor, Some("USBHUB3")));
        // Right number, wrong contents or wrong place in the tree.
        assert!(!is_control_interface(r"USB\VID_2CA3&PID_4011&MI_06\x", &mi("06"), &audio, parent));
        assert!(!is_control_interface(r"USB\VID_2CA3&PID_4011&MI_06\x", &mi("06"), &vendor, Some("USBHUB3")));
        assert!(!is_control_interface(r"USB\VID_1234&PID_4011&MI_06\x", &mi("06"), &vendor, parent));
    }

    #[test]
    fn exit_codes_survive_the_process_boundary() {
        for e in [Error::NotFound, Error::Ambiguous, Error::NoInboxDriver, Error::NotBound, Error::OthersChanged, Error::NotUndone, Error::Windows(5), Error::Windows(0xE000_0203)] {
            assert_eq!(Error::from_exit_code(e.exit_code()), e);
        }
    }

    #[test]
    fn helper_arguments() {
        let parse = |a: &str| Action::from_args(["micdeck.exe", a].iter().map(|s| s.to_string()));
        assert_eq!(parse("--winusb=install"), Some(Action::Install));
        assert_eq!(parse("--winusb=remove"), Some(Action::Remove));
        assert_eq!(parse("--winusb="), None);
        assert_eq!(parse("--hidden"), None);
    }

    /// Read-only, and only says something with a receiver plugged in.
    #[test]
    fn others_never_include_the_control_interface() {
        let Ok(target) = find() else { return };
        let list = others(&target);
        assert!(list.iter().any(|(id, driver, _)| id.contains("&MI_01") && driver.as_deref() == Some("usbaudio")));
        assert!(list.iter().all(|(id, ..)| !id.contains("&MI_06")));
        assert_eq!(list, others(&target));
    }

    #[test]
    fn windows_ships_the_driver() {
        assert!(std::path::Path::new(&inbox_inf()).exists());
    }
}
