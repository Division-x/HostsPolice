# BEN-01: the installed product measured on the lab (F-40)

| | |
|---|---|
| Item | [BEN-01](../../backlog/items/BEN-01.md); requirement F-40, budgets OD-08 and OD-14 (`docs/requirements.md`) |
| Windows | Windows 11 Home 26H2, build 26300.10251, 8 logical cores, on AC power |
| Product | `HostsPolice-0.0.0-x64.msi`, CI run 49030309278 (commit `d878258`, AGT-06), sha256 `1392093a…3713a`, 8,060,928 bytes |
| Procedure commit | run1 `f36f41b`; run2 and run3 `9284b0f` |
| Date / operator | 2026-12-12 / Division-x (agent) |
| Lab lock | taken and released by `run.sh` for each run; restore check passed in all three |

## Procedure
[`procedure/run.sh`](procedure/run.sh) reuses LAB-014's driver (`ed.ps1`, `probe.ps1`) and SVC-01's
load worker. [`procedure/ben.ps1`](procedure/ben.ps1) measures. Steps:

1. **MSI time.** The CI-built MSI is installed and uninstalled silently three times. Each
   `msiexec` call is timed from start to exit.
2. **Install.** The MSI is installed with LAB-014's `hosts` fixture. The console goes to
   `hostspd-user-a`, whose settings say the update check was already done today, so the agent
   makes no request. Then its agent starts.
3. **Idle.** After a 60 s wait, the service and the agent are sampled every second for 300 s:
   working set, private bytes, handles and CPU time.
4. **Editor open time.** In the user's session, [`procedure/editor-time.ps1`](procedure/editor-time.ps1)
   asks the running agent for its editor (`hostspd-agent --show editor`) five times. It times the
   wait until the editor's window exists, polling every 10 ms, then closes the window.
5. **Load.** Two workers in the user's session resolve a fixture name 30,000 times each
   (`GetAddrInfoW`, 1 ms sleep between lookups). Every lookup is a `hosts` hit the service
   detects and sends to the agent. Both processes are sampled for 120 s from the start.
6. **After the load.** Idle again: 120 s of samples.
7. **Writer.** One save through the editor with the temporary administrator's credentials (UAC).
   `hostspd-writer` is sampled every 50 ms: peak working set and how long it lived.
8. **Teardown.** LAB-014's teardown runs, then its state check, before and after.

CPU is the process's CPU time divided by wall time: "% of one core" (OD-08's unit), and divided
again by 8 for the share of the whole machine.

## Expected observations
None was written down before run1, so there is no prior hypothesis to compare against. This is a
measurement item: the figures below are the result.

## Actual observations
Logs: [`raw/run1/log.txt`](raw/run1/log.txt), [`raw/run2/log.txt`](raw/run2/log.txt),
[`raw/run3/log.txt`](raw/run3/log.txt). Per-second samples: `raw/runN/{idle,load,after}.csv`.

**Run1: FAIL, harness bug.** The workers' duration overflowed a 32-bit cast in `ben.ps1`, so one
of the two lines was lost. Its numbers below agree with runs 2 and 3, but it is not counted. In
run1 each worker did 15,000 lookups, which may have ended before the 120 s window did. Runs 2
and 3 doubled that (each worker ran 486–488 s), so their load window is fully under load.

| Measurement | Run 2 | Run 3 | OD-08 / OD-14 budget |
|---|---|---|---|
| MSI install, 3 cycles | 2.09 / 2.04 / 2.03 s | 2.06 / 2.03 / 2.03 s | — |
| MSI uninstall, 3 cycles | 2.04 / 2.03 / 2.02 s | 2.03 / 2.02 / 2.03 s | — |
| Service idle: working set (median / peak) | 7.3 / 7.5 MB | 7.3 / 7.5 MB | ≤ 15 MB |
| Service idle: CPU | 0.248 % of one core | 0.289 % | < 1 % of one core |
| Agent idle: working set (median / peak) | 12.5 / 15.5 MB | 12.5 / 15.5 MB | ≤ 128 MB |
| Agent idle: CPU | 0.010 % of one core | 0.010 % | ≤ 3 % |
| Editor open (5 opens) | 111, 31, 47, 47, 31 ms | 120, 31, 32, 63, 48 ms | — |
| Load: lookups | 2 × 30,000, 0 failed, ~123/s | 2 × 30,000, 0 failed, ~123/s | — |
| Service under load: working set / CPU | 7.4 MB / 1.16 % of one core | 7.3 MB / 1.03 % | — |
| Agent under load: working set / CPU | 27.4 MB / 8.2 % of one core (1.0 % of the machine) | 27.2 MB / 8.0 % (1.0 %) | — |
| After the load: service / agent working set | 7.3 / 9.8 MB | 7.4 / 9.9 MB | — |
| After the load: service / agent CPU | 0.245 % / 0.013 % | 0.206 % / 0.013 % | — |
| Writer during one save: peak working set, lifetime | 10.5 MB, 5.2 s | 10.5 MB, 5.1 s | — |
| Restore | passed | passed | — |

Handles stayed flat in every window: service 81, agent 195 idle and 263–270 after the first
detections.

## Interpretation
- **Within budget.** Every OD-08 and OD-14 figure of the installed product is within budget, by a
  wide margin. The service's numbers agree with LAB-004 and LAB-012, which used a lab build.
- **Repeatable.** Runs 2 and 3 agree on every memory figure to 0.2 MB and on every CPU figure to
  0.05 percentage points or less, except the agent under load (8.2 % against 8.0 %).
- **The agent under a constant stream of detections** (about 123 a second, far above normal use)
  takes about 8 % of one core. That is about 1 % of the machine, and it drops back to 0.01 % when
  the stream stops. Its memory grows from 12.5 to 27.5 MB under load and settles at about 10 MB
  afterwards. No budget covers load. The figure is recorded here; it is not a limit.
- **Editor.** The first open of a run takes about 110–120 ms; later opens take 31–63 ms.
- **MSI.** An install or an uninstall takes about 2 s on this machine.

**Proposed budgets** (F-40). These figures become budgets only by owner decision, never by this
document. A proposal: keep OD-08 and OD-14 as they are, and add three:
- editor open ≤ 500 ms;
- writer ≤ 32 MB;
- MSI install ≤ 30 s.

Each is several times the measured figure, so a regression shows before a user notices it.

**Owner decision 2026-12-13 (OD-23):** accepted as proposed.

## Limitations
- One machine and one build. The figures are of this laptop.
- Polling resolution: `Start-Sleep -Milliseconds 10` sleeps about 15 ms on Windows, so editor
  times are ±15 ms.
- The editor time runs from the `--show editor` request, not from a click in the tray menu. A
  second agent process starts, forwards the request and exits; that cost is included.
- The load is SVC-01's load worker against the installed product. LAB-004's FX-11 protocol needs
  a lab-sink build of the service, which the MSI does not contain.
- The writer was sampled every 50 ms; its peak working set is the process's own
  `PeakWorkingSet64`, read while it lived.
- The update check was kept out of the idle window on purpose. It is one request a day
  (ADR-0028).

## Cleanup and rollback
LAB-014's teardown ran in each run:
- the product uninstalled;
- the per-user leftovers removed;
- `hosts` written back from that run's own copy;
- the temporary administrator deleted.

`state-before.json` and `state-after.json` are identical in every run, so the lock was released
each time.
