# DEP-01: ETW binding choice: ferrisetw or own bindings on windows-sys

- **Status:** Done (ADR-0018 accepted by the owner, 2026-12-07)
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
- [x] Choice recorded with the ADR-0010 checklist:
      [ADR-0018](../../docs/adr/0018-etw-binding.md) (Accepted), own bindings on `windows-sys`.
      Measured in the lab: [experiments/DEP-01](../../experiments/DEP-01/README.md). With
      `ferrisetw` 1.2.0, real-time loss (about 600,000 events) reached the callback as 0
      records; own bindings saw 3–5 `RT_LostEvent` records and the kernel counters. Also
      compared: 34 against 2 transitive crates, last release 2024-06, and no API for the
      counters.
- [x] Version pinned; Dependabot policy for it stated: `windows-sys = "=0.59.0"`. Updates are
      Windows-facing changes, so they need the lab battery and human review and are never
      auto-merged; a 0.x → 0.y jump is its own PR with the loss probe re-run.
