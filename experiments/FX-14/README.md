# FX-14: Detector lifecycle: Dnscache restart, lock, Modern Standby, hibernation, user switching

| Field | Value |
|---|---|
| Experiment ID | FX-14 run 1 (one continuous 64-minute capture through every transition) |
| Backlog item | [backlog/items/FX-14.md](../../backlog/items/FX-14.md) |
| Question | Does a real-time DNS-Client session in a LocalService service survive the transitions a service lives through? Are events lost? Is the requester identity still right afterwards? |
| Code | `poc/hostspd-monitor` with the FX-14 changes in this PR (`--service --dump --log`), built on `db0bf3c`; binary `8B26BE67…0DA7` |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64; laptop with Modern Standby (S0 low power idle) and hibernation, no S3 |
| Date / operator | 2026-12-06 / Division-x (agent, remote) and the owner (console steps) |

## Procedure
[`procedure/`](procedure/): `fx14-start.ps1`, `fx14-mark.ps1`, `fx14-stop.ps1`, and the two
helpers `driver.ps1` and `sampler.ps1`. Lab lock held for the whole run.

**Setup** (`fx14-start.ps1`)
- Three `hosts` entries: `sys.`, `u1.` and `u2.fx14.hostspd.test`.
- A temporary standard account, the **test user**, with a random password. It is deleted at the
  end.
- The **detector**: service `hostspd-fx14` running as LocalService (unrestricted service SID,
  `SeChangeNotifyPrivilege` only, as ADR-0016 A3). It runs the PoC `--dump`: every 3006 and
  3016–3020 event with SID, session and Process Start Key, appended to a file.
- Three **drivers**, each resolving its own name once a second through the system resolver and
  logging time, sequence, result, PID and session:
  - `sys`: SYSTEM, session 0;
  - `u1`: the owner, in their console session;
  - `u2`: the test user, started at that user's logon.
- A **sampler** (SYSTEM) logs every 10 s the service state and PID, the Dnscache PID, who owns
  the console and the ETW session's lost-buffer count (`logman`).

**Transitions, in order**

| # | Transition | Done by |
|---|---|---|
| 1 | Dnscache crash: its process killed (it runs alone in its svchost); the SCM recovery action restarts it | agent (`fx14-mark.ps1 -Label dnscache-kill`) |
| 2 | Workstation lock, then unlock | agent (lock), owner (unlock) |
| 3 | Modern Standby, about 2.5 min | owner |
| 4 | Hibernation, about 7 min | owner |
| 5 | Fast user switching: owner → test user (first logon) → owner → test user → test user signs out → owner | owner |
| 6 | AC power unplugged for 42 s | owner |

**Stop** (`fx14-stop.ps1`): stop flag, tasks and service removed, ETW session stopped. Then it
exports the power and session events since the start: time, provider, ID and session number
only. Finally it removes the test user and its profile, restores `hosts` and writes
`restore.txt`.

**Analysis**: [`analysis/lifecycle.py`](analysis/lifecycle.py). ETW timestamps and the drivers'
wall clock are different clocks, so events are matched to driver lines **by order**, not by
time:
- each resolution yields exactly one A-record 3006 and one 3018 for that PID and name, and FX-13
  saw no reordering;
- so after the lines written before the capture started, the k-th event is the k-th line;
- the alignment is checked by the per-segment clock offset, which must stay tight.

## Raw evidence
[`raw/run1/`](raw/run1/), with `SHA256SUMS`:
- `dump.tsv.gz`: the service's capture. Only the test names are kept. SIDs are replaced by
  labels: `SID-OWNER`, `SID-TEST-USER`, `SID-SYSTEM`, and `SID-OTHER` for events the Dnscache
  service writes.
- `sys.log`, `u1.log`, `u2.log` (drivers), `sampler.log`, `transitions.log`, `events.tsv`,
  `restore.txt`.

Result: [`analysis/run1.json`](analysis/run1.json). The unsanitized capture gives the same
result once its SIDs are mapped to the same labels. It is kept off the repository.

Times below are seconds from the start mark (wall clock).

## Results (build 26300.9974)

**The capture.** The service process (one PID for the whole run) and its ETW session were never
restarted and the provider was never re-enabled.
- `logman` reported 0 lost buffers in all 306 samples.
- The capture ran from 52.2 s to the stop at 3869 s.

**Every resolution was captured, with the right identity:**

| Driver | Resolutions in the capture | Failed | With 3006 and 3018 | 3006 identity = driver's | 3018 header PID = live Dnscache |
|---|---|---|---|---|---|
| `sys` (SYSTEM, session 0) | 3,244 | 0 | 3,244 | 3,244 (`SID-SYSTEM`, 0) | 3,244 |
| `u1` (owner, session 1) | 3,236 | 0 | 3,236 | 3,236 (`SID-OWNER`, 1) | 3,236 |
| `u2` (test user, session 2) | 242 | 0 | 242 | 242 (`SID-TEST-USER`, 2) | 242 |

Each driver has exactly as many 3006 and 3018 events as lines once the capture is running. The
offset check below confirms the alignment.

**Per transition:**

