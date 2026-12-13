# ADR-0015: Feasibility gates measured against the owner-approved budget

- **Status:** Accepted (owner, 2026-12-05)
- **Date:** 2026-12-05
- **Decision owner:** project owner (encodes confirmed requirements R-01..R-10)
- **Related requirements:** R-01..R-10, P-03; OD-06, OD-08
- **Related experiments / work items:** FX-01..FX-11, FEAS-001
- **Supersedes:** [ADR-0003](0003-feasibility-gates.md)
- **Superseded by:** —

## Context
ADR-0003 required "no measurable interference" for GO. Phase 0 then measured the
interference:
- FX-08: +15–35 µs p50 per cached resolution, −25 % throughput at synthetic saturation, 0 failed
  resolutions.
- The owner approved a numeric budget (OD-08, `docs/requirements.md` §5) allowing up to
  +50 µs. That conflicts with ADR-0003's wording (X-21).
- Any ETW-based detector pays a cost while the provider is enabled. A literal "no measurable
  interference" therefore rules out the only passive mechanism found, without any judgement
  of the cost itself.

ADR-0003 rule 4 ("one successful experiment on one build … never yields GO") was written
when the matrix had several releases. Since OD-06 the matrix holds one release (Windows 11
26H2, ADR-0014), so the rule needs to say how much evidence that single release requires.

Everything else in ADR-0003 stands and is restated here, so this ADR is complete on its own.

## Decision
1. Phase 0 (feasibility) comes first. No product code (UI, tray, editor, installer, updater,
   service) until FEAS-001 records **GO** and the owner approves it.
2. Gates: GATE-001 provenance (R-01, R-02), GATE-002 attribution (R-03), GATE-003 passivity
   (R-04, R-05, R-07), GATE-004 security (R-08, R-09), GATE-005 platform (P-03, R-06).
3. Outcomes:
   - **GO**: all of the following:
     - a causal provenance signal exists and never produces `Confirmed` for a deliberate
       DNS/hosts collision;
     - zero observed cross-user leaks;
     - zero monitor-generated queries;
     - **zero resolutions failed or blocked because of the monitor**;
     - **every metric of the owner-approved OD-08 budget met**;
     - IPv4 and IPv6;
     - validated on every release in the supported matrix (ADR-0014).

     Interference is judged **against the budget**, not against zero. A cost above the budget
     is not GO unless the owner accepts that specific overrun in writing in FEAS-001.
   - **NO-GO**: on every tested build, hosts and DNS answers with the same name and IP are
     indistinguishable and no stable cache origin exists, so only `Inferred` is possible. The
     product is then recommended for cancellation (R-10).
   - **INDETERMINATE**: anything else (unvalidated releases, undocumented-only signal not
     covered by OD-01, unexplained variance, unresolved leaks, a budget metric not yet
     measured). More experiments, or escalation to the owner.
4. **Evidence per release.** One successful experiment never makes an ADR Accepted and never
   yields GO. For each release in the matrix:
   - the decisive results must be **reproduced**: at least two independent runs or experiments
     against independent ground truth (not against the detector);
   - the OD-08 metrics must be measured end to end.

   With a one-release matrix, this applies to that release's tested build. Every new UBR is
   rechecked as ADR-0014 describes.
5. Absence of evidence is not impossibility: a NO-GO lists what was tried (events, keywords,
   levels, privileges, APIs).
6. Negative results are valid, completed work.

## Alternatives
- Keep ADR-0003's wording: no ETW design could ever pass, whatever its cost.
- Edit ADR-0003 in place: forbidden for Accepted ADRs (`docs/adr/README.md`).
- Leave the budget only in `requirements.md`: the binding GO rule would still contradict it.

## Evidence
OD-08 decision (owner, 2026-12-05). FX-08, FX-11 measurements. X-21.

## Consequences
- X-21 is resolved.
- FEAS-001 applies this ADR, not ADR-0003.
- GATE-003 is judged against the budget.
- The remaining condition for GO on 26H2 is the 24 h soak (FX-11) and the owner's approval.

## Security implications
None weakened. The `Confirmed` precision rule, zero leaks and zero monitor queries are
unchanged. Interference now has an explicit, owner-set ceiling instead of an unmeetable
zero.

## Validation requirements
None (owner decision). FEAS-001 applies it.

## Conditions for reconsideration
An owner change of R-01..R-10, of the OD-08 budget, or of the matrix (OD-06).
