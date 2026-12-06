# Evidence matrix

One row per technical claim. **Every experiment updates the rows it touches** (status, evidence
link, commit). Levels: DOC, DOC✓, 3P, LAB✓, HYP, UNK (see [README](README.md)). Verdicts:
`open`, `supported (build …)`, `refuted (build …)`, `inconclusive`.

"Reports" lists which inputs assert the claim (01/02/03). Agreement is **not** evidence.

| ID | Claim | Reports | Level now | Verdict | Settled by | ADR | Evidence |
|---|---|---|---|---|---|---|---|
| C-01 | DNS Client preloads hosts entries into its cache | 01, 02, 03 | **LAB✓** | supported (build 26300.9974): hosts names answered by 3018 cache lookups with no wire events; hosts edits override cached DNS answers immediately (P09) | FX-02, FX-03 | 0005 | [FX-02](../../experiments/FX-02/README.md) |
| C-02 | DnsQuery option flags (NO_HOSTS_FILE 0x40, NO_WIRE_QUERY 0x10, BYPASS_CACHE 0x8, WIRE_ONLY 0x100) | 01, 03 | **LAB✓** (behaviour) | as stimuli: BYPASS_CACHE (0x8) skips cached DNS answers but still returns hosts entries; resolver-issued companion lookups carry 0x38 (build 26300.9974) | FX-02 | 0005 | [FX-02](../../experiments/FX-02/README.md) |
| C-03 | No public provenance field in DnsQuery results | 01, 02, 03 | DOC | open | — | 0005 | — |
| C-04 | ETW extended data: SID, TS_ID, Process Start Key | 01, 03 | **LAB✓** | supported (build 26300.9974): with `EVENT_ENABLE_PROPERTY_SID/TS_ID`, event 3006 (written in the requesting process) carries the requester's user SID and session; 0 leaks in FX-06 run 6. **Process Start Key** (`EVENT_ENABLE_PROPERTY_PROCESS_START_KEY`, ext type 13) is on 3006 with one key per requesting process; on 3018 it is the Dnscache service's key (FX-13) | FX-06, FX-13 | 0006 | [FX-06](../../experiments/FX-06/README.md), [FX-13](../../experiments/FX-13/README.md) |
| C-05 | Who may enable the provider in a cross-process session | 01, 02, 03 (disagree, X-01) | **LAB✓** | supported (build 26300.9974): elevated admin, LocalService, NetworkService, SYSTEM and **Performance Log Users** members can start a real-time session; standard users and non-elevated admins get access denied | FX-07 | 0008 | [FX-07](../../experiments/FX-07/README.md) |
| C-06 | ≤ 8 sessions per manifest provider | 01 | DOC | open | FX-07 | 0008 | — |
| C-07 | WTS session notifications (lock/logon/…) | 01, 02, 03 | DOC | open (post-GO) | post-GO | — | — |
| C-08 | SHQueryUserNotificationState misses modern DND | 01, 02, 03 | DOC/HYP | open (post-GO) | post-GO | — | — |
| C-09 | Win11 DoH observable via DNS Client; Chromium built-in resolver not | 01, 02 | **LAB✓** (partial) | Firefox `network.trr.mode=3` still resolved a hosts name through the system resolver (observable); Chrome secure DoH resolved it outside (not observable). Windows' own DoH not tested | FX-09 | 0005 | [FX-09](../../experiments/FX-09/README.md) |
| C-10 | Defender reverts/flags some hosts edits | 01 | DOC | open (post-GO) | post-GO | — | — |
| C-11 | Provider `Microsoft-Windows-DNS-Client` GUID `1c95126e-7eea-49a9-a3fe-a378b03ddb4d` | 01 | **LAB✓** | supported (build 26300.9974); full manifest recorded, message file `dnsapi.dll` | FX-01 (done) | 0005 | discovery (private lab notes), [FX-01](../../experiments/FX-01/README.md) |
| C-11b | Provider exposes 147 events, 18 keywords; Operational channel disabled by default | — | **LAB✓** | observed (build 26300.9974): 147 definitions / 106 IDs, 18 `ut:` keywords, no value maps | FX-01 (done) | 0005 | discovery (private lab notes), [FX-01](../../experiments/FX-01/README.md) |
| C-12 | Event 3008 carries name/options/status/results and requester PID | 01, 03 | **LAB✓** (fields) / 3P (PID) | fields supported (build 26300.9974); 3008 has only v0 and **no ClientPID payload field**, so requester PID is open (header) | FX-02, FX-06 | 0005, 0006 | [FX-01](../../experiments/FX-01/README.md) |
| C-13 | 3008 QueryOptions high bits undocumented | 01 | **LAB✓** | low bits 0x8/0x38 behave as the documented DNS_QUERY_* flags and reveal the hosts path (S1/S2); high bits (e.g. 0x200000000000 with an NRPT match) open | FX-02 | 0005 | [FX-01](../../experiments/FX-01/README.md), [FX-02](../../experiments/FX-02/README.md) |
| C-14 | 3008 QueryResults may include ADDITIONAL records | 01 | 3P | open | FX-02 | 0005 | — |
| C-15 | 3006/3010/3018/3020 semantics | 03 | **LAB✓** | runtime sequences recorded per API and source (build 26300.9974): 3016/3018 emitted by Dnscache; 3019/3010/3011/3020 only on the wire path; localhost/own host name answered in-process (3006/3008 only) | FX-02 | 0005 | [FX-01](../../experiments/FX-01/README.md), [FX-02](../../experiments/FX-02/README.md) |
| C-20 | A signal separates hosts-origin from DNS-cached answers with identical name+IP | none claim it exists; all say UNK | **LAB✓** | **supported for dual-family and bypass-cache requests** (S1/S2: 642/642 hosts and collision trials Confirmed, 0/721 false); **refuted for single-family non-bypass requests** (identical to a warm DNS-cache hit). Build 26300.9974 only; undocumented semantics, accepted for `Confirmed` by OD-01 (2026-12-05) with sufficient evidence | FX-02, FX-04 | 0004, 0005 | [FX-02](../../experiments/FX-02/README.md), [FX-04](../../experiments/FX-04/README.md) |
| C-21 | Resolver cache exposes per-entry origin | 01 (maybe) | HYP | open | FX-03 | 0005 | — |
| C-22 | ETW header PID/SID = requester (not Dnscache svchost) for the relevant events | 01, 02, 03 (03 warns) | **LAB✓** | for 3016/3018/3019/3020 the header PID is the Dnscache svchost and the v2 `ClientPID` is the requester; requester user/session come from the 3006 extended data (C-04). 0 leaks across 7 identities (FX-06) | FX-06 | 0006 | [FX-02](../../experiments/FX-02/README.md), [FX-06](../../experiments/FX-06/README.md) |
| C-23 | Request↔result correlation without time-window guessing | 01 (thread+start key), 02 (ActivityId), 03 (to validate) | **LAB✓** | supported (build 26300.9974): resolver events of one request share `QueryBlob` + `ClientPID` (FX-02, POC-01, FX-11 with 2,612 labelled trials); the requester's 3006 binds to its 3018 by PID + name + type with 0 errors under heavy cross-identity PID reuse (FX-13: reuse gap ≥ 21 s vs ≤ 5.4 ms latency). Windows reuses `QueryBlob` across consecutive requests (FX-11) | FX-02, FX-11, FX-13 | 0005, 0006 | [FX-02](../../experiments/FX-02/README.md), [FX-13](../../experiments/FX-13/README.md) |
| C-24 | LocalService + restricted SID can open the real-time session | 01 | **LAB✓** | **refuted for the restricted SID; supported for unrestricted LocalService** (build 26300.9974): LocalService (unrestricted service SID) starts the session and receives events; with `SERVICE_SID_TYPE_RESTRICTED` the session setup fails with `0x80070005`, with or without Performance Log Users; a virtual service account needs Performance Log Users. LocalService also works with a required-privileges list of `SeChangeNotifyPrivilege` only. 4 runs | FX-07, FX-12 | 0008, 0016 | [FX-12](../../experiments/FX-12/README.md) |
| C-25 | Standard user cannot consume the provider | 01, 02; 03 says investigate | **LAB✓** | supported (build 26300.9974): access denied (`0x80070005`), also for a non-elevated admin; a standard user in Performance Log Users can | FX-07 | 0007, 0008 | [FX-07](../../experiments/FX-07/README.md) |
| C-26 | ETW consumer has no measurable effect on resolution | 01, 02 | **LAB✓** | **refuted as stated; within the OD-08 budget** (build 26300.9974; X-21 resolved by ADR-0015): 0 failed resolutions in ~1.4 M, killing the consumer has no effect, consumer issues no DNS; but +15–35 µs p50 per cached resolution and −25 % throughput at synthetic saturation (~26k/s) | FX-08 | 0003 | [POC-01](../../experiments/POC-01/README.md), [FX-08](../../experiments/FX-08/README.md) |
| C-27 | Schema stable across Win10 22H2 and Win11 builds | none; all say validate | UNK | moot: matrix is Windows 11 26H2 only (OD-06, ADR-0014); per-UBR recheck via FX-02 capture | FX-10 | 0005, 0014 | — |
| C-28 | Service can read tokens of user's elevated processes | 02 | HYP | not needed: identity comes from ETW extended data, not from process tokens (FX-06) | FX-06, FX-07 | 0006 | [FX-06](../../experiments/FX-06/README.md) |
| C-29 | Without Dnscache running, dnsapi reads hosts in-process | 02 | HYP | open (low priority) | — | — | — |
| C-30 | Chromium/Edge built-in resolver and browser DoH bypass the system resolver | 01, 02, 03 | **LAB✓** (partial) | Chrome with secure DoH: hosts resolved by Chrome itself, 0 provider events (false negative). Default Chrome, Edge and Firefox use the system resolver, AF_UNSPEC → `Confirmed` | FX-09 | 0005 | [FX-09](../../experiments/FX-09/README.md) |
| C-31 | `DnsFlushResolverCache` is undocumented; `ipconfig /flushdns` is the documented path | 01, 02 | DOC | open (post-GO) | post-GO | — | — |
| C-32 | WiX v6 binaries carry the Open Source Maintenance Fee for revenue-generating users | 01 | DOC | open (OD-11) | owner | 0013 | — |

## Lab environment facts (from bootstrap discovery)

| Fact | Level | Evidence |
|---|---|---|
| Lab = physical laptop, Windows 11 Home 26H2 build 26300.9974, no snapshots | LAB✓ | [windows-lab.md](../lab/windows-lab.md) |
| No Rust / MSVC / Windows SDK on the lab | LAB✓ | same |
| ~40 active system ETW sessions on the lab | LAB✓ | same |
