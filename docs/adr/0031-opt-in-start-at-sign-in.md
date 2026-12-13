# ADR-0031: The installer offers "Start HostsPolice at sign-in, for every user", off by default

- **Status:** Accepted (owner, 2026-12-13)
- **Date:** 2026-12-13
- **Decision owner:** project owner (Accepted needs the project owner)
- **Related requirements:** OD-02, ADR-0022 §3
- **Related experiments / work items:** INS-05, INS-04
- **Supersedes:** ADR-0025 §6, second bullet ("The MSI registers **no** sign-in entry"), for the
  case where the user asks for one. Nothing else of ADR-0025.
- **Superseded by:** —

## Context
The owner, 2026-12-13, asked for a way to have HostsPolice always running, at the user's request.
The part that watches is already a service that always runs. The tray app cannot be a service,
because a service cannot show an icon or a window in a user's session. It can be started at every
sign-in, and today only each user can turn that on, in the settings (ADR-0022 §3). The owner chose
a checkbox in the installer (recorded as OD-25).

## Decision
1. **Checkbox.** On a first install with the UI, one dialog before the install says what will
   happen, and offers **"Start HostsPolice at sign-in, for every user"**, unticked. The buttons
   are Install and Cancel. A silent install takes `AUTOSTART=1`.
2. **How: Active Setup, not HKLM `Run`.** When ticked, the MSI writes one Active Setup entry
   under `HKLM\SOFTWARE\Microsoft\Active Setup\Installed Components\{9D0A9865-…}`. Windows runs
   its `StubPath` once per user, at that user's next sign-in, as that user, before the shell
   starts. The stub runs `reg.exe add HKCU\…\Run /v hostspd-agent`, which is the user's own
   switch, the very value the settings window writes. So:
   - the agent starts at that sign-in and every later one, not elevated (ADR-0016 rule 2);
   - each user can still turn it off in the settings, and Active Setup does not turn it back on
     (it runs once per user and version);
   - no machine-wide `Run` entry that a user could not turn off (ADR-0025's reason to refuse one
     still holds).
3. **Upgrade** keeps the choice: a registry search finds the entry the previous version wrote and
   sets `AUTOSTART`. **Uninstall** removes the entry. Per-user `Run` values stay behind, as
   ADR-0025's consequences already say; they point to a file that no longer exists, and Windows
   skips them.
4. `installer/check_msi.py` refuses any other registry write, a changed stub, or an entry that is
   not conditional on `AUTOSTART`.
5. The dialog is English only, like the rest of the MSI (`Language="1033"`). A Spanish dialog is
   later work.

## Alternatives
- **HKLM `Run`:** starts the agent for every user, and a standard user cannot turn it off.
  Refused.
- **A service that runs the tray app:** impossible. A service runs in session 0, with no access
  to the user's desktop.
- **WiX's UI extension (WixUI dialogs):** a new dependency (ADR-0010) and a full wizard for one
  checkbox. One dialog written in core WiX does the job.

## Consequences
- The double-click install shows one small dialog. Users who do not tick the box get today's
  behaviour.
- The installing user's own `Run` value is written at their next sign-in, not at once. ADR-0030
  already starts the agent after the install.

## Security implications
Nothing runs elevated: Active Setup runs the stub as the signed-in user, and the stub only writes
that user's `HKCU`. The table check keeps the stub and its key exact on every build.

## Validation requirements
INS-05's lab run passes:
- after a silent install with `AUTOSTART=1`, a new sign-in starts the agent as that user, not
  elevated;
- after the user turns the switch off, a later sign-in does not start it;
- a double-click install with the box ticked registers the entry, and with it unticked it does
  not;
- uninstall removes the entry.
