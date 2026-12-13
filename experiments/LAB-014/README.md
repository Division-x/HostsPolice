# LAB-014: the MSI on the lab

| Field | Value |
|---|---|
| Backlog item | [backlog/items/LAB-014.md](../../backlog/items/LAB-014.md) |
| Question | Does the MSI built by CI install, work for a standard user and an administrator, upgrade, repair, refuse a downgrade and uninstall on the lab as ADR-0025 and ADR-0026 say? |
| Package | `HostsPolice-0.0.0-x64.msi` from CI run 48964317951 (`dev` at dde9622), SHA-256 `99a44d4b…ddbff87`; the 0.0.1 upgrade package built on the lab (below) |
| Git commit | first line of each `raw/run*/log.txt` |
| Windows | Windows 11 Home 26H2, build 26300.10251 |
| Date / operator | 2026-12-12 / Division-x (agent) |
| Lab lock | taken and released by [`procedure/run.sh`](procedure/run.sh) |

## Procedure
[`procedure/run.sh`](procedure/run.sh) `<run> <ci-run-id>` drives LAB-012's tools against the
installed product:
- [`ed.ps1`](procedure/ed.ps1), [`probe.ps1`](procedure/probe.ps1) and FX-22's `uac.ps1`;
- [`installer/smoke.ps1`](../../installer/smoke.ps1) for the install and uninstall checks.

1. Lock and record the state. Download the CI artefact. Build on the lab an **upgrade package
   0.0.1**: version and a throwaway ProductCode changed in the lab's copy only, binaries rebuilt
   with that version so that they differ.
2. Save `hosts`, append a fixture, then `msiexec /i /qn` the CI package. Smoke checks: service as
   ADR-0016/0026, folder DACL, files, shortcut, no sign-in entry, no agent started.
3. **Standard user** `hostspd-user-a` at the console:
   - starts the installed agent with its defaults (service `hostspd-detector`, `%APPDATA%`
     settings);
   - opens the editor, adds a name, and saves through the credential prompt;
   - checks: banner, line written, one backup in `%ProgramData%\hostspd\backups`, the flush seen
     by a later resolution, and the installed service's detection card.
4. **Administrator** `hostspd-admin-t` (temporary) at the console: same save through the consent
   prompt, one more backup.
5. **Upgrade** to 0.0.1 while both agents run:
   - exit code, version, service running, backups and the user's settings kept;
   - the installed agent is 0.0.1's;
   - the agents' PIDs before and after; whether a restart is pending.
6. **Repair:** delete the installed writer, `msiexec /fa`. It must be back with the same hash.
7. **Downgrade:** installing 0.0.0 over 0.0.1 must be refused, with 0.0.1 still installed.
8. **Uninstall:** smoke checks (service, folder, shortcut and Installed apps gone); `hosts` not
   touched by the uninstall; backups kept (ADR-0025 §7).
9. Teardown: `hosts` back byte-identical, per-user leftovers removed, administrator removed. The
   state after must equal the state before.

