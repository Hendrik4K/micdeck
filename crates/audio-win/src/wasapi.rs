//! Thin, safe wrappers around the Core Audio calls MicDeck needs.

use std::collections::HashMap;

use micdeck_core::{AudioGraph, AudioSource};
use windows::core::{GUID, HSTRING, Interface, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{CloseHandle, PROPERTYKEY};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, AudioSessionStateActive, IAudioCaptureClient, IAudioClient, IAudioRenderClient,
    IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, DEVICE_STATE_ACTIVE, WAVEFORMATEX,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// Parent USB device of an audio endpoint, e.g. `{1}.USB\VID_2CA3&PID_4011&MI_01\…`.
const PKEY_ENDPOINT_PARENT: PROPERTYKEY =
    PROPERTYKEY { fmtid: GUID::from_u128(0xb3f8fa53_0004_438e_9003_51a46e139bfc), pid: 2 };
/// 200 ms in 100-ns units.
const BUFFER_HNS: i64 = 2_000_000;
const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;

pub fn init_thread() -> Result<(), String> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok().map_err(|e| e.to_string())
}

fn err(what: &str) -> impl Fn(windows::core::Error) -> String + '_ {
    move |e| format!("{what} ({})", e.message().trim())
}

/// Reads a `PWSTR` the system allocated, then frees it.
pub(crate) fn take_pwstr(p: PWSTR) -> String {
    let s = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
    s
}

/// `(vendor, product)` from text such as `USB\VID_2CA3&PID_4011&MI_01`.
fn usb_ids(text: &str) -> Option<(u16, u16)> {
    let upper = text.to_ascii_uppercase();
    let field = |tag: &str| {
        let at = upper.find(tag)? + tag.len();
        u16::from_str_radix(upper.get(at..at + 4)?, 16).ok()
    };
    Some((field("VID_")?, field("PID_")?))
}

/// Stable small number for an endpoint id (FNV-1a).
fn stable_id(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

fn float_format(rate: u32, channels: u16) -> WAVEFORMATEX {
    WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_IEEE_FLOAT,
        nChannels: channels,
        nSamplesPerSec: rate,
        nAvgBytesPerSec: rate * u32::from(channels) * 4,
        nBlockAlign: channels * 4,
        wBitsPerSample: 32,
        cbSize: 0,
    }
}

/// Shared-mode stream setup: float samples at `rate`/`channels`; Windows
/// converts from or to the device's own format.
fn init_client(device: &IMMDevice, wanted: Option<(u32, u16)>) -> Result<(IAudioClient, u32, u16), String> {
    unsafe {
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(err("Audiogerät nicht nutzbar"))?;
        let (rate, channels) = match wanted {
            Some(w) => w,
            None => {
                let mix = client.GetMixFormat().map_err(err("Format unbekannt"))?;
                let w = ((*mix).nSamplesPerSec, (*mix).nChannels);
                CoTaskMemFree(Some(mix as *const _));
                w
            }
        };
        let format = float_format(rate, channels);
        client
            .Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                BUFFER_HNS,
                0,
                &format,
                None,
            )
            .map_err(err("Stream konnte nicht eingerichtet werden"))?;
        Ok((client, rate, channels))
    }
}

/// The system's list of audio endpoints.
pub struct Endpoints {
    enumerator: IMMDeviceEnumerator,
}

impl Endpoints {
    pub fn new() -> Result<Self, String> {
        let enumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
            .map_err(err("Windows-Audiodienst nicht erreichbar"))?;
        Ok(Self { enumerator })
    }

    fn device(&self, id: &str) -> Result<IMMDevice, String> {
        unsafe { self.enumerator.GetDevice(&HSTRING::from(id)) }.map_err(err("Audiogerät nicht gefunden"))
    }

