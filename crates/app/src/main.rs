// No console window next to the app in normal use.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod selftest;
#[cfg(windows)]
mod settings;
#[cfg(windows)]
mod vision;

#[cfg(windows)]
fn main() {
    app::main();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("AirControl runs on Windows for now. The other crates build and test on any system.");
}
