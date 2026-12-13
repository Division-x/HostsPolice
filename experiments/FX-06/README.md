# FX-06: User and session attribution and isolation

| Field | Value |
|---|---|
| Experiment ID | FX-06 (run 6 is the reference run; runs 1–5 below) |
| Backlog item | [backlog/items/FX-06.md](../../backlog/items/FX-06.md) |
| Question | Can each DNS-Client event be attributed to the requesting user **and** session, so a monitor reports only its own user's resolutions, with zero leaks? |
| Code | [`poc/hostspd-monitor`](../../poc/hostspd-monitor/README.md) on top of commit `40b4db7` with the uncommitted attribution changes of this branch (binary SHA-256 `E469CB1B…6CA775`) |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64 |
| Accounts | interactive user (RID 1000, admin, session 1); `hostspd-std` (RID 1006, standard user); `hostspd-plu` (RID 1007, standard user + Performance Log Users); SSH lab account (RID 1005, admin, session 0); SYSTEM |
| Date / operator | 2026-12-05 / Division-x (agent) |
| Lab lock | Held for FX-06/07/08/09 |

## Procedure
[`procedure/fx06.ps1`](procedure/fx06.ps1) adds one hosts name per stimulus identity
(`192.0.2.70–76`), then runs two phases. In each phase a monitor runs `--console`, and
[`procedure/stim.ps1`](procedure/stim.ps1) (5 × `[Dns]::GetHostAddresses`, AF_UNSPEC) runs
concurrently from 7 identities, each with its own name:

| Stimulus | User | Session | Elevated |
|---|---|---|---|
| `s1-me-elevated` | interactive user | 1 | yes |
| `s1-me-limited` | interactive user | 1 | no |
| `s1-std` | hostspd-std | 1 | no |
| `s1-plu` | hostspd-plu | 1 | no |
| `s0-plu-batch` | hostspd-plu | 0 (batch task) | no |
| `s0-ssh` | SSH lab account | 0 | yes |
| `s0-system` | SYSTEM | 0 | yes |

- Phase 1: monitor as the interactive user, session 1, elevated.
- Phase 2: monitor as `hostspd-plu`, session 1, **not admin**, started with
  [`procedure/launch-as.ps1`](procedure/launch-as.ps1).

Accounts that run in session 1 are started with `Start-Process -Credential` from session 1:
a standard user has no batch-logon right, so a scheduled task fails with `0x41303`. Passwords
are random per run, live only in memory and in an admin-only file that is deleted after use.

Monitor attribution in run 6:
- Event 3006 is written by the requesting process itself. With
  `EVENT_ENABLE_PROPERTY_SID | _TS_ID`, ETW attaches that process's user SID and session.
- The monitor remembers that identity per PID and accepts a 3018/3019/3020 (`ClientPID`)
  only when the identity equals its own token user **and** session. Anything else is
  discarded before any queue.
- A live-process lookup remains as a fallback; in run 6 it was never needed.

## Observations (run 6, [`raw/run6/`](raw/run6/))
| Monitor | Reported | Expected | Leaks from other identities |
|---|---|---|---|
| interactive user, elevated | `own-a` 5, `own-b` 5 (= `s1-me-elevated`, `s1-me-limited`) | 10 | **0** of 25 (`std`, `plu`, `plu-batch`, `ssh`, `system`) |
| hostspd-plu, non-admin | `plu-self` 5 (= `s1-plu`) | 5 | **0** of 30, including the same user in session 0 (`s0-plu-batch`) |

- Counters: phase 1 `events_seen=110 (identity from 3006: 110) unattributed=58`; phase 2
  `events_seen=124 (identity from 3006: 124) unattributed=114`. Every decisive event was
  attributed from ETW's own identity data, none from a process lookup.
- Elevation does not split a user: the elevated and limited processes of the same user are
  both reported. This is the intended scope (same user, same session).
- RDP and fast user switching with two interactive desktops were **not executed**: Windows 11
  Home has no RDP server, and the lab has one console.

## Earlier runs (kept on the lab)
- **run 1:** no output captured. A GUI-subsystem binary under `& exe > file` writes nothing;
  fixed with `Start-Process -RedirectStandardOutput -Wait`.
- **run 2:** attribution by `OpenProcess` + token lookup when the event arrived, ETW flush 1 s.
  0 leaks, but 4/5 per identity: the last resolution of each short-lived process arrived after
  the process had exited and was discarded.
- **run 3:** 50 ms flush (`EVENT_TRACE_USE_MS_FLUSH_TIMER`): 5/5, 0 leaks; the race was only
  made smaller.
- **runs 4–5:** identity from 3006 extended data: 5/5, 0 leaks.

## Verdict (build 26300.9974)
- C-04 **supported**: the extended SID and TS_ID on 3006 identify the requester's user and
  session.
- C-22 **supported**: the v2 `ClientPID` is the requester; header PID/SID of 3016–3020 belong
  to Dnscache.
- GATE-002: **0 leaks** across 7 identities and 2 monitor identities. The PID-reuse window
  between a 3006 and its 3018 is open but small (milliseconds, in-order delivery). A
  Process Start Key binding would close it.
