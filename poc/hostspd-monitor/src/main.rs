//! EXPERIMENTAL PoC — not production detection logic.
//!
//! Tray monitor that reports resolutions served from the Windows `hosts` file, using the
//! signals found in FX-02/FX-04 (build 26300.9974 only). Requires an elevated process (ETW).
//! `--console`: no tray; print one line per detection to stdout (lab automation).
//! `--for <secs>`: with `--console`, exit cleanly after that long and print counters to stderr.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod classify;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let for_secs = args
        .iter()
        .position(|a| a == "--for")
        .and_then(|i| args.get(i + 1)?.parse().ok());
    let console = args.iter().any(|a| a == "--console");
    if let Err(e) = win::run(console, for_secs) {
        win::fatal(&e, console);
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("poc-hostspd-monitor runs on Windows only");
}
