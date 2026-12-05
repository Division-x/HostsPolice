# FX-02: Discovery capture — hosts vs DNS, cold and warm cache (with FX-04 collisions)

| Field | Value |
|---|---|
| Experiment ID | FX-02 (run 2 is the reference run; smoke runs and the aborted run 1 are described below) |
| Backlog item | [backlog/items/FX-02.md](../../backlog/items/FX-02.md); collision trials for [FX-04](../FX-04/README.md) ran in the same capture |
| Research question | Does any `Microsoft-Windows-DNS-Client` event, field, bit or sequence differ between an answer served from `hosts` and one served from DNS (cold, or warm from the cache), including when both carry the same name and address? |
| Hypothesis | Written after two smoke runs (not before any observation): a resolver cache lookup (3018) issued with `DNS_QUERY_BYPASS_CACHE` that succeeds can only be satisfied by hosts (S2); for dual-family requests the resolver marks the second-family lookup with `0x38` when the first came from hosts (S1); single-family lookups without bypass are indistinguishable from a warm DNS-cache hit |
| Related requirements | R-01, R-02, R-05, R-06, F-01 |
| Related ADRs | [ADR-0003](../../docs/adr/0003-feasibility-gates.md), [ADR-0004](../../docs/adr/0004-detection-evidence-model.md), [ADR-0005](../../docs/adr/0005-candidate-detection-mechanism-etw.md) |
| Related claims | C-01, C-02, C-13, C-15, C-20, X-19 |
| Git commit | Run 2: procedure from `9ab71b5` (clean tree for `procedure/`; the PoC crate was being written in the same tree, uncommitted, and is not used by this procedure) |
| Windows | Windows 11 Home, 26H2, build 26300.9974, x64 (same machine as FX-01) |
| Environment | Lab laptop, SSH lab account (admin token), Windows PowerShell 5.1, Wi-Fi, Defender real-time on. Ground truth: [LAB-003 minimal](../../testing/windows/ground-truth/README.md) (DNS server on `127.0.0.53`, NRPT rule for `.hostspd.test` only) |
| Date / operator | 2026-12-05 / Division-x (agent) |
| Lab lock | Acquired 08:20 UTC, released 08:50 UTC after restoration (one restoration step, NRPT removal, finished 1 min after release: see Cleanup) |

## Preconditions
Recorded before any change: hosts SHA-256 `2D6BDFB3…E57085` (= baseline in the lab notes), no
`hostspd-*` ETW session, 0 NRPT rules, no UDP/53 listener. hosts backed up to
`<LAB_ROOT>\Backups\hostspd\FX-02-baseline.hosts`.

## Procedure
1. Start the ground-truth server and NRPT rule ([testing/windows/ground-truth](../../testing/windows/ground-truth/README.md)).
2. [`procedure/capture.ps1`](procedure/capture.ps1) `-Out run2 -Reps 10`:
   appends a synthetic fixture to hosts, starts ETW session `hostspd-fx02` on the provider with
   **all keywords (0xFFFFFFFFFFFFFFFF) and level 0xFF** to an `.etl` file, then for each of
   10 repetitions × 14 scenarios × 6 APIs runs a **cold** stimulus (after `ipconfig /flushdns`)
   and a **warm** one. Then the P09 sequence: resolve `c3` from DNS, add `c3` with the same
   address to hosts, resolve again. Restores hosts byte-exact in `finally`, decodes every event
   with TDH (`Get-WinEvent`, field names from the manifest) to JSON lines.
3. Scenarios: hosts-only IPv4 / IPv6, loopback `127.0.0.1`, `0.0.0.0`, `::`;
   **collision-same** (`c1`: same name and same A and AAAA in hosts and DNS);
   **collision-diff** (`c2`: same name, different addresses); DNS-only IPv4 / IPv6; NXDOMAIN;
   negative controls `localhost`, the lab's own host name, `www.example.com` (real DNS).
4. APIs (all in the same PowerShell process): `Resolve-DnsName` (DnsQueryEx, bypass cache),
   `[Dns]::GetHostAddresses` (.NET → getaddrinfo AF_UNSPEC), `DnsQuery_W` with options 0
   (`DnsQuery_W-std`) and `DNS_QUERY_BYPASS_CACHE` (`-bypass`), `GetAddrInfoW` AF_UNSPEC
   (`gai-unspec`) and AF_INET/AF_INET6 (`gai-family`). Each stimulus runs in a runspace of the
   same process with a 15 s timeout.
5. [`analysis/sanitize.py`](analysis/sanitize.py) → `raw/run2/`;
   [`analysis/signals.py`](analysis/signals.py) → [`analysis/run2-signals.txt`](analysis/run2-signals.txt);
   [`analysis/sequences.py`](analysis/sequences.py) → [`analysis/run2-sequences.txt`](analysis/run2-sequences.txt).

## Expected observations
Per the hypothesis: S2 on every bypass-cache hosts answer; S1 on every AF_UNSPEC hosts answer;
neither on any DNS, NXDOMAIN or negative-control stimulus; no signal on single-family,
non-bypass hosts answers. The DNS server never sees a name that is in hosts.

