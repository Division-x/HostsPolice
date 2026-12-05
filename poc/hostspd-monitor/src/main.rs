//! EXPERIMENTAL PoC — not production detection logic.
//!
//! Tray monitor that reports resolutions served from the Windows `hosts` file, using the
//! signals found in FX-02/FX-04 (build 26300.9974 only). Requires an elevated process (ETW).
//! `--console`: no tray; print one line per detection to stdout (lab automation).
#![cfg_attr(windows, windows_subsystem = "windows")]

mod classify;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    if let Err(e) = win::run(std::env::args().any(|a| a == "--console")) {
        win::fatal(&e);
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("poc-hostspd-monitor runs on Windows only");
}
