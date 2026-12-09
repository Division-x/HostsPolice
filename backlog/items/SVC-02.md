# SVC-02: Service: per-session routing and hosts change notice

- **Status:** Done
- **Owner:** Division-x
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
- [x] Client identity from the token only; a client never receives another `(SID, session)` (negative tests; FX-06-style lab run with two sessions, 0 leaks).
- [x] A detection with no connected agent for its session is dropped and counted, never queued for later delivery to someone else.
- [x] `hosts` changes are announced to every connected agent without content (F-02, ADR-0012).
- [x] LAB-004 still PASS with the pipe server active.
- [x] Battery smoke check extended to connect a client and receive its own test detection.

## Result
- Server end in `hostspd_win::pipe` (pipe `hostspd-detector`, FX-17's DACL, owner, first-instance and remote-reject flags; identity from the identification-level token). Routing in `crates/service/src/route.rs`: one bounded queue per connection, one connection per `(SID, session)`, at most 64; no agent → dropped and counted; full queue → dropped, counted, `Dropped` sent; `EventsLost` and `HostsChanged` to every agent, without content. Unit tests over a fake pipe end, negative cases included.
- Lab: [experiments/SVC-02](../../experiments/SVC-02/README.md) run 4, 38/38, 0 leaks (two users × sessions 0 and 1 plus the owner; SYSTEM refused); C-44.
- LAB-004 run 3 PASS with the pipe server active ([experiments/LAB-004](../../experiments/LAB-004/README.md)), on 26300.10248 after FX-20 validated it.
- Battery: new smoke check `agent pipe (SVC-02)` (owner, no foreign instance, own detection, `hosts-changed`).

## Definition of Done
See `AGENTS.md` → Definition of Done.
