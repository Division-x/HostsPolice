//! `hostspd-agent`: the unprivileged per-session agent (AGT-01, ADR-0016 rule 2): tray icon and
//! menu, the custom popup, history and mutes, in English and Spanish, fed by the detector service
//! over the pipe (ADR-0020) and drawn with Slint (ADR-0019).
//!
//! - Runs as the signed-in user, never elevated, with no network access.
//! - Trusts the pipe only if the service's SID owns it (FX-17); names processes only for PIDs of
//!   its own session (F-03).
//! - History and mutes live in memory only ([`hostspd_core::view`], ADR-0012): nothing about a
//!   detection is written to disk, the registry or a log.
//! - Service unavailable or events lost is shown as a degraded state, never as silence
//!   ([`state`]).
//! - The hosts editor (AGT-04) reads `hosts` as the user and saves only through the elevated
//!   writer after an explicit Save and the approval prompt (ADR-0023, invariant 7); edits live
//!   in memory only.
//! - The popup stays quiet during a focus session and while Windows reports busy, D3D full
//!   screen or presentation mode (F-17, FX-18), using documented signals only.
//!
//! Arguments, for lab runs (the settings window is the user's way, AGT-02): `--lang en|es`
//! (this run only), `--settings <file>` instead of `%APPDATA%\hostspd\settings.ini`,
//! `--service <name>` for a service with another name, `--theme light|dark` over the Windows app
//! theme. Started again while it runs, it asks the running agent to open its history
//! (`--show menu`: the tray menu, `--show settings`: the settings window, `--show editor`: the
//! hosts editor) and exits.
#![cfg_attr(windows, windows_subsystem = "windows")]
// Our code has no `unsafe`; the code Slint generates from the markup allows it for its own
// item tree, so the lint is `deny` (Cargo.toml), not `forbid`, and the generated module is the
// only place where it is allowed (src/app.rs, ADR-0021).
#![deny(unsafe_code)]
// Off Windows only the tests use the platform-independent modules.
#![cfg_attr(not(windows), allow(dead_code))]

mod settings;
mod state;
mod text;
mod update;
mod upgrade;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod link;

use std::process::ExitCode;

#[cfg(windows)]
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    app::run(app::Options::parse(&args))
}

#[cfg(not(windows))]
fn main() -> ExitCode {
    eprintln!("hostspd-agent runs only on Windows");
    ExitCode::FAILURE
}
