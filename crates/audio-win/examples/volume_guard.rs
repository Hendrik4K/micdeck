//! Check on the real output: sends Windows the "volume up" key the way the
//! side button does, and shows that the step is undone when a press was
//! announced and stays when it was not. Leaves the volume as it was.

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
    let state = || unsafe { (volume.GetMasterVolumeLevelScalar().unwrap(), volume.GetMute().unwrap().as_bool()) };
    let key = || unsafe {
        keybd_event(VK_VOLUME_UP.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(VK_VOLUME_UP.0 as u8, 0, KEYEVENTF_KEYUP, 0);
    };
    let pause = |ms| std::thread::sleep(Duration::from_millis(ms));
    let guard = audio_win::volume_guard::spawn();
    pause(500);
    let start = state();
    println!("start            {start:?}");
    guard.pressed(Instant::now());
    key();
    pause(700);
    println!("press, then key  {:?}", state());
    key();
    pause(60);
    guard.pressed(Instant::now());
    pause(700);
    println!("key, then press  {:?}", state());
    key();
    pause(700);
    println!("key alone        {:?}", state());
    unsafe { volume.SetMasterVolumeLevelScalar(start.0, std::ptr::null()).unwrap() };
    pause(200);
    println!("end              {:?}", state());
}

#[cfg(not(windows))]
fn main() {}
