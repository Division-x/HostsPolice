# Consolidated research

This document consolidates [llm-01](llm-01.md), [llm-02](llm-02.md) and [llm-03](llm-03.md).
It is a working index, not a verdict. Claim IDs (`C-xx`) refer to
[evidence-matrix.md](evidence-matrix.md). Disagreements are in
[contradictions.md](contradictions.md) (`X-xx`). Section references such as "§E" point into the
inputs.

**All three reports agree on the central point:** product viability is **INDETERMINATE**. No
documented mechanism is known to mark a resolution as coming from `hosts`. A PoC limited to
experiments is recommended, and the product is not authorized. That agreement is **not evidence**;
it just repeats the question this project must answer:

> Can Windows expose passive, causally attributable evidence that a specific name resolution
> originated from the hosts file, rather than a DNS-derived cache entry, while reliably
> identifying the requesting user? (llm-03, final section)

## 1. Confirmed product requirements

Restated authoritatively in [`docs/requirements.md`](../requirements.md). The reports'
"interpretations" (llm-01 §B, llm-02 §B, llm-03 §B) are **proposals**. The conservative ones are
adopted as Proposed in requirements.md (e.g. R-05: no resolution API calls at all).

## 2. Documented technical facts (cited by the reports, not yet re-checked by us)

| Claim | Source in reports |
|---|---|
| C-01 The DNS Client service preloads `hosts` entries into its resolver cache (visible in `ipconfig /displaydns`) | llm-01 §A/§D, llm-03 §A (Microsoft "View the DNS Client Resolver Cache", "DNS Queries and Lookups") |
| C-02 `DNS_QUERY_NO_HOSTS_FILE` (0x40), `DNS_QUERY_NO_WIRE_QUERY` (0x10), `DNS_QUERY_BYPASS_CACHE` (0x8), `DNS_QUERY_WIRE_ONLY` (0x100) exist | llm-01 §D, llm-03 §D.4 |
| C-03 `DNS_QUERY_RESULT` has no provenance field | llm-01 §A |
| C-04 `EnableTraceEx2` can attach SID, TS session ID and Process Start Key as extended data | llm-01 §D, llm-03 §F.2 |
| C-05 Cross-process ETW sessions for providers need admin, Performance Log Users, or certain service accounts | all three; **they disagree on which service accounts** (X-01) |
| C-06 At most 8 trace sessions can enable a manifest provider | llm-01 §D |
| C-07 `WTSRegisterSessionNotification` delivers lock/unlock/logon/logoff/remote events | all three |
| C-08 `SHQueryUserNotificationState` does not reflect every modern Focus/DND state | all three (degree disputed, X-11) |
| C-09 Windows 11 DoH is done by the DNS Client itself; Chromium has a built-in resolver with its own hosts parser | llm-01 §D/§G, llm-02 §D.6 |
| C-10 Defender flags some hosts edits (`SettingsModifier:Win32/HostsFileHijack`) | llm-01 §M |

## 3. Experimental / third-party observations

| Claim | Source |
|---|---|
| C-11 Provider GUID `{1C95126E-7EEA-49A9-A3FE-A378B03DDB4D}` | llm-01 (winevt-kb). **LAB✓ on build 26300** |
| C-12 Event 3008 "query completed" carries QueryName, QueryOptions, QueryStatus, QueryResults and the requesting PID | llm-01 (gist, etw-dns), llm-03 §D.3 (NirSoft, PSalander) |
| C-13 QueryOptions high bits in 3008 are undocumented | llm-01 |
| C-14 QueryResults sometimes includes ADDITIONAL-section records | llm-01 (gist) |
| C-15 Event IDs 3006/3010/3018/3020 = start / wire send / cache lookup / response | llm-03 §D.3 (secondary sources) |

## 4. Unverified technical claims (the ones that decide the project)

| Claim | Decides |
|---|---|
| C-20 Some ETW event, field, bit or sequence distinguishes a hosts-origin answer from a DNS-cached answer **for the same name and IP** | GATE-001 |
| C-21 The resolver cache exposes origin per entry (`DnsGetCacheDataTable`, undocumented) | GATE-001 (auxiliary) |
| C-22 The PID/SID in the ETW header of the relevant events identifies the **requester**, not the emitter (the svchost Dnscache) | GATE-002 |
| C-23 Correlation of request and result is possible via ActivityId / thread / Process Start Key, without time-window guessing | GATE-001/002 |
| C-24 A LocalService service with a restricted service SID can open the real-time session | GATE-004, architecture |
| C-25 An unprivileged standard-user process cannot consume the provider | architecture |
| C-26 An ETW consumer has no measurable effect on resolution latency or results | GATE-003 |
| C-27 Provider schema is stable across Windows 10 22H2 and Windows 11 builds | GATE-005 |
| C-28 A service can read tokens of the user's elevated processes (OpenProcessToken path) | GATE-002 alt. mechanism |

## 5. Candidate architectures (none approved)

