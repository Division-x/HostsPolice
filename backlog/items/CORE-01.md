# CORE-01: Platform-independent detection core crate

- **Status:** Done (replay on the CORE-02 corpus as built so far; FX-16 extends it)
- **Owner:** Division-x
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
ADR-DET. The replay criterion also needs CORE-02, which the original item did not list.

## Expected artifacts
`crates/core` (`hostspd-core`).

## Acceptance criteria
- [x] Unit and property tests for every ADR-0004 rule, including collision and blob-reuse cases:
      `crates/core/src/tests.rs`. The sequences are taken from FX-02 run 2. Properties: exhaustive
      degrade-only over `classify`, and fixed-seed differential streams (unvalidated build, inserted
      losses) that never upgrade a class. Written without `proptest`, because a dev-dependency
      needs an ADR-0010 review.
- [x] Replays the CORE-02 corpus with 0 false `Confirmed`: `crates/core/tests/replay.rs`, 0 of
      721 negatives. The corpus is smaller than CORE-02's target until FX-16 lands; the same
      test then covers the new negatives.

## Notes
- Measured for the S1 companion wait: in FX-02 run 2 the companion follows the first-family
  lookup after at most 0.048 ms (321 pairs). `COMPANION_WAIT_MS` stays at 250 ms.
- Loss rule: a lookup whose matching 3006 was opened before a loss is discarded, not bound,
  because the loss may have hidden its own 3006 or a conflicting one. An S1 lookup waiting for
  its companion through a loss ends at most `Inferred`.
- Table caps (`MAX_BINDINGS`, `MAX_PENDING`, `hosts` caps) are placeholders until the F-40
  benchmarks. Hitting a cap only degrades.
