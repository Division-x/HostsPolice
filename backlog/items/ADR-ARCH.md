# ADR-ARCH: Architecture ADR: process model and service identity

- **Status:** In review: [ADR-0016](../../docs/adr/0016-process-architecture-and-service-identity.md) Proposed (waits for FX-14, the forged-event test and owner acceptance)
- **Owner:** project owner (decision); drafted by Division-x
- **Type:** Decision

## Objective
Choose the process model (ADR-0007) and the service identity (ADR-0008) on the FX-07/FX-12 evidence.

## Context
A1/A2 need the interactive user to consume the provider, which needs Performance Log Users, which ADR-0008 forbids; A3 (least-privilege service + per-session tray + on-demand elevated writer) is the remaining candidate. A service needs a per-machine MSI (OD-07).

## Related requirements / ADRs
R-03, R-08, R-09, F-42, F-43 / ADR-0007, ADR-0008

## Constraints
New ADR superseding the undecided parts of ADR-0007/0008. Includes the IPC trust rules (client authenticated by token, SID and session).

## Dependencies
FX-12, OD-07

## Expected artifacts
ADR-0016 (number at creation).

## Acceptance criteria
- [ ] Owner accepts it.
- [ ] ADR-0007 and ADR-0008 marked superseded or updated as their rules allow.
