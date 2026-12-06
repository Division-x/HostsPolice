# SVC-01: Headless detector service

- **Status:** Blocked (ADR-ARCH, CORE-01, WIN-01, FX-14)
- **Owner:** —
- **Type:** Product (Phase 1)

## Objective
The service of the chosen architecture: runs the detector under the chosen identity, attributes per (SID, session), survives the FX-14 transitions. Output in Phase 1 is a lab-only test sink; the per-session IPC to the tray is Phase 2.

## Related requirements / ADRs
R-03..R-05, R-08, F-21 / ADR-ARCH, ADR-0012

## Constraints
No hostnames, IPs, SIDs or paths in logs (ADR-0012). Install/uninstall only by a lab script in Phase 1.

## Dependencies
ADR-ARCH, CORE-01, WIN-01, FX-14

## Expected artifacts
Service binary.

## Acceptance criteria
- [ ] 24 h soak and FX-11 protocol under the service identity meet OD-08.
- [ ] Cross-user isolation re-run (FX-06 identities): 0 leaks.
