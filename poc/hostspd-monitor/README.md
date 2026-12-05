# poc-hostspd-monitor

**EXPERIMENTAL PoC — not production detection logic.** Phase 0 harness (POC-01) that turns the
FX-02/FX-04 findings into a tray app. Validated only on Windows 11 26H2 build 26300.9974.

## What it does
- Consumes `Microsoft-Windows-DNS-Client` in a real-time ETW session `hostspd-poc`
  (keyword `0x8000000000000000`, level 4), events 3018/3019/3020 version 2, decoded with TDH
  (`ferrisetw`).
- Discards, inside the ETW callback, every event whose `ClientPID` is not in the monitor's own
  Windows session (security invariant 3; session, not user, granularity).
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
- `--console`: no tray, one line per detection on stdout (used by `experiments/POC-01`).

## Build and run (Windows)
```powershell
rustup toolchain install 1.99.1          # rust-toolchain.toml pins it; gnu or msvc host both work
cargo build --release -p poc-hostspd-monitor
# Run elevated (ETW real-time sessions need admin): right-click > Run as administrator,
# or a scheduled task with "Run with highest privileges".
target\release\poc-hostspd-monitor.exe
```
If a previous instance was killed, its session may linger: `logman stop hostspd-poc -ets`.
The monitor also stops a leftover session on start, which means **a second instance takes the
session away from the first**.

## Known gaps (it is a PoC)
Admin-only single process (no service/tray split, ADR-0007/0008); session-level attribution
with a PID-reuse race; fixed 250 ms S1 window; balloons, not the custom popup (F-11, F-14);
no mutes (F-15), DND (F-17), autostart (F-10), Spanish (P-06), settings, editor, installer;
no event-loss accounting surfaced in the UI; signals validated on one build only.

## Dependencies (ADR-0010 notes)
| Crate | Why | Alternative considered |
|---|---|---|
| `ferrisetw =1.2.0` (MIT OR Apache-2.0) | ETW session lifecycle and TDH decoding; keeps all ETW `unsafe` out of this crate | Hand-written `StartTraceW`/`ProcessTrace`/TDH over `windows-sys` (~500 lines of `unsafe`) |
| `windows-sys 0.59` | Tray icon, notifications, menu, `ProcessIdToSessionId`, process image name | A GUI framework (needs an ADR) |

`ferrisetw` pulls `windows 0.57`, `num`, `rand 0.8`, `zerocopy 0.7` and others (about 40 crates
in the Windows build). Acceptable for a PoC; a product would revisit it.
