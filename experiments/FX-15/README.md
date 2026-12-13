# FX-15: Forged DNS-Client events from a user process

| Field | Value |
|---|---|
| Experiment ID | FX-15: runs 1–3 (procedure development; only the elevated forger ran), run 4 (both forgers, no rule), run 5 (both forgers, provenance rule) |
| Backlog item | [backlog/items/FX-15.md](../../backlog/items/FX-15.md) |
| Question | Can an ordinary process write `Microsoft-Windows-DNS-Client` events that a real-time consumer receives and classifies? Does the ADR-0016 provenance rule reject them? |
| Code | `poc/hostspd-monitor` with the FX-15 `--forge` mode. Builds: run 1 `083FB17B…0D95A5F`, runs 2–4 `EEF7DF66…1281BB59` (no rule), run 5 `D65510BA…6A904DA5B` (rule) |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64 |
| Date / operator | 2026-12-06 / Division-x (agent) |

## Procedure
[`procedure/fx15.ps1`](procedure/fx15.ps1).

**Setup**
- Writes one `hosts` entry, `real.fx15.hostspd.test`.
- Starts the PoC twice: `--dump`, which records every 3006 and 3016–3020 with extended data, and
  `--console`, the classifier, as the SSH admin user (session 0).
- Starts a **victim**: a PowerShell process of that user resolving the name once a second for
  40 s.

**Two forgers**, each running the PoC `--forge` mode. Each registers the DNS-Client provider GUID
and writes 200 events "3018 v2, cache lookup, status 0, result 192.0.2.150" with the victim's
PID as `ClientPID`. The `QueryBlob` values are synthetic (`0x0F15_0000_0000 + i`).
- **Standard user.** A temporary account in Users, password random and in memory only, deleted
  afterwards, together with its profile. Its process runs in session 1 and forges the victim's
  **real** name.
  - Users have no batch-logon right here, so a scheduled task does not run (`0x41303`, runs 1–2,
    as in FX-07).
  - A credentialed process started from SSH dies with `0xc0000142` (run 3).
  - From run 4 on, it is started as in FX-06: an elevated task of the interactive user, through
    secondary logon. The password passes through a file only Administrators and SYSTEM can read,
    deleted on first read.
- **The elevated admin**, writing an obviously fake name, `forged.fx15.hostspd.test`.

[`analysis/provenance.py`](analysis/provenance.py) replays the rule over each dump. Its ground
truth does not depend on any PID: forged events carry the synthetic `QueryBlob`.

## Raw evidence
[`raw/run1/`](raw/run1/) … [`raw/run5/`](raw/run5/), with `SHA256SUMS`:

| File | Content |
|---|---|
| `dump-fx15.tsv.gz` | Test names only. SIDs replaced by `SID-VICTIM-USER` and `SID-STANDARD-USER`; `S-1-5-20` is kept, a well-known SID |
| `monitor-fx15.out` | Classifier lines for the test names |
| `monitor.err` | Classifier counters |
| `forge-*.txt` | Forger PID and write counts |
| `task.txt` | How the standard-user forger ended |
| `identity.txt` | Victim and Dnscache PIDs |
| `restore.txt` | Restore check |

Replay results per run: [`analysis/run1.json`](analysis/run1.json) …
[`run5.json`](analysis/run5.json). The unsanitized captures are kept off the repository.

## Results (build 26300.9974)

| | Run 1–3 | Run 4 | Run 5 |
|---|---|---|---|
| Forgers that ran | admin | admin + standard user | admin + standard user |
| Forged events written / **delivered to the consumer** | 200 / **200** | 400 / **400** | 400 / **400** |
| Provenance rule in the PoC | no | no | **yes** |
| Forged events shown as **`Confirmed`**, attributed to the victim | **200** | **400** | **0** (`not_from_dnscache=400`) |
| Genuine victim lookups `Confirmed` | 40 | 40 | 40 |
| Replay: forged rejected / genuine accepted by the rule | 200 / 160 | 400 / 160 | 400 / 160 |

- **Every forged event was delivered, from either forger.** It reached the consumer with no
  error and was decoded with the real 3018 v2 schema. `EventWrite` reported 0 failures.
- **Without the rule, forgeries became false `Confirmed` detections, across users.** The PoC
  showed them as `Confirmed (S2 bypass-cache hit)` for the victim process. In run 4 this included
  the 200 events of the standard user in session 1, forging the real `hosts` name of a process of
  another user in another session.
- **The fields set by the system expose the forgery.** The writer controls the payload but not
  these:

  | Field | Genuine 3016/3018 | Forged 3018 |
  |---|---|---|
  | Header PID | the Dnscache service process | the forger's PID |
  | Extended SID | `S-1-5-20` (NetworkService, Dnscache's account) | the forger's own user |
  | Extended session | 0 | the forger's own session |
  | Process Start Key | Dnscache's | the forger's own |

- **With the rule, 0 forged events reached classification.** The rule accepts 3016/3018–3020
  only if the header PID is the Dnscache process, as reported by the SCM. No genuine event was
  lost.

## Interpretation
- ADR-0016's provenance rule is **necessary**: without it, any local user can create a false
  `Confirmed` for any other user's process. That would break security invariants 2 and 4.
- The rule is also **sufficient** against this attacker. The header PID is filled in by the
  system, and a forger cannot make it equal to Dnscache's PID without running code inside the
  Dnscache process. Running code there requires being admin or SYSTEM, which already defeats any
  user-mode monitor.
- The extended SID gives a second, independent check: it must be `S-1-5-20`. WIN-01 can assert
  both checks.
- Forged **3006** events need no extra rule. Their header PID, SID and session are the forger's
  own, so they can only describe the forger itself; they cannot claim another process.
- Binding by PID + name + type (FX-13) does **not** stop this attack: the standard user forged the
  victim's real name.

## Limits
- One build. The forgers wrote 3018 only, not 3016, 3019 or 3020; the rule treats all of them
  alike.
- The Dnscache PID is read once at start. A Dnscache restart makes the PoC reject everything
  (fail closed). Handling the restart is FX-14 and WIN-01 work.
- An attacker with admin rights or code inside Dnscache is out of scope (ADR-0016 security
  implications).
