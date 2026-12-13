# INS-01: MSI build

- **Status:** In review
- **Owner:** Division-x
- **Type:** Feature

## Objective
Build the MSI from CI as INS-00 says.

## Context
Phase 4, authorized by the owner on 2026-12-12 ([PLAN-04](PLAN-04.md)).

## Dependencies
INS-00 Accepted

## Acceptance criteria
- [x] CI builds the MSI from a tag, reproducibly, and publishes its SHA-256
- [x] Checks fail on an MSI that differs from INS-00 (files, service settings, DACL)
- [ ] An uninstall leaves no service, task, folder or registry key of ours (checked in CI-03 and LAB-014, not in this item)

## Definition of Done
See `AGENTS.md` → Definition of Done.

## Result
[installer/](../../installer/README.md). The `msi` CI job builds twice, compares every table and checks them against ADR-0025; `check_msi.py --self-test` refuses 13 forbidden changes. The decompiler drops the folder DACL row (WIX1059), so the tables are read through Windows Installer's API.
