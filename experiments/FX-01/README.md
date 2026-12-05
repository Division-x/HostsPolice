# FX-01: DNS-Client provider schema inventory

| Field | Value |
|---|---|
| Experiment ID | FX-01 (run 1; run 2 = determinism re-run) |
| Backlog item | [backlog/items/FX-01.md](../../backlog/items/FX-01.md) |
| Research question | What does `Microsoft-Windows-DNS-Client` declare on the lab build, and which declared fields could carry hosts-file provenance? |
| Hypothesis | The manifest exposes 3006/3008-style query events with QueryOptions/QueryResults but no explicit "source/hosts" field (stated before running, from C-12..C-15) |
| Related requirements | R-01, P-03 |
| Related ADRs | [ADR-0005](../../docs/adr/0005-candidate-detection-mechanism-etw.md), [ADR-0014](../../docs/adr/0014-supported-windows-builds.md) |
| Related claims | C-11, C-11b, C-12, C-13, C-15 |
| Git commit | Procedure ran from `16f44a4` (clean tree: yes), a pre-publication local commit whose `collect.ps1` is byte-identical to the one in this branch; the history was rebuilt before publishing |
| Windows | Windows 11 Home (EditionID `Core`), 26H2, 26300.9974, AMD64 (`raw/build.json`) |
| Environment | Lab laptop, SSH with the lab account (admin token), Windows PowerShell 5.1, UI locale Spanish |
| Date / operator | 2026-12-05 / Division-x |
| Lab lock | Not taken: read-only item (no ETW session, no setting or hosts change), as the backlog item states |

## Preconditions
None changed. Read-only queries only; no initial-state snapshot needed beyond `raw/build.json`.

## Procedure
1. `scp` [`procedure/collect.ps1`](procedure/collect.ps1) to `<LAB_ROOT>\Workspace\hostspd\FX-01\`.
2. `powershell -NoProfile -ExecutionPolicy Bypass -File collect.ps1 -Out …\run1`, then again with `-Out …\run2`.
   The script records the build, runs `wevtutil gp … /ge:true /gm:true /f:xml`,
   `Get-WinEvent -ListProvider` (flattened to JSON), `logman query providers`, and file
   versions/hashes of `dnsapi.dll`, `dnsrslvr.dll` and the provider's registered message file.
3. `Get-FileHash` over both runs; copy run1 to `raw/`; sanitize (`analysis/sanitization.md`).
4. `python3 analysis/build_tables.py` → `analysis/events-table.md`.

## Expected observations
Provider GUID as in C-11; events 3006 and 3008 present with QueryOptions/QueryResults; no value
map for QueryOptions; no field explicitly naming hosts provenance.

## Actual observations
- 147 event definitions, 106 distinct IDs, 18 `ut:` keywords, 3 levels, 10 opcodes, 43 tasks,
  2 channels, **no value maps**. Message/resource file `dnsapi.dll` 10.0.26100.9949.
- 3006, 3008, 3009, 3010, 3018, 3019, 3020 all present. 3008 exists only as v0 with
  QueryName, QueryType, QueryOptions (UInt64), QueryStatus, QueryResults; no ClientPID field.
- 3009–3014, 3016, 3018–3020 have v1 (+ClientPID) and mostly v2 (+QueryBlob/…) definitions.
- 3017, 3021, 3022 not defined. Only hosts-named events: 1011/1012 (hosts read error).
- Run 1 and run 2 produced identical SHA-256 for all six files (table below).

| File | Run 1 = Run 2 SHA-256 |
|---|---|
| build.json | `7CA77350130EB16651BB56B3C9B57F5111F62FBA7E958BCCDBB8965594FA8DA0` |
| events.json | `7EE0D32B115D6CEE489D728F69A28338B54D9F260E2F09947A381E6331953394` |
| file-versions.json | `81D85B5A406DB73C705830B65AACAD97C2355C74B58A4226CB67E47BF159044D` |
| logman-provider.txt (unsanitized) | `D985D4F84200375DF2F200B71E07289C8B819D4FA480F3E672DC86DA64D16062` |
| provider-manifest.xml | `81DAF48292E8BDCA82C6E41DC8373470623194C3FC93C31CBF5AADF61BC8687D` |
| publisher-registration.json | `95FBC94E7C14E89DEEBCDFFC939B091126072729161E0B34353ABB070618AE4F` |

## Raw evidence
`raw/` with [`raw/SHA256SUMS`](raw/SHA256SUMS) (hashes of the committed files; the logman file is
the sanitized one). Unsanitized originals of both runs remain on the lab under
`<LAB_ROOT>\Workspace\hostspd\FX-01\run{1,2}\`.

Quirks recorded as-is, not fixed in `raw/`:
- `provider-manifest.xml` declares `encoding="UTF-8"` but non-ASCII message characters are
  single-byte (ANSI code page, from the `cmd` redirect). Templates/names are ASCII and unaffected.
- `file-versions.json` lists `dnsapi.dll` twice (`System32` vs `system32` path casing defeated
  `Select-Object -Unique`). Same hash.
- Messages are localized (Spanish). Field names, types and keywords are not.

## Interpretation
See [`schema.md`](schema.md). In short: the manifest declares no explicit provenance field and no
value maps. Indirect candidates are QueryOptions (unmapped UInt64), the 3018 cache-lookup
status/results, the presence/absence of wire-path events, and the 3023 `Flag`. Blob pointers look
like correlation keys, not provenance.

## Limitations
- One build (26300.9974), one edition (Home). ADR-0003: not enough for any ADR.
- The manifest describes what *can* be logged, not what fires or with which values; semantics
  of every field above are unverified until FX-02/FX-04 captures.
- English message text not collected (locale is Spanish); our English glosses in `schema.md` are
  translations.
- `logman` process table removed during sanitization (not schema).

## Cleanup and rollback
Nothing on the system was modified. Files left in `<LAB_ROOT>\Workspace\hostspd\FX-01\`
(script and two output folders) are this experiment's lab-side evidence.

## Verdict (build 26300.9974 only)
- C-11 supported (GUID, message DLL). C-11b supported (147 events; manifest has 18 `ut:` keywords).
- C-12: fields **supported** from the manifest; "requester PID" is **not** a 3008 payload field →
  remains open for the ETW header (FX-06).
- C-13: supported at manifest level (QueryOptions is UInt64 with no value map); bit semantics open (FX-02).
- C-15: 3006/3010/3018/3020 definitions described from the manifest; runtime semantics open (FX-02).
- Hypothesis: supported.
