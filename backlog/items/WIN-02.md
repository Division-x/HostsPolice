# WIN-02: Static C runtime on MSVC builds

- **Status:** Done
- **Owner:** Division-x
- **Type:** Build (Phase 2)

## Objective
The product binaries start on a clean Windows without the Visual C++ Redistributable.

## Context
Found in LAB-002 (2026-12-08): built with the MSVC host, `hostspd-service.exe` imported
`VCRUNTIME140.dll` and the `api-ms-win-crt-*` sets. A clean Windows 11 does not ship
`VCRUNTIME140.dll`, and Phase 2 has no installer (AGENTS.md), so nothing would put it there.

## Constraints
No new dependency. Applies to `x86_64-pc-windows-msvc` only; the GNU host links Windows' own
`msvcrt.dll` and is unchanged.

## Dependencies
None.

## Acceptance criteria
- [x] `.cargo/config.toml` builds the MSVC target with `-C target-feature=+crt-static`.
- [x] On the lab (MSVC host, commit `23eeb2d`): workspace release build and 91 tests pass;
      `hostspd-service.exe` (436 KB, was 338 KB) and `poc-hostspd-monitor.exe` import no CRT DLL
      (`dumpbin /dependents`: only `kernel32`, `advapi32`, `tdh`, `ntdll`, `bcryptprimitives`,
      `api-ms-win-core-synch` and, for the PoC, its UI and COM DLLs).
- [x] CI's Windows job fails if `hostspd-service.exe` imports `vcruntime`, `msvcp`, `ucrtbase` or
      `api-ms-win-crt-*`.
- [x] Lab battery passes.

## Required tests
CI import check; lab battery.

## Definition of Done
See `AGENTS.md` → Definition of Done.
