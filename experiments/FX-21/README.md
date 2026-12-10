# FX-21: writing hosts on 26H2: what survives and what reacts

| Field | Value |
|---|---|
| Experiment ID | FX-21 (run 0 aborted, run 1, run 2 with line-length follow-ups, Defender case) |
| Backlog item | [backlog/items/FX-21.md](../../backlog/items/FX-21.md) |
| Research question | When an elevated process writes `hosts` on build 26300, which write method keeps the file's security descriptor, attributes and identity; does the resolver pick the change up without a flush, in any encoding; what limits does it apply to lines and names; can a writer detect hard links and reparse points by handle; how does Defender react to a triggering entry? |
| Hypothesis | Stated before the run (llm-01 §M, E8): `ReplaceFileW` keeps attributes and ACL; a flush is needed after a write; encodings other than ANSI may not be read |
| Related requirements | F-32, F-34, R-05, R-07 |
| Related ADRs | ADR-0016 rule 4; threat model T3, T12 |
| Related claims | C-10, C-49, C-50, C-51 |
| Git commit | procedure at the branch's FX-21 commits (`procedure/run.ps1`, `procedure/line-length.ps1`) |
| Windows | Windows 11 Home 26H2, build 26300.10248, x64; Defender 4.18.26100.4, real-time on, Tamper Protection on |
| Environment | Elevated administrator over SSH (the writer will run elevated through UAC); script detached from SSH (WMI `Win32_Process.Create`) so a dropped link cannot leave `hosts` modified |
| Date / operator | 2026-12-10 / Division-x (agent) |
| Lab lock | taken 17:37, released 17:42 after the final check |

## Preconditions
`hosts` at the lab baseline (SHA-256 in the private notes), 824 bytes, ASCII, CRLF, attributes
`Archive`, owner SYSTEM, group SYSTEM, DACL fully inherited from `etc` (no explicit ACE,
no auto-inherited flag): `O:SYG:SYD:(A;ID;FA;;;SY)(A;ID;FA;;;BA)(A;ID;0x1200a9;;;BU)(A;ID;0x1200a9;;;AC)(A;ID;0x1200a9;;;S-1-15-2-2)`.
A byte copy went to `<LAB_ROOT>\Backups\hostspd\FX-21-<timestamp>.hosts` before every run.

## Procedure
`procedure/run.ps1`: every case starts from the baseline and is restored to it (bytes, owner,
group and DACL written back exactly with `SetFileSecurityW`, attributes), and the run stops at
the first restore that does not verify. Write methods: in-place (`File.WriteAllBytes`:
truncate and write), `ReplaceFileW` from a temporary file in `etc`, the same followed by
writing back the original owner, group and DACL (`replace+sd`), and `MoveFileExW` with
`REPLACE_EXISTING`. Pickup = time until `GetHostAddresses` returns the new entry.
`procedure/line-length.ps1`: lines of increasing length, by in-place writes.
`procedure/defender.ps1` (owner go-ahead 2026-12-10, lock 17:47–17:52): candidate entries that block a Microsoft
name, one at a time, written in place and watched for 60 s; stops at the first detection.

## Actual observations
Run 2 ([raw/run2/observations.tsv](raw/run2/observations.tsv)); run 1 gave the same results
except two transient sharing violations (below).

| Method | Plain file | Read-only | Hidden | Owner after | Group, DACL after | File ID |
|---|---|---|---|---|---|---|
| in-place | written, pickup 15 ms | refused (access denied) | refused (access denied) | SYSTEM | identical | kept |
| `ReplaceFileW` | written, pickup 1 ms | fails, error 5 | written, `Hidden` kept | **Administrators** | **changed**: machine "None" group, an explicit `SYSTEM:F` ACE, auto-inherited flag | new |
| `ReplaceFileW` + write back owner, group, DACL | written, pickup 2 ms | fails, error 5 | written, `Hidden` kept | SYSTEM | identical | new |
| `MoveFileExW` | written, pickup 2 ms | fails, error 5 | fails, error 5 | **Administrators** | **changed**: group and auto-inherited flag | new |

- **Sharing violations.** In run 1, `ReplaceFileW` failed once with error 32 on the read-only and
  hidden cases. Run 2 retried error 32 up to five times, 300 ms apart: the read-only case then
  failed with error 5 on the second try, and the hidden case wrote on the first try. Something
  (Defender or the DNS Client reading the file just changed) briefly holds `hosts` after a write.
- **Pickup, no flush needed.** Every method and every encoding was read within 1–32 ms, with no
  flush, even with a negative answer for the same name already cached (2–12 ms).
- **Encodings.** ANSI CRLF, ANSI LF, UTF-8 without BOM, UTF-8 with BOM and UTF-16 LE with BOM
  were all read (pickup 2 ms each).
- **Names per line.** At most 9 names after the address: with 10, 20 or 40 names only the first 9
  resolve; a line over the length limit resolves none.
