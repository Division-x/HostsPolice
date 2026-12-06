# ADR-0007: Process architecture

- **Status:** Superseded by ADR-0016 (2026-12-06)
- **Date:** 2026-12-04
- **Decision owner:** project owner
- **Related requirements:** R-07, R-09, F-41, F-42, F-43
- **Related experiments / work items:** FX-07, FX-06, FX-08
- **Supersedes:** —
- **Superseded by:** [ADR-0016](0016-process-architecture-and-service-identity.md)

## Context
The reports disagree (X-03). A service implies a per-machine MSI (T-01).

## Decision
**No architecture is chosen.** Candidates kept open:

| ID | Shape | Hinges on |
|---|---|---|
| A1 | One unprivileged tray process | C-25: can a standard user consume the provider? (expected: no) |
| A2 | Unprivileged tray/monitor + on-demand elevated hosts writer (UAC per save) | Same as A1 |
| A3 | Least-privilege Windows service (ETW consumer, attribution, per-session routing; never writes hosts) + unprivileged per-session tray + on-demand elevated writer | C-24 (LocalService enough?), C-22 |

Rejected outright: a permanently elevated UI process; injection/hooking/drivers/DNS proxies (A5).
Undocumented Event Log channel approach (A4): rejected unless ADR-0012 is superseded.

Whichever wins, it must satisfy: the elevated writer accepts typed operations only and never
paths or commands; nothing in the monitor sits on the resolution path; IPC (if any) authenticates
the client by token, SID and session.

## Alternatives
See table and research: llm-01 §H, llm-02 §H, llm-03 §H.

## Evidence
None experimental yet.

## Consequences
The workspace layout stays provisional (ADR-0011).

## Security implications
A3 adds IPC and a resident privileged component; A1/A2 avoid both if feasible.

## Validation requirements
FX-07 result, then a new ADR choosing one candidate after GO.

## Conditions for reconsideration
N/A until decided.
