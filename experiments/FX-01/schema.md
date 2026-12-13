# FX-01 schema: Microsoft-Windows-DNS-Client on build 26300.9974

**Interpretation.** Facts come from `raw/` (lab, 2026-12-05); the full per-event table is
derived in [`analysis/events-table.md`](analysis/events-table.md). Valid for Windows 11 Home
26H2, build 26300.9974 only. Message strings in `raw/` are in the lab's Spanish UI locale; the
English glosses below are our translations, not Microsoft's text.

## Provider

| Item | Value | Source |
|---|---|---|
| Name / GUID | `Microsoft-Windows-DNS-Client` / `1c95126e-7eea-49a9-a3fe-a378b03ddb4d` | manifest |
| Message + resource file | `%SystemRoot%\system32\dnsapi.dll` (10.0.26100.9949) | manifest, publisher registration, file-versions |
| Resolver service DLL | `dnsrslvr.dll` 10.0.26100.9949 | file-versions |
| Event definitions | 147 (106 distinct IDs; 23 IDs have 2–3 versions) | events.json |
| Channels | `Microsoft-Windows-DNS-Client/Operational` (id 16, 97 events), `System` (id 8, 50 events) | manifest |
| Levels | Error (2), Warning (3), Informational (4) | manifest, logman |
| Keywords | 18 `ut:*` keywords in the manifest (0x100 and 0x10000000 … 0x100000000000); logman also lists the 2 channel keywords (0x8000000000000000 Operational, 0x4000000000000000 System) | manifest, logman |
| Opcodes / tasks | 10 opcodes; 43 tasks. All 3000-range events use task 0, opcode `win:Info` | manifest |
| Value maps | **None** (`<maps>` absent). No field has a documented bitmask or enumeration | manifest |

Keyword detail that matters for captures: 3000–3005 carry `ut:PerfCheckPoints` (0x40000000) in
addition to the Operational channel keyword; every other 3000-range event carries only
0x8000000000000000. A capture that filters keywords must include both.

## Query-path events (3000–3024)

Fields per version from `raw/events.json`; `+` means "previous version plus".

| ID | Our reading of the message | Versions and fields |
|---|---|---|
| 3000 | DNS query started (name, type, options) | v0: QueryName, QueryType, QueryOptions |
| 3001 | DNS query completed with result | v0: Status |
| 3002 | DNS cache lookup started | v0: QueryName, QueryType, QueryOptions |
| 3003 | DNS cache lookup completed | v0: QueryName, QueryType, Status |
| 3004 | FQDN DNS query started | v0: QueryName, QueryType, QueryOptions |
| 3005 | FQDN DNS query completed | v0: QueryName, QueryType, Status |
| **3006** | DNS query called (name, type, options, server list, isNetwork, network index, interface index, isAsync) | v0: QueryName, QueryType, QueryOptions:UInt64, ServerList, IsNetworkQuery, NetworkQueryIndex, InterfaceIndex, IsAsyncQuery |
| 3007 | DnsQueryEx pending | v0: QueryName |
| **3008** | DNS query completed (name, type, options, status, results) | v0 only: QueryName, QueryType, QueryOptions:UInt64, QueryStatus, QueryResults:UnicodeString. **No ClientPID field** |
| **3009** | Network query started (parallel?, network index, interface count, first adapter, local addresses, DNS servers) | v0: QueryName, IsParallelNetworkQuery, NetworkIndex, InterfaceCount, AdapterName, LocalAddress, DNSServerAddress; v1 + ClientPID; v2 + QueryBlob, ParentBlob |
| **3010** | DNS query sent to server | v0: QueryName, QueryType, DnsServerIpAddress; v1 + ClientPID |
| 3011 | Response received from DNS server | v0: QueryName, QueryType, DnsServerIpAddress, ResponseStatus; v1 + ClientPID; v2 + SendBlob, SendBlobContext |
| 3012 | NETBIOS query started | v0: QueryName, NetworkIndex, InterfaceCount, AdapterName, LocalAddress; v1 + ClientPID; v2 + QueryBlob |
| 3013 | NETBIOS query completed | v0: QueryName, Status, QueryResults; v1 + ClientPID; v2 + QueryBlob |
| 3014 | NETBIOS query pending | v0: QueryName; v1 + ClientPID; v2 + QueryBlob |
| 3015 | DnsQueryEx cancelled | v0: QueryName |
| 3016 | Cache lookup called (name, type, options, interface index) | v0: QueryName, QueryType, QueryOptions, InterfaceIndex; v1 + ClientPID; v2 + QueryBlob |
| (3017) | — not defined on this build | — |
| **3018** | Cache lookup returned status with results | v0: QueryName, QueryType, QueryOptions, Status, QueryResults; v1 + ClientPID; v2 + QueryBlob |
| **3019** | Query wire transmission called (name, type, interface index, network index) | v0: QueryName, QueryType, InterfaceIndex, NetworkIndex; v1 + ClientPID; v2 + QueryBlob |
| **3020** | Query response for name/type/interface/network returned status with results | v0: QueryName, QueryType, NetworkIndex, InterfaceIndex, Status, QueryResults; v1 + ClientPID; v2 + QueryBlob |
| (3021, 3022) | — not defined on this build | — |
| 3023 | Starting resolution operation (operation, name, flag, client PID) | v0: OperationName, Name, Flag:UInt32, ClientPID |
| 3024 | (System, Warning) Server could not validate DDR certificate for original address | v0: ActualServer, OriginalServer, Status |

