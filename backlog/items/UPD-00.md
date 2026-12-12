# UPD-00: Manual update notice

- **Status:** In progress
- **Owner:** Division-x
- **Type:** Feature

## Objective
Tell the user when a newer release exists, per OD-21.

## Context
Phase 4, authorized by the owner on 2026-12-12 ([PLAN-04](PLAN-04.md)).

## Dependencies
OD-21 (decided)

## Acceptance criteria
- [ ] At most one request a day to the public GitHub releases API, from the agent as the user; the version is compared and a notice with a link to the releases page is shown
- [ ] Nothing downloaded, nothing run (invariant 8); no hostname, path or user data sent
- [ ] An off switch in settings (ADR-0022 extended by an ADR amendment or a new ADR); network failures are silent and harmless
- [ ] Negative tests: malformed or hostile responses, no network, rate limits

## Definition of Done
See `AGENTS.md` → Definition of Done.