    /// All active inputs and the default one. `channels` caches each
    /// input's channel count (asking for it opens an audio client).
    pub fn graph(&self, channels: &mut HashMap<String, u32>) -> Result<AudioGraph, String> {
        let collection = unsafe { self.enumerator.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) }
            .map_err(err("Eingänge nicht lesbar"))?;
        let count = unsafe { collection.GetCount() }.map_err(err("Eingänge nicht lesbar"))?;
        let mut sources = Vec::new();
        for i in 0..count {
            let Ok(device) = (unsafe { collection.Item(i) }) else { continue };
            match source(&device, channels) {
                Ok(s) => sources.push(s),
                Err(e) => log::debug!("skipping input {i}: {e}"),
            }
        }
        let default_source = unsafe { self.enumerator.GetDefaultAudioEndpoint(eCapture, eConsole) }
            .ok()
            .and_then(|d| unsafe { d.GetId() }.ok())
            .map(take_pwstr);
        Ok(AudioGraph { sources, default_source, configured_default_source: None })
    }

    pub fn set_mute(&self, id: &str, mute: bool) -> Result<(), String> {
        unsafe {
            let volume: IAudioEndpointVolume =
                self.device(id)?.Activate(CLSCTX_ALL, None).map_err(err("Lautstärke nicht erreichbar"))?;
            volume.SetMute(mute, std::ptr::null()).map_err(err("Stummschalten fehlgeschlagen"))
        }
    }

    pub fn open_capture(&self, id: &str) -> Result<CaptureStream, String> {
        let (client, rate, channels) = init_client(&self.device(id)?, None)?;
        unsafe {
            let capture: IAudioCaptureClient = client.GetService().map_err(err("Aufnahme nicht verfügbar"))?;
            client.Start().map_err(err("Aufnahme startet nicht"))?;
            Ok(CaptureStream { client, capture, rate, channels: usize::from(channels) })
        }
    }

    /// Playback on the default output, fed with float samples at `rate`/`channels`.
    pub fn open_render(&self, rate: u32, channels: usize) -> Result<RenderStream, String> {
        let device = unsafe { self.enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }
            .map_err(err("Kein Ausgabegerät"))?;
        let (client, _, _) = init_client(&device, Some((rate, channels as u16)))?;
        unsafe {
            let render: IAudioRenderClient = client.GetService().map_err(err("Wiedergabe nicht verfügbar"))?;
            let size = client.GetBufferSize().map_err(err("Wiedergabe nicht verfügbar"))?;
            Ok(RenderStream { client, render, size, channels, started: false })
        }
    }
}

fn source(device: &IMMDevice, channels: &mut HashMap<String, u32>) -> Result<AudioSource, String> {
    unsafe {
        let id = take_pwstr(device.GetId().map_err(err("ohne Kennung"))?);
        let store = device.OpenPropertyStore(STGM_READ).map_err(err("ohne Eigenschaften"))?;
        let description = store.GetValue(&PKEY_Device_FriendlyName).map(|v| v.to_string()).unwrap_or_default();
        let parent = store.GetValue(&PKEY_ENDPOINT_PARENT).map(|v| v.to_string()).unwrap_or_default();
        let ids = usb_ids(&parent);
        let (muted, volume) = match device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
            Ok(v) => (v.GetMute().ok().map(|b| b.as_bool()), v.GetMasterVolumeLevelScalar().ok()),
            Err(_) => (None, None),
        };
        let count = match channels.get(&id) {
            Some(&c) => Some(c),
            None => {
                let c = device.Activate::<IAudioClient>(CLSCTX_ALL, None).ok().and_then(|client| {
                    let mix = client.GetMixFormat().ok()?;
                    let c = u32::from((*mix).nChannels);
                    CoTaskMemFree(Some(mix as *const _));
                    Some(c)
                });
                if let Some(c) = c {
                    channels.insert(id.clone(), c);
                }
                c
            }
        };
        Ok(AudioSource {
            id: stable_id(&id),
            description: if description.is_empty() { id.clone() } else { description },
            usb_vendor_id: ids.map(|i| i.0),
            usb_product_id: ids.map(|i| i.1),
            alsa_card: None,
            state: None,
            muted,
            volume,
            channels: count,
            capture_apps: capture_apps(device),
            jack_plugged: None,
            node_name: id,
        })
    }
}

/// Programs recording from `device` right now, MicDeck itself excluded.
fn capture_apps(device: &IMMDevice) -> Vec<String> {
    let own = std::process::id();
    let mut apps = Vec::new();
    unsafe {
        let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { return apps };
        let Ok(sessions) = manager.GetSessionEnumerator() else { return apps };
        let count = sessions.GetCount().unwrap_or(0);
        for i in 0..count {
            let Ok(session) = sessions.GetSession(i) else { continue };
            let Ok(session) = session.cast::<IAudioSessionControl2>() else { continue };
            if session.GetState().ok() != Some(AudioSessionStateActive) {
                continue;
            }
            let Ok(pid) = session.GetProcessId() else { continue };
            if pid == 0 || pid == own {
                continue;
            }
            if let Some(name) = process_name(pid)
                && !apps.contains(&name)
            {
                apps.push(name);
            }
        }
    }
    apps.sort();
    apps
}

/// File name (without `.exe`) of process `pid`.
pub(crate) fn process_name(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(handle);
        ok.ok()?;
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        let file = path.rsplit('\\').next()?;
        Some(file.strip_suffix(".exe").or_else(|| file.strip_suffix(".EXE")).unwrap_or(file).to_string())
    }
}

