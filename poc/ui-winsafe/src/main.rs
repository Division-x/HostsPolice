//! DEP-02 candidate B: the same tray icon, popup and small window on `winsafe`
//! (safe wrappers over Win32, high-level `gui` module). EXPERIMENTAL, not product code (experiments/DEP-02).
//!
//! Writes `<exe>.log`: the DPI winsafe uses, and the window DPI at creation and on `WM_DPICHANGED`.
#![windows_subsystem = "windows"]

#[cfg(windows)]
mod app;

fn main() {
    #[cfg(windows)]
    app::run();
    #[cfg(not(windows))]
    eprintln!("Windows only");
}