- **Line length** ([raw/run2/line-length-*.tsv](raw/run2/)): lines of 992 characters were read
  (9 names of 108), lines of 999 or more were ignored whole (4 names of 246, which are short
  enough on their own).
- **Name length.** A name of 248 characters resolved, 258 and longer did not; a label of 63
  characters resolved, 64 did not.
- **Hard link.** A second link made `hosts` report `links=2` by handle. `ReplaceFileW` then
  gave `hosts` a new file with `links=1`, and the other name kept the old content.
- **Reparse points** (scratch files only; `hosts` itself was never replaced by a link): a
  symbolic link and a junction opened with `FILE_FLAG_OPEN_REPARSE_POINT` report
  `FILE_ATTRIBUTE_REPARSE_POINT`; opened normally, the symbolic link reports its target.
- **Defender** ([raw/defender/](raw/defender/)): `0.0.0.0 telemetry.microsoft.com` and
  `0.0.0.0 vortex.data.microsoft.com` raised nothing. `0.0.0.0 settings-win.data.microsoft.com`
  was detected 2 s after the write as `SettingsModifier:Win32/PossibleHostsFileHijack` (event
  1116, real-time protection, process `powershell.exe`), but Defender **did not revert or
  quarantine** the file: the entry stayed for the whole 60 s, and the threat stayed active until
  `Remove-MpThreat` (event 1117, action "clean", nothing found because `hosts` had already been
  restored). The write itself was not blocked.

## Raw evidence
`raw/run0-aborted/`: the first run, stopped by its own restore check after `ReplaceFileW`
(the procedure compared the DACL in a way that failed on the auto-inherited flag); `hosts`
was then put back by hand with `SetFileSecurityW` and verified. `raw/run1/`, `raw/run2/`:
observations, baseline metadata (machine SIDs replaced by `<machine-sid>`), console logs.
Checksums: `raw/SHA256SUMS`.

## Interpretation
- **Hypothesis partly refuted.** `ReplaceFileW` keeps attributes (`Hidden`) but not the security
  descriptor: the file gets the elevated writer's owner, its primary group and an explicit ACE.
  The rights are about the same, but the writer is then the owner of a system file and the
  file no longer matches what Windows set up. A writer that uses `ReplaceFileW` must write the
  original owner, group and DACL back from the descriptor it read under the same handle: that
  restores the descriptor exactly (`replace+sd`).
- In-place writing keeps everything, the file ID included, but it is not atomic, and .NET's
  create-and-truncate is refused on hidden files.
- `ReplaceFileW` and `MoveFileExW` refuse a read-only `hosts`: the writer must report that,
  not clear the attribute silently. Error 32 must be retried briefly.
- The DNS Client re-reads `hosts` on change within milliseconds, so a flush is not needed for
  the new entries to work, and every encoding tested is read. Whether to flush anyway (OD-20)
  is for FX-23 and the writer ADR.
- Validation limits for CORE-04: at most 9 names per line, lines under about 990 characters
  (the limit is between 992 and 999), names of at most 253 characters (the limit is between
  248 and 258: the DNS limit fits), labels of at most 63.
- A hard link to `hosts` is visible by handle (`nNumberOfLinks`), and a replace silently splits
  it, which is why the writer must refuse a multi-link file (T3).

## Limitations
- One build, one machine; the writer ran as an elevated administrator over SSH, not through UAC.
- Defender: one triggering name found among four tried; other names, other signature versions
  or a longer wait might lead to automatic remediation. Signatures 1.465.30.0, engine 1.1.26110.6.
- The exact line limit (between 992 and 999 characters) and name limit (between 248 and 258)
  were not narrowed further.

## Cleanup and rollback
After every case and at the end: baseline bytes written back in place, owner, group and DACL
written back exactly, attributes reset, DNS cache flushed. Final check: SHA-256 equal to the
baseline, descriptor identical, attributes `Archive`, no `fx21-*` file left in `etc`, one link,
one Defender detection in the history (cleared, not active). The file ID is new (any replace gives a new ID; it cannot be restored).

## Verdict
- C-49 (`ReplaceFileW` keeps hosts' attributes and ACL): **refuted** for the descriptor,
  supported for attributes (build 26300.10248); writing the descriptor back restores it exactly.
- C-50 (the DNS Client picks up a hosts write without a flush, in any common encoding):
  **supported** (build 26300.10248).
- C-51 (Windows' hosts limits): **supported** as measured: 9 names per line, lines under ~990
  characters, names up to 253, labels up to 63 (build 26300.10248).
- C-10 (Defender reverts or flags some hosts edits): **supported for flagging**, not for reverting
  (build 26300.10248, signatures 1.465.30.0): a block of `settings-win.data.microsoft.com` is
  flagged in 2 s and left in place for at least 60 s; the writer must check Defender's verdict
  after a write rather than expect a revert (T12).
