# WRT-01: Hosts writer on the lab (ADR-0023 validation)

| Field | Value |
|---|---|
| Experiment ID | WRT-01 (battery run and UAC run 1) |
| Backlog item | [backlog/items/WRT-01.md](../../backlog/items/WRT-01.md) |
| Question | Do the four HYP rows of ADR-0023 hold for the real writer, and does it pass every negative case in the ADR's "Validation requirements"? |
| Related requirements | F-32..F-35, OD-15..OD-18, OD-20; invariants 5 and 7; T3, T12 |
| Related ADRs | ADR-0023, ADR-0016 rule 4, ADR-0017 rule 10 |
| Related claims | C-49, C-53, C-54 |
| Git commit | battery: `30f901b`; UAC run: the same code (the procedure fix after it is in `procedure/run.ps1` only) |
| Windows | Windows 11 Home 26H2, build 26300.10248, x64; UAC defaults (as FX-22) |
| Date / operator | 2026-12-10 / Division-x (agent) |
| Lab lock | held for each run and released after the verified cleanup |

## Procedure
- **Battery** (`testing/lab/battery.ps1`, check *hosts writer (WRT-01)*): elevated over SSH,
  the real `hostspd-writer.exe` installed in `C:\Program Files\hostspd\` and driven by
  `examples\writer-drive.exe`, which calls the product's agent side (`hostspd_win::ui::writer`).
  From an elevated token `runas` does not prompt. Every case checks the result code, the bytes of
  `hosts` and its SDDL. Flushes are counted as `ipconfig.exe` starts seen by WMI. It does not use
  the DNS cache for this: the resolver re-reads `hosts` on every change.
- **UAC run** ([`procedure/run.ps1`](procedure/run.ps1), with FX-22's `uac.ps1` answering the
  prompt as SYSTEM on the secure desktop): `writer-drive.exe save` runs from a scheduled task
  with the session user's limited token, as the agent will. Cases:
  - the owner's administrator session: Yes (a1) and No (a2);
  - `hostspd-user-a`, signed in remotely with `testing/lab/session.ps1`, with a temporary
    administrator's credentials: a normal save (b1), then a save after the user created
    `C:\ProgramData\hostspd` (b2).
  The parent of every writer process was recorded from WMI while the case ran.
- `hosts` was copied before any write and put back byte-exact after each case.
- Windows lab tests (`crates/win/tests/writer_lab.rs`, `-- --ignored`) cover the checks the
  writer cannot be pointed at on the real `etc`: a junction as `etc`, a symbolic link as
  `hosts`, an unexpected final path, an extra hard link, and the descriptor write-back.

## Actual observations
Raw: [raw/battery-30f901b.txt](raw/battery-30f901b.txt), [raw/uac-a1.txt](raw/uac-a1.txt),
[a2](raw/uac-a2.txt), [b1](raw/uac-b1.txt), [b2](raw/uac-b2.txt),
[cleanup](raw/uac-cleanup.txt). The owner's account name and machine SIDs are replaced.

### HYP rows of ADR-0023
| HYP | Result |
|---|---|
| 1. `ReplaceFileW` succeeds while the writer holds `hosts` open sharing read and delete | **holds**: every save was `Saved` with the step-2 handle open (battery, a1, b1) |
| 2. Owner SYSTEM written back from a UAC-elevated token | **holds**: after a1 (consent) and b1 (credentials), owner SYSTEM and the SDDL identical to before. The write needed no `SeRestorePrivilege` on this build (lab test `descriptor_written_back_exactly`: "plain"); the fallback stays |
| 3. The writer's parent is the agent, under both prompts | **holds**: a1 and b1, the writer's parent was `writer-drive.exe`. The writer connected (`connected=true`), so its own parent and pipe-server checks passed. b2 also connected; its parent had already exited when WMI read the name |
| 4. A `ProgramData\hostspd` created first by a standard user is refused | **holds**: b2, folder owned by `hostspd-user-a`. Result `Unsafe`; `hosts` unchanged; the folder's SDDL unchanged; no `backups` inside |

### Validation requirements (battery, all on one run)
| Case | Result |
|---|---|
| Second instance of the agent's pipe name | refused |
| Writer outside a protected folder (copy in the work dir) | not started (`NotProtected`), no prompt |
| Save | `Saved`; exact bytes; SDDL identical; one backup holding the previous bytes; folder created `O:BA D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)`; one flush |
| Wrong hash | `Conflict`; no backup, no write, no flush |
| Bad version, wrong-direction kind, oversize header | `Rejected` |
| Unknown backup identifier | `Rejected` |
| Read-only `hosts` | `ReadOnly`; attribute not cleared by the writer |
| Extra hard link on `hosts` | `Unsafe` |
| Change 2 s after the write | `ChangedAfterSave` |
| Retention (25 old backups placed by hand) | `Saved`; 20 kept, the oldest removed |
| Restore of the first backup (list, then restore, one elevation) | `Saved`; original bytes; SDDL identical |
| `ProgramData\hostspd` owned by Users / a junction | `Unsafe`; nothing written there or through it |
| Restore check | `hosts`, its SDDL and attributes, both folders, services, tasks: unchanged |

In the lab tests, the junction as `etc`, the symbolic link as `hosts`, the final path through a
junction, the extra hard link (also for a delete) and the junction level in the protected-path
check are all refused.

### Descriptor: `SetSecurityInfo` does not restore it exactly
The first save on the lab used `SetSecurityInfo` as ADR-0023 rule 4 step 7 names it. The DACL then
gained the `SE_DACL_AUTO_INHERITED` flag (`D:AI(...)` instead of `D:(...)`): owner, group and
ACEs equal, the descriptor not. FX-21's `replace+sd`, the evidence the ADR cites, used
`SetFileSecurityW`, which writes the descriptor as given. The writer now uses
`SetKernelObjectSecurity` on the checked handle with the descriptor read in step 3. The result is
identical in the battery and the UAC run. The lab's `hosts` was put back with its original
descriptor right after the first run (SDDL verified).

## Interpretation
- The four HYP rows of ADR-0023 hold on build 26300.10248. Every negative case of its
  "Validation requirements" refuses as specified and leaves `hosts` unchanged.
- The ADR's named call for step 7 does not meet its stated outcome ("ends exactly as before").
  The writer follows the outcome and FX-21's method. The text of the Accepted ADR is not
  changed: [ADR-0024](../../docs/adr/0024-writer-descriptor-write-back.md) supersedes that phrase
  (owner decision, 2026-12-11).

## Limitations
- One run of each UAC case, one build, default UAC settings, unsigned writer.
- A Defender revert or quarantine was not provoked; `ChangedAfterSave` was shown with a write by
  another process, which is the only way the writer can see either (ADR-0023 rule 6).
- `etc` itself was never made a reparse point or given a link: that would mean altering a
  system folder on a machine with no snapshots. The same handle checks run in the lab tests on
  junctions and links the tests create.
- The agent is the lab driver, not the editor (AGT-04).

## Cleanup and rollback
Temporary administrator and its profile deleted. `hostspd-user-a` signed out and the console
returned to the owner. `C:\Program Files\hostspd`, `C:\ProgramData\hostspd` and
`C:\ProgramData\hostspd-wrt01` removed, tasks removed. `hosts` matches the baseline hash with
its original SDDL and attributes ([raw/uac-cleanup.txt](raw/uac-cleanup.txt)).

## Verdict
ADR-0023's HYP rows: **supported** (build 26300.10248). C-54 (`SetSecurityInfo` puts back the
same descriptor): **refuted**. Writing it as read restores it exactly.
