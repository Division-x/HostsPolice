# WRT-01: Hosts writer executable

- **Status:** Blocked (CORE-04; WRT-00 done: ADR-0023 Accepted 2026-12-10)
- **Owner:** —
- **Type:** Product (Phase 3)

## Objective
The writer ADR as code.

## Context
Phase 3 plan approved by the owner on 2026-12-10 ([PLAN-03](PLAN-03.md)).

## Related requirements / ADRs
F-32..F-35 / ADR-0023 (WRT-00), ADR-0016, ADR-0017; invariants 5, 7

## Constraints
Security-sensitive path: CODEOWNERS review. Lab battery extended with writer cases (ADR-0017 rule 10).

## Dependencies
WRT-00 (ADR Accepted), CORE-04

## Expected artifacts
A new writer crate and binary as the ADR says.

## Acceptance criteria
- [ ] Wrong hash → conflict, no write.
- [ ] Reparse point, extra hard link, unexpected path → refused.
- [ ] Defender revert → reported.
- [ ] Backup written before the replace and kept per OD-16.
- [ ] Flush only after a verified write.
- [ ] Negative tests for every refusal; battery PASS with writer cases.

## Definition of Done
See `AGENTS.md` → Definition of Done.
