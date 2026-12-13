# ADR-0030: The MSI starts the tray app after an interactive install, and shows the app icon

- **Status:** Accepted (owner, 2026-12-13)
- **Date:** 2026-12-13
- **Decision owner:** project owner (Accepted needs the project owner)
- **Related requirements:** OD-02, OD-22, invariant 5
- **Related experiments / work items:** INS-04, INS-01, LAB-014, CI-03
- **Supersedes:** ADR-0025 §6, first bullet ("The MSI does **not** start the agent"), and its
  consequence "Users start the agent from Start once". Nothing else of ADR-0025.
- **Superseded by:** —

## Context
The owner installed v0.1.1 (2026-12-13). Nothing started, and the Start menu showed HostsPolice
with Windows' blank program icon. ADR-0025 §6 kept the MSI from starting the agent, because the
install runs elevated and outside the user's session: started from the installer, the agent
could run elevated, which ADR-0016 rule 2 forbids. `assets/icons/app.ico` (ART-01) existed,
marked "future installer", but the MSI never used it.

## Decision
1. **Icon.** The MSI carries `app.ico` in its Icon table. The Start menu shortcut uses it, and so
   does the entry in Installed apps (`ARPPRODUCTICON`).
2. **Start after install.** One custom action, `LaunchAgent`, runs
   `"[WindowsFolder]explorer.exe" "[#AgentExe]"`:
   - in the **UI sequence**, after `ExecuteAction`: it runs in the `msiexec` the user started,
     not in the elevated installer service, and only once the install succeeded;
   - only when `NOT Installed AND NOT WIX_UPGRADE_DETECTED`, that is on a first install.
     A silent install has no UI sequence and starts nothing. Repairs, upgrades and uninstall
     start nothing either. On upgrade, running agents restart themselves (ADR-0027).
   - **Through the shell, never directly:** a new `explorer.exe` hands the launch to the shell
     already running in the user's session and exits. The agent then runs with the shell's
     token: the signed-in user, not elevated, in their session.
3. No sign-in entry. Starting at sign-in stays the user's switch (ADR-0025 §6, ADR-0022 §3).
4. `installer/check_msi.py` refuses any other launch: a custom action that runs the agent
   directly, or one in the elevated execute sequence, or one that also runs on upgrades.

## Alternatives
- **Run the agent directly from the custom action:** it would inherit the installer's token,
  which can be elevated. Refused (invariant 5, ADR-0016 rule 2).
- **A "Launch HostsPolice" checkbox on a WiX UI exit dialog:** needs the WixToolset.UI extension,
  a new dependency (ADR-0010), and a dialog sequence. It does not give more than this does.
- **Turn on start at sign-in by default:** a separate decision about the user's switch, not made
  here.

## Evidence
INS-04's lab run (`experiments/INS-04/`): what the custom action starts, as which user, at which
integrity level and in which session. The run covers an administrator's install and a standard
user's install with an administrator's approval, plus the icon in Start and Installed apps.

## Consequences
- After a double-click install, the tray icon appears without looking for the app.
- A standard user who installs with an administrator's credentials gets the agent as themselves.
  The shell hands the launch to its own session's user.

## Security implications
The one new path that starts a process from the installer goes through the user's shell, so the
agent never inherits the installer's elevation. The table check keeps it that way on every build.

## Validation requirements
INS-04's lab run passes: the agent runs as the installing user, not elevated, in their session,
in both cases above. LAB-014 and CI-03 still pass, since their silent installs start nothing.
