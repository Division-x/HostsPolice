# DEP-01: ETW binding choice: ferrisetw or own bindings on windows-sys

- **Status:** In progress
- **Owner:** Division-x
- **Type:** Decision + measurement

## Objective
Decide how product code talks to ETW (ADR-0010 review), before WIN-01.

## Context
The PoC uses `ferrisetw` 1.2.0 and `windows-sys` 0.59. ADR-0010 requires a reasoned choice for each product dependency.

## Related requirements / ADRs
R-04 / ADR-0005, ADR-0010

## Constraints
Compare: unsafe surface, transitive crates, maintenance, license, TDH and extended-data support, behaviour under loss. Measure, do not assume.

## Dependencies
—

## Expected artifacts
Short ADR (or ADR-0010 addendum if still Proposed).

## Acceptance criteria
- [ ] Choice recorded with the ADR-0010 checklist.
- [ ] Version pinned; Dependabot policy for it stated.
