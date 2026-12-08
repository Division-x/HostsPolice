# CORE-03: Presentation model in the core crate

- **Status:** In review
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
- [x] One visible popup at a time (F-12); detections aggregated by hostname with counts (F-13).
- [x] A dismissed hostname reappears on its next resolution (F-14); per-hostname mutes of 5/15/30/60 min or session (F-15); global mute (F-16); no permanent exclusion exists in the model (F-19).
- [x] History holds at most 100 events, oldest dropped, memory only (F-20, R-08).
- [x] Every F-21 reset (logon/logoff, lock, suspend, hibernate, agent restart, service restart, shutdown, reboot) clears the mutes; one test per reset.
- [x] Loopback and null addresses (F-01) and the evidence class (F-04) are carried to the view; `Inferred` is never shown as `Confirmed` (negative test).

## Result
`crates/core/src/view.rs`: `View` with `detect`, `popup`, `dismiss`, `mute`/`unmute`, `set_global_mute`, `reset(Reset)` and `history`. Bounds: 100 history entries, 100 queued hostnames (overflow counted), 256 mutes (a new one beyond that is refused). Choices the ADRs leave open:
- An aggregated popup shows its latest detection's class and addresses, so an `Inferred` after a `Confirmed` shows `Inferred`.
- History records muted detections too, flagged `muted`.
- The global mute stops new popups; popups already queued stay.
- A reset clears mutes only; the queue and history stay until the agent ends. An agent restart is a new `View`.
- Mapping SCM transitions to `Reset` is left to SVC-02/AGT-01.

## Definition of Done
See `AGENTS.md` → Definition of Done.
