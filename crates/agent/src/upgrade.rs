//! INS-03 (ADR-0027): what the agent does when its own executable changes on disk.
//!
//! An MSI upgrade puts a new `hostspd-agent.exe` in place while the old one runs (Windows
//! Installer moves the in-use file aside; LAB-014 run5). An uninstall removes it. The agent looks
//! at the file every [`POLL`] and feeds what it sees here:
//! - the same file it started from: stay;
//! - another file, seen unchanged for [`STABLE_MS`]: restart into it (the install has finished
//!   writing it), unless the editor holds unsaved edits or a save is running, then once it does not;
//! - no file for [`GONE_MS`]: exit (uninstalled), with the same hold. An upgrade leaves the path empty only for the
//!   seconds between removing the old product and installing the new one.
//!
//! Platform-independent; every call takes `now_ms`. The identity is whatever the caller can read
//! of the file (on Windows: its volume and file index, ADR-0027).

use std::time::Duration;

/// How often the agent looks at its executable.
pub const POLL: Duration = Duration::from_secs(5);
/// How long a new file must stay the same before the agent restarts into it.
pub const STABLE_MS: u64 = 10_000;
/// How long the file may be missing before the agent takes it as an uninstall and exits.
pub const GONE_MS: u64 = 120_000;

/// What the agent does after a look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Stay,
    Restart,
    Exit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase<I> {
    Same,
    /// Another file since `since`.
    New {
        id: I,
        since: u64,
    },
    /// No file since `since`.
    Missing {
        since: u64,
    },
}

/// The watch over the agent's own executable.
#[derive(Debug)]
pub struct Watch<I> {
    start: I,
    phase: Phase<I>,
}

impl<I: Clone + Eq> Watch<I> {
    /// `start`: the identity of the file this process was started from.
    pub fn new(start: I) -> Self {
        Self {
            start,
            phase: Phase::Same,
        }
    }

    /// One look: `seen` is the file's identity now (`None`: no file), `hold` whether the hosts
    /// editor has unsaved edits or a save running (a restart or exit waits for it).
    pub fn look(&mut self, seen: Option<I>, hold: bool, now_ms: u64) -> Action {
        self.phase = match (seen, &self.phase) {
            (Some(id), _) if id == self.start => Phase::Same,
            (Some(id), Phase::New { id: was, since }) if id == *was => {
                Phase::New { id, since: *since }
            }
            (Some(id), _) => Phase::New { id, since: now_ms },
            (None, Phase::Missing { since }) => Phase::Missing { since: *since },
            (None, _) => Phase::Missing { since: now_ms },
        };
        match self.phase {
            Phase::Same => Action::Stay,
            Phase::New { since, .. } if now_ms.saturating_sub(since) >= STABLE_MS && !hold => {
                Action::Restart
            }
            Phase::New { .. } => Action::Stay,
            Phase::Missing { since } if now_ms.saturating_sub(since) >= GONE_MS && !hold => {
                Action::Exit
            }
            Phase::Missing { .. } => Action::Stay,
        }
    }
}

/// The arguments for the restarted agent: this run's, without a one-off `--show <surface>`.
pub fn restart_args(args: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(args.len());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--show" {
            it.next();
        } else {
            out.push(a.clone());
        }
    }
    out
}

/// The arguments as one command line (`RegisterApplicationRestart`): an argument with a space or
/// a quote is quoted. Our arguments are flags, a language and a settings path.
pub fn command_line(args: &[String]) -> String {
    args.iter()
        .map(|a| {
            if a.is_empty() || a.contains([' ', '\t', '"']) {
                format!("\"{}\"", a.replace('"', "\\\""))
            } else {
                a.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_file_stays() {
        let mut w = Watch::new(1);
        for t in [0, 5_000, 1_000_000] {
            assert_eq!(w.look(Some(1), false, t), Action::Stay);
        }
    }

    #[test]
    fn a_new_file_restarts_once_it_is_stable() {
        let mut w = Watch::new(1);
        assert_eq!(w.look(Some(2), false, 0), Action::Stay);
        assert_eq!(w.look(Some(2), false, STABLE_MS - 1), Action::Stay);
        assert_eq!(w.look(Some(2), false, STABLE_MS), Action::Restart);
    }

    #[test]
    fn a_file_still_changing_restarts_the_wait() {
        let mut w = Watch::new(1);
        w.look(Some(2), false, 0);
        assert_eq!(w.look(Some(3), false, STABLE_MS), Action::Stay);
        assert_eq!(w.look(Some(3), false, 2 * STABLE_MS - 1), Action::Stay);
        assert_eq!(w.look(Some(3), false, 2 * STABLE_MS), Action::Restart);
    }

    #[test]
    fn an_upgrade_gap_then_the_new_file_restarts_not_exits() {
        // RemoveExistingProducts empties the path for a few seconds, then the new file lands.
        let mut w = Watch::new(1);
        assert_eq!(w.look(None, false, 0), Action::Stay);
        assert_eq!(w.look(None, false, 20_000), Action::Stay);
        assert_eq!(w.look(Some(2), false, 25_000), Action::Stay);
        assert_eq!(w.look(Some(2), false, 25_000 + STABLE_MS), Action::Restart);
    }

    #[test]
    fn a_missing_file_exits_after_the_grace() {
        let mut w = Watch::new(1);
        assert_eq!(w.look(None, false, 1_000), Action::Stay);
        assert_eq!(w.look(None, false, 1_000 + GONE_MS - 1), Action::Stay);
        assert_eq!(w.look(None, false, 1_000 + GONE_MS), Action::Exit);
    }

    #[test]
    fn unsaved_edits_hold_the_restart_until_saved_or_dropped() {
        let mut w = Watch::new(1);
        w.look(Some(2), true, 0);
        assert_eq!(w.look(Some(2), true, STABLE_MS * 100), Action::Stay);
        assert_eq!(
            w.look(Some(2), false, STABLE_MS * 100 + 5_000),
            Action::Restart
        );
    }

    #[test]
    fn unsaved_edits_hold_the_exit_too() {
        let mut w = Watch::new(1);
        w.look(None, true, 0);
        assert_eq!(w.look(None, true, GONE_MS * 2), Action::Stay);
        assert_eq!(w.look(None, false, GONE_MS * 2 + 5_000), Action::Exit);
    }

    #[test]
    fn the_original_file_back_cancels_the_restart() {
        // A rollback restores the very file the agent runs from.
        let mut w = Watch::new(1);
        w.look(Some(2), false, 0);
        assert_eq!(w.look(Some(1), false, STABLE_MS), Action::Stay);
        assert_eq!(w.look(Some(1), false, STABLE_MS * 3), Action::Stay);
    }

    #[test]
    fn command_line_quotes_what_needs_it() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(command_line(&a(&["--lang", "es"])), "--lang es");
        assert_eq!(
            command_line(&a(&["--settings", "C:\\a b\\s.ini"])),
            "--settings \"C:\\a b\\s.ini\""
        );
        assert_eq!(command_line(&a(&[])), "");
    }

    #[test]
    fn restart_drops_a_one_off_show() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            restart_args(&a(&["--show", "editor", "--lang", "es"])),
            a(&["--lang", "es"])
        );
        assert_eq!(
            restart_args(&a(&["--settings", "x.ini"])),
            a(&["--settings", "x.ini"])
        );
        assert_eq!(restart_args(&a(&["--show"])), Vec::<String>::new());
    }
}
