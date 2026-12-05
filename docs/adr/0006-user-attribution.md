# ADR-0006: User and session attribution

- **Status:** Conditional
- **Date:** 2026-12-04
- **Decision owner:** project owner
- **Related requirements:** R-03, F-03
- **Related experiments / work items:** FX-05, FX-06, FX-07
- **Supersedes:** —
- **Superseded by:** —

## Context
R-03: events not reliably attributable to the current user are discarded. The reports propose
two mechanisms (X-02) and warn that the ETW identity may be the emitter's (svchost/Dnscache), not
the requester's (C-22).

## Decision (conditional)
Experiments evaluate, in this order:
1. ETW extended data requested at enable time: user SID, terminal-services session ID, Process
   Start Key. The process key is `(Process Start Key, PID)`, never PID alone.
2. Only as a comparison: after-the-fact `OpenProcess`/`OpenProcessToken` with creation-time checks.
   It is race-prone for short-lived processes (llm-02 §F, llm-03 §F.2).

Proposed rule: a monitoring instance is bound to one `(user SID, session ID)`. An event is
delivered only if both match. Elevated processes of the same user (same SID and session) count.
Other users, `runas` as another user, service identities (SYSTEM, LocalService, NetworkService),
events emitted inside the Dnscache service, and any event with a missing or ambiguous identity
are discarded before classification.

## Alternatives
Time-window correlation between processes (rejected by all reports). Trusting a SID/PID sent by a
client (rejected).

## Evidence
C-04 DOC, C-22 3P/HYP, C-28 HYP. No lab evidence yet.

## Consequences
Lab needs a second interactive test account (LAB-002). RDP cases cannot be tested on the current
lab (Windows 11 Home: no inbound RDP).

## Security implications
This is the cross-user isolation boundary (invariant 4). Negative tests are mandatory once code
exists.

## Validation requirements
FX-06 covers: normal process, elevated same user, `runas` other user, SYSTEM/service queries,
two users via Fast User Switching, PID reuse, short-lived processes, impersonation. Requirements:
zero leaks, and every discarded case explained.

## Conditions for reconsideration
FX-06 shows the header identity is the emitter's for the decisive events (then another source is
needed, or GATE-002 fails).
