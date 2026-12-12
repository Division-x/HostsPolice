# UPD-00: Manual update notice

- **Status:** In review
- **Owner:** Division-x
- **Type:** Feature

## Objective
Tell the user when a newer release exists, per OD-21.

## Context
Phase 4, authorized by the owner on 2026-12-12 ([PLAN-04](PLAN-04.md)).

## Dependencies
OD-21 (decided)

## Acceptance criteria
- [x] At most one request a day to the public GitHub releases API, from the agent as the user; the version is compared and a notice with a link to the releases page is shown
- [x] Nothing downloaded, nothing run (invariant 8); no hostname, path or user data sent
- [x] An off switch in settings ([ADR-0028](../../docs/adr/0028-update-notice.md)); network failures are silent and harmless
- [x] Negative tests: malformed or hostile responses, no network, rate limits

## Definition of Done
See `AGENTS.md` → Definition of Done.

## Result
Lab run2 PASS ([experiments/UPD-00](../../experiments/UPD-00/README.md)). The visible notice waits for a first release (REL-01, LAB-015); it is unit-tested.