Then, on the same commit, the lab battery and LAB-004 (LAB-012's [`lab004.sh`](../LAB-012/procedure/lab004.sh)).

## Results

| Run | Result | What it showed |
|---|---|---|
| run1 | FAIL 5 | The administrator's editor was asked for before that agent existed (a slow first sign-in), and two backup checks expected a fixed count. The raw folder was lost (worktree removed before copying, my error); [`raw/run1/console.txt`](raw/run1/console.txt) is the console output kept at the time |
| run2 | FAIL 3 | The probe read the first `hostspd-agent` of any session: user-a's, whose windows are not on the administrator's desktop |
| run3 | FAIL 3 | Same symptom. Debugged by hand ([`raw/debug-admin/notes.txt`](raw/debug-admin/notes.txt)): both agents used one scheduled-task name, so the administrator's agent never started, and the driver's `--show editor` became that session's first agent, which does not open the editor. Driver fault, not the product's |
| run4 | **PASS** | Every check. But the upgrade package's binaries were identical to 0.0.0's, so Windows Installer replaced nothing in use |
| run5 | **PASS** | Upgrade with rebuilt binaries. `msiexec` 0, the agent on disk is 0.0.1's, no restart pending, and **the running agents keep their PIDs** (finding below) |
| run6 | **PASS** | All 24 checks, now including the user's settings file kept by the upgrade; the agents again keep their PIDs |
| run7 | FAIL 2 | INS-03 (ADR-0027) first build: the agents kept their PIDs. Their executable was identified by times and size, which the upgrade did not change |
| run8 | FAIL 2 | Identified by volume and file index now, but both agents had their editor open (after a save) and an open editor held the restart |
| run9 | FAIL 4 | Only unsaved edits hold it now: **both agents restarted 10 s after the upgrade**. The lab's SSH connection was lost after the repair step; restored by hand |
| run10 | FAIL 15 | The console stayed on another user, so the standard-user steps did not run; the connection was lost after the repair again. Restored by hand |
| run11 | FAIL 16 | With Restart Manager hooks in the agent (later removed). user-a had no session left. Connection lost after the repair. Windows Installer events 1025 (agent file in use by a process in another session), 1038 and 1005; Restart Manager closed only the service |
| run12 | FAIL 4 | Repair in the default mode (`/fpecms`) with a log: still exit **1641**, and its command line had no `REBOOT` |
| run13 | FAIL 5 | `REBOOT=ReallySuppress` added to `/f`: still absent from the command line, exit 1641. `msiexec /f` calls `MsiReinstallProduct`, which takes no properties |
| run14 | **PASS** | All 28 checks: both agents restarted into 0.0.1 within 10 s of the upgrade; the repair (through `/i REINSTALL=ALL REINSTALLMODE=pecms REBOOT=ReallySuppress`) restored the writer with exit 0/3010 and no restart; the agents left on their own within 110 s of the uninstall |

- Every lab run restored the state (state after = state before), except run1, whose aborted
  first attempt left nothing installed, and runs 9–13, restored by hand once the connection was
  back (`state-after-manual.json`: the same, except the console user). `hosts` was byte-identical each time.
- Lab battery on the same commit: **PASS 11/11**.
- LAB-004 on the same commit: **PASS against OD-08**, isolation 5/5 identities, 0 leaks ([`raw/lab004/`](raw/lab004/summary.txt)).

## Findings
- **Running agents are not closed by an upgrade** (run5, now [INS-03](../../backlog/items/INS-03.md)).
  - Windows Installer moves the in-use `hostspd-agent.exe` aside and installs the new one: exit 0,
    no reboot.
  - The old agents go on with the old code until their user signs in again.
  - ADR-0020 rule 3 assumed a protocol mismatch could only mean a broken install. After a future
    protocol change, it would also follow an ordinary upgrade.
  - Fixed by [ADR-0027](../../docs/adr/0027-agent-restart-on-upgrade.md): run9 and run14 show
    both agents restarting into the new executable within 10 s.
- **A silent repair through `msiexec /f` restarts Windows when an agent of another session holds
  its executable** (runs 9–13, exit 1641). `/f` calls `MsiReinstallProduct`, which takes no
  properties, so `/norestart` and `REBOOT` never apply. Through `/i … REINSTALL=ALL
  REINSTALLMODE=pecms REBOOT=ReallySuppress` it returns 0 or 3010 instead (run14;
  [installer/README.md](../../installer/README.md)).
- The product behaved as ADR-0025 and ADR-0026 say in every step the driver reached correctly.
  The failures of runs 1–3 and 9–13 were the driver's.

## Limitations
- LAB-004 and the battery build their own binaries: LAB-004 needs the `lab-sink` feature, and
  the battery registers its own test service. They run on the same commit as the installed
  product, not on the MSI's files.
- The 0.0.1 package is a lab-only build, not a CI one.
- One lab, one build. The service-recovery actions were read, not triggered.
