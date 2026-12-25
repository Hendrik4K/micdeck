//! Check on the real output: sends Windows the "volume up" key the way the
//! side button does, and shows that it does nothing when a press was
//! announced and works as usual when it was not. Watches the output, so a
//! step that was only taken back again shows, too. Leaves the volume as it was.

#[cfg(windows)]
fn main() {
    use std::time::{Duration, Instant};
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
    use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_VOLUME_UP};

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("debug")).init();
    let volume: IAudioEndpointVolume = unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).unwrap();
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
        e.GetDefaultAudioEndpoint(eRender, eConsole).unwrap().Activate(CLSCTX_ALL, None).unwrap()
    };
    let level = || unsafe { volume.GetMasterVolumeLevelScalar().unwrap() };
    let key = || unsafe {
        let start = Instant::now();
        keybd_event(VK_VOLUME_UP.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(VK_VOLUME_UP.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        start.elapsed()
    };
    // The highest volume seen in the next 700 ms.
    let highest = || {
        let until = Instant::now() + Duration::from_millis(700);
        let mut top = 0f32;
        while Instant::now() < until {
            top = top.max(level());
            std::thread::sleep(Duration::from_millis(1));
        }
        top
    };
    let button = audio_win::volume_key::VolumeKey::new(audio_win::volume_guard::spawn());
    button.watch(true);
    std::thread::sleep(Duration::from_millis(500));
    let start = level();
    println!("start            {start:.3}");
    button.pressed(Instant::now());
    let took = key();
    println!("press, then key  highest {:.3}, after {:.3}, key took {took:?}", highest(), level());
    let took = std::thread::scope(|s| {
        let key = s.spawn(key);
        std::thread::sleep(Duration::from_millis(8));
        button.pressed(Instant::now());
        key.join().unwrap()
    });
    println!("key, then press  highest {:.3}, after {:.3}, key took {took:?}", highest(), level());
    let took = key();
    println!("key alone        highest {:.3}, after {:.3}, key took {took:?}", highest(), level());
    button.watch(false);
    unsafe { volume.SetMasterVolumeLevelScalar(start, std::ptr::null()).unwrap() };
    std::thread::sleep(Duration::from_millis(200));
    println!("end              {:.3}", level());
}

#[cfg(not(windows))]
fn main() {}
