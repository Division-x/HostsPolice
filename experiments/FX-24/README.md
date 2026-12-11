# FX-24: FX-02's capture on build 26300.10251 (ADR-0014)

| Field | Value |
|---|---|
| Experiment ID | FX-24 run 1 |
| Backlog item | [backlog/items/FX-24.md](../../backlog/items/FX-24.md) |
| Research question | Does the resolver behave on 26300.10251 as on 26300.9974, so that the UBR can be validated (ADR-0014)? |
| Hypothesis | Stated before the run: yes. Same signal table and same per-stimulus sequences as FX-02 run 2, except the answers of `www.example.com` (real DNS) |
| Related requirements | R-01, R-02, OD-08 |
| Related ADRs | ADR-0004, ADR-0005, ADR-0014 |
| Related claims | C-20 (build list) |
| Git commit | `raw/run1/commit.txt` (clean tree for the procedure; `experiments/FX-02/procedure/capture.ps1` and `analysis/` unchanged since FX-02) |
| Windows | Windows 11 Home 26H2, build 26300.10251, x64 (`raw/run1/build.txt`; the lab updated itself after 2026-12-09) |
| Environment | Lab laptop, SSH lab account (admin token), Windows PowerShell 5.1. Ground truth: LAB-003 minimal (DNS server on `127.0.0.53`, NRPT rule for `.hostspd.test` only) |
| Date / operator | 2026-12-11 / Division-x (agent) |
| Lab lock | taken and released by [`procedure/drive.sh`](procedure/drive.sh) |

## Why
AGT-04's lab battery on 2026-12-11 failed its agent GUI check with an `Inferred` card where
`Confirmed` was expected, on AGT-04's commit and on `dev` (`b5141d6`) alike: the lab had updated
itself to 26300.10251, which was not in `VALIDATED_BUILDS`, so ADR-0004 caps the class. That is
correct behaviour, but it makes every battery fail on this lab. ADR-0014 says a new UBR is
checked by rerunning FX-02's capture, as FX-20 did for 26300.10248.

## Procedure
[`procedure/drive.sh`](procedure/drive.sh) `run1 <private dir>`:
1. takes the lock and records the state (hosts hash, NRPT rules, UDP/53 listeners, `hostspd*`
   sessions, Dnscache);
2. starts the ground-truth server and NRPT rule, checks that `d4.hostspd.test` answers from it;
3. runs [FX-02's `capture.ps1`](../FX-02/procedure/capture.ps1) `-Reps 10`, unchanged: 10
   repetitions × 14 scenarios × 6 APIs, cold and warm, plus the P09 sequence, with all keywords
   and levels to an `.etl`, decoded to JSON lines; hosts restored in `finally`;
4. removes the ground truth, fetches the unsanitized files to a private folder, sanitizes them
   with [FX-02's `sanitize.py`](../FX-02/analysis/sanitize.py) into `raw/run1/`;
5. compares the state with the state before; releases the lock only if equal.

Then, on the workstation, FX-02's own analysis and a line-by-line comparison:

```bash
python3 experiments/FX-02/analysis/sequences.py experiments/FX-24/raw/run1 > experiments/FX-24/analysis/run1-sequences.txt
python3 experiments/FX-02/analysis/signals.py   experiments/FX-24/raw/run1 > experiments/FX-24/analysis/run1-signals.txt
python3 experiments/FX-24/analysis/compare.py experiments/FX-24/analysis/run1-sequences.txt experiments/FX-24/analysis/run1-signals.txt
```

[`analysis/compare.py`](analysis/compare.py) (FX-20's) masks only the addresses in `www.example.com`
lines, which are real DNS answers.

## Expected observations
Per the hypothesis: 0 differing signal-table lines, 0 differing stimuli after the mask.

## Actual observations
- 1,685 stimuli, as in FX-02 run 2; 13,558 events, 12,618 kept after sanitization, 940 dropped
  (FX-02 run 2: 12,618 kept).
- **Signal table** ([`analysis/run1-signals.txt`](analysis/run1-signals.txt)): byte-identical to
  FX-02 run 2, all 111 lines. 0 `Confirmed` on a non-hosts source; the DNS server saw none of
  the hosts or collision names during their stimuli.
- **Sequences** ([`analysis/run1-sequences.txt`](analysis/run1-sequences.txt)): 1,685 of 1,685
  identical after the mask ([`analysis/compare-run1.txt`](analysis/compare-run1.txt)). Without
  the mask 72 lines differ, all `www.example.com` (`dns-internet`) stimuli, and only in the public
  addresses the real DNS returned (their set and order); the event sequences are the same.
- The comparison applied to FX-02 run 2 itself gives 0 differences (sanity check of the script).
- State after = state before (`raw/run1/state-*.json`); hosts restored byte-exact
  (`raw/run1/restore.txt`).

## Raw evidence
[`raw/run1/`](raw/run1/) (sanitized; [`SHA256SUMS`](raw/run1/SHA256SUMS)): `events.jsonl`,
`stimuli.jsonl`, `dns-log.jsonl`, `restore.txt` (converted from UTF-16), `etl.sha256`,
`build.txt`, state before and after. The unsanitized files stay outside the repository; the
`.etl` was deleted on the lab after the run.

## Interpretation
On 26300.10251 the DNS-Client provider emits the same events, with the same `QueryOptions` and
`Status` values, for every stimulus FX-02 defined. S1 and S2 behave as on 26300.9974. The
build meets ADR-0014's check, so `(26300, 10251)` joins `VALIDATED_BUILDS`
(`crates/win/src/decode.rs`).

## Limitations
- One run, one machine (the lab). ADR-0014 asks for the FX-02 capture; FX-11's budget on this
  build is LAB-004's, not run by this item (LAB-012 runs it for Phase 3's exit).
- The same limitations as FX-02 (one PowerShell process, no packet capture, single-family
  non-bypass requests have no signal).

## Cleanup and rollback
hosts restored by `capture.ps1` (`match=True`), NRPT rule removed and server stopped
(`nrpt-remove.ps1`: 0 rules, 0 UDP/53 listeners), no `hostspd*` session, Dnscache running. The
lab work folder keeps the unsanitized JSON files (lab-only); the `.etl`, the sources and the
bundle were deleted.

## Verdict
26300.10251 behaves as 26300.9974 for every FX-02 stimulus: **validated** (ADR-0014).
