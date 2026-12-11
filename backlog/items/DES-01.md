# DES-01: Editor and conflict dialog design

- **Status:** Done
- **Owner:** Division-x
- **Type:** Design (Phase 3)

## Objective
A mockup of the hosts editor, its validation messages, save, the F-35 conflict dialog and the backups list (OD-17), in the agreed Windows 11 style, dark and light, English and Spanish.

## Context
Phase 3 plan approved by the owner on 2026-12-10 ([PLAN-03](PLAN-03.md)). The owner rejected the plain Win32 look in Phase 2: mockup first, then bindings. Editor scope per OD-19: table (enabled, address, names, comment), enable/disable an entry by commenting it out, filter by name; no import or bulk operations.

## Related requirements / ADRs
F-32..F-35, OD-17, OD-18, OD-19 / ADR-0019, ADR-0022

## Constraints
Design only: no product code. Standard users can edit, and saving asks for an administrator's credentials (OD-18): the design shows that.

## Dependencies
PLAN-03

## Expected artifacts
Mockup and notes in `docs/design/`.

## Acceptance criteria
- [x] Mockup covers table, validation, save, conflict dialog, backups list and restore, dark and light, EN and ES ([docs/design/hosts-editor](../../docs/design/hosts-editor/README.md)).
- [x] The owner approves the mockup before AGT-04 starts (approved 2026-12-11, with both open points as proposed).

## Definition of Done
See `AGENTS.md` → Definition of Done.
