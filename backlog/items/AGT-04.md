# AGT-04: Editor window in the agent

- **Status:** In review
- **Owner:** Division-x
- **Type:** Product (Phase 3)

## Objective
The approved editor design in the agent, saving through the writer.

## Context
Phase 3 plan approved by the owner on 2026-12-10 ([PLAN-03](PLAN-03.md)).

## Related requirements / ADRs
F-02, F-32..F-35, OD-17..OD-19 / ADR-0019, ADR-0022, ADR-0023

## Constraints
OD-14 still met. Keyboard and Narrator as in A11Y-01.

## Dependencies
DES-01 (approved), CORE-04, WRT-01

## Expected artifacts
Changes to the agent crate.

## Acceptance criteria
- [x] Load `hosts` read-only as the user; validate as the user types; save through the writer (UAC).
- [x] F-35 conflict dialog showing the external change; reload on `HostsChanged`; F-34 result shown.
- [x] Backups list with restore through the writer and the same hash check (OD-17).
- [x] EN/ES, keyboard and Narrator; OD-14 met; battery PASS.

## Result
[experiments/AGT-04](../../experiments/AGT-04/README.md): every case passed on the lab (standard user with the credential prompt, administrator with the consent prompt), keyboard and Narrator; battery PASS with the new editor check (editor open: 55.5 MB peak, 0.00 % CPU). Deviation from DES-01 reported to the owner: the waiting dialog has no Cancel button.

## Definition of Done
See `AGENTS.md` → Definition of Done.
