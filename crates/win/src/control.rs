//! SCM controls for the detector service (SVC-01), platform-independent so the mapping is tested
//! on Linux. Codes from `winsvc.h`, `winuser.h` (`PBT_*`) and `wtsapi32.h` (`WTS_*`).

pub const STOP: u32 = 0x1;
pub const INTERROGATE: u32 = 0x4;
pub const SHUTDOWN: u32 = 0x5;
pub const POWEREVENT: u32 = 0xD;
pub const SESSIONCHANGE: u32 = 0xE;

/// A control the SCM sent. `Interrogate` only asks for the current status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Stop,
    Shutdown,
    Interrogate,
    Power(Power),
    /// The change and its session ID (`None` if the SCM sent no notification data).
    Session(SessionChange, Option<u32>),
}

/// `SERVICE_CONTROL_POWEREVENT` event types (`PBT_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Power {
    /// `PBT_APMSUSPEND`
    Suspend,
    /// `PBT_APMRESUMEAUTOMATIC`: every resume.
    ResumeAutomatic,
    /// `PBT_APMRESUMESUSPEND`: a resume a user started; follows `ResumeAutomatic`.
    ResumeSuspend,
    /// `PBT_APMPOWERSTATUSCHANGE`: AC/battery change.
    PowerStatus,
    /// `PBT_POWERSETTINGCHANGE` or another type.
    Other(u32),
}

/// `SERVICE_CONTROL_SESSIONCHANGE` event types (`WTS_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionChange {
    ConsoleConnect,
    ConsoleDisconnect,
    RemoteConnect,
    RemoteDisconnect,
    Logon,
    Logoff,
    Lock,
    Unlock,
    Other(u32),
}

/// Maps a control code and its event type. `None`: not a control the service accepts.
pub fn control(code: u32, event_type: u32, session: Option<u32>) -> Option<Control> {
    Some(match code {
        STOP => Control::Stop,
        SHUTDOWN => Control::Shutdown,
        INTERROGATE => Control::Interrogate,
        POWEREVENT => Control::Power(match event_type {
            0x4 => Power::Suspend,
            0x12 => Power::ResumeAutomatic,
            0x7 => Power::ResumeSuspend,
            0xA => Power::PowerStatus,
            t => Power::Other(t),
        }),
        SESSIONCHANGE => Control::Session(
            match event_type {
                0x1 => SessionChange::ConsoleConnect,
                0x2 => SessionChange::ConsoleDisconnect,
                0x3 => SessionChange::RemoteConnect,
                0x4 => SessionChange::RemoteDisconnect,
                0x5 => SessionChange::Logon,
                0x6 => SessionChange::Logoff,
                0x7 => SessionChange::Lock,
                0x8 => SessionChange::Unlock,
                t => SessionChange::Other(t),
            },
            session,
        ),
        _ => return None,
    })
}
