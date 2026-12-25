//! Shows every press of the transmitter's side button for 20 seconds (or as
//! many as given). Only reads.

#[cfg(windows)]
fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    usb_link::side_button::spawn(|event| log::info!("{event:?}"));
    let seconds = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(20);
    std::thread::sleep(std::time::Duration::from_secs(seconds));
}

#[cfg(not(windows))]
fn main() {
    println!("Windows only.");
}
