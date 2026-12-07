# CORE-02: Replay corpus from the lab captures

- **Status:** In review (corpus and replay merged with #21; criterion 1 met with FX-16)
- **Owner:** Division-x
- **Type:** Test infrastructure

## Objective
Turn FX-02/FX-04/FX-11 raw evidence into sanitized event traces with ground-truth labels, so classification is regression-tested on Linux.

## Context
Raw evidence exists under `experiments/` (synthetic names, RFC 5737 addresses).

## Related requirements / ADRs
R-01 / ADR-0009, ADR-0012

## Constraints
Synthetic names only; no SIDs or user names (replace with placeholders). Format documented.

## Dependencies
—

## Expected artifacts
`testing/corpus/` (or as ADR-0009 says) plus a loader.

## Acceptance criteria
- [x] ≥ 2,000 negatives incl. ≥ 500 collisions and ≥ 500 positives, labelled: 2,783 negatives
      (550 collisions) and 1,547 positives, with FX-16 run 1.
- [x] Checksums recorded; provenance (experiment, build) per file: `# source`, `# stimuli`,
      `# build` headers and `testing/corpus/SHA256SUMS`; `build.py --check` in CI.

## Notes
- Format and limits: [`testing/corpus/README.md`](../../testing/corpus/README.md). Plain TSV, so
  the Rust loader uses std only (ADR-0010).
- Identity is not in these exports. Each request gets one placeholder user, so the corpus does
  not test isolation (FX-06/13/15 and WIN-01/SVC-01 do).
- Replay through `hostspd-core` matches every label: 0/721 false `Confirmed`, 661/661
  `Confirmed`, 331/331 `Inferred`, 5/5 nothing.
