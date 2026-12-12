# INS-01: MSI build

- **Status:** Ready
- **Owner:** —
- **Type:** Feature

## Objective
Build the MSI from CI as INS-00 says.

## Context
Phase 4, authorized by the owner on 2026-12-12 ([PLAN-04](PLAN-04.md)).

## Dependencies
INS-00 Accepted

## Acceptance criteria
- [ ] CI builds the MSI from a tag, reproducibly, and publishes its SHA-256
- [ ] Checks fail on an MSI that differs from INS-00 (files, service settings, DACL)
- [ ] An uninstall leaves no service, task, folder or registry key of ours (checked in CI-03 and LAB-014)

## Definition of Done
See `AGENTS.md` → Definition of Done.
