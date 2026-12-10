# WRT-00: Hosts writer ADR

- **Status:** Done (ADR-0023 Accepted by the owner, 2026-12-10)
- **Owner:** Division-x
- **Type:** ADR (Phase 3)

## Objective
Write and get Accepted the ADR for the elevated hosts writer (next free number, ADR-0023).

## Context
Phase 3 plan approved by the owner on 2026-12-10 ([PLAN-03](PLAN-03.md)). ADR-0016 rule 4 fixes the shape: a separate executable started by the agent through UAC for one save, typed operations (new content plus the hash it replaces), backup before writing.

## Related requirements / ADRs
F-32..F-35, OD-15, OD-16 / ADR-0010, ADR-0011, ADR-0016; T3, T12; invariants 5, 7

## Constraints
Proposed, then Accepted by the owner. No writer code before it is Accepted.

## Dependencies
FX-21, FX-22, FX-23

## Expected artifacts
`docs/adr/0023-*.md`.

## Acceptance criteria
- [x] Covers: executable location until the installer (OD-15: admin-only folder, refusal elsewhere), content channel and checks, typed operations and result codes, write sequence (open by handle, reject reparse/multi-link, hash under the same handle, backup, replace as FX-21 shows, re-read and verify, flush per FX-23), backups (OD-16: `%ProgramData%\hostspd\backups\`, Administrators and SYSTEM only, last 20), Defender handling (T12), `SetDefaultDllDirectories`, crate layout and its `unsafe` (ADR-0011), ADR-0010 review if a crate is added.
- [x] Accepted by the owner (2026-12-10: "acepto el ADR").

## Definition of Done
See `AGENTS.md` → Definition of Done.
