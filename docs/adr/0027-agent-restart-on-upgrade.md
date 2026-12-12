# ADR-0027: The agent restarts itself when its executable is replaced

- **Status:** Proposed
- **Date:** 2026-12-12
- **Decision owner:** project owner (Accepted needs the project owner)
- **Related requirements:** P-07, F-45
- **Related experiments / work items:** INS-03, LAB-014
- **Supersedes:** —
- **Superseded by:** —

## Context
LAB-014 run5 and run6 (C-58) upgraded the MSI while agents ran in two sessions:
- Windows Installer moved the in-use `hostspd-agent.exe` aside and installed the new one, with
  exit 0 and no restart pending.
- The agents kept running the old code until their user signed in again.

ADR-0025 §6 expected the Restart Manager to close them, and asked for a follow-up if it did not.
ADR-0020 rule 3 assumed that an agent and a service of different versions can only come from a
broken install.

The owner decided on 2026-12-12: **an update must restart the agent** (INS-03).

## Decision
1. Every 5 s the agent reads the identity of the executable it started from: the volume serial
   number and file index (`GetFileInformationByHandle`), through a handle that only reads
   attributes, shares everything and is closed at once. Times and size are not used. NTFS
   tunnelling gives a new file of the same name the old creation time, and in LAB-014 run7 an
   upgraded agent was not told apart by creation time, write time and size.
2. **Replaced:** if the path holds another file, and that file stays unchanged for 10 s, the
   install has finished. The agent then:
   - quits its event loop and removes its windows and tray icon;
   - releases the session's single-instance mutex;
   - starts the executable at the same path with the same arguments, without a one-off `--show`;
   - exits.
   The new agent starts as the same user, in the same session, with the same token, because the
   old agent starts it.
3. **Unsaved edits:** the restart waits while the hosts editor holds unsaved edits or a save is
   running, so unsaved edits are never lost and a save is never cut. An open editor with nothing
   unsaved does not hold it: it reopens closed after the restart. LAB-014 run8: both agents had
   their editor open after a save, and an "editor open" hold kept them on the old code.
4. **Missing:** if the path stays empty for 2 minutes, the agent takes it as an uninstall and
   exits, with the same hold. An upgrade empties it only for the seconds between removing the old product and
   installing the new one.
5. **Same file:** if the original file comes back, as in an installer rollback, nothing happens.
6. **Restart Manager:** the agent also lets Windows Installer close it and start it again, for
   any install that must replace its executable in place (a repair, or an upgrade that cannot
   move it aside):
   - at start it calls `RegisterApplicationRestart` with its arguments, without a one-off
     `--show`, and with no restart after a crash, a hang or a reboot;
   - its hidden tray window answers `WM_QUERYENDSESSION` with yes, and quits on `WM_ENDSESSION`.
   LAB-014 run9 and run10: a repair with the agents running from the installed executable
   (Windows Installer events 1025, "file in use", and 1038, "requires a system restart") lost
   the lab's network connection twice, at the same step. Point 2 covers the cases where the
   Restart Manager does not act.
   Limit: an install that closes the agent this way does not ask about unsaved edits in the
   editor.
7. The decision is a platform-independent state machine (`crates/agent/src/upgrade.rs`) with
   unit tests. The agent only feeds it observations. The Windows calls are
   safe functions in `hostspd-win`: `files::File::identity`, on the existing handle wrapper, and
   `ui::register_restart` (windows-sys feature `Win32_System_Recovery`, declarations only). No
   new crate.

## Alternatives
- **Restart Manager** (`RegisterApplicationRestart`, closing on `WM_ENDSESSION`): it depends on
  how msiexec is run (UI level, `MSIRESTARTMANAGERCONTROL`), and run5 shows that the silent upgrade
  did not close the agents. Restarting into another user's session from the installer's SYSTEM
  context is also outside what we have measured.
- **The service refuses old agents:** this tells the user, but restarts nothing. It stays the
  fallback that ADR-0020 rule 3 already gives ("service unavailable").
- **Restart only on the next sign-in:** this is what happens today, and the owner rejected it.

## Evidence
- LAB✓: LAB-014 run5/run6 (C-58): running agents keep their PIDs across an upgrade, and the file
  on disk is the new one.
- DOC: Windows lets a running image be renamed, which is how Windows Installer replaces it.

## Consequences
- After an upgrade, every agent runs the new code within about 15 s, except where the editor
  holds unsaved edits: there, once they are saved or dropped.
- After an uninstall, the agents leave within about 2 minutes, on their own.
- A repair that rewrites the executable also restarts the agents, which is harmless.

## Security implications
- The agent starts only the file at its own installed path. The protected folder (ADR-0023 §1,
  ADR-0025 §4) is what makes that file trustworthy, as it already is for a sign-in start. Nothing
  new is elevated, and no argument comes from outside the agent's own command line.

## Validation requirements
- Unit tests for the state machine: stay, restart once stable, the upgrade gap, exit when gone,
  unsaved edits holding the restart and the exit, the original file back.
- LAB-014's upgrade step: after the upgrade, every user's agent has a new PID, runs from the
  installed path, and started after the upgrade. Its uninstall step: the agents exit on their own
  within the grace period.
