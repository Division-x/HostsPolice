# PLAN-02: Phase 2 plan: desktop

- **Status:** In progress
- **Owner:** Division-x
- **Type:** Planning

## Objective
Turn the owner's Phase 2 authorization (2026-12-08) into an ordered, gated backlog and the matching
`AGENTS.md` phase rules.

## Context
Phase 1 closed on 2026-12-08 (GOV-08). Roadmap Phase 2: tray, popup, queue, mutes, sessions, EN/ES.
ADR-0016 already fixes the shape: a per-session, unprivileged agent that talks to the detector
service over a named pipe and receives only its own `(SID, session)`.

**Owner decisions, 2026-12-08:**
- Phase 2 is authorized.
- A **minimal settings window** (F-30, F-31) is part of Phase 2: language, sound (F-18), custom
  popup or native notification (F-11), start at logon (F-10). The hosts editor stays in Phase 3.
- The owner's logo is versioned in [`assets/brand/`](../../assets/brand/README.md) under GPL-3.0,
  as the source for the tray and application icons.

## Related requirements / ADRs
P-04..P-06, F-01..F-04, F-10..F-21, F-30, F-31, R-03, R-08 / ADR-0004, ADR-0010..0012, ADR-0016,
ADR-0017

## Constraints
Planning only: no product code in this item.

## Dependencies
GOV-08

## Expected artifacts
Phase 2 table in `backlog/README.md`; one file per item; `AGENTS.md` phase section; roadmap row.

## Acceptance criteria
- [ ] Every Phase 2 item has scope, dependencies and acceptance criteria.
- [ ] The ADRs Phase 2 needs are named, with the item that writes each one.
- [ ] Owner decisions needed during Phase 2 are listed (OD-02 name, OD-14 agent budget, T-03).
- [ ] `AGENTS.md` says exactly what Phase 2 allows and forbids.
