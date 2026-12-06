# ADR-0008: Windows privilege model

- **Status:** Superseded by ADR-0016 (2026-12-06)
- **Date:** 2026-12-04
- **Decision owner:** project owner
- **Related requirements:** R-09, F-41, F-42, F-43
- **Related experiments / work items:** FX-07
- **Supersedes:** —
- **Superseded by:** [ADR-0016](0016-process-architecture-and-service-identity.md)

## Context
Consuming DNS-Client events cross-process requires privilege; the documentation as quoted by the
reports differs on which accounts qualify (X-01). Adding the user to Performance Log Users would
let them trace other users (llm-01 §H).

## Decision (conditional)
Least privilege, decided by FX-07, in this order of preference:
1. Standard user (if possible: A1/A2).
2. Windows service as **LocalService** with `SERVICE_SID_TYPE_RESTRICTED` and an explicit required
   privileges list.
3. A dedicated service account, or LocalSystem, only with an ADR stating why (2) fails, with the
   exact error recorded.

Never: adding the interactive user to Performance Log Users; a permanently elevated UI.
The hosts writer elevates per operation via UAC and exits.

## Alternatives
See above.

## Evidence
C-05 DOC (disputed), C-24 HYP, C-25 HYP.

## Consequences
If (2) or (3), the MSI is per-machine (T-01 → OD-07).

## Security implications
The service's attack surface (event parsing, IPC) runs with service privileges; this must be the
smallest privilege that works.

## Validation requirements
FX-07: for each identity (standard user, user in PLU, LocalService restricted, LocalService
unrestricted, NetworkService, LocalSystem), record whether a real-time session with the provider
can be started and consumed, with exact Win32 errors, on each supported build.

## Conditions for reconsideration
New documentation, or build-specific behaviour.
