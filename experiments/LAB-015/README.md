# LAB-015: Phase 4 exit run on the 0.1.0 release candidate

| | |
|---|---|
| Item | [LAB-015](../../backlog/items/LAB-015.md); ADR-0015 rule 4 |
| Release candidate | `HostsPolice-0.1.0-x64.msi`, CI run 49089005743 (REL-01's head `0537bec`, whose tree equals `dev` at `2ffdcf8` after the squash merge), sha256 `75b4879b…0dca6` |
| Procedure commit | `6489b94` (run1 at `4fbe601`, the same tree before a rebase) |
| Windows | Windows 11 Home 26H2, build 26300.10251, x64 |
| Date / operator | 2026-12-13 / Division-x (agent) |
| Lab lock | taken and released by each run; every restore check passed |

## Procedure
- **LAB-014** ([procedure](../LAB-014/procedure/run.sh)) on the candidate MSI. One change: the
  candidate's version is read from the MSI's name, and the upgrade package is one patch above it.
  The script used to say 0.0.0 and 0.0.1; here it is 0.1.0 and 0.1.1.
  - Install, then a standard user and an administrator save through UAC, and the service detects
    the saved entry.
  - Upgrade to 0.1.1 with agents running in two sessions: each agent restarts into the new
    executable (ADR-0027).
  - Repair, refused downgrade, uninstall with the agents left running: they exit on their own.
  - Teardown.
- **LAB-004** (`winlab.sh regression`, through
  [LAB-012's wrapper](../LAB-012/procedure/lab004.sh), which puts a temporary administrator at the
  console). The FX-11 protocol through the service built from the same tree, judged against OD-08.

## Expected observations
PASS in every run, with the figures of LAB-014 run14 and LAB-012's LAB-004 runs.

## Actual observations

| Run | Result | Notes |
|---|---|---|
| [LAB-014 run1](raw/lab014-run1/log.txt) | **PASS**, 28/28 | |
| [LAB-014 run2](raw/lab014-run2/log.txt) | FAIL, 13 | Harness, not product. A `merge-stack.sh` run in the same checkout switched branches mid-run. The rest of the run used the old script, which looked for 0.0.1, so there was no upgrade package (msiexec 1619). Restore passed. Not counted |
| [LAB-014 run3](raw/lab014-run3/log.txt) | **PASS**, 28/28 | Run from a separate worktree |
| [LAB-004 run1](raw/lab004-run1/summary.txt), [run2](raw/lab004-run2/summary.txt) | not executed | Precondition: the console user was the standard test user, and SVC-01's isolation step needs an administrator. Nothing changed on the lab |
| [LAB-004 run3](raw/lab004-run3/summary.txt) | **PASS** against OD-08 | 0 false `Confirmed` in 2,062 (550 collisions); 550/550; P95 65 ms; 7.8 MB; 0.27 % idle; 5/5 identities, 0 leaks |
| [LAB-004 run4](raw/lab004-run4/summary.txt) | **PASS** against OD-08 | 0 in 2,062 (550); 550/550; P95 65 ms; 7.8 MB; 0.23 % idle; 5/5, 0 leaks |

In both LAB-014 passes:
- the upgrade reported version 0.1.1;
- both agents restarted into the new executable;
- the downgrade was refused, and 0.1.1 stayed installed;
- after the uninstall, the agents exited on their own within 110 s;
- `hosts` and the backups were left alone.

## Interpretation
**Two PASS runs of LAB-014 and two of LAB-004 on the release candidate.** That meets LAB-015's
acceptance criterion and Phase 4's exit condition on the lab side. The other half of the exit,
publishing the preview, is the owner's (REL-01).

OD-23's budgets (editor ≤ 500 ms, writer ≤ 32 MB, MSI install ≤ 30 s) were not measured again on
this candidate. BEN-01 measured them on the build before it, whose code differs only in the
version number: 31–120 ms, 10.5 MB and about 2 s.

## Limitations
- One machine and one build.
- LAB-004 builds the service from source with the lab-sink feature, so it tests the candidate's
  code, not the MSI's binary. LAB-014 tests the MSI itself.
- The 0.1.1 upgrade package was built on the lab from the same tree. Its only change is the
  version number.

## Cleanup and rollback
Every run ended with its restore check passed: `hosts` byte-identical, no product, service, task,
temporary user or agent left. The console went back to the test user.
