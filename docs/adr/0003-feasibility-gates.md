# ADR-0003: Feasibility gates decide whether the product proceeds

- **Status:** Superseded
- **Date:** 2026-12-04
- **Decision owner:** project owner (encodes confirmed requirements R-01..R-10)
- **Related requirements:** R-01..R-10, P-03
- **Related experiments / work items:** FX-01..FX-10, FEAS-001
- **Supersedes:** —
- **Superseded by:** [ADR-0015](0015-feasibility-gates-budget.md)

## Context
The product exists only if Windows can provide passive, attributable evidence of hosts
provenance. The owner made this an elimination criterion (R-10).

## Decision
1. Phase 0 (feasibility) comes first. No product code (UI, tray, editor, installer, updater,
   service) until FEAS-001 records **GO** and the owner approves it.
2. Gates: GATE-001 provenance (R-01, R-02), GATE-002 attribution (R-03), GATE-003 passivity
   (R-04, R-05, R-07), GATE-004 security (R-08, R-09), GATE-005 platform (P-03, R-06).
3. Outcomes:
   - **GO**: a causal provenance signal exists and never produces `Confirmed` for a deliberate
     DNS/hosts collision; zero observed cross-user leaks; zero monitor-generated queries; no
     measurable interference; IPv4 and IPv6; validated on **every** build in the supported matrix
     (ADR-0014); every quantitative threshold the owner approves (OD-08) is met.
   - **NO-GO**: on every tested build, hosts and DNS answers with the same name and IP are
     indistinguishable and no stable cache origin exists, so only `Inferred` is possible. The
     product is then recommended for cancellation (R-10).
   - **INDETERMINATE**: anything else (partial builds, undocumented-only signal pending OD-01,
     unexplained variance, unresolved leaks). More experiments, or escalation to the owner.
4. One successful experiment on one build never makes an ADR Accepted, and never yields GO.
5. Absence of evidence is not impossibility: a NO-GO lists what was tried (events, keywords,
   levels, privileges, APIs).
6. Negative results are valid, completed work.

## Alternatives
Build the product and accept inference (violates R-02). Use active probing (violates R-05).

## Evidence
Owner requirements. All three research inputs reach INDETERMINATE for GATE-001 (llm-01 §T, llm-02 §T, llm-03 §T).

## Consequences
Product work may be cancelled; governance effort stays proportionate until GO.

## Security implications
Prevents shipping a detector whose `Confirmed` label is not trustworthy.

## Validation requirements
None (owner requirement). FEAS-001 applies it.

## Conditions for reconsideration
Only an owner change of R-01..R-10.
