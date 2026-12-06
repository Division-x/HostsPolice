# Feasibility decision record (FEAS-001): draft, pending owner approval

- **Date:** 2026-12-05
- **Drafted by:** Division-x (agent), from recorded evidence only
- **Owner approval:** **not yet given**
- **Rules applied:** [ADR-0003](adr/0003-feasibility-gates.md) (qualitative rules only; OD-08 thresholds not set)

## Outcome

**Not NO-GO. Recommendation: GO, with the scope limits below.**

On the supported matrix, which is Windows 11 26H2 only (OD-06, ADR-0014; tested build
26300.9974), every gate has lab evidence:
- the resolver emits a causal, per-request signal of hosts provenance that survives
  same-name/same-IP collisions;
- events can be attributed to user and session with zero leaks;
- a non-admin consumer works;
- resolution never failed, even when the monitor was killed.

Every metric of the owner-approved OD-08 budget measured so far is met ([FX-11](../experiments/FX-11/README.md)).

A working PoC monitor exists: [`poc/hostspd-monitor`](../poc/hostspd-monitor/README.md).

**Formal ADR-0003 outcome: INDETERMINATE until three points close:**
1. **24 h soak** (FX-11): running, the last budget metric.
2. **X-21:** ADR-0003 (Accepted) asks for "no measurable interference", while the OD-08
   budget allows ≤ +50 µs and FX-08 measured +15–35 µs. A new ADR must supersede that clause
   with the OD-08 budget, because an Accepted ADR's text is not edited. ADR-0003 rule 4 ("one
   build never yields GO") should be read in the same ADR against a one-release matrix.
3. **Owner approval** of this record.

## Gate by gate (build 26300.9974)

| Gate | Verdict | Evidence | Limits |
|---|---|---|---|
| **GATE-001** provenance (R-01, R-02) | **Passes** for dual-family (AF_UNSPEC) and bypass-cache requests: S1/S2 `Confirmed` 642/642 hosts and collision trials (FX-02) and 550/550 end to end (FX-11); **0 false `Confirmed` in 721 (FX-02) + 2,062 end-to-end negatives with 550 collisions (FX-11)**. Real clients: ping, Python `getaddrinfo`, Node, Edge, Chrome, Firefox, PowerShell all AF_UNSPEC → `Confirmed`. Passive sample: 36/36 requests dual-family | [FX-02](../experiments/FX-02/README.md), [FX-04](../experiments/FX-04/README.md), [FX-09](../experiments/FX-09/README.md), [FX-11](../experiments/FX-11/README.md), [POC-01](../experiments/POC-01/README.md) | Single-family requests (curl, `ping -4`, `gethostbyname`, `DnsQuery` defaults) can only be `Inferred`. Chrome with secure DoH resolves hosts itself: invisible (false negative). Signals are undocumented, accepted by OD-01 with sufficient evidence |
| **GATE-002** attribution (R-03) | **Passes.** Requester user and session come from ETW extended data (SID, TS_ID) on event 3006, which the requester's own process writes; `ClientPID` binds it to the decisive 3018. 7 identities (other users, other session, SYSTEM, same user elevated/limited) against 2 monitor identities: **0 leaks**, full recall | [FX-06](../experiments/FX-06/README.md) | PID reuse between 3006 and 3018 is possible in theory (millisecond window); Process Start Key not used. RDP / two interactive desktops not testable on Home |
| **GATE-003** passivity (R-04, R-05, R-07) | **Passes within the OD-08 budget.** 0 failed resolutions in ~1.4 M; killing the monitor mid-burst has no effect; no DNS-Client activity from the monitor; 100 % recall and 0 loss at 1,000 resolutions/s; +15–35 µs p50 (budget ≤ 50); idle CPU ≈ 0.11 %; working set 9–12.6 MB (budget 15); P95 detection-to-report 65 ms (budget 500). Under saturation, losses are counted and the class only degrades | [FX-08](../experiments/FX-08/README.md), [FX-11](../experiments/FX-11/README.md), [POC-01](../experiments/POC-01/README.md) | Soak running; power/battery not measured; X-21 |
| **GATE-004** security (R-08, R-09) | **Passes on feasibility.** Consumption needs elevated admin, a service account or **Performance Log Users**; a non-admin PLU monitor worked end to end. History is memory-only | [FX-07](../experiments/FX-07/README.md), [FX-06](../experiments/FX-06/README.md) | PLU grants control of ETW sessions in general (broader than needed). The PLU vs LocalService broker choice belongs to ADR-0007/0008 (post-GO) |
| **GATE-005** platform (P-03, R-06) | **Passes.** The matrix is Windows 11 26H2 x64 only (OD-06, ADR-0014), validated on 26300.9974; IPv4 and IPv6 both work | [FX-02](../experiments/FX-02/README.md), [ADR-0014](adr/0014-supported-windows-builds.md) | New UBRs: rerun the FX-02 capture; until then `Inferred` at most |

## What was tried (for the negative part of GATE-001)
- All keywords and levels of `Microsoft-Windows-DNS-Client`, and every event and field of its
  manifest (FX-01).
- Six APIs (`Resolve-DnsName`, .NET `GetHostAddresses`, `DnsQuery_W` default and bypass,
  `GetAddrInfoW` AF_UNSPEC and single family), cold and warm cache, ten repetitions.
- Eleven real clients (FX-09).

For single-family non-bypass requests no event, field, bit or sequence differed between a
hosts answer and a warm DNS-cache answer.

## Scope the product can honestly promise (if GO)
- `Confirmed` for applications that resolve with AF_UNSPEC or bypass the cache. That covers
  every browser and runtime tested with default settings.
- `Inferred` (name and address match the current hosts file) for single-family requests.
- No visibility into applications that read hosts themselves or do their own DNS (Chrome
  secure DoH, `nslookup`).

## Next steps
1. FX-11: finish the 24 h soak, then record its results here.
2. Write the ADR that supersedes ADR-0003's interference clause with the OD-08 budget (X-21).
3. Owner: approve or reject this record, and confirm that the FX-02/FX-04/FX-11 protocol is
   "sufficient evidence" for OD-01.
4. Post-GO: ADR-0007/0008 (PLU vs LocalService broker), ADR-0006 (attribution via 3006
   extended data, Process Start Key).
