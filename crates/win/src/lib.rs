//! Windows ETW crate (WIN-01): turns the real-time `Microsoft-Windows-DNS-Client` session into
//! [`hostspd_core::Event`]s for the detector.
//!
//! - **Session** (ADR-0005, ADR-0018): own bindings on `windows-sys`; keyword
//!   `0x8000000000000000`, level 4, extended data SID, TS_ID and Process Start Key (ADR-0006,
//!   FX-13). RAII: stopped and closed on drop.
//! - **Decoding**: the event's own TDH schema, walked over the payload ([`decode`]); only the
//!   validated versions (3006 v0, 3018 v2). An unknown version, a schema without the fields or a
//!   payload that does not match it becomes [`hostspd_core::Event::Lost`]: degrade, never guess.
//! - **Provenance** (ADR-0016 rule 5, FX-15): 3018 must carry the Dnscache service's SID
//!   (S-1-5-20), checked here; its header PID must be the Dnscache PID from the SCM, which the
//!   session reports as [`Input::Resolver`] for the core to check.
//! - **Loss** (ADR-0004 condition 6, DEP-01): `RT_LostEvent` records, the session's loss counters
//!   and a full hand-off queue all become `Event::Lost`.
//! - **Hand-off**: the ETW callback never blocks; a bounded queue drops with a counter.
//!
//! - **Service** (SVC-01): the SCM dispatcher, control handler and status ([`service`]); the
//!   power and session controls are mapped by [`control`].
//!
//! - **Pipe** (SVC-02): the agent–service named pipe with FX-17's security, server and client
//!   ends ([`pipe`]).
//!
//! - **Agent UI** (AGT-01, ADR-0019, feature `ui`): tray icon, window style, quiet state,
//!   process names ([`ui`]); [`icon`] picks a tray image out of an `.ico`.
//!
//! - **Hosts writer** (WRT-01, ADR-0023): the writer's side (feature `writer`, [`writer`]) and
//!   the agent's ([`ui::writer`]), sharing the handle-based file checks and CNG hashing of
//!   `files`.
//!
//! [`decode`], [`icon`] and [`control`] are platform-independent and tested on Linux. The Windows part is
//! in the `sys`, `svc`, `pipe`, `ui`, `net`, `files` and `writer` modules, the only places with `unsafe` (ADR-0011).
pub mod control;
pub mod decode;
pub mod icon;

/// What the agent needs from Windows beyond Slint (AGT-01, ADR-0019).
#[cfg(all(windows, feature = "ui"))]
#[allow(unsafe_code)]
pub mod ui;

/// The update notice's one HTTPS request through WinHTTP (UPD-00, ADR-0028).
#[cfg(all(windows, feature = "ui"))]
#[allow(unsafe_code)]
pub mod net;

/// Handle-based file checks, security descriptors and CNG hashing (WRT-01).
#[cfg(all(windows, any(feature = "ui", feature = "writer")))]
#[allow(unsafe_code)]
pub mod files;

/// The hosts writer's Windows side (WRT-01, ADR-0023).
#[cfg(all(windows, feature = "writer"))]
#[allow(unsafe_code)]
pub mod writer;

#[cfg(windows)]
#[allow(unsafe_code)]
mod sys;

#[cfg(windows)]
#[allow(unsafe_code)]
mod svc;

/// The agent–service named pipe (SVC-02, ADR-0016 rule 3, FX-17).
#[cfg(windows)]
#[allow(unsafe_code)]
pub mod pipe;

#[cfg(windows)]
pub use sys::{Config, Error, Input, Session, build, dnscache_pid, windows_build};

/// The detector service's side of the SCM (SVC-01).
#[cfg(windows)]
pub mod service {
    pub use crate::svc::{Service, dispatch};
}

#[cfg(test)]
mod tests;
