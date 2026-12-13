# INS-04: Start the tray app after install; app icon in Start and Installed apps

- **Status:** In review
- **Owner:** Division-x
- **Type:** Installer

## Objective
Owner, 2026-12-13, on v0.1.1: after the install nothing runs, and the Start menu entry has no
icon. Fix both ([ADR-0030](../../docs/adr/0030-launch-after-install-and-app-icon.md)).

## Dependencies
INS-01, ADR-0030 Accepted.

## Acceptance criteria
- [x] The MSI uses `assets/icons/app.ico` for the Start menu shortcut and Installed apps.
- [x] One custom action starts the agent through `explorer.exe` from the UI sequence after an
      interactive first install only; `check_msi.py` refuses other launches (self-test mutations).
- [x] Lab: after a full-UI install by an administrator, the agent runs as that user, not elevated,
      in their session; the same for a standard user's install with an administrator's approval.
- [x] Lab: the Start menu and Installed apps show the HostsPolice icon.
- [x] Silent installs start nothing (run2 C; CI-03 smoke).

Evidence: [experiments/INS-04](../../experiments/INS-04/README.md), C-63.

## Definition of Done
See `AGENTS.md` → Definition of Done.
