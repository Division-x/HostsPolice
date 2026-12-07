# Lab battery (ADR-0017 rule 10, LAB-006)

`battery.ps1` tests **one commit** on a Windows desktop.

1. It fetches the commit into an empty directory and verifies it is the exact commit.
2. It builds the workspace natively and runs the workspace tests, then the
   `needs:windows-lab` tests (`-- --ignored`).
3. It runs the smoke checks of the real binaries.
4. It stops whatever it started and compares the machine's state with the state before.

It prints one line per check (`passed`, `failed`, `skipped`, `not executed`) and a
`RESULT: PASS|FAIL` line. It exits 0 only on PASS, and it fails if any check failed or was not
executed. `skipped` is used only for "this commit has nothing to run here".

Whether a branch needs the battery is decided by
`python3 scripts/check_platform_independent.py --battery origin/dev`, not by judgement. Paste the
summary into the PR (template, "Checks"). A new push needs a new run.

## Running it

**On the owner's lab** (from Linux, with SSH access):

```bash
scripts/lab/winlab.sh battery <commit> [ITEM-ID]
```

The wrapper does the following:
- It takes the lab lock, and stops with "not executed" if the lab is busy.
- It sends the commit as a `git bundle`, so the lab does not fetch from GitHub.
- It runs **this checkout's** `battery.ps1`, so the tested commit cannot change what tests it.
- It releases the lock only if the restore check passed. Otherwise the lock stays and the
  recovery is manual (`docs/lab/windows-lab.md` §6).

**On a code owner's own machine** (ADR-0017 rules 9 and 12), in PowerShell:

```powershell
git clone https://github.com/Division-x/HostsPolice hostspd; cd hostspd
git fetch origin pull/<N>/head:pr-<N>            # external PRs: review the whole diff first
powershell -NoProfile -ExecutionPolicy Bypass -File testing\lab\battery.ps1 `
  -Source $PWD -Commit (git rev-parse pr-<N>) -WorkDir $env:TEMP\hostspd-battery-<N> -Operator <you>
```

Run the `battery.ps1` from your own reviewed checkout (`dev`), not from the PR. The script
removes environment variables that look like secrets (`*TOKEN*`, `*SECRET*`, `GH_*`, …) before
anything is built.

## Prerequisites for a machine

- A Windows **desktop** on a supported build (ADR-0014: 26H2, build 26300). The battery fails
  on Windows Server or another build.
- Git for Windows, and `rustup` with the version in `rust-toolchain.toml`.
  - The owner's lab builds with the `x86_64-pc-windows-gnu` host (LAB-002).
  - The MSVC host with Build Tools works too.
  - The summary records which toolchain was used.
- An elevated administrator, or a member of **Performance Log Users**, for the checks that start
  ETW sessions (FX-07). Under a standard user those checks are *not executed* and the run fails.
- Disk: one release build of the workspace (about 1 GB in `-WorkDir`). The sources and the build
  tree are deleted at the end; the summary and `logs\` stay.

## What it checks today

| Check | Fails when |
|---|---|
| preconditions | not a desktop, unsupported build, `git`/`cargo`/`rustup` missing, `-WorkDir` not empty |
| checkout | the commit cannot be fetched, or `HEAD` differs from it |
| build | `cargo build --workspace --release --locked` fails |
| tests | `cargo test --workspace --release --locked` fails or runs 0 tests |
| `needs:windows-lab` tests | `-- --ignored` fails (*skipped* if the commit has none) |
| poc loss probe (DEP-01) | `--loss-probe` in any mode exits non-zero, does not print JSON, cannot query its session, or leaves `hostspd-dep01` running |
| detector service (SVC-01) | The product `hostspd-service`, installed as `hostspd-battery-svc` with ADR-0016's identity, does not reach Running, has no `hostspd-detector` ETW session while running, does not stop with exit 0, or leaves its session behind. Not executed without an elevated admin; fails without touching anything if a `hostspd-detector` session already exists |
| restore | `hosts` SHA-256, `hostspd*` ETW sessions, processes and services, or the Dnscache state differ from before. The values are written only to `logs\restore.log` |

The tests run in release mode so that one build serves the tests and the smoke checks. CI runs
them in debug mode on every PR.

## Adding a check

A Windows-facing or GUI feature adds its check **in the same PR**:

- **A Rust integration test** that needs the lab: mark it `#[ignore = "needs:windows-lab"]`
  (ADR-0017 rule 2). The battery runs it with `--ignored`; nothing else changes.
- **A smoke check of a real binary:** add an entry to `$SmokeChecks` in `battery.ps1`.
  - `Applies` returns `$true` when the tested commit contains the feature, so older commits skip
    the check.
  - `Run` returns `'passed'|'failed', '<detail>'`, using the release binaries in `$Bin`.
  - Anything the check changes must be restorable. If the restore check does not already cover
    it, extend `Get-LabState`.
- **A GUI check** follows the same pattern once the desktop phase starts. The battery has none
  today.

Never print user names, SIDs, host names or addresses in a detail line: the summary is public.

## Limitations

- It runs under the caller's identity. A non-admin test identity per check needs LAB-002's test
  accounts.
- It does not check `hosts`-writing or DNS behaviour: no such product code exists yet (Phase 1).
  LAB-004 is the long per-build run; it is expected to reuse this harness.