| ID | Shape | Proposed by | Status |
|---|---|---|---|
| A1 | Single unprivileged tray process | llm-03 (preferred if feasible); llm-01/02 reject | Depends on C-25 |
| A2 | Unprivileged tray + on-demand elevated hosts writer | llm-03 (preferred if A1's monitoring works) | Depends on C-25 |
| A3 | Least-privilege service (ETW consumer + attribution + per-session router) + per-session tray + on-demand elevated writer | llm-01 (LocalService, restricted SID), llm-02 (dedicated account or SYSTEM) | Depends on C-20, C-22, C-24 |
| A4 | Enable the DNS-Client/Operational channel + `EvtSubscribe` | llm-01 (rejected: privacy/disk), llm-03 (investigate) | Persists all users' queries on disk |
| A5 | Injection / hooking / driver / proxy DNS | all reject | Violates R-04/R-05/R-07 |

Recorded in ADR-0007 (Proposed, undecided). Scores in the reports (llm-01 6.95, llm-02 7.64,
llm-03 6.45 for A3) are judgement, not data (X-03).

## 6. Proposed experiments, mapped to our backlog

| Our item | llm-01 | llm-02 §S | llm-03 §S |
|---|---|---|---|
| FX-01 provider schema inventory | E1 | — | EXP-001, EXP-012 |
| FX-02 discovery capture, cold/warm cache | E2 | exp. 1 | EXP-002, EXP-003 |
| FX-03 resolver cache origin | E3 | — | (complementary) |
| FX-04 deliberate collisions | E2 (case 5) | exp. 2 | EXP-003 P04 |
| FX-05 request/result correlation | (F rule 2) | (ActivityId) | EXP-004 |
| FX-06 user/session attribution & isolation | E4 | exp. 4 | EXP-005 |
| FX-07 privileges | E5 | (§O) | EXP-006 |
| FX-08 passivity / non-interference | E7 | — | EXP-011 |
| FX-09 client coverage (browsers, DoH, runtimes) | E6 | exp. 5 | EXP-007, EXP-008 |
| FX-10 build compatibility | E1 per build | matrix | §S.3, EXP-012 |
| LAB-003 ground truth (controlled DNS + capture) | §S lab network | §S lab DNS | §S.7 |
| later (post-GO) | E8 hosts writer | exp. 3, 6 | EXP-009, EXP-010 |

## 7. Security risks (merged)

Highest first. The full list is in [threat-model.md](../threat-model.md).

1. False `Confirmed` from an ambiguous signal (llm-01 R1/R2, llm-03 R01/R02).
2. Cross-user leakage / wrong attribution (all).
3. Elevated hosts writer abused for arbitrary writes (reparse points, path injection, TOCTOU) (all).
4. Unauthenticated or downgraded updates (all).
5. Supply chain: dependencies, Actions, agent-written changes (all).
6. Diagnostics leaking hostnames/IPs/SIDs. Note that hashing a hostname is not anonymization (llm-03 §P).
7. ETW session exhaustion (8-session limit) and event loss.
8. The lab itself being reachable by untrusted code (llm-03 R18). The lab is a physical, personal machine, which raises this risk.

## 8. Proposed acceptance criteria and GO/NO-GO conditions (NOT approved)

The qualitative rules all three share are adopted in ADR-0003:

- GO needs a causal provenance signal that never yields `Confirmed` for a deliberate DNS/hosts
  collision, zero observed cross-user leaks, zero monitor-generated queries, IPv4 and IPv6, and
  validation on every supported build.
- NO-GO if hosts and DNS answers with the same name and IP are indistinguishable on every build
  and the cache gives no stable origin: only `Inferred` would be possible.
- INDETERMINATE otherwise (partial builds, undocumented-only signal pending OD-01, unexplained
  variance). "Absence of evidence is not impossibility" (llm-01 §T, llm-03 §T.3).

**Model-generated numbers awaiting owner approval (OD-08):** precision 100 % on ≥ 2,000
negatives per build incl. 500 collisions, recall ≥ 95 % (llm-01 §T; llm-03 "≥ 95 % preliminary").
Resource budgets: llm-01 service ≤ 8 MB / tray ≤ 12 MB, P95 ≤ 250 ms; llm-02 ≤ 15 MB, P95 ≤ 100 ms;
llm-03 ≤ 20 MiB private / ≤ 15 MiB WS, P95 ≤ 250 ms. Regression thresholds 10 % (llm-01) vs 20 %
(llm-03). Soak 72 h vs 24 h. Queue limits 50/128 hostnames, 200/256/512 mutes. Phase 0 time box
3 weeks (llm-01 only, OD-09).

## 9. Unresolved owner decisions

See [requirements.md §6](../requirements.md#6-open-owner-decisions). The reports raise: OD-01
(undocumented signal, llm-01 AK.1), OD-02/03 (name, license: all recommend MIT/Apache-2.0 dual or
Apache-2.0), OD-04 (agent identity / reviewer, llm-01 AK.2), OD-11 (WiX OSMF, llm-01 AK.4),
service account (llm-02 AK.4 → FX-07).

## 10. Governance proposals

All three propose [external-reference]-inspired governance: trunk-based `main`, ADRs with
Conditional/Supersede, a short AGENTS.md, CI plus human review for critical paths (rejecting
"CI is the only reviewer"), cargo-deny, SHA-pinned Actions, release rehearsal, GitHub Issues
instead of Plane. They were adopted proportionately in ADR-0002 and AGENTS.md, and checked
against the reference commit `[commit]`, which we cloned on
2026-12-04 and which matches llm-01 §U.
