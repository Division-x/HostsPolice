# FX-12: Least-privileged service identity for the DNS-Client consumer

| Field | Value |
|---|---|
| Experiment ID | FX-12: runs 1–2 (variants a–g), runs 3–4 (b and h) |
| Backlog item | [backlog/items/FX-12.md](../../backlog/items/FX-12.md) |
| Question | Which Windows service identity, least privileged first (ADR-0008), can start a real-time ETW session on `Microsoft-Windows-DNS-Client` and receive its events? |
| Code | `poc/hostspd-monitor` with the FX-12 `--service` mode (commit `7a7d55d` + this item's changes), build `F9ED69B2…74E769D2` |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64 |
| Date / operator | 2026-12-06 / Division-x (agent) |

## Procedure
[`procedure/fx12.ps1`](procedure/fx12.ps1). It registers the PoC as a real service
(`--service`: `StartServiceCtrlDispatcherW`, so service SID types apply) once per identity. It
runs it for 120 s while the driver resolves a `hosts` name once a second, and records the
service's own result line: counters, or the exact error. The service is then deleted.

| Variant | Account | Service SID type | Required privileges | Performance Log Users |
|---|---|---|---|---|
| a | LocalSystem | none | default | — |
| b | `NT AUTHORITY\LocalService` | unrestricted | default | — |
| c | LocalService | **restricted** | `SeChangeNotifyPrivilege` only | — |
| d | LocalService | **restricted** | default | — |
| e | virtual account `NT SERVICE\<name>` | unrestricted | default | — |
| f | virtual account | unrestricted | default | **member** |
| g | virtual account | **restricted** | `SeChangeNotifyPrivilege` only | **member** |
| h | LocalService | unrestricted | **`SeChangeNotifyPrivilege` only** | — |

Run 1 gave the service identities write access to the directory holding the binary. Run 2 used
the hardened procedure now in the file: the binary is in a directory only Administrators and
SYSTEM can write to, and the services can write only to `results/`. The run 1 binary directory
was deleted. The measured results do not depend on this.

## Raw evidence
[`raw/run1/`](raw/run1/), [`raw/run2/`](raw/run2/), [`raw/run3/`](raw/run3/), [`raw/run4/`](raw/run4/): `results.jsonl` (one line per variant,
including the localized `sc.exe` output) and `restore.txt`, with `SHA256SUMS`. Lab paths are
replaced by `<LAB_ROOT>`.

## Results (build 26300.9974)

| Variant | Run 1 | Run 2 |
|---|---|---|
| a LocalSystem | session OK, 334 events | session OK, 324 events |
| **b LocalService** | **session OK, 320 events** | **session OK, 316 events** |
| c LocalService, restricted SID, one privilege | `0x80070005` access denied | `0x80070005` |
| d LocalService, restricted SID | `0x80070005` | `0x80070005` |
| e virtual account | `0x80070005` | `0x80070005` |
| f virtual account in Performance Log Users | session OK, 330 events | session OK, 340 events |
| g f with restricted SID | `0x80070005` | `0x80070005` |
| **h LocalService, one privilege** | run 3: **session OK, 320 events** (b: 320) | run 4: **session OK, 320 events** (b: 336) |

Runs 3–4 (added for ADR-ARCH) ran only b and h. `sc qprivs` confirms h's list is exactly
`SeChangeNotifyPrivilege`.

- 110 lookups and 0 failed resolutions per variant. Events count every v2 3018–3020 seen in the
  window, from all processes on the machine, so ±5 % between variants is background activity.
- Every delivered event carried requester identity from 3006 extended data (`identity from
  3006` = `events_seen`).
- The error is returned while setting up the trace: session start or provider enable. The PoC
  does not tell which of the two failed.
- **A restricted service SID always fails**, even with Performance Log Users membership. The
  likely cause is the write-restricted token, but this is not proven.
- Restore verified after each run: 0 test services, 0 Performance Log Users members, 0
  `hostspd` ETW sessions, `hosts` back at its baseline hash.

## Interpretation
- **LocalService with an unrestricted service SID is the least-privileged identity that works,
  and it works with a required-privileges list reduced to `SeChangeNotifyPrivilege` (h).**
  It needs no group membership and no change to system security settings. It answers C-24, which
  FX-07 left open: LocalService receives events, not only starts the session.
- ADR-0008's first service choice (LocalService + `SERVICE_SID_TYPE_RESTRICTED`) **is not
  possible** on this build. The ADR-ARCH decision has to choose between:
  - LocalService unrestricted (variant b);
  - a virtual account added to Performance Log Users (f). This is broader: Performance Log Users
    controls every ETW session, FX-07.
- Not tried: granting the service SID access through the WMI/ETW security descriptors in the
  registry, which would let a restricted service start the session. That changes system
  security configuration at install time; it is an option for ADR-ARCH to weigh, not a result.

## Limits
- One build (26300.9974), Windows 11 Home.
- 120 s per variant. A 24 h run under the chosen identity belongs to SVC-01.
- End-to-end per-session routing (service → tray) is not tested here (Phase 2).
