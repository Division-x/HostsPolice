# AGT-05: No shell error box when the writer's elevation fails

- **Status:** In review
- **Owner:** Division-x
- **Type:** Product fix (Phase 3)

## Objective
When the writer's elevation ends without a "Yes" or "No" answer (the consent process ends, a policy
refuses it), the editor shows its own result and Windows shows no error box of its own.

## Context
Found by LAB-012 (2026-12-11): ending `consent.exe` while the editor waited made Windows show its
"Restrictions" box ("Esta operación ha sido cancelada debido a las restricciones...") over the
editor. `crates/win/src/ui/writer.rs` calls `ShellExecuteExW` "runas" without
`SEE_MASK_FLAG_NO_UI`, so the shell reports the failure itself.

Owner decision the same day: the waiting dialog keeps no Cancel button (a deviation from DES-01).
The UAC prompt has its own "No"; the agent cannot close that prompt, and ending its process is what
raised the box above.

## Related requirements / ADRs
F-34 / ADR-0023, ADR-0024

## Constraints
No change to the elevation path itself (ADR-0023); the result mapping stays typed.

## Dependencies
AGT-04

## Expected artifacts
`crates/win/src/ui/writer.rs`; a regression test for the flag; a lab check that ends the consent
process and finds no shell box and the editor's "not saved" result.

## Acceptance criteria
- [x] `SEE_MASK_FLAG_NO_UI` set; the failure maps to the editor's existing "not saved" result.
- [x] Lab: ending the consent process leaves no Windows error box; hosts unchanged; battery PASS.
