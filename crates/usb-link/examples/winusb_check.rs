//! Shows which device node MicDeck would give the WinUSB driver to and which
//! driver it would take. Only reads, changes nothing, needs no admin rights.

#[cfg(windows)]
fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("debug")).init();
    println!("{:#?}", usb_link::winusb::check());
}

#[cfg(not(windows))]
fn main() {
    println!("Windows only.");
}
