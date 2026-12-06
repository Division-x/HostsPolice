# ADR-0005: Detection source: real-time ETW `Microsoft-Windows-DNS-Client`

- **Status:** Proposed (validation met; awaiting owner acceptance, ADR-DET)
- **Date:** 2026-12-04, rewritten with lab evidence 2026-12-06
- **Decision owner:** project owner
- **Related requirements:** R-01, R-04, R-05, R-06, R-07, P-03
- **Related experiments / work items:** FX-01, FX-02, FX-04, FX-08, FX-09, FX-11, FX-15, POC-01, ADR-DET
- **Supersedes:** —
- **Superseded by:** —

## Context
A passive source is needed that observes resolutions through the system resolver, with
per-process attribution and a trace of the resolution path. This ADR started as the experiments'
target (Conditional); the experiments are done.

## Decision
The product detects through a **real-time ETW session** on `Microsoft-Windows-DNS-Client`
(GUID `1c95126e-7eea-49a9-a3fe-a378b03ddb4d`). The session is owned by the detector service
(ADR-0016).

- **Enable configuration:**
  - keyword `0x8000000000000000`, level 4 (information);
  - extended data `SID | TS_ID` (ADR-0006).
  This is the configuration measured by FX-08/FX-11, not "all keywords".
- **Events used:**
  - 3006 (requester side; identity);
  - 3016/3018 v2 (cache lookups, with `ClientPID`, `QueryBlob`, options, status, results);
  - 3019/3020 v2 (wire path).
  Older versions lack `QueryBlob` or `ClientPID` and are ignored.
- **Decoding:** the event's own schema through TDH, never hard-coded offsets. An unknown event
  version degrades the class (ADR-0004).
- **Provenance:** 3016/3018–3020 are accepted only from the Dnscache service process
  (ADR-0016 rule 5).
- **Hand-off:** the ETW callback never blocks. It hands off through bounded queues, and drops
  are counted.
- **Passivity (R-04, R-05):** the detector never queries DNS, never changes resolver
  configuration and is not in the resolution path.
- **Builds:** only the builds validated under ADR-0014.

## Alternatives
| Alternative | Why not |
|---|---|
| DNS-Client/Operational channel + EvtSubscribe | Persists every user's queries to disk (privacy, X-06, ADR-0012); fewer extended data |
| Resolver cache inspection (`Get-DnsClientCache`, `DnsGetCacheDataTable`) | Says nothing about which process queried what; undocumented API |
| Packet capture / WFP | Hosts answers produce no traffic; absence of traffic proves nothing |
| ETW File I/O / minifilter on `hosts` | Reading hosts ≠ resolving from it (cache preload, C-01) |
| Hooking / injection / driver / DNS proxy | Violate R-04/R-05/R-07; EDR and stability risk |
| Contrast queries (`DNS_QUERY_NO_HOSTS_FILE`) | Issues additional queries (R-05) |

## Evidence
LAB✓, build 26300.9974:
- C-11 provider and manifest (FX-01).
- C-15 event semantics and C-20 signals (FX-02, FX-04).
- C-26 passivity within the OD-08 budget:
  - 0 failed resolutions in about 1.4 M;
  - killing the consumer has no effect;
  - +15–35 µs p50 per resolution (FX-08, FX-11).
- 24 h soak: memory and handles flat, 0 events dropped in 826,020 (FX-11).
- C-33: forged events are delivered, so provenance is required (FX-15).

## Consequences
- **Coverage is the system resolver only.** Browser DoH (Chrome secure DNS), applications with
  their own resolver (`nslookup`), WSL, containers and VMs are out of scope (FX-09, README).
- The provider's events and their meaning are undocumented. Every build is revalidated before
  `Confirmed` is shown on it (ADR-0014, OD-01, LAB-004).
- The consumer adds a small, measured cost to every resolution on the machine, within the
  OD-08 budget.

## Security implications
- Consuming the provider requires privilege; ADR-0016 sets the identity.
- The provider sees every user's queries, so filtering by identity and provenance happens in
  the callback, before any queue (ADR-0006, ADR-0016).
- Payloads are written by arbitrary processes. Decoding is bounded and fuzzed, and no payload
  value is used as a path, command or format string.

## Validation requirements (before Accepted)
1. FX-01, the schema on the supported build: done.
2. FX-02/FX-04, a causal signal surviving collisions: done.
3. FX-05 correlation (via FX-02/FX-13, C-23): done.
4. FX-08/FX-11, passivity and budget: done.
5. FX-10 is moot: the matrix is 26H2 only (ADR-0014).
6. OD-01: decided.
7. Owner acceptance.

## Conditions for reconsideration
- No signal on a future supported build, or a schema change that cannot be validated.
- A documented provenance source appears.
- The OD-08 budget is exceeded on a supported build.