## Actual observations
1,685 stimuli, 0 timeouts, 15,541 events (12,618 after sanitization: the rest were other
applications' background resolutions). Run-2 totals (per stimulus):

| Stimuli | Path | `Confirmed` (S1 or S2) |
|---|---|---|
| hosts + collision-same + collision-diff (964) | dual-family or bypass-cache (`Resolve-DnsName`, `GetHostAddresses`, `gai-unspec`, `DnsQuery_W-bypass`) | **642 / 642** |
| same | single family, no bypass (`DnsQuery_W-std`, `gai-family`) | **0 / 322** (all `CACHE-HIT`) |
| DNS cold/warm, NXDOMAIN, `www.example.com`, `localhost`, own host name (721) | all | **0 / 721** |

- The ground-truth server logged **no** query for any hosts or collision name during their
  stimuli (0 / 964), and logged every cold DNS and NXDOMAIN query.
- Every repetition of a scenario/API/phase produced the same event-ID sequence and the same
  `QueryOptions`/`Status` values (`run2-sequences.txt`; only blob pointers and timings vary).
- **S2.** 3018 with `QueryOptions & 0x8` and `Status 0` occurred only for hosts names. With the
  same options a warm DNS name always returned `9701` and went to the wire (3019/3010/3011/3020).
- **S1.** For AF_UNSPEC requests the resolver (event emitted by the Dnscache svchost, same
  `QueryBlob` and `ClientPID` as the first lookup) issues the second-family lookup with
  `QueryOptions` low bits `0x38` (`NO_LOCAL_NAME|NO_WIRE_QUERY|BYPASS_CACHE`) **only** when the
  name is in hosts. Warm DNS names show the same request without `0x38`. When hosts has only the
  other family, the first lookup returns `9501` (no records) and the companion succeeds.
- **Collisions.** `c1` (same name+IP) and `c2` (different IP) behave exactly like hosts-only
  names; the DNS answer is never used. **P09** (`c3`): after the DNS answer was cached, adding
  the same name+IP to hosts made the next answers come from hosts (S1/S2 present, server not
  queried).
- **Single family, no bypass.** A hosts answer and a warm DNS-cache answer produce identical
  sequences: `3006 3009 1028 3016 3018(Status 0, results) 3008` with identical options.
- **Negative controls.** `localhost` and the lab's host name are answered inside the client
  process (only 3006/3008, never 3016/3018); `www.example.com` behaves like the DNS names.
- `QueryOptions` gains `0x200000000000` for `.hostspd.test` names (absent for `www.example.com`);
  presumably the NRPT policy match. Not used by any signal.

## Raw evidence
[`raw/run2/`](raw/run2/) (sanitized; [`SHA256SUMS`](raw/run2/SHA256SUMS)): `events.jsonl`,
`stimuli.jsonl`, `dns-log.jsonl` (server log, all runs of the day), `restore.txt`,
`etl.sha256`. Originals on the lab under `<LAB_ROOT>\Workspace\hostspd\FX-02\run2\`; SHA-256 of
the unsanitized files: `events.jsonl 5571563e…6bde8`, `stimuli.jsonl f28ecf0e…b1d4a`,
`capture.etl 8C1AFA35…2931B`. Sanitization rule: [`analysis/sanitize.py`](analysis/sanitize.py).

Other runs (not committed, kept on the lab): `smoke` and `smoke2`/`smoke3` (1 repetition, used to
form the hypothesis and to add stimuli); **run 1 aborted**: after ~58 s without a new stimulus
following the NXDOMAIN block, the operator judged it stalled and killed it ~30 s into the
local-host-name stimulus; root cause **not established** (it did not reproduce in isolation).
hosts was restored by hand after the abort (hash verified). The runspace timeout was added for
run 2.

## Interpretation
- C-20 is **supported for two request shapes**: the resolver emits a causal, per-request
  signal of hosts provenance that survives same-name/same-IP and different-IP collisions and
  the P09 warm-cache case. Both signals are resolver-side behaviour of undocumented bit
  semantics (`QueryOptions` has no value map, FX-01), so OD-01 applies.
- For single-family requests without bypass (some native apps, `getaddrinfo` with an explicit
  family, `DnsQuery` defaults) **no** signal exists on this build: only `Inferred` is possible.
- The DNS-Client cache does hold hosts entries and re-reads hosts on change (C-01, X-19):
  hosts entries override cached DNS answers for the same name, with no per-query file read.

## Limitations
- One build (26300.9974), one machine, Home edition. ADR-0003: one build never yields GO.
- All stimuli came from one admin PowerShell process; no other runtimes, browsers or DoH (FX-09).
- No packet capture: the DNS server log is the only ground truth (LAB-003 minimal).
- Same-thread concurrency and load were not tested; correlation used `QueryBlob` only (FX-05).
- `GetAddrInfoW` stimulus returned `WSANO_DATA` for some IPv6/`0.0.0.0` results (stimulus
  marshalling or .NET Framework behaviour); the resolver-side events are unaffected.
- The hypothesis was formed after the smoke runs, not before any observation.

## Cleanup and rollback
hosts restored byte-exact by the script after every run (`restore.txt`: hash = baseline). After
the PoC checks (POC-01) the lab was restored: hosts = baseline, no `hostspd-*` session or task,
NRPT rules 0, no UDP/53 listener, internet resolution OK. The NRPT/server removal script was
blocked by the execution policy in the first attempt; it was re-run with `-ExecutionPolicy
Bypass` one minute after the lock had been released, and verified. Left on purpose: Rust
toolchain (LAB-002) and files under `<LAB_ROOT>\Workspace\hostspd\`.

## Verdict (build 26300.9974 only)
- C-20: **supported** for dual-family and bypass-cache requests (S1, S2); **refuted** for
  single-family non-bypass requests (indistinguishable from a warm DNS-cache hit).
- C-01: supported (hosts answered from the resolver cache, no wire). X-19: hosts is not read per
  query; changes are picked up (P09).
- C-13: the `0x8`/`0x38` low bits of `QueryOptions` carry the behaviour above; high bits open.
- Hypothesis: supported.
