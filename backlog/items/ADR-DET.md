# ADR-DET: Accept the detection ADRs with the measured evidence

- **Status:** Ready (FX-13 done: binding rule in its README)
- **Owner:** project owner (decision); any agent may draft
- **Type:** Decision

## Objective
Turn ADR-0004 (evidence model), ADR-0005 (ETW DNS-Client as the product mechanism) and ADR-0006 (attribution from 3006 extended data) into Accepted decisions that say what was measured.

## Context
They are Proposed/Conditional; FX-02/04/06/09/11 settled most of their questions.

## Related requirements / ADRs
R-01..R-03 / ADR-0004, ADR-0005, ADR-0006

## Constraints
Proposed/Conditional ADRs may be edited; any change to an Accepted ADR is a new ADR.

## Dependencies
FEAS-001 (FX-13 for ADR-0006)

## Expected artifacts
Updated ADRs and index.

## Acceptance criteria
- [ ] S1/S2 named as the only `Confirmed` signals, with the per-build validation rule (ADR-0014).
- [ ] Degrade-only rules listed as testable statements for CORE-01.
- [ ] Owner accepts each.