/// A running shared-mode capture stream delivering float samples.
pub struct CaptureStream {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    rate: u32,
    channels: usize,
}

impl CaptureStream {
    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    /// Appends everything captured since the last call (interleaved).
    pub fn read(&mut self, out: &mut Vec<f32>) -> Result<(), String> {
        unsafe {
            loop {
                let next = self.capture.GetNextPacketSize().map_err(err("Aufnahme unterbrochen"))?;
                if next == 0 {
                    return Ok(());
                }
                let mut data = std::ptr::null_mut();
                let mut frames = 0u32;
                let mut flags = 0u32;
                self.capture
                    .GetBuffer(&mut data, &mut frames, &mut flags, None, None)
                    .map_err(err("Aufnahme unterbrochen"))?;
                let n = frames as usize * self.channels;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                    out.resize(out.len() + n, 0.0);
                } else {
                    out.extend_from_slice(std::slice::from_raw_parts(data as *const f32, n));
                }
                self.capture.ReleaseBuffer(frames).map_err(err("Aufnahme unterbrochen"))?;
            }
        }
    }
}

impl Drop for CaptureStream {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

/// A shared-mode playback stream on the default output.
pub struct RenderStream {
    client: IAudioClient,
    render: IAudioRenderClient,
    size: u32,
    channels: usize,
    started: bool,
}

impl RenderStream {
    /// Writes as much of `samples` as fits, scaled by `gain`; returns the
    /// number of samples taken.
    pub fn write(&mut self, samples: &[f32], gain: f32) -> Result<usize, String> {
        unsafe {
            let padding = self.client.GetCurrentPadding().map_err(err("Wiedergabe unterbrochen"))?;
            let frames = (self.size.saturating_sub(padding) as usize).min(samples.len() / self.channels.max(1));
            if frames > 0 {
                let data = self.render.GetBuffer(frames as u32).map_err(err("Wiedergabe unterbrochen"))?;
                let n = frames * self.channels;
                let out = std::slice::from_raw_parts_mut(data as *mut f32, n);
                for (o, s) in out.iter_mut().zip(&samples[..n]) {
                    *o = s * gain;
                }
                self.render.ReleaseBuffer(frames as u32, 0).map_err(err("Wiedergabe unterbrochen"))?;
            }
            if !self.started {
                self.client.Start().map_err(err("Wiedergabe startet nicht"))?;
                self.started = true;
            }
            Ok(frames * self.channels)
        }
    }

    /// Nothing queued any more.
    pub fn drained(&self) -> bool {
        unsafe { self.client.GetCurrentPadding() }.map_or(true, |p| p == 0)
    }
}

impl Drop for RenderStream {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_usb_ids() {
        assert_eq!(usb_ids(r"{1}.USB\VID_2CA3&PID_4011&MI_01\7&1a2b3c4d&0&0001"), Some((0x2ca3, 0x4011)));
        assert_eq!(usb_ids("{0.0.1.00000000}.{abc}"), None);
    }
}

/// `IPolicyConfig`: the interface the Windows sound settings use to set the
/// default device. Not in the SDK headers, but stable since Windows 7.
const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const IID_POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
/// Slot of `SetDefaultEndpoint` in its vtable (after IUnknown's three and ten others).
const SET_DEFAULT_ENDPOINT: usize = 13;

/// Makes `id` the default capture device for console, multimedia and
/// communications, as picking it in the sound settings does.
pub fn set_default_capture(id: &str) -> Result<(), String> {
    use std::ffi::c_void;
    use windows::core::{IUnknown, HRESULT, PCWSTR};
    use windows::Win32::Media::Audio::{eCommunications, eMultimedia, ERole};

    type SetDefault = unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT;
    let fail = err("Windows hat das Standard-Mikrofon nicht umgestellt");
    unsafe {
        let unknown: IUnknown = CoCreateInstance(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL).map_err(&fail)?;
        let mut policy: *mut c_void = std::ptr::null_mut();
        unknown.query(&IID_POLICY_CONFIG, &mut policy).ok().map_err(&fail)?;
        // Owns the reference `query` added; released when this ends.
        let policy_ref = IUnknown::from_raw(policy);
        let vtable = *(policy as *const *const usize);
        let set_default: SetDefault = std::mem::transmute(*vtable.add(SET_DEFAULT_ENDPOINT));
        let wide = HSTRING::from(id);
        for role in [eConsole, eMultimedia, eCommunications] {
            set_default(policy, PCWSTR(wide.as_ptr()), role).ok().map_err(&fail)?;
        }
        drop(policy_ref);
    }
    Ok(())
}
