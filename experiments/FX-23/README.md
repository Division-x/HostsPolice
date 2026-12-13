# FX-23: DNS cache flush without a resolution API

| Field | Value |
|---|---|
| Experiment ID | FX-23 (run 1) |
| Backlog item | [backlog/items/FX-23.md](../../backlog/items/FX-23.md) |
| Research question | Which documented way can the writer use to flush the DNS client cache once after a save (OD-20), from which token does each work, what does each change, and is the flush the only resolver effect? |
| Hypothesis | Stated before the run (llm-01 §M step 7): `ipconfig.exe /flushdns` by absolute System32 path is the documented way; `DnsFlushResolverCache` is undocumented |
| Related requirements | F-34, R-05, OD-20 |
| Related ADRs | security invariant 1 |
| Related claims | C-52 |
| Git commit | procedure at this branch's FX-23 commit (`procedure/run.ps1`) |
| Windows | Windows 11 Home 26H2, build 26300.10248, x64 |
| Environment | Elevated administrator over SSH (the writer's token: elevated through UAC); the console user's limited token through a scheduled task (`-RunLevel Limited`) |
| Date / operator | 2026-12-10 / Division-x (agent) |
| Lab lock | taken 17:52, released 17:54 |

## Documentation (checked 2026-12-10)
- `ipconfig /flushdns`: documented, "flushes and resets the contents of the DNS client resolver
  cache" ([ipconfig](https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/ipconfig)).
- `MSFT_DNSClientCache.Clear` (`root\StandardCimv2`): documented
  ([class](https://learn.microsoft.com/en-us/windows/win32/fwp/wmi/dnsclientcimprov/msft-dnsclientcache));
  `Clear-DnsClientCache` is "equivalent to running `ipconfig /flushdns`"
  ([cmdlet](https://learn.microsoft.com/en-us/powershell/module/dnsclient/clear-dnsclientcache)).
- `DnsFlushResolverCache` (dnsapi.dll): no Microsoft Learn page found.

## Procedure
`procedure/run.ps1`: one test entry added to `hosts` in place (keeps the descriptor, FX-21).
For each method and token: prime the cache (`example.com`, `example.net`, the hosts entry, a
missing `.test` name), flush, then record the cache (`Get-DnsClientCache`), whether the hosts
entry still resolves, and the other resolver settings (Dnscache state, DNS servers, NRPT rules,
global settings, DoH servers, `hosts` hash) against their values before the first flush.

## Actual observations
[raw/run1/observations.tsv](raw/run1/observations.tsv):

| Method | Elevated token | Limited token |
|---|---|---|
| `ipconfig.exe /flushdns` (absolute path) | exit 0; cache 8 → 3 entries, `example.*` 4 → 0 | **refused**: exit 1, "the requested operation requires elevation"; cache unchanged |
| `MSFT_DNSClientCache.Clear` (CIM) | cache 7 → 3, `example.*` 4 → 0 (no `ReturnValue` returned) | nothing returned, **cache unchanged** |
| `DnsFlushResolverCache` | returns true; cache 7 → 3, `example.*` 4 → 0 | **returns true, cache unchanged** |

In every case the `hosts` entry still resolved right after the flush (its cache entries stayed),
and no other resolver setting changed. Final: `hosts` hash and descriptor identical to the
baseline, no task left.

## Interpretation
- **Hypothesis supported.** From the writer's elevated token, the documented `ipconfig.exe
  /flushdns` and `MSFT_DNSClientCache.Clear` both clear what the resolver learned from the
  network, keep the `hosts` entries, and change nothing else: the flush is the only resolver
  effect (OD-20).
- A limited token cannot flush: the agent could not do it itself, which fits OD-20 (the writer
  flushes).
- `DnsFlushResolverCache` is undocumented and **reports success from a limited token without
  flushing**: a writer must not rely on it.
- `MSFT_DNSClientCache.Clear` gives no return value and no error from a limited token, so its
  success cannot be checked; `ipconfig` reports elevation failures with an exit code.
- FX-21 showed that new `hosts` entries work without a flush. The flush only matters for names
  the resolver had already cached from the network before the save.

## Recommendation for the writer ADR (WRT-00)
After a verified write, run `%SystemRoot%\System32\ipconfig.exe /flushdns` by absolute path
(resolved from the system directory, not `PATH`), once, and report a non-zero exit code. Do not
use `DnsFlushResolverCache`.

## Limitations
One run, one build. The cache counts include a few entries Windows adds on its own, so they are
compared by kind (`example.*`, `hosts`), not by total. The limited token was the console user's.

## Cleanup and rollback
Test entry removed (baseline bytes in place), cache flushed, task removed; hash and descriptor
verified identical to the baseline.

## Verdict
C-52 (the writer can flush the DNS cache by a documented means, as the only resolver effect):
**supported** (build 26300.10248) for `ipconfig.exe /flushdns` and `MSFT_DNSClientCache.Clear`
from an elevated token; a limited token cannot flush; `DnsFlushResolverCache` falsely reports
success from a limited token.

## Procedure change after run 1
A review found that run 1's elevated side ran `flush.ps1` from a folder the limited token could
write to. The procedure now runs the elevated methods from memory and lets the limited task
write only to `limited\`. Run 1 is unaffected in substance (only the lab's own accounts existed),
but the change is recorded rather than hidden.
