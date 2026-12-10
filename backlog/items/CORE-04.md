# CORE-04: Lossless hosts document model

- **Status:** In review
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
- [x] Parse and print back byte-identical: comments, blank lines, order, inline comments, encoding and line endings.
- [x] Typed edits: add, change, enable/disable by comment, remove.
- [x] Validation: IPv4/IPv6 (R-06), name syntax and length, duplicates, Windows' limits (FX-21).
- [x] The SHA-256 the writer checks is computed from the bytes read. ADR-0023 §7 (Accepted) puts the hash in `hostspd-win` (CNG, no new crate); the model guarantees `to_bytes(parse(b)) == b`, so the hash of the bytes read is the hash of the unedited document.
- [x] Round-trip, negative and fuzz tests (`crates/core/src/hosts_doc.rs`).

## Definition of Done
See `AGENTS.md` → Definition of Done.
