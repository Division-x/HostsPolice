# ADR-0006: User and session attribution

- **Status:** Proposed (validation met; awaiting owner acceptance, ADR-DET)
- **Date:** 2026-12-04, rewritten with lab evidence 2026-12-06
- **Decision owner:** project owner
- **Related requirements:** R-03, F-03
- **Related experiments / work items:** FX-05, FX-06, FX-07, FX-13, FX-15, ADR-DET
- **Supersedes:** —
- **Superseded by:** —

## Context
R-03: events that cannot be reliably attributed to the current user are discarded. The reports
proposed two mechanisms (X-02) and warned that the ETW identity may be the emitter's
(Dnscache), not the requester's (C-22).

The lab has measured it (build 26300.9974):
- 3016/3018–3020 are written by the Dnscache service. Their header identity is Dnscache's, and
  the v2 `ClientPID` field names the requester (C-22).
- **3006 is written inside the requesting process.** With `EVENT_ENABLE_PROPERTY_SID | TS_ID`
  it carries the requester's user SID and session (C-04).
- FX-06 ran 7 identities against 2 monitor identities: **0 leaks**, full recall. The identities
  were:
  - other users and another session;
  - SYSTEM;
  - the same user elevated and limited.
- FX-13 measured PID reuse, which happens even across identities under process churn:
  - binding 3006 → 3018 by PID + name + type gave **0 errors** in 7,220 pairs;
  - the shortest reuse gap was 21 s, against at most 5.4 ms latency;
  - the Process Start Key is on 3006 (the requester's), but on 3018 it is Dnscache's.
- FX-15: forged 3018 events from any process reach the consumer. A forged 3006 carries only its
  writer's own identity.

## Decision
1. **Source of identity.** The requester's `(user SID, session ID)` comes from the extended data
   of its own 3006, which the ETW runtime fills in. It never comes from a payload field, a
   client message or a process lookup.
2. **Binding.** Each 3016/3018–3020 is bound to the requester's 3006 by:
   - `ClientPID` = the 3006 header PID, **and** the same query name and type;
   - the 3006 binding table is keyed by `(PID, Process Start Key)`, so a new key for a known PID
     replaces the old process's entries;
   - a binding expires after 1 s, about 200 times the longest observed latency. The value is a
     constant WIN-01 tests against the measured distribution.
3. **Provenance.** Only events from the Dnscache service process are bound (ADR-0016 rule 5).
4. **No guessing.** An event with no live binding, or a missing or ambiguous identity, is
   discarded before any queue and counted. There is no fallback to opening the process (the
   PoC's fallback is not carried over).
5. **Routing.** The detector delivers an event only to the agent of the same
   `(SID, session)` (ADR-0016). The following count as the user and are delivered: elevated and
   limited processes of the same user, in the same session. The following are not delivered:
   other users, `runas` as another user, service identities (SYSTEM, LocalService,
   NetworkService), and other sessions of the same user.

## Alternatives
- **After-the-fact `OpenProcess`/`OpenProcessToken`:** race-prone for short-lived processes
  (FX-06). Not needed (C-28).
- **Time-window correlation between processes:** rejected by all reports and unnecessary
  (C-23).
- **Trusting a SID or PID sent by a client:** rejected.
- **Binding by Process Start Key alone:** 3018 does not carry the requester's key (FX-13).

## Evidence
LAB✓, build 26300.9974: FX-06 (C-04, C-22, 0 leaks), FX-13 (binding under PID reuse, C-23),
FX-15 (C-33).

## Consequences
- The detector must see the requester's 3006. If a 3006 is lost, its later 3018s cannot be
  bound and are discarded, which degrades the class, never upgrades it.
- RDP and two simultaneous interactive desktops cannot be tested on the Home lab (OD-10).
  Session changes are measured by FX-14.

## Security implications
This is the cross-user isolation boundary (invariant 4). WIN-01 and CORE-01 carry negative
tests:
- events of another SID, another session or another PID are discarded;
- a reused PID with a new start key does not inherit the old binding;
- forged events from a non-Dnscache process are rejected;
- an expired binding is not used.

The FX-06 isolation run is repeated through SVC-01 before Phase 1 exits.

## Validation requirements (before Accepted)
1. FX-06, 0 leaks across identities: done.
2. FX-13, PID reuse: done.
3. FX-15, forged events: done.
4. Owner acceptance.

## Conditions for reconsideration
- A build where 3006 stops carrying the requester's identity, or `ClientPID` disappears.
- A leak in any isolation run.
- Multi-session support (OD-10).
