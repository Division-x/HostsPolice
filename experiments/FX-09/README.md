# FX-09: Client coverage — runtimes, browsers, DoH, share of request shapes

| Field | Value |
|---|---|
| Experiment ID | FX-09 runs 3, 4 and 5 (reference); runs 1–2 below |
| Backlog item | [backlog/items/FX-09.md](../../backlog/items/FX-09.md) |
| Question | Which real clients produce a request shape the monitor can classify `Confirmed`? Which bypass the system resolver? What share of ordinary traffic has each shape? |
| Code | `poc/hostspd-monitor` from this branch (same logic as FX-06 run 6) |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64 |
| Clients | Windows inbox `curl.exe`, `ping`, Python 3.14.10, Node.js v26.14.0, Windows PowerShell 5.1 `Invoke-WebRequest`, `nslookup`, Edge 157.0.4341.42, Chrome 158.0.8127.108, Firefox 161.0.1 (browsers headless, fresh profiles) |
| Date / operator | 2026-12-05 / Division-x (agent) |

## Procedure
- **Run 5** ([`procedure/fx09.ps1`](procedure/fx09.ps1)): one hosts name per client
  (`n-<client>.hostspd.test → 127.0.0.1`). Each client resolves its name 3 times while the
  monitor runs `--console` and a file ETW session records the DNS-Client provider (all
  keywords). Only events for fixture names are exported.
- **Run 3** ([`procedure/fx09b.ps1`](procedure/fx09b.ps1)): two DoH configurations, each run 3
  times. Chrome uses machine policy `DnsOverHttpsMode=secure` (Cloudflare template). Firefox
  uses `network.trr.mode=3` in a fresh profile. After that, a 5-minute **passive** capture
  (keyword `0x8000000000000000`, level 4) of the lab's normal activity. Requests are grouped by
  `ClientPID`+`QueryBlob` and classified by shape; only the per-shape totals are committed.
- **Run 4** ([`procedure/chromedoh.ps1`](procedure/chromedoh.ps1)): whether Chrome in secure
  DoH mode still honours hosts. A local `http.server` listens on `127.0.0.1:8099`, and Chrome
  loads `http://doh-chrome.hostspd.test:8099/` with the policy on, then off.

## Observations
**Run 5, per client** ([`raw/run5/`](raw/run5/)):

| Client | API path seen | Monitor (3 stimuli) |
|---|---|---|
| `ping` | AF_UNSPEC (3018 A + companion AAAA `0x38`) | **Confirmed** 3/3 |
| Python `socket.getaddrinfo` | AF_UNSPEC | **Confirmed** 3/3 |
| Node.js `dns.lookup` | AF_UNSPEC | **Confirmed** 3/3 |
| Edge (default settings) | AF_UNSPEC, 2 requests per load | **Confirmed** 6 lines |
| Chrome (default settings) | AF_UNSPEC | **Confirmed** 3/3 |
| Firefox (default settings) | AF_UNSPEC, plus a lookup with `0x40` (`NO_HOSTS_FILE`) that goes to the wire | **Confirmed** 6 lines |
| PowerShell 5.1 `Invoke-WebRequest` | AF_UNSPEC, 1st call only | **Confirmed** 1/1 (calls 2–3 produced no DNS-Client event at all) |
| curl | **two single-family requests** (A and AAAA separately) | **Inferred** 3/3 |
| `ping -4` | single family | **Inferred** 3/3 |
| Python `socket.gethostbyname` | single family | **Inferred** 3/3 |
| `nslookup` | does not use the system resolver (0 events) | nothing (expected: it never reads hosts) |

- For `Invoke-WebRequest`, calls 2–3 produced no events, so no resolution reached the system
  resolver. This is consistent with .NET Framework's in-process DNS cache (not checked
  further).
- PowerShell 7 (`pwsh`) was not tested. The MSIX-installed binary refused execution
  ("access denied") from the SSH session, so it was dropped. Its .NET `GetHostAddresses`
  path is the one tested in FX-02.

**Run 3/4, DoH:**
- **Chrome with secure DoH:** **0** DNS-Client events for the name, and the monitor reported
  nothing. The page still loaded from `127.0.0.1` (run 4 `http.log`: `GET /?mode=secure` →
  200). Chrome resolved the hosts entry **by itself**, outside the Windows resolver. This is
  invisible to the monitor: a false negative, never a false positive.
- **Firefox with `network.trr.mode=3`:** the name was still resolved by the system resolver
  (AF_UNSPEC) and reported **Confirmed** 6 lines (2 per load). Whether TRR was active for other
  names was not checked; Firefox's own hosts exclusion may be what sends it to the system
  resolver.

**Run 3, passive share** ([`raw/run3-doh-passive/passive-shapes.jsonl`](raw/run3-doh-passive/passive-shapes.jsonl)):
36 resolver requests in 5 minutes, **36 dual-family (100 %)**, 0 single-family, 0 bypass. It is
one small sample, from an idle desktop with background apps (Teams, OneDrive, browsers, system
services). It is not a usage study.

## Earlier runs (kept on the lab)
- **run 1:** attribution by process lookup missed short-lived clients (curl, ping, python, node
  exit before the event arrives). This led to identity from the 3006 extended data (FX-06).
- **run 2:** same matrix as run 5 with that fix. Same results.

## Verdict (build 26300.9974)
- Every mainstream client tested except curl and explicit single-family calls uses AF_UNSPEC,
  so it gets **Confirmed**.
- curl, `ping -4` and `gethostbyname` get **Inferred** only.
- C-30 **supported for Chrome secure DoH**: Chrome resolves hosts itself and nothing
  reaches the provider (false negative). Default Chrome and Edge use the system resolver.
- C-09 partly: Firefox TRR mode 3 still sent the hosts name to the system resolver. Windows'
  own DoH was not tested.
- No client produced a false `Confirmed`.
