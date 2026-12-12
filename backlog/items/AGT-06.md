# AGT-06: Show the product name HostsPolice in the agent

- **Status:** In progress
- **Owner:** Division-x
- **Type:** Feature

## Objective
Show the name the owner chose (OD-02) wherever the user sees one in the agent: the window titles,
the tray tooltip, the cards and the notification display name. Internal names stay `hostspd`
(ADR-0025 §3).

## Context
`crates/agent/src/text.rs` has `app_name: "hostspd"` in both the EN and ES tables, and ADR-0022
registers the AUMID `hostspd.agent` with `DisplayName` = `hostspd`.

## Dependencies
ADR-0025 Accepted (INS-00).

## Acceptance criteria
- [ ] EN and ES show HostsPolice in the windows, tooltip and cards; the AUMID key's `DisplayName`
      is HostsPolice, and the AUMID itself is unchanged.
- [ ] Tests updated; battery PASS.

## Definition of Done
See `AGENTS.md` → Definition of Done.
