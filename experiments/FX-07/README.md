# FX-07: Privileges needed to consume the DNS-Client provider

| Field | Value |
|---|---|
| Experiment ID | FX-07 run 1 |
| Backlog item | [backlog/items/FX-07.md](../../backlog/items/FX-07.md) |
| Question | Which identities can start a real-time ETW session on `Microsoft-Windows-DNS-Client` and receive its events? |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64 |
| Date / operator | 2026-12-05 / Division-x (agent) |

## Procedure
[`procedure/fx07.ps1`](procedure/fx07.ps1) creates the test accounts `hostspd-std` (Users) and
`hostspd-plu` (Users + Performance Log Users). It copies the PoC binary to
`C:\ProgramData\hostspd-poc` and runs [`procedure/probe.cmd`](procedure/probe.cmd) as each
identity. The probe records `whoami /groups /priv`, starts and stops
`logman start … -rt -ets` on the provider, and runs the monitor with `--console --for 4`.
Identities ran through scheduled tasks. Exceptions: the standard user and the non-elevated
admin, whose tasks did not run (`0x41303` = no batch-logon right, `0x41301` = still running at
collection), were run with `Start-Process -Credential` from session 1 instead.

## Observations ([`raw/run1/`](raw/run1/))
| Identity | Integrity | `logman -rt` | PoC monitor |
|---|---|---|---|
| standard user | Medium | **Access denied** | **Access denied** (`0x80070005`) |
| admin, not elevated | Medium | **Access denied** | **Access denied** |
| standard user + **Performance Log Users** | Medium | OK | OK, events received |
| admin, elevated | High | OK | OK, events received |
| LocalService | System | OK | session started; 0 events in its 4 s window (delivery not demonstrated) |
| NetworkService | System | OK | OK, events received |
| SYSTEM | System | OK | session started; 0 events in its 4 s window (delivery not demonstrated) |

`events_seen` counts events before attribution. Nothing resolved during those two short windows,
so event delivery to LocalService and SYSTEM is not proven by this run.

The groups and privileges CSVs hold SIDs and account names. They stay on the lab, and only
their hashes are committed ([`withheld.sha256`](raw/run1/withheld.sha256)).

FX-06 later ran a full non-admin monitor as the Performance Log Users member: it detected its
own user's resolutions with zero leaks ([FX-06](../FX-06/README.md)).

## Verdict (build 26300.9974)
- C-25 **supported**: a standard user cannot consume the provider. X-01 resolved.
- C-05: consuming needs admin, LocalService, NetworkService, SYSTEM **or membership in
  Performance Log Users**.
- C-24 partly: LocalService can start the session; event delivery was not observed in the 4 s window. A restricted SID was not tried.
- Consequence for the design (GATE-004): no elevated process is needed at run time. A
  standard user added once to Performance Log Users (an admin action at install time) can run
  the monitor unprivileged. That group grants ETW control to its members in general, which
  is broader than this provider: this must be weighed in ADR-0007/0008 against a
  LocalService broker.

## Cleanup (FX-06/07/08/09, verified 2026-12-05)
| Item | State after cleanup |
|---|---|
| hosts | baseline (hash verified) |
| NRPT rules, test DNS server | 0 rules; nothing listening on UDP 53 |
| `hostspd-*` tasks and ETW sessions | none |
| Chrome policy key | removed |
| `C:\ProgramData\hostspd-poc` | removed |
| Test accounts `hostspd-std` and `hostspd-plu` | deleted; Performance Log Users has no members |
| Internet resolution | OK |

Left in place:
- `C:\Users\hostspd-plu`: its registry hive stays loaded until the next reboot. Delete it
  after a reboot.
- **Chrome 158 and Firefox 161**, installed with winget for FX-09. They are kept for future
  client tests; remove them with `winget uninstall` if they are not wanted.
- Rust toolchain (LAB-002) and `<LAB_ROOT>\Workspace\hostspd\`.
