# CORE-04: Lossless hosts document model

- **Status:** In progress
- **Owner:** Division-x
- **Type:** Product (Phase 3)

## Objective
In `hostspd-core`, a model of `hosts` that prints back byte-identical and supports typed edits and validation.

## Context
Phase 3 plan approved by the owner on 2026-12-10 ([PLAN-03](PLAN-03.md)). `hostspd_core::hosts` is a lookup snapshot (CORE-01) and drops comments, order and formatting, so it cannot be the editor's model.

## Related requirements / ADRs
F-32, R-06 / ADR-0010, ADR-0017

## Constraints
Platform-independent: CI proves it (ADR-0017). Encodings, line endings and limits from FX-21 once available; until then the round-trip covers what the current file uses.

## Dependencies
PLAN-03

## Expected artifacts
Changes to `crates/core`.

## Acceptance criteria
- [ ] Parse and print back byte-identical: comments, blank lines, order, inline comments, encoding and line endings.
- [ ] Typed edits: add, change, enable/disable by comment, remove.
- [ ] Validation: IPv4/IPv6 (R-06), name syntax and length, duplicates, Windows' limits (FX-21).
- [ ] The SHA-256 the writer checks is computed from the bytes read.
- [ ] Round-trip, negative and fuzz tests.

## Definition of Done
See `AGENTS.md` → Definition of Done.
