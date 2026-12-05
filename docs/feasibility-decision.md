# Feasibility decision record (FEAS-001) — DRAFT, pending owner approval

- **Date:** 2026-12-05
- **Drafted by:** Division-x (agent), from recorded evidence only
- **Owner approval:** **not yet given**
- **Rules applied:** [ADR-0003](adr/0003-feasibility-gates.md) (qualitative rules only; OD-08 thresholds not set)

## Outcome

**Not NO-GO.** On the only build tested (Windows 11 26H2, 26300.9974) the resolver emits a causal,
per-request signal of hosts provenance that survives deliberate same-name/same-IP collisions.
ADR-0003's NO-GO condition ("hosts and DNS answers with the same name and IP are
indistinguishable on every tested build") is therefore **false**.

**Formal ADR-0003 outcome: INDETERMINATE**, because GO needs every build in the supported matrix and
attribution and privilege experiments that were not run. OD-01 is decided (2026-12-05: an
undocumented signal may ground `Confirmed` with sufficient evidence), so S1/S2 qualify on
build 26300.9974, where they were validated against independent ground truth.

**Recommendation to the owner:** treat the product as technically feasible and continue Phase 0
on the remaining gates (below), with the scope limit stated in GATE-001. A working PoC exists:
[`poc/hostspd-monitor`](../poc/hostspd-monitor/README.md).

## Gate by gate

| Gate | Verdict (build 26300.9974) | Evidence | Limitations / what is missing |
|---|---|---|---|
| **GATE-001** provenance (R-01, R-02) | **Passes for dual-family and bypass-cache requests; fails for single-family non-bypass requests.** S1/S2 confirmed 642/642 hosts and collision trials, 0/721 false `Confirmed`; ground truth from our DNS server | [FX-02](../experiments/FX-02/README.md), [FX-04](../experiments/FX-04/README.md), [POC-01](../experiments/POC-01/README.md) | Signals rely on undocumented `QueryOptions` behaviour, accepted by **OD-01** (owner, 2026-12-05) given sufficient evidence; that evidence exists only for this build. Single-family requests (`getaddrinfo` with an explicit family, `DnsQuery` defaults) can only be `Inferred`. Share of real traffic per request shape unknown (FX-09) |
| **GATE-002** attribution (R-03) | **Indeterminate.** v2 events carry `ClientPID` = requester (header PID is Dnscache); the PoC filters by Windows session before queuing | FX-02, POC-01 | FX-06 not run: no second user/session, no SID check, PID-reuse race open |
| **GATE-003** passivity (R-04, R-05, R-07) | **Partially supported.** The consumer issued 0 DNS-Client events; it performs no resolution and is not in the path | POC-01 | FX-08 not run: latency/interference under load not measured |
| **GATE-004** security (R-08, R-09) | **Indeterminate.** History is memory-only in the PoC; consuming the provider required admin | POC-01 | FX-07 not run: least-privilege consumer (service, Performance Log Users) unknown; no privilege separation designed |
| **GATE-005** platform (P-03, R-06) | **Indeterminate.** IPv4 and IPv6 both work (A and AAAA, `::`, `0.0.0.0`, loopback) | FX-02 | Only one build; Windows 10 22H2 and other Windows 11 builds untested (FX-10, OD-06) |

## What was tried (for the negative part of GATE-001)
All keywords and levels of `Microsoft-Windows-DNS-Client`, every event and field of its manifest
(FX-01), six APIs (`Resolve-DnsName`, .NET `GetHostAddresses`, `DnsQuery_W` default and
bypass, `GetAddrInfoW` AF_UNSPEC and single family), cold and warm cache, ten repetitions.
For single-family non-bypass requests no event, field, bit or sequence differed between a hosts
answer and a warm DNS-cache answer.

## Next steps that would move this to GO or NO-GO
1. ~~OD-01~~ decided 2026-12-05: yes, with sufficient evidence. Owner to confirm that the FX-02/FX-04
   protocol (zero false `Confirmed` against independent ground truth) is "sufficient", or set counts in OD-08.
2. **FX-10**: rerun `experiments/FX-02/procedure/capture.ps1` on Windows 10 22H2 and the
   Windows 11 builds of OD-06. If S1/S2 disappear on a supported build, that build is
   `Inferred`-only.
3. **FX-06 / FX-07**: second user and session; non-admin consumer.
4. **FX-09**: browsers (built-in resolvers bypass the system resolver), other runtimes, DoH;
   measure the share of single-family requests.
5. **FX-08**: latency and interference under load.
