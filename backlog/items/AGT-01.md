# AGT-01: Per-session agent: tray, popup, history, EN/ES

- **Status:** In progress
- **Owner:** Division-x
- **Type:** Product (Phase 2)

## Objective
The unprivileged per-session agent of ADR-0016: tray icon and menu, custom popup, history, mutes, in English and Spanish.

## Context
Shows what CORE-03 decides, fed by SVC-02 over IPC-01, drawn with DEP-02's choice.

## Related requirements / ADRs
P-04..P-06, F-01, F-03, F-04, F-10..F-21, R-08 / ADR-0004, ADR-0012, ADR-0016, DEP-02's ADR

## Constraints
No privileges, no elevation, no network. Verifies the service end of the pipe (FX-17) before trusting it. Process names (F-03) only for PIDs in its own session. Nothing about detections written to disk. In Phase 2 start-at-logon is registered by a lab script; the installer is Phase 4. F-17 (T-03, owner 2026-12-08): the popup stays quiet during a focus session (`FocusSessionManager`) and while `SHQueryUserNotificationState` reports busy, D3D full-screen or presentation mode; no undocumented signal.

## Dependencies
DEP-02, CORE-03, IPC-01, SVC-02, ART-01

## Expected artifacts
An agent binary crate.

## Acceptance criteria
- [x] Tray icon with states (ART-01), menu with global mute (F-16), history (F-20), settings, exit.
- [x] Custom popup: one at a time, aggregated, stays until dismissed, per-hostname mute menu (F-11..F-15); `Confirmed` and `Inferred` look different (F-04).
- [x] Every visible string exists in English and Spanish (test); language follows the Windows display language unless set.
- [x] Service unavailable or events lost is shown as a degraded state, never as silence.
- [x] Keyboard and screen-reader access for popup and menu.
- [x] Lab battery GUI check added (ADR-0017 rule 11); resource use within OD-14 (128 MB, 3 % idle CPU).

## Results
Agent crate `crates/agent`, lab evidence in [experiments/AGT-01](../../experiments/AGT-01/README.md).
The settings item of the menu is shown disabled until AGT-02 (owner, 2026-12-09).

## Definition of Done
See `AGENTS.md` → Definition of Done.