| Transition | When (s) | Detector | Events lost | Identity after it | What the system did |
|---|---|---|---|---|---|
| Dnscache crash | kill 87.6, running 88.5 | survives | 0 | correct | SCM restarted Dnscache in under 1 s under a new PID (event 7031). The session went on delivering the new process's events with no re-enable. The query in flight waited: its 3006 → 3018 took 48.8 ms, against at most 10.1 ms elsewhere in this run. No resolution failed |
| Lock and unlock | lock 185.2; unlock not logged | survives | 0 | correct | Nothing observable: the owner's driver kept resolving while locked. Lock and unlock leave no event without audit policy |
| Modern Standby | 2870.2 → 3017.1 (147 s; Kernel-Power 506/507) | survives | 0 | correct | Session-1 processes were paused for the whole 147 s (u1 driver), and so was the SYSTEM sampler. The SYSTEM driver ran twice during standby, and both resolutions were captured |
| Hibernation | 3060.7 (Kernel-Power 42) → resume ~3471.7 (clock corrected, Kernel-General 1); 408.6 s without any resolution | survives | 0 | correct | Everything froze and resumed. **ETW timestamps jumped 8.48 s ahead of the system clock at hibernation entry and stayed there** (offset +5 ms before, +8.478 s after, ±10 ms) |
| Fast user switching | owner disconnected 3491.5; test-user logon 3514.7; switches at 3729.8 / 3736.5; test-user logoff 3770.3; owner back 3778.1 | survives | 0 | correct | Processes of a **disconnected** session keep running and resolving: the owner's while the test user had the console, the test user's while the owner had it. Their 3006 kept their own SID and session. The test user's sign-out ended its driver |
| AC → battery → AC | 3784.5 / 3826.6 (Kernel-Power 105) | survives | 0 | correct | Nothing observable |

**Clock offset** (3006 timestamp minus the driver's wall-clock time for the same resolution,
min / median / max):
- before hibernation: −49 / +5 / +10 ms;
- after it: +8,460 / +8,478 / +8,484 ms.

The one outlier is the SYSTEM driver's last resolution before hibernation (3063.9 s). Its event
already carries the new offset, so the jump happened at hibernation entry, not on resume.

**Restore**: `service_left=False tasks_left=0 user_left=False profile_left=0 etw_sessions=0
hosts_restored=True`. Lab state verified after the run, lock released.

## Interpretation
- **Under the ADR-0016 A3 identity, a single long-lived real-time session needs no recovery
  logic** for:
  - a Dnscache crash;
  - lock;
  - Modern Standby;
  - hibernation;
  - fast user switching;
  - a power-source change.

  It neither loses events nor misattributes. The FX-13 identity binding (header SID, session and
  start key on 3006) holds across every transition. For the cases measured, the service does not
  need to restart the session or re-enable the provider.
- **A Dnscache restart breaks provenance, not the session.** After the restart the genuine
  events carry a new header PID. A detector that read the Dnscache PID once (the FX-15 PoC does)
  would reject every genuine event from then on. It would fail closed, but blind. The PID must
  be re-resolved when it changes: WIN-01 and SVC-01 below.
- **ETW timestamps are not wall-clock time after hibernation.** Within the session they stay
  ordered and consistent. Against the system clock they were off by 8.5 s after one hibernation,
  and nothing says the offset will not grow with more transitions. This confirms ADR-0004's rule
  never to bind across sources by time. Anything that compares an event time with
  `GetSystemTime*` must not depend on the two clocks agreeing: OD-08 latency measurements, the
  mute expiry of F-21, any "recent" window.
- **Disconnected sessions keep resolving.** Their events are correctly attributed to their own
  session, but nobody is looking at that session. What a per-session agent does with detections
  of a disconnected session is a Phase 2 question, not decided here.
- **Modern Standby is not a pause for everything.** SYSTEM work can still resolve names during
  standby, and the session captures it. User-session processes were fully paused in this run.

## Limits
- **One run, one laptop, build 26300.9974.** Durations: Modern Standby 147 s and hibernation
  about 7 min. Long standby periods (hours, network-connected maintenance) are not measured.
- **Not tested:**
  - network change: lab rule, never alter the lab's network access;
  - S3 sleep: not supported by this hardware;
  - reboot and shutdown: no authorization during this run, and a service starts fresh anyway;
  - RDP: Windows 11 Home;
  - a crash of the detector service itself, and the SCM restarting it.
- **Service notifications not tested.** The service did not ask the SCM for power or session
  notifications (`SERVICE_CONTROL_POWEREVENT`, `SERVICE_CONTROL_SESSIONCHANGE`). F-21 needs them
  to reset mutes on lock, suspension, hibernation and logon/logoff. Lock and unlock leave no
  event-log trace by default, so the event log is not a substitute.
- **Delivery latency after resume is not measured.** The dump records event timestamps, not
  delivery times.
- **Unlock time unknown.** The owner unlocked between 185 s and 2870 s, and nothing logs it.
- **Harness stop.** The PoC's stop handler exits the process without reporting
  `SERVICE_STOPPED`, so the SCM logged event 7034 at the stop and the counters file was not
  written. The capture itself ran to the stop.
- The test user had a single logon session (session 2): its first logon, with profile creation,
  then disconnected, reconnected and signed out. Its driver ran 244 s.
