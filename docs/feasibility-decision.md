# Feasibility decision record (FEAS-001): draft, pending owner approval

- **Date:** 2026-12-05
- **Drafted by:** Division-x (agent), from recorded evidence only
- **Owner approval:** **not yet given**
- **Rules applied:** [ADR-0003](adr/0003-feasibility-gates.md) (qualitative rules only; OD-08 thresholds not set)

## Outcome

**Not NO-GO. Recommendation: GO, with the scope limits below, once the owner rules on two
points.**

On the tested build (Windows 11 26H2, 26300.9974) every gate has lab evidence:
- the resolver emits a causal, per-request signal of hosts provenance that survives
  same-name/same-IP collisions;
- events can be attributed to user and session with zero leaks;
- a non-admin consumer works;
- resolution never failed, even when the monitor was killed.

A working PoC monitor exists: [`poc/hostspd-monitor`](../poc/hostspd-monitor/README.md).

**Formal ADR-0003 outcome: INDETERMINATE.** Three points keep it from being GO:
1. **Builds.** ADR-0003 requires validation on every build in the supported matrix, and
   "one build never yields GO". Windows 10 was removed as a blocker by the owner
   (2026-12-05) and will not be tested. Only one Windows 11 build has been tested; the
   matrix (OD-06) is still open.
2. **"No measurable interference."** FX-08 *measured* interference: +15–35 µs p50 on a
   cached resolution, −25 % throughput at synthetic saturation. There were no errors and
   nothing blocked. Read strictly, this fails ADR-0003. The owner must either set an OD-08
   budget that this meets, or record that this cost is acceptable. Any ETW-based design pays
   it, because the cost comes from the provider being enabled.
3. **Owner approval** of this record.

## Gate by gate (build 26300.9974)

| Gate | Verdict | Evidence | Limits |
|---|---|---|---|
| **GATE-001** provenance (R-01, R-02) | **Passes** for dual-family (AF_UNSPEC) and bypass-cache requests: S1/S2 `Confirmed` 642/642 hosts and collision trials, **0/721 false `Confirmed`**. Real clients: ping, Python `getaddrinfo`, Node, Edge, Chrome, Firefox, PowerShell all AF_UNSPEC → `Confirmed`. Passive sample: 36/36 requests dual-family | [FX-02](../experiments/FX-02/README.md), [FX-04](../experiments/FX-04/README.md), [FX-09](../experiments/FX-09/README.md), [POC-01](../experiments/POC-01/README.md) | Single-family requests (curl, `ping -4`, `gethostbyname`, `DnsQuery` defaults) can only be `Inferred`. Chrome with secure DoH resolves hosts itself: invisible (false negative). Signals are undocumented, accepted by OD-01 with sufficient evidence |
| **GATE-002** attribution (R-03) | **Passes.** Requester user and session come from ETW extended data (SID, TS_ID) on event 3006, which the requester's own process writes; `ClientPID` binds it to the decisive 3018. 7 identities (other users, other session, SYSTEM, same user elevated/limited) against 2 monitor identities: **0 leaks**, full recall | [FX-06](../experiments/FX-06/README.md) | PID reuse between 3006 and 3018 is possible in theory (millisecond window); Process Start Key not used. RDP / two interactive desktops not testable on Home |
| **GATE-003** passivity (R-04, R-05, R-07) | **Passes with a measured cost.** 0 failed resolutions in ~1.4 M; killing the monitor mid-burst has no effect; the monitor issues no DNS-Client activity; 100 % recall and 0 loss at 1,000 resolutions/s. Cost: see point 2 above. Under saturation, losses are counted and the class degrades only | [FX-08](../experiments/FX-08/README.md), [POC-01](../experiments/POC-01/README.md) | Power/battery and multi-hour runs not measured |
| **GATE-004** security (R-08, R-09) | **Passes on feasibility.** Consumption needs elevated admin, a service account or **Performance Log Users**; a non-admin PLU monitor worked end to end. History is memory-only | [FX-07](../experiments/FX-07/README.md), [FX-06](../experiments/FX-06/README.md) | PLU grants control of ETW sessions in general (broader than needed). The PLU vs LocalService broker choice belongs to ADR-0007/0008 (post-GO) |
| **GATE-005** platform (P-03, R-06) | **Indeterminate.** IPv4 and IPv6 both work (A, AAAA, `::`, `0.0.0.0`, loopback) | [FX-02](../experiments/FX-02/README.md) | One build. Windows 10: owner decision, not a blocker, not tested. Other Windows 11 builds untested (FX-10) |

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
1. Owner: approve or reject this record. Rule on "no measurable interference" (OD-08 budget),
   and confirm that the FX-02/FX-04 protocol is "sufficient evidence" for OD-01.
2. Owner: define the Windows 11 build matrix (OD-06). **FX-10**: rerun
   `experiments/FX-02/procedure/capture.ps1` on each build. If S1/S2 disappear on a build,
   that build is `Inferred`-only.
3. Post-GO: ADR-0007/0008 (PLU vs LocalService broker), ADR-0006 (attribution via 3006
   extended data, Process Start Key).
