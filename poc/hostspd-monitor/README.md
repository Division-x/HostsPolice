# poc-hostspd-monitor

**EXPERIMENTAL PoC — not production detection logic.** Phase 0 harness (POC-01) that turns the
FX-02/FX-04 findings into a tray app. Validated only on Windows 11 26H2 build 26300.9974.

## What it does
- Consumes `Microsoft-Windows-DNS-Client` in a real-time ETW session `hostspd-poc`
  (keyword `0x8000000000000000`, level 4, extended data SID + TS_ID, 50 ms flush), events
  3006 and 3018/3019/3020 version 2, decoded with TDH (`ferrisetw`).
- Attribution (security invariant 3): event 3006 is written by the requesting process, so its
  extended SID and session are the requester's. Inside the ETW callback, a 3018–3020 whose
  `ClientPID` does not map to the monitor's own user **and** session is discarded before any
  queue. Fallback when no 3006 was seen: the live process's token; if unreadable → discard
  ([FX-06](../../experiments/FX-06/README.md): 0 leaks).
- Classifies per address ([`src/classify.rs`](src/classify.rs), unit-tested on any OS):
  - `Confirmed (S2)`: cache lookup with `BYPASS_CACHE` returned addresses.
  - `Confirmed (S1)`: the resolver's hosts-only companion lookup (`0x38`) in the same
    `QueryBlob` marks the first answer as hosts-sourced.
  - `Inferred`: a cache hit with no wire query and no S1 within 250 ms whose name and address
    match the current hosts file.
  - Nothing else is reported (DNS answers, NXDOMAIN, cache hits not in hosts).
- Tray icon with Windows notifications (one per batch), per-hostname counts, in-memory history
  of 100 entries (double-click or menu), pause, exit. Polls hosts every second and notifies when
  it changes (F-02). Nothing is written to disk.
- `--console`: no tray, one line per detection on stdout (used by the experiments);
  `--for <secs>` exits after that time. On exit it prints counters to stderr: events seen,
  how many got their identity from 3006, and drops (worker queue, attribution, UI queue).
- `--service --for <secs> --out <file>` (FX-12 only): the same capture inside a real Windows
  service started by the SCM, to test service identities. It writes the counters, or the exact
  error, to `<file>`.
- `--dump --for <secs>` (FX-13 only): raw binding fields of every 3006 and 3016–3020 as TSV,
  with extended SID, session and Process Start Key. The output contains SIDs and names: lab use
  only, sanitize before committing.
- `--forge <victim_pid> <count> [name]` (FX-15 only): an attacker model. Registers the DNS-Client
  provider GUID and writes `count` forged 3018 v2 events naming `victim_pid` as the requester.
- All queues are bounded; under overload it drops and counts, never blocks the ETW thread
  ([FX-08](../../experiments/FX-08/README.md)).

## Build and run (Windows)
```powershell
rustup toolchain install 1.99.1          # rust-toolchain.toml pins it; gnu or msvc host both work
cargo build --release -p poc-hostspd-monitor
# Needs one of: elevated admin, or (no admin at run time) membership in Performance Log Users:
#   net localgroup "Performance Log Users" <user> /add    (once, as admin; then log off/on)
target\release\poc-hostspd-monitor.exe
```
If a previous instance was killed, its session may linger: `logman stop hostspd-poc -ets`.
The monitor also stops a leftover session on start, which means **a second instance takes the
session away from the first**.

## Known gaps (it is a PoC)
Single process (no service/tray split, ADR-0007/0008); PID-reuse window between 3006 and 3018
(Process Start Key not used); fixed 250 ms S1 window; ETW `EventsLost` not read by the app; balloons, not the custom popup (F-11, F-14);
no mutes (F-15), DND (F-17), autostart (F-10), Spanish (P-06), settings, editor, installer;
loss counters only on the console; signals validated on one build only.

## Dependencies (ADR-0010 notes)
| Crate | Why | Alternative considered |
|---|---|---|
| `ferrisetw =1.2.0` (MIT OR Apache-2.0) | ETW session lifecycle and TDH decoding; keeps all ETW `unsafe` out of this crate | Hand-written `StartTraceW`/`ProcessTrace`/TDH over `windows-sys` (~500 lines of `unsafe`) |
| `windows-sys 0.59` | Tray icon, notifications, menu, `ProcessIdToSessionId`, process token user, process image name | A GUI framework (needs an ADR) |

`ferrisetw` pulls `windows 0.57`, `num`, `rand 0.8`, `zerocopy 0.7` and others (about 40 crates
in the Windows build). Acceptable for a PoC; a product would revisit it.
