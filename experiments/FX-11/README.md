# FX-11: OD-08 budget verification on Windows 11 26H2

| Field | Value |
|---|---|
| Experiment ID | FX-11: run 1, c3 probe, run 2 (reference), 24 h soak |
| Backlog item | [backlog/items/FX-11.md](../../backlog/items/FX-11.md) |
| Question | Does the PoC meet the owner-approved budget (`docs/requirements.md` §5) end to end, against independent ground truth? |
| Code | `poc/hostspd-monitor`. Run 1: build `E469CB1B…6CA775`. Run 2 and soak: build `C843D12D…88C781`, which includes the blob-reuse fix found here |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64 |
| Ground truth | LAB-003 server + NRPT rule; one server log per run (`dns-log.jsonl`) |
| Date / operator | 2026-12-05 / Division-x (agent) |

## Procedure
[`procedure/fx11.ps1`](procedure/fx11.ps1) runs the monitor (`--console`) in the same session and
user as the stimuli.

**Negatives** (must never be `Confirmed`):

| Kind | Count | What it does |
|---|---|---|
| `neg-collision-nohosts` | 400 | `c1` is in hosts with the **same** address the DNS server returns, but `DnsQuery_W` asks with `NO_HOSTS_FILE` (`0x40`) or `NO_HOSTS_FILE`+`BYPASS_CACHE` (`0x48`). DNS answers with the same name and IP while hosts holds them |
| `neg-collision-toggle` | 150 | `d4` is added to hosts with its DNS address, resolved, removed, then resolved again from DNS. Same name and IP, while the monitor's hosts snapshot may still list it |
| `neg-plain` | 1,512 | DNS-only and NXDOMAIN names × 4 APIs × cold and warm |

**Positives:** 400 on `h4` (hosts only) and `c3` (hosts = DNS) through `GetAddrInfoW` AF_UNSPEC
and `DnsQuery_W` bypass, plus 150 `d4` positives from the toggle.

**Scoring:** [`analysis/budget.py`](analysis/budget.py) assigns each monitor line to the latest
stimulus of the same name. For ground truth it checks whether the server logged that name
before the next stimulus.

**c3 probe:** [`procedure/c3probe.ps1`](procedure/c3probe.ps1), 100 × `h4`/`c3` with a full
DNS-Client capture.

**Soak:** [`procedure/soak.ps1`](procedure/soak.ps1), started by
[`procedure/soak-start.ps1`](procedure/soak-start.ps1) as scheduled task `hostspd-soak`
(SYSTEM). It runs 24 h, resolving a hosts name every second and `www.example.com` every
10 s, and samples memory, handles, threads and CPU every 5 min.

## Observations
**Run 2** ([`analysis/run2-budget.txt`](analysis/run2-budget.txt), [`raw/run2/`](raw/run2/)):

| Kind | n | `Confirmed` | `Inferred` | Server saw the query |
|---|---|---|---|---|
| negative, collision `NO_HOSTS_FILE` | 400 | **0** | 0 | 400 / 400 |
| negative, collision toggle | 150 | **0** | 0 | 150 / 150 |
| negative, plain (cold / warm) | 1,512 | **0** | 0 | 756 cold; warm ones came from the cache |
| positive (AF_UNSPEC, bypass, toggle) | 550 | **550** | 0 | 0 (server never queried) |

- Detection-to-report latency for `Confirmed`: p50 64 ms, **P95 65 ms**, max 68 ms.
- Every negative collision really came from DNS: the server logged each one.

**Run 1** ([`analysis/run1-budget.txt`](analysis/run1-budget.txt)): same negatives, 0
`Confirmed`. Positives: 536/550 `Confirmed` (97.45 %); 14 were reported `Inferred` (13 `c3`,
1 `h4`).
- **Idle:** 656 ms of CPU in 600 s (≈ 0.11 % of one core), working set 9.1 MB, 154 handles
  ([`raw/run1/idle.json`](raw/run1/idle.json)).

**c3 probe** ([`raw/c3probe/`](raw/c3probe/)): the resolver emitted the S1 companion on
**every** request (200/200), so the gap in run 1 was not Windows.

The cause is in the PoC classifier. Windows **reuses `QueryBlob`** across consecutive
requests of the same process. The expiry queued for an earlier request could fire between a new
request's lookup and its companion, and it evicted the new lookup, which was then reported
`Inferred`. It is fixed by expiring only the lookups that are due, with regression test
`reused_blob_does_not_expire_newer_lookup`; run 2 was made after the fix. A remaining,
documented corner can only lose an `Inferred` (a later request's wire query on a reused blob),
never create a `Confirmed`.

**Soak** ([`raw/soak/`](raw/soak/)): 2026-12-05 12:55 → 2026-12-06 12:56 (lab time), monitor
as SYSTEM in session 0, one hosts lookup per second and one DNS lookup every 10 s.
- 288 samples, one every 5 min. The monitor was alive in all of them, with 0 failed resolutions.
- **Private bytes 2.19–2.39 MB, flat:** 2.39 MB at most in the first hour, 2.32 MB in the last.
  Handles stayed at **133** in every sample.
- Threads went from 6 to 3 after start-up. Working set fell from 9.1 to 3.2 MB as Windows
  trimmed it.
- CPU: 292 s over 86,101 s, **0.34 % of one core** under this load.
- **85,620 reports, all `Confirmed` (S1)** for the hosts name; none for the DNS name. The
  longest gap between two reports was 1.1 s. The driver counted 85,323 hosts lookups at the last
  sample, and it ran about 5 more minutes.
- stderr: 826,020 events, all with identity from 3006. 0 dropped for a full queue or UI. 635,128
  were discarded as another user's or session's, as designed.
- `monitor-exit.txt` has no exit code: `Start-Process -PassThru` did not keep it. The process
  had ended by itself at `--for` when checked.

## Budget verdict (build 26300.9974)
| Metric | Budget | Measured | Verdict |
|---|---|---|---|
| False `Confirmed` | 0 in ≥ 2,000 negatives, ≥ 500 collisions | 0 in 2,062 (550 collisions), each run | **met** |
| Recall on dual-family / bypass | ≥ 95 % | 100 % (run 2) | **met** |
| Resolutions failed because of the monitor | 0 | 0 (FX-08, ~1.4 M) | **met** |
| Added latency, cached resolution p50 | ≤ +50 µs | +15–35 µs (FX-08) | **met** |
| Working set | ≤ 15 MB | 9.1 idle, 12.6 under saturation | **met** |
| Detection-to-report P95 | ≤ 500 ms | 65 ms | **met** |
| CPU while idle | < 1 % of one core | ≈ 0.11 % | **met** |
| Soak 24 h | no growth, no crash | private bytes and handles flat for 24 h; alive throughout; 0 errors | **met** |

## Cleanup (done 2026-12-06)
Verified: task removed, NRPT rule removed, DNS server stopped, hosts = baseline, no `hostspd-*`
ETW session, no monitor process, lock released.

1. `Unregister-ScheduledTask hostspd-soak -Confirm:$false`.
2. Check hosts = baseline (the soak restores it itself).
3. Run `nrpt-remove.ps1` with `powershell -ExecutionPolicy Bypass -File` (the lab's policy is
   `Restricted`, so `& nrpt-remove.ps1` silently does nothing), and stop the DNS server (pid
   file in `<LAB_ROOT>\Workspace\hostspd\FX-02\`).
4. Check that no `hostspd-*` ETW session is left.
5. Release the lab lock.
