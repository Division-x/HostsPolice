# POC-01: End-to-end PoC monitor on the lab

| Field | Value |
|---|---|
| Experiment ID | POC-01 (run 1 headless, plus a manual tray check and a passivity check) |
| Backlog item | [backlog/items/POC-01.md](../../backlog/items/POC-01.md) |
| Question | Can a passive monitor built on the FX-02 signals report hosts resolutions live, without false `Confirmed`, and without querying DNS itself? |
| Code | [`poc/hostspd-monitor`](../../poc/hostspd-monitor/README.md) (crate `poc-hostspd-monitor`), built on the lab with Rust 1.99.1 `x86_64-pc-windows-gnu`, release profile, 2.0 MB |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64 |
| Ground truth | LAB-003 minimal server + NRPT rule, as in FX-02 |
| Date / operator | 2026-12-05 / Division-x (agent) |
| Lab lock | Same lock as FX-02 (held across both) |

## Procedure
1. Build: `cargo build --release -p poc-hostspd-monitor` on the lab. `cargo clippy -D warnings`,
   `cargo fmt --check` and the 6 unit tests also ran there (pass).
2. Headless run: [`procedure/e2e.ps1`](procedure/e2e.ps1) `-Reps 5` starts the monitor with
   `--console` (stdout redirected), adds a hosts fixture (`h4`, `h6`, `c1` = collision with the
   DNS zone), and drives 4 APIs × 7 names × 5 repetitions plus the P09 sequence (`c3`), then kills
   the monitor, stops its leftover ETW session, restores hosts.
3. [`analysis/e2e_table.py`](analysis/e2e_table.py) → [`analysis/e2e-run1.txt`](analysis/e2e-run1.txt).
4. Tray: the monitor started without arguments in the interactive session (scheduled task,
   highest run level), hosts entry `h4` added, `GetHostAddresses("h4.hostspd.test")` run in a
   loop, screenshot through the lab's MCP server.
5. Passivity: ETW capture of the DNS-Client provider (all keywords/levels) while the tray
   monitor handled 5 detections and one hosts-file change; count events whose header PID or
   `ClientPID` is the monitor's.

## Observations
Headless run (`e2e-run1.txt`; 143 stimuli, 67 detection lines + 1 "hosts file modified"):

| Stimulus (ground truth) | `gai-unspec` | `DnsQuery_W-bypass` | `gai-family` | `DnsQuery_W-std` |
|---|---|---|---|---|
| hosts (`h4`, `h6`) | Confirmed 10/10 | Confirmed 10/10 | Inferred 10/10 | Inferred 10/10 |
| hosts, DNS has same name+IP (`c1`) | Confirmed 5/5 | Confirmed 5/5 | Inferred 5/5 | Inferred 5/5 |
| DNS cold, DNS warm, NXDOMAIN, `www.example.com` | no report 20/20 | no report 20/20 | no report 20/20 | no report 20/20 |

- P09 (`c3`): the raw output has one `Confirmed (S1)` and one `Inferred` line for the two
  after-add stimuli, as expected; the table script puts both on the second stimulus because the
  two are only 400 ms apart and ETW delivery is batched (an analysis artifact, recorded as is).
- ETW real-time delivery arrived in batches about 1–2 s after the stimulus.
- Tray: a Windows notification "Resolved from hosts (Confirmed) — `h4.hostspd.test -> 192.0.2.10 |
  Confirmed (S1 hosts-only companion) | pwsh.exe (pid …) (x2)`" was shown
  ([`raw/tray-notification.png`](raw/tray-notification.png), cropped to the notification).
  The tray menu (history, pause, exit) was **not** exercised.
- Passivity: 115 DNS-Client events captured, **0** with the monitor as header PID or
  `ClientPID` (capture SHA-256 `DD175A9D…C656B`, kept on the lab).
- Working set of the tray process: about 12 MB right after start (one `Get-Process` sample, not a
  benchmark).

## Incidents
- A monitor started from an MCP PowerShell command looked dead to a later `Get-Process` (empty
  output through MCP) but was alive. `logman stop hostspd-poc` then stopped its session, and a
  second instance was started. The first was killed. Lesson recorded in the PoC README: a
  second instance takes over the session name.
- Killing the monitor leaves its ETW session running (no `Drop`); the e2e script and the
  monitor's start-up both stop a leftover `hostspd-poc` session.

## Limitations
Single build, single user and session, admin only (FX-07 not run), no browsers or other
runtimes (FX-09), no load or event-loss test, no resource benchmark (F-40), tray menu not
exercised, no standard-user or cross-session test (FX-06).

## Cleanup
See [FX-02 Cleanup](../FX-02/README.md#cleanup-and-rollback): hosts = baseline, task
`hostspd-poc-tray` unregistered, no `hostspd-*` session, NRPT and server removed.

## Verdict (build 26300.9974 only)
The PoC works end to end: 30/30 hosts resolutions on dual-family/bypass paths reported
`Confirmed`, 30/30 single-family hosts resolutions reported `Inferred`, 0/81 non-hosts (80 plus the P09 DNS stimulus)
resolutions reported, and the monitor issued no DNS-Client activity of its own.
