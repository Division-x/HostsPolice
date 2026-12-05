# ADR-0005: Candidate detection source — ETW Microsoft-Windows-DNS-Client

- **Status:** Conditional
- **Date:** 2026-12-04
- **Decision owner:** project owner
- **Related requirements:** R-01, R-04, R-05, R-06, R-07, P-03
- **Related experiments / work items:** FX-01, FX-02, FX-03, FX-04, FX-05, FX-08, FX-09, FX-10
- **Supersedes:** —
- **Superseded by:** —

## Context
A passive source is needed that observes resolutions through the system resolver, with
per-process attribution and some trace of the resolution path.

## Decision (conditional)
Experiments target real-time ETW consumption of `Microsoft-Windows-DNS-Client`
(GUID `1c95126e-7eea-49a9-a3fe-a378b03ddb4d`, LAB✓ on build 26300), decoding with TDH and never
with hard-coded offsets. Discovery captures may enable all keywords/levels. A product
configuration would be minimal and is decided later.

This is **not** approval of ETW as the product mechanism.

## Alternatives
| Alternative | Why not the primary candidate |
|---|---|
| DNS-Client/Operational channel + EvtSubscribe | Persists every user's queries to disk (privacy, X-06); fewer extended data |
| Resolver cache inspection (`Get-DnsClientCache`, `DnsGetCacheDataTable`) | Says nothing about which process queried what; undocumented API. FX-03 explores it as auxiliary only |
| Packet capture / WFP | Hosts answers produce no traffic; absence of traffic proves nothing |
| ETW File I/O / minifilter on `hosts` | Reading hosts ≠ resolving from it (cache preload) |
| Hooking / injection / driver / DNS proxy | Violate R-04/R-05/R-07 and EDR/stability |
| Contrast queries (`DNS_QUERY_NO_HOSTS_FILE`) | Additional queries (R-05) |

## Evidence
C-11 LAB✓; C-12..C-15 3P; C-20 UNK (decisive). See evidence matrix.

## Consequences
Coverage is limited to the system resolver: browsers with built-in resolvers, browser DoH, WSL,
VMs and in-app caches are out of scope (FX-09 measures this).

## Security implications
Consuming the provider needs privilege (ADR-0008). The provider sees every user's queries, so
filtering must happen before any data crosses a boundary (ADR-0006).

## Validation requirements
To become Accepted: FX-01 (schema per build), FX-02/FX-04 (a causal signal surviving collisions,
or a documented NO-GO), FX-05 (correlation), FX-08 (passivity), FX-10 (all supported builds),
plus owner decision OD-01 if the signal is undocumented.

## Conditions for reconsideration
No signal (→ NO-GO); a different documented source appears; schema instability across builds.
