# ADR-0004: Detection evidence model

- **Status:** Proposed
- **Date:** 2026-12-04
- **Decision owner:** project owner
- **Related requirements:** R-01, R-02, R-03, F-04
- **Related experiments / work items:** FX-02, FX-04, FX-05, FX-06, OD-01
- **Supersedes:** —
- **Superseded by:** —

## Context
F-04 requires distinguishing confirmed from inferred detections. R-02 says inference alone does
not justify the product. The reports disagree on how to treat the collision case (X-04).

## Decision (proposed)
Three classes, applied **per returned address**:

- **Confirmed**: all of the following hold. (1) A resolver-emitted signal identifies the hosts
  path for this concrete query, validated by experiment for the exact running build. (2) The signal
  is bound to the query by a provider identifier or same-thread sequence, never by a cross-process
  time window. (3) The requester user and session are verified (ADR-0006). (4) The build is in the
  validated list. (5) No event loss in the correlation window.
- **Inferred**: name and address match the current hosts snapshot and the user is known, but
  condition (1) or (4) is missing. Shown with a distinct label; never worded as "hosts was used".
- **Unknown**: everything else. No popup. Events without verified attribution are discarded
  **before** classification.

Degradation only: unknown schema version, lost events, or unknown build lowers the class and
never raises it. A deliberate DNS/hosts collision must never be `Confirmed` without condition (1).

## Alternatives
Confidence percentages (rejected by all three reports: arbitrary). Collision ⇒ Unknown/discard
(llm-02). Under that rule, Inferred is still shown for non-colliding matches.

## Evidence
llm-01 §F (five conditions), llm-02 §F, llm-03 §F.1. No experiments yet.

## Consequences
Whether `Inferred` is surfaced at all (vs. only `Confirmed`) is an owner product decision tied to
OD-01.

## Security implications
Prevents false assurance; the classifier must be covered by negative "tripwire" tests once code
exists (ADR-0009).

## Validation requirements
FX-04 demonstrates the collision rule; owner decides OD-01.

## Conditions for reconsideration
FX-02/FX-04 reveal a documented provenance field (simplifies (1)), or no signal at all (NO-GO).
