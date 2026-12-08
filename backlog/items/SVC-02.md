# SVC-02: Service: per-session routing and hosts change notice

- **Status:** Blocked (IPC-01, FX-17)
- **Owner:** —
- **Type:** Product (Phase 2)

## Objective
The detector service serves the IPC-01 protocol on the ADR-0016 pipe, routes each detection only to the agent of its `(SID, session)`, and announces `hosts` file changes (F-02).

## Context
In Phase 1 the service's only output is the lab sink. The sink stays as a lab feature.

## Related requirements / ADRs
F-02, F-21, R-03, R-07, invariant 4 / ADR-0016, IPC-01

## Constraints
Bounded per-client queues; a slow or absent agent drops with a counter and never blocks ETW. The pipe and the watcher never touch the resolution path.

## Dependencies
IPC-01, FX-17

## Expected artifacts
Changes to `crates/service`; lab checks in `testing/lab/battery.ps1`.

## Acceptance criteria
- [ ] Client identity from the token only; a client never receives another `(SID, session)` (negative tests; FX-06-style lab run with two sessions, 0 leaks).
- [ ] A detection with no connected agent for its session is dropped and counted, never queued for later delivery to someone else.
- [ ] `hosts` changes are announced to every connected agent without content (F-02, ADR-0012).
- [ ] LAB-004 still PASS with the pipe server active.
- [ ] Battery smoke check extended to connect a client and receive its own test detection.

## Definition of Done
See `AGENTS.md` → Definition of Done.
