# Fixtures

Synthetic data only. Names live under the reserved `.test` TLD (RFC 6761); addresses come from
documentation ranges (RFC 5737, RFC 3849), except loopback/null cases required by F-01.

## Proposed name table (for FX-02/FX-04; LAB-003 serves the DNS side)

| Name | hosts | DNS zone | Purpose |
|---|---|---|---|
| `h-only.hostspd.test` | 192.0.2.1 | NXDOMAIN | Pure hosts, IPv4 |
| `h-only6.hostspd.test` | 2001:db8::1 | NXDOMAIN | Pure hosts, IPv6 |
| `d-only.hostspd.test` | — | 192.0.2.11 | Pure DNS |
| `same.hostspd.test` | 192.0.2.22 | 192.0.2.22 | **Collision** (same IP) |
| `diff.hostspd.test` | 192.0.2.33 | 192.0.2.34 | Discrepancy |
| `same6.hostspd.test` | 2001:db8::22 | 2001:db8::22 | Collision IPv6 |
| `multi.hostspd.test` | 192.0.2.51, 192.0.2.52 | 192.0.2.51 | Multiple addresses |
| `loop.hostspd.test` | 127.0.0.1 / ::1 | NXDOMAIN | Loopback (F-01) |
| `null.hostspd.test` | 0.0.0.0 / :: | 192.0.2.61 | Null address (F-01) |

`hosts/` will hold byte-exact hosts files (encodings, BOMs, CRLF); `.gitattributes` keeps them
untouched.
