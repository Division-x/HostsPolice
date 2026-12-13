# INS-02: Installer service name is `hostspd-detector` (ADR-0026)

- **Status:** In review (ADR-0026 Accepted by the owner 2026-12-12)
- **Owner:** Division-x
- **Type:** Fix

## Objective
Make the MSI install the service under the name the product uses, `hostspd-detector`, instead of
the `hostspd` ADR-0025 listed by mistake.

## Context
Found while preparing LAB-014: the agent trusts the pipe only from `NT SERVICE\hostspd-detector`
(`crates/win/src/pipe.rs`), so an MSI service named `hostspd` could never serve it.

## Dependencies
INS-01, CI-03. ADR-0026 Accepted.

## Acceptance criteria
- [x] `hostspd.wxs`, `check_msi.py` (with a mutation that names the service `hostspd`) and
      `smoke.ps1` use `hostspd-detector`; the reference dump comes from a real build.
- [x] CI's `msi` job passes.
- [x] The owner accepts ADR-0026.

## Definition of Done
See `AGENTS.md` → Definition of Done.
