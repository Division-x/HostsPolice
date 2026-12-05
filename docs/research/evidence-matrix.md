# Evidence matrix

One row per technical claim. **Every experiment updates the rows it touches** (status, evidence
link, commit). Levels: DOC, DOC✓, 3P, LAB✓, HYP, UNK (see [README](README.md)). Verdicts:
`open`, `supported (build …)`, `refuted (build …)`, `inconclusive`.

"Reports" lists which inputs assert the claim (01/02/03). Agreement is **not** evidence.

| ID | Claim | Reports | Level now | Verdict | Settled by | ADR | Evidence |
|---|---|---|---|---|---|---|---|
| C-01 | DNS Client preloads hosts entries into its cache | 01, 02, 03 | DOC | open | FX-02, FX-03 | 0005 | — |
| C-02 | DnsQuery option flags (NO_HOSTS_FILE 0x40, NO_WIRE_QUERY 0x10, BYPASS_CACHE 0x8, WIRE_ONLY 0x100) | 01, 03 | DOC | open (used only as lab stimuli) | FX-02 | 0005 | — |
| C-03 | No public provenance field in DnsQuery results | 01, 02, 03 | DOC | open | — | 0005 | — |
| C-04 | ETW extended data: SID, TS_ID, Process Start Key | 01, 03 | DOC | open | FX-06 | 0006 | — |
| C-05 | Who may enable the provider in a cross-process session | 01, 02, 03 (disagree, X-01) | DOC | open | FX-07 | 0008 | — |
| C-06 | ≤ 8 sessions per manifest provider | 01 | DOC | open | FX-07 | 0008 | — |
| C-07 | WTS session notifications (lock/logon/…) | 01, 02, 03 | DOC | open (post-GO) | post-GO | — | — |
| C-08 | SHQueryUserNotificationState misses modern DND | 01, 02, 03 | DOC/HYP | open (post-GO) | post-GO | — | — |
| C-09 | Win11 DoH observable via DNS Client; Chromium built-in resolver not | 01, 02 | DOC | open | FX-09 | 0005 | — |
| C-10 | Defender reverts/flags some hosts edits | 01 | DOC | open (post-GO) | post-GO | — | — |
| C-11 | Provider `Microsoft-Windows-DNS-Client` GUID `1c95126e-7eea-49a9-a3fe-a378b03ddb4d` | 01 | **LAB✓** | supported (build 26300.9974); full manifest recorded, message file `dnsapi.dll` | FX-01 (done) | 0005 | discovery (private lab notes), [FX-01](../../experiments/FX-01/README.md) |
| C-11b | Provider exposes 147 events, 18 keywords; Operational channel disabled by default | — | **LAB✓** | observed (build 26300.9974): 147 definitions / 106 IDs, 18 `ut:` keywords, no value maps | FX-01 (done) | 0005 | discovery (private lab notes), [FX-01](../../experiments/FX-01/README.md) |
| C-12 | Event 3008 carries name/options/status/results and requester PID | 01, 03 | **LAB✓** (fields) / 3P (PID) | fields supported (build 26300.9974); 3008 has only v0 and **no ClientPID payload field**, so requester PID is open (header) | FX-02, FX-06 | 0005, 0006 | [FX-01](../../experiments/FX-01/README.md) |
| C-13 | 3008 QueryOptions high bits undocumented | 01 | **LAB✓** (manifest) | supported at manifest level (build 26300.9974): UInt64, no value map; bit semantics open | FX-02 | 0005 | [FX-01](../../experiments/FX-01/README.md) |
| C-14 | 3008 QueryResults may include ADDITIONAL records | 01 | 3P | open | FX-02 | 0005 | — |
| C-15 | 3006/3010/3018/3020 semantics | 03 | **LAB✓** (definitions) / 3P (runtime) | definitions recorded (build 26300.9974); runtime semantics open | FX-02 | 0005 | [FX-01](../../experiments/FX-01/README.md) |
| C-20 | A signal separates hosts-origin from DNS-cached answers with identical name+IP | none claim it exists; all say UNK | UNK | **open, decisive** | FX-02, FX-04 | 0004, 0005 | — |
| C-21 | Resolver cache exposes per-entry origin | 01 (maybe) | HYP | open | FX-03 | 0005 | — |
| C-22 | ETW header PID/SID = requester (not Dnscache svchost) for the relevant events | 01, 02, 03 (03 warns) | 3P/HYP | open, decisive | FX-06 | 0006 | — |
| C-23 | Request↔result correlation without time-window guessing | 01 (thread+start key), 02 (ActivityId), 03 (to validate) | HYP | open | FX-05 | 0005, 0006 | — |
| C-24 | LocalService + restricted SID can open the real-time session | 01 | DOC/HYP | open | FX-07 | 0008 | — |
| C-25 | Standard user cannot consume the provider | 01, 02; 03 says investigate | DOC/HYP | open | FX-07 | 0007, 0008 | — |
| C-26 | ETW consumer has no measurable effect on resolution | 01, 02 | HYP | open | FX-08 | 0003 | — |
| C-27 | Schema stable across Win10 22H2 and Win11 builds | none; all say validate | UNK | open (lab has only 26300) | FX-10 | 0005, 0014 | — |
| C-28 | Service can read tokens of user's elevated processes | 02 | HYP | open | FX-06, FX-07 | 0006 | — |
| C-29 | Without Dnscache running, dnsapi reads hosts in-process | 02 | HYP | open (low priority) | — | — | — |
| C-30 | Chromium/Edge built-in resolver and browser DoH bypass the system resolver | 01, 02, 03 | DOC (Chromium) | open | FX-09 | 0005 | — |
| C-31 | `DnsFlushResolverCache` is undocumented; `ipconfig /flushdns` is the documented path | 01, 02 | DOC | open (post-GO) | post-GO | — | — |
| C-32 | WiX v6 binaries carry the Open Source Maintenance Fee for revenue-generating users | 01 | DOC | open (OD-11) | owner | 0013 | — |

## Lab environment facts (from bootstrap discovery)

| Fact | Level | Evidence |
|---|---|---|
| Lab = physical laptop, Windows 11 Home 26H2 build 26300.9974, no snapshots | LAB✓ | [windows-lab.md](../lab/windows-lab.md) |
| No Rust / MSVC / Windows SDK on the lab | LAB✓ | same |
| ~40 active system ETW sessions on the lab | LAB✓ | same |
