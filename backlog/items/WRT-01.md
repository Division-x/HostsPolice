# WRT-01: Hosts writer executable

- **Status:** In review
- **Owner:** Division-x
- **Type:** Product (Phase 3)

## Objective
The writer ADR as code.

## Context
Phase 3 plan approved by the owner on 2026-12-10 ([PLAN-03](PLAN-03.md)).

## Related requirements / ADRs
F-32..F-35 / ADR-0023 (WRT-00), ADR-0016, ADR-0017; invariants 5, 7

## Constraints
Security-sensitive path: CODEOWNERS review. Lab battery extended with writer cases (ADR-0017 rule 10).

## Dependencies
WRT-00 (ADR Accepted), CORE-04

## Expected artifacts
A new writer crate and binary as the ADR says.

## Acceptance criteria
- [x] Wrong hash → conflict, no write (battery: `Conflict`, no backup, no flush).
- [x] Reparse point, extra hard link, unexpected path → refused (battery: hard link on `hosts`, junction as the backup folder; lab tests: junction as `etc`, symbolic link as `hosts`, final path through a junction).
- [x] Defender revert → reported: as `ChangedAfterSave`, the only signal the writer has (ADR-0023 rule 6), shown with a change by another process inside the watch window. No Defender revert was provoked (FX-21 saw none).
- [x] Backup written before the replace and kept per OD-16 (backup of the previous bytes, flushed before the temporary file; 20 kept).
- [x] Flush only after a verified write (one `ipconfig` start per verified save, none on refusals).
- [x] Negative tests for every refusal; battery PASS with writer cases ([experiments/WRT-01](../../experiments/WRT-01/README.md)); the four HYP rows of ADR-0023 hold under real UAC prompts.

## Result
Done on the lab, build 26300.10248 ([experiments/WRT-01](../../experiments/WRT-01/README.md)). One deviation from ADR-0023's text: step 7 names `SetSecurityInfo`, which leaves the DACL with `AI` set; the writer writes the descriptor as read (`SetKernelObjectSecurity`), which ends exactly as before, as the ADR requires and as FX-21 did (C-54). The owner decided (2026-12-11) that it needs a superseding note: [ADR-0024](../../docs/adr/0024-writer-descriptor-write-back.md).

## Definition of Done
See `AGENTS.md` → Definition of Done.
