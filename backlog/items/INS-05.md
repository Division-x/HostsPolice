# INS-05: Installer option "Start HostsPolice at sign-in, for every user"

- **Status:** In review
- **Owner:** Division-x
- **Type:** Installer

## Objective
Owner, 2026-12-13 (OD-25): the user can ask, while installing, for HostsPolice to always run.
[ADR-0031](../../docs/adr/0031-opt-in-start-at-sign-in.md).

## Dependencies
INS-04, ADR-0031 Accepted.

## Acceptance criteria
- [x] A first install with the UI shows one dialog with the checkbox, unticked; `AUTOSTART=1` on
      silent installs.
- [x] Ticked: one Active Setup entry whose stub writes the user's own `Run` value; an upgrade
      keeps it, an uninstall removes it. `check_msi.py` refuses anything else (self-test).
- [x] Lab: silent install with `AUTOSTART=1`, then a new sign-in starts the agent as that user,
      not elevated; after the user turns it off, the next sign-in does not.
- [x] Lab: a double-click install with the box ticked registers the entry; unticked, it does not.
- [x] Lab: uninstall removes the entry.

Evidence: [experiments/INS-05](../../experiments/INS-05/README.md), C-64 (runs 3 and 4 PASS).

## Definition of Done
See `AGENTS.md` → Definition of Done.
