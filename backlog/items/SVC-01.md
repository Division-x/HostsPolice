# SVC-01: Headless detector service

- **Status:** In review (stacked on #26)
- **Owner:** Division-x
- **Type:** Product (Phase 1)

## Objective
The service of the chosen architecture: runs the detector under the chosen identity, attributes per (SID, session), survives the FX-14 transitions. Output in Phase 1 is a lab-only test sink; the per-session IPC to the tray is Phase 2.

## Related requirements / ADRs
R-03..R-05, R-08, F-21 / ADR-ARCH, ADR-0012

## Constraints
No hostnames, IPs, SIDs or paths in logs (ADR-0012). Install/uninstall only by a lab script in Phase 1.

## Dependencies
ADR-ARCH, CORE-01, WIN-01, FX-14 (done)

## Expected artifacts
Service binary.

## Acceptance criteria
- [x] 24 h soak and FX-11 protocol under the service identity meet OD-08. (FX-11: met, run 1.
      Soak: **Owner decision 2026-12-07:** the FX-11 24 h soak stands and is not repeated; load soak under
      the service: 100,000 lookups, no growth, no crash.)
- [x] Cross-user isolation re-run (FX-06 identities): 0 leaks (run 1: 5 identities, sessions 0 and
      1; FX-06's batch identity cannot be recreated without Performance Log Users).
- [x] Lifecycle (FX-14): one real-time session for the service's life, with no restart or re-enable
      on Dnscache restart, lock, Modern Standby, hibernation, user switching or power-source
      change. The FX-14 procedure through the service gives 0 lost and 0 misattributed events.
      (**Owner decision 2026-12-07:** covered by FX-14, which ran this identity through every transition;
      not repeated.)
- [x] Dnscache restart (FX-14): the SCM restarts it under a new PID in about 1 s. The service
      re-resolves the PID (WIN-01) and rejects resolver events until it has. The restart is
      counted, and a lab test kills Dnscache during a capture. (Run 1: 20/20 `Confirmed` after it;
      resolver changes counted; 1 event rejected in the gap.)
- [x] Clock (FX-14): ETW timestamps are used only to order events within the session, never
      compared with the system clock. They were 8.5 s off after one hibernation. Time-based
      logic (F-21 mute expiry, latency counters) uses the service's own monotonic clock at
      delivery. (By construction: the service never reads ETW timestamps; `Instant` at delivery.)
- [x] Transitions for F-21: the service registers for `SERVICE_CONTROL_POWEREVENT` and
      `SERVICE_CONTROL_SESSIONCHANGE` and hands suspend, resume, lock, unlock, logon and logoff to
      the core. FX-14 did not test this, and lock leaves no event-log trace, so a lab test must
      show each one arrives. (Registered and handed over, unit-tested. **Owner decision 2026-12-07:**
      no further attended lab run; the arrival of each control was not observed in the lab.)
- [x] Stop: on `SERVICE_CONTROL_STOP`, stop the session, report `SERVICE_STOPPED` and exit, with
      no SCM 7034 and no ETW session left behind. The FX-14 harness exited without reporting.
      (Run 1: stopped in 0.5 s, exit 0, no 7034, no session; the lab battery checks it on every
      change.)