All of these are on the Operational channel at Informational level except 3024 (System,
Warning). Other ranges: 1000–1028 (server/config/registration and send-path errors), 8001–8052
(registration, DoT, DLL/mitigation), 60004–60103 (activity/policy/socket); see the derived table.

Hosts-specific definitions: only **1011** (`DnsHostFileError`, Operational) and **1012**
(`DnsHostFileErrorSystem`, System), both "error while trying to read the local hosts file",
with fields Location, Context, ErrorCode. They are error-path events, not per-resolution.

## Provenance-candidate fields

**No field in the manifest names hosts-file origin** (no `Source`, `Origin`, `Section`,
`HostsFile` or similar on any query-path event, and no value map anywhere). What remains are
indirect candidates, each to be tested by captures, not assumed:

| Candidate | Where | Why it might carry provenance | Why it might not |
|---|---|---|---|
| `QueryOptions` (UInt64) | 3000, 3002, 3004, 3006, 3008, 3016, 3018 | 64-bit and unmapped: internal flags could be set by the resolver path, not only the caller (C-13) | It may only echo the caller's `DNS_QUERY_*` options |
| `Status` / `QueryResults` of **3018** | cache lookup returned | Distinguishes "answered from cache" from wire paths; hosts entries are reported to live in the cache (C-01) | Cache hit ≠ hosts: DNS-cached answers hit the same path. This is exactly the C-20 collision |
| Event **sequence** (3018 hit without 3009/3019/3010/3020) | query path | Wire-path events absent ⇒ answer did not come from the network for this query | Also true for a warm DNS-cache hit; does not separate hosts from cache (FX-02/FX-04) |
| `Flag` (UInt32) of **3023** | resolution operation start | Unnamed flag on a new resolution-operation event | Meaning unknown; may be caller flags |
| `QueryResults` text (3008, 3013, 3018, 3020) | completion events | Formatting or TTL-like differences between hosts-synthesised and wire records might show up | Reported as plain record text; may include ADDITIONAL records (C-14) |
| `QueryBlob` / `ParentBlob` / `SendBlob` (Pointer) | v2 of 3009, 3011–3014, 3016, 3018–3020; 1016–1028 | Not provenance; a likely **correlation** key across events of one query (C-23, FX-05) | Pointer values can be reused; unvalidated |

Attribution note (not provenance): the query-path events that have a v1 or v2 (3009–3014, 3016,
3018–3020) add a `ClientPID` payload field, and 3023 v0 has one. **3000–3008 and 3015 exist only
as v0 and have no `ClientPID`.** Requester attribution for 3006/3008 therefore depends on the ETW
header PID (C-12, C-22, FX-06).

## What this does not show

Which events fire, in what order, with which values, on a hosts hit versus a DNS hit. That is
FX-02 (discovery capture) and FX-04 (collisions). Nothing here supports C-20.
