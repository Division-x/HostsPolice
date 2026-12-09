# AGT-02: Minimal settings window

- **Status:** In progress
- **Owner:** Division-x
- **Type:** Product (Phase 2)

## Objective
A native settings window with language, sound (F-18), popup or native notification (F-11) and start at logon (F-10), saved in AppData (F-31).

## Context
Owner decision 2026-12-08: minimal settings in Phase 2; the hosts editor stays in Phase 3.

## Related requirements / ADRs
F-10, F-11, F-18, F-30, F-31 / ADR-0012, ADR-0019 (DEP-02), ADR-0022

## Constraints
The settings file holds preferences only: no hostnames, mutes, history, SIDs or paths (ADR-0012; test). A missing or corrupt file falls back to defaults and is not overwritten silently. Native notifications only if FX-19 found a way. The settings window says that Do Not Disturb turned on by hand is not detected by the custom popup and that native notifications respect it (T-03, owner 2026-12-08).

## Dependencies
AGT-01, FX-19

## Expected artifacts
Changes to the agent crate.

## Acceptance criteria
- [x] Settings persist across restarts in the user's AppData; one config per user.
- [x] Corrupt or unknown-version config: defaults used, the user told, original kept (negative tests).
- [x] Strings in English and Spanish; keyboard and screen-reader access.
- [x] Lab battery GUI check extended.

## Results
ADR-0022 (owner, 2026-12-09); lab evidence in [experiments/AGT-02](../../experiments/AGT-02/README.md) (C-46). Found and filed: A11Y-01.

## Definition of Done
See `AGENTS.md` → Definition of Done.
