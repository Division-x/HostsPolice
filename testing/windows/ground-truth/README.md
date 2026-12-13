# Ground truth for DNS-vs-hosts experiments (LAB-003, minimal variant)

Ground truth must not come from the detector. Here it is the query log of a DNS server we run:
if the server logged a query for a name during a stimulus, the resolver went to DNS for it.

| Piece | What |
|---|---|
| [`dns_server.py`](dns_server.py) | Stdlib UDP DNS server, authoritative for the fixture names in `ZONE` (synthetic `*.hostspd.test`, documentation addresses), NXDOMAIN otherwise. Appends `{ts, qname, qtype, rcode}` per query to a JSON-lines log |
| [`nrpt-add.ps1`](nrpt-add.ps1) | Name Resolution Policy rule: only `.hostspd.test` goes to the server. The adapter's DNS settings are untouched |
| [`nrpt-remove.ps1`](nrpt-remove.ps1) | Removes the rule, stops the server, flushes the cache, prints what is left |

Topology chosen (owner authorization 2026-12-05): the server runs **on the lab itself**, bound to
`127.0.0.53:53`, started detached with `Win32_Process.Create` so it survives the SSH session.
This is option (a) of LAB-003 moved onto the lab: no workstation service, no firewall change.

Start (lab, lock held):

```powershell
$py = '<LAB_ROOT>\Tools\python\<cpython>\python.exe'
$r = Invoke-CimMethod Win32_Process -MethodName Create -Arguments @{
  CommandLine = "$py <dir>\dns_server.py 127.0.0.53 <dir>\dns-log.jsonl"; CurrentDirectory = '<dir>' }
Set-Content <dir>\dns_server.pid $r.ProcessId
powershell -NoProfile -ExecutionPolicy Bypass -File .\nrpt-add.ps1   # scripts are blocked by the default execution policy
```

Verified 2026-12-05 (build 26300.9974): `Resolve-DnsName d4.hostspd.test -DnsOnly` answered
192.0.2.20 with TTL 300 and was logged; `zz.hostspd.test` got NXDOMAIN (A and AAAA logged);
`www.example.com` still resolved through the adapter's DNS and was not logged.

Not done (LAB-003 acceptance gaps): no packet capture (the server log is the only ground-truth
source), UDP only (no TCP fallback; fixture answers are small), no SOA in negative answers.
