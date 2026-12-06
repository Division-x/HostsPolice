# CORE-01: Platform-independent detection core crate

- **Status:** Blocked (ADR-0011 accepted; ADR-DET done)
- **Owner:** —
- **Type:** Product (Phase 1)

## Objective
First product crate: event model, request/lookup correlation, classifier (Confirmed/Inferred/Unknown, degrade-only), hosts snapshot parser. No Windows APIs; `#![forbid(unsafe_code)]`; builds and tests on Linux.

## Context
The PoC classifier (`poc/hostspd-monitor/src/classify.rs`) is the reference, including the blob-reuse lesson. It is rewritten, not copied.

## Related requirements / ADRs
R-01, R-02 / ADR-0004, ADR-0011

## Constraints
Replaces `crates/scaffold`. Bounded structures only. Property tests for degrade-only (no input ever upgrades a class).

## Dependencies
ADR-DET

## Expected artifacts
`crates/<core>`.

## Acceptance criteria
- [ ] Unit and property tests for every ADR-0004 rule, including collision and blob-reuse cases.
- [ ] Replays the CORE-02 corpus with 0 false `Confirmed`.
