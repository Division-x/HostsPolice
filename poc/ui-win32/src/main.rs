//! DEP-02 candidate A: tray icon with menu, one popup and one small window on raw Win32
//! (`windows-sys`), per-monitor DPI v2. EXPERIMENTAL, not product code (experiments/DEP-02).
//!
//! Writes `<exe>.log`: the DPI of each window at creation and on every `WM_DPICHANGED`.
#![windows_subsystem = "windows"]

#[cfg(windows)]
mod app;

fn main() {
    #[cfg(windows)]
    app::run();
    #[cfg(not(windows))]
    eprintln!("Windows only");
}
