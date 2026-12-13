# FX-04: Deliberate hostname/IP collisions (decisive for GATE-001)

| Field | Value |
|---|---|
| Experiment ID | FX-04 (run 1 = FX-02 run 2: same capture, same commit `9ab71b5`) |
| Backlog item | [backlog/items/FX-04.md](../../backlog/items/FX-04.md) |
| Research question | With the same name (and the same or a different address) in hosts and in a DNS zone we control, does a passive signal still identify which source answered? |
| Hypothesis | See [FX-02](../FX-02/README.md): S1/S2 survive collisions; single-family non-bypass requests do not carry a signal |
| Related requirements / ADRs | R-01, R-02, R-06 / ADR-0003, ADR-0004, ADR-0005 |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64 |
| Ground truth | Query log of the LAB-003 server ([testing/windows/ground-truth](../../testing/windows/ground-truth/README.md)), never the detector |
| Date / operator | 2026-12-05 / Division-x (agent) |

## Trials (all in `../FX-02/raw/run2/`, 10 repetitions each, cold and warm)

| Case | hosts | DNS zone | Trials |
|---|---|---|---|
| collision-same (A and AAAA) | `c1` → 192.0.2.30, 2001:db8::30 | same | 2 types × 6 APIs × 2 phases × 10 = 240 |
| collision-diff | `c2` → 192.0.2.40, 2001:db8::40 | 192.0.2.41, 2001:db8::41 | 6 APIs × 2 phases × 10 = 120 |
| P09: DNS answer cached, then same name+IP added to hosts | `c3` → 192.0.2.50 (added during run) | 192.0.2.50 | 1 DNS + 4 after-add stimuli (1 repetition) |

## Confusion table (from `../FX-02/analysis/run2-signals.txt`)

Ground truth for every collision trial: **the DNS server was not queried** (0 / 364): the answer
came from hosts in every case.

| Case | API path | Observed: Confirmed (S1/S2) | Observed: cache hit, no signal |
|---|---|---|---|
| collision-same | dual-family / bypass | 160 / 160 | 0 |
| collision-same | single family, no bypass | 0 | 80 / 80 |
| collision-diff | dual-family / bypass | 80 / 80 | 0 |
| collision-diff | single family, no bypass | 0 | 40 / 40 |
| P09 after add | `Resolve-DnsName`, `GetHostAddresses` | 2 / 2 | 0 |
| P09 after add | `gai-family`, `DnsQuery_W-std` | 0 | 2 / 2 |

Opposite direction (the decisive false-positive check): over 721 non-hosts stimuli (DNS cold
and warm, NXDOMAIN, real DNS, `localhost`, own host name) **no** S1/S2 was observed. A warm
DNS-cache answer is therefore never reported as `Confirmed` by these signals.

What could not be built on this resolver: a "DNS-cached answer for a name that is currently in
hosts". Adding a name to hosts overrides the cached DNS answer at once (P09), so the collision
that ADR-0004 worries about (DNS answer with the same name+IP as hosts) does not reach the
client while the entry is in hosts. A race (resolution in flight while hosts is edited) was
not tested.

## Not executed (acceptance criteria gaps)
Concurrent trials; multi-address hosts entries; P10/P11 (hosts edited during a run, other than
P09); more than one repetition of P09; owner-set trial counts (OD-08).

## Verdict (build 26300.9974 only)
**Signal survives collisions** for dual-family and bypass-cache requests (S1, S2: 242/242
collision trials `Confirmed`, 0/721 false `Confirmed`). **Does not exist** for single-family
non-bypass requests (0/122): those stay `Inferred`. What was tried: all keywords, all levels,
every event and field of the provider (FX-01 schema), six APIs, cold and warm cache.
