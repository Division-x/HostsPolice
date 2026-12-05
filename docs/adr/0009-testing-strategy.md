# ADR-0009: Testing strategy and honest reporting

- **Status:** Proposed
- **Date:** 2026-12-04
- **Decision owner:** project owner
- **Related requirements:** all gates
- **Related experiments / work items:** —
- **Supersedes:** —
- **Superseded by:** —

## Context
[external-reference]'s integration tests return early with `eprintln!("skipped")` when their environment
is missing, and Cargo reports them as passed (llm-01 §U, confirmed in the reference AGENTS.md:
"without the variable they are skipped"). Windows desktop behaviour can only be validated on
Windows desktop machines.

## Decision (proposed)
1. Every result is one of: **passed, failed, skipped, not executed**. Only *passed* counts.
2. Tests needing an environment use `#[ignore = "needs:<resource>"]` and run with `--ignored` in a
   job that **fails** when the resource is missing. Never return early from a test as a pass.
3. Levels, introduced when the code they test exists:
   unit (Linux + Windows) → property tests (`proptest`, fixed seed in PRs, long runs scheduled) →
   fuzzing (`cargo-fuzz`, scheduled) → Windows integration (lab) → E2E/smoke (lab) → security
   negatives → performance/soak (lab, AC power) → installer → release rehearsal.
4. GitHub-hosted Windows runners are **Windows Server**. They prove compilation and pure-logic
   tests only, never desktop behaviour, ETW semantics or compatibility.
5. Lab experiments follow `experiments/README.md` (ID, hypothesis, preconditions, procedure,
   expected vs actual, raw evidence, interpretation, limitations, cleanup, verdict, commit).
6. Every fixed defect gets a regression test; security logic gets negative "tripwire" tests that
   fail if a rule is relaxed.
7. Lab CI runners (if ever) never run code from untrusted PRs.

## Alternatives
[external-reference]'s skip-as-pass (rejected).

## Evidence
Reference AGENTS.md (commit [commit]); llm-01 §AE, llm-02 §AE, llm-03 §AE.

## Consequences
More visible red/not-executed states; honest coverage.

## Security implications
Prevents "green" CI from hiding missing security validation.

## Validation requirements
Owner acceptance; first Windows integration job implemented this way.

## Conditions for reconsideration
—
