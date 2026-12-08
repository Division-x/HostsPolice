# CORE-03: Presentation model in the core crate

- **Status:** In progress
- **Owner:** Division-x
- **Type:** Product (Phase 2)

## Objective
The platform-independent state the agent shows: detection queue, aggregation, popup choice, mutes, history and their resets, tested on Linux.

## Context
F-11..F-21 are rules about what the user sees, not about Windows. Keeping them in `hostspd-core` means CI proves them (ADR-0017).

## Related requirements / ADRs
F-01, F-04, F-12..F-16, F-19..F-21, R-08 / ADR-0004, ADR-0011, ADR-0012

## Constraints
No I/O, no clock reads (time is passed in), no persistence. Bounded everything.

## Dependencies
—

## Expected artifacts
A module in `crates/core` with unit and property tests.

## Acceptance criteria
- [ ] One visible popup at a time (F-12); detections aggregated by hostname with counts (F-13).
- [ ] A dismissed hostname reappears on its next resolution (F-14); per-hostname mutes of 5/15/30/60 min or session (F-15); global mute (F-16); no permanent exclusion exists in the model (F-19).
- [ ] History holds at most 100 events, oldest dropped, memory only (F-20, R-08).
- [ ] Every F-21 reset (logon/logoff, lock, suspend, hibernate, agent restart, service restart, shutdown, reboot) clears the mutes; one test per reset.
- [ ] Loopback and null addresses (F-01) and the evidence class (F-04) are carried to the view; `Inferred` is never shown as `Confirmed` (negative test).

## Definition of Done
See `AGENTS.md` → Definition of Done.
