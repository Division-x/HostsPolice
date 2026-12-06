# CORE-02: Replay corpus from the lab captures

- **Status:** In progress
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
- [ ] ≥ 2,000 negatives incl. ≥ 500 collisions and ≥ 500 positives, labelled.
- [ ] Checksums recorded; provenance (experiment, build) per file.
