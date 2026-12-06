# ADR-0004: Detection evidence model

- **Status:** Proposed (validation met; awaiting owner acceptance, ADR-DET)
- **Date:** 2026-12-04, rewritten with lab evidence 2026-12-06
- **Decision owner:** project owner
- **Related requirements:** R-01, R-02, R-03, F-04; OD-01
- **Related experiments / work items:** FX-02, FX-04, FX-05, FX-06, FX-09, FX-11, FX-13, FX-15, POC-01, ADR-DET
- **Supersedes:** —
- **Superseded by:** —

## Context
F-04 requires distinguishing confirmed from inferred detections. R-02 says inference alone does
not justify the product. The reports disagreed on how to treat a DNS/hosts collision (X-04).

The lab has since measured what the resolver exposes (build 26300.9974):
- Two resolver-side signals of hosts provenance exist, S1 and S2 (FX-02, C-20):
  - **S2:** a 3018 cache lookup issued with `DNS_QUERY_BYPASS_CACHE` (0x8) that returns status 0
    with addresses. Only hosts records can satisfy it.
  - **S1:** for a dual-family request, when the first family was answered from hosts, the
    resolver itself issues the second-family lookup with options 0x38 in the same `QueryBlob`.
- Both signals survive same-name/same-IP and different-IP collisions (FX-04):
  - 642/642 hosts and collision trials `Confirmed`, 0/721 false (FX-02);
  - 550/550 end to end, 0 false `Confirmed` in 2,062 negatives (FX-11).
- Single-family requests that do not bypass the cache carry **no** signal: a hosts answer is
  identical to a warm DNS-cache answer (FX-02).
- The signals are undocumented. The owner accepted them as grounds for `Confirmed`, provided
  the FX-02/FX-04/FX-11 protocol is passed on each build (OD-01, 2026-12-05/06).

## Decision
Three classes, applied **per returned address**.

**Confirmed.** All of the following hold:
1. **Signal.** S1 or S2 is present for this concrete request.
2. **Validated build.** The running build is in the validated list: the FX-02/FX-04/FX-11
   protocol passed on it (ADR-0014, OD-01).
3. **Binding.** The signal is bound to the request by `QueryBlob` + `ClientPID` (C-23), never
   by a cross-process time window. Windows reuses `QueryBlob` across consecutive requests of one
   process (FX-11), so state is keyed per request and expires per entry.
4. **Provenance.** The events come from the Dnscache service process (ADR-0016 rule 5, FX-15).
5. **Attribution.** The requester's user and session are verified (ADR-0006).
6. **No loss.** No event loss was counted while the request was open.

**Inferred.** The name and address match the current hosts snapshot and the user is verified,
but condition 1 or 2 is missing. In practice that means a single-family request or an
unvalidated build. It is shown with a distinct label and is never worded as "hosts was used".

**Unknown.** Everything else. No popup.

Events without verified attribution or provenance are discarded **before** classification
(invariant 3).

Degradation only: an unknown schema version, lost events or an unknown build lowers the class and
never raises it. A collision is never `Confirmed` without condition 1. FX-04 shows the signals
hold in that case.

## Alternatives
- Confidence percentages: rejected by all three reports as arbitrary.
- Collision ⇒ Unknown (llm-02): unnecessary, because S1/S2 are causal and survive collisions
  (FX-04).
- `Confirmed` from a hosts match alone: rejected, since it is indistinguishable from a DNS
  answer for the same name and IP (FX-02, C-20).

## Evidence
LAB✓, all on build 26300.9974:
- FX-02 (signals, 642/642, 0/721 false);
- FX-04 (collisions);
- FX-09 (real clients: browsers and runtimes resolve dual-family → `Confirmed`);
- FX-11 (end to end and 24 h soak, 0 false `Confirmed`);
- FX-13 (binding under PID reuse);
- FX-15 (forged events);
- POC-01 (classifier reference with regression tests).

C-20, C-23, C-33.

## Consequences
- `Confirmed` coverage depends on how the application resolves. AF_UNSPEC and bypass-cache
  requests can be confirmed: every browser and runtime tested with default settings
  (FX-09). Single-family requests (`curl`, `ping -4`, `gethostbyname`, `DnsQuery` defaults) can
  be `Inferred` at most.
- Applications that read hosts themselves or do their own DNS (Chrome secure DoH, `nslookup`)
  are invisible (README, FX-09).
- Each new build needs the protocol run before `Confirmed` is shown on it (LAB-004).
- Whether `Inferred` is shown to the user by default is a Phase 2 product setting. The class
  exists either way.

## Security implications
Prevents false assurance. The classifier is covered by negative "tripwire" tests (ADR-0009):
collisions, single-family requests, lost events, unknown builds, forged events. CORE-01 carries
them over from the PoC and the CORE-02 replay corpus.

## Validation requirements (before Accepted)
1. FX-02/FX-04 demonstrate the signal and the collision rule: done.
2. FX-11 end to end with 0 false `Confirmed`: done.
3. OD-01 decided by the owner: done (2026-12-05/06).
4. Owner acceptance.

## Conditions for reconsideration
- A build where S1/S2 disappear or change meaning: that build stays `Inferred` at most.
- A documented provenance field appears.
- A false `Confirmed` in any replay or lab run.
