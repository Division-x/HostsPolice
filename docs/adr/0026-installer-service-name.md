# ADR-0026: Installer service name is `hostspd-detector` (amends ADR-0025 §3 and §5)

- **Status:** Accepted (owner, 2026-12-12)
- **Date:** 2026-12-12
- **Decision owner:** project owner (Accepted needs the project owner)
- **Related requirements:** P-07, OD-02
- **Related experiments / work items:** INS-02, INS-01, CI-03, LAB-014
- **Supersedes:** the service name in ADR-0025 §3 and §5 (nothing else of ADR-0025)
- **Superseded by:** —

## Context
ADR-0025 §3 meant to keep every internal name unchanged, so that no Accepted ADR and no code
would move. Its list, though, named the service `hostspd`. The name the product actually uses is
`hostspd-detector`:
- `crates/win/src/svc.rs` (`NAME`);
- `crates/win/src/pipe.rs`: the product pipe `\\.\pipe\hostspd-detector`, and the agent's check
  that the pipe's server runs as `NT SERVICE\hostspd-detector`;
- the agent's default `--service` (`crates/agent/src/app.rs`);
- every lab procedure since SVC-02.

An MSI that installs the service as `hostspd` gives a service whose SID is not the one the agent
trusts. The agent would then refuse the pipe, or find no service at all. INS-01 and CI-03 copied
the ADR's name; LAB-014's preparation caught it before any install of the product.

## Decision
- The service the MSI installs is named **`hostspd-detector`**. Its display name stays
  "HostsPolice detector".
- Everything else in ADR-0025 stands. In particular, the folder stays `C:\Program Files\hostspd\`
  and the binaries keep their names.
- INS-02 changes `installer/hostspd.wxs`, `installer/check_msi.py` (and its reference dump) and
  `installer/smoke.ps1` to match.

## Alternatives
- **Rename the service to `hostspd` in the code:** it would touch the pipe name, the
  pipe-owner check and every lab procedure, which is security-relevant code, to match a list that
  was meant to change nothing.

## Evidence
- DOC (repository): `git grep hostspd-detector` gives 45 occurrences across code, lab scripts and
  experiments. `hostspd` is not a service name anywhere else.

## Consequences
- ADR-0025's other rules and checks are unchanged.

## Security implications
- With a matching name, the agent's pipe-owner check (ADR-0020) works as designed against the
  installed service. With a mismatched name, it would fail closed: no detections, and no trust in
  a wrong server.

## Validation requirements
- `check_msi.py` and `smoke.ps1` check the name `hostspd-detector`.
- LAB-014 shows the installed agent connected to the installed service.
