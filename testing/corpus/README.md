# Replay corpus (CORE-02)

Lab captures of `Microsoft-Windows-DNS-Client` events, with ground-truth labels, so the
detection core is regression-tested on Linux (ADR-0009). `crates/core/tests/replay.rs` loads
it and replays it through `hostspd_core::Detector`.

**Generated, do not edit:** `python3 testing/corpus/build.py` rewrites every file here from the
sanitized raw evidence under `experiments/`; `--check` (run in CI) fails if a committed file
differs from what the sources produce.

## Files

| File | Source (experiment, run) | Build | Stimuli | Positives / negatives |
|---|---|---|---|---|
| `fx02-run2.*` | [FX-02](../../experiments/FX-02/README.md) run 2, including the FX-04 P09 case | 26300.9974 | 1,685 | 964 / 721 |
| `fx09-run5.*` | [FX-09](../../experiments/FX-09/README.md) run 5 (real clients: browsers, runtimes, curl, ping) | 26300.9974 | 33 | 33 / 0 |
| `fx16-run1.*` | [FX-16](../../experiments/FX-16/README.md) run 1 (the FX-11 stimuli, LAB-003 ground truth) | 26300.9974 | 2,612 | 550 / 2,062 |

Each file starts with `# key: value` lines: the source file with its SHA-256 (as committed in
the experiment's `raw/SHA256SUMS`), the stimuli file with its SHA-256, the Windows build and,
for events, the Dnscache PID of that capture (`resolver_pid`). `SHA256SUMS` covers the corpus
files themselves.

## `*.events.tsv`

Tab-separated, one event per line in delivery order. `-` means not applicable.
`t_ms` is milliseconds since the start of the capture.

| Column | `request` (3006 v0) | `lookup` (3018 v2) | `hosts` / `unhosts` |
|---|---|---|---|
| `pid` | header PID (requester) | header PID (must be `resolver_pid`) | — |
| `client_pid` | — | `ClientPID` | — |
| `blob` | — | `QueryBlob` (hex) | — |
| `name`, `qtype` | `QueryName`, `QueryType` | `QueryName`, `QueryType` | name |
| `options` | `QueryOptions` (information only) | `QueryOptions` | — |
| `status`, `results` | — | `Status`, `QueryResults` | address |

- **`hosts`** adds one `address name` line to the snapshot at that time: the fixture lines of
  the experiment's procedure (`capture.ps1`, `fx09.ps1`). The lab's baseline `hosts` is not
  included.
- **`unhosts`** removes that line again (FX-16: `d4` is added before each toggle positive and
  removed before its negative). Both are placed 300 ms before the stimulus, when `fx11.ps1`
  wrote `hosts`.
- **`lost`** (no columns): event loss. No capture reported any.
- Only the events the core reads are kept. 3016, 3008–3011, 3019/3020 and 10xx are in the
  experiment's raw files.

## `*.labels.tsv`

One line per stimulus: `from_ms`, `to_ms`, `pid` (`-` if each client was its own process),
`name`, `truth`, `scenario`, `api`, `phase`, `expect`.

- **`truth`.** `positive` means `hosts` answered. In FX-02 the scenario was hosts-only or a
  collision, and the LAB-003 server saw no query (0/964). In FX-09 the names exist only in
  `hosts`. `negative` means DNS, NXDOMAIN, `localhost` or the lab's own name answered.
- **`expect`.** The class ADR-0004 can reach for that request shape:
  - `confirmed`: dual family or bypass cache, which carry S1 or S2 (FX-02, FX-09).
  - `inferred`: single family without bypass (`DnsQuery_W` defaults, `gai-family`, curl,
    `ping -4`, `gethostbyname`).
  - `none`: no resolver event at all (`nslookup`; `Invoke-WebRequest` repetitions 2–3, served
    from the .NET Framework cache), and every negative.

## Limits (read before trusting a green run)

- **Identity is not captured.** These exports have no SID, session or Process Start Key. The
  loader gives every request one placeholder user. The corpus therefore tests
  classification and request binding by PID, name and type, but not cross-user isolation.
  FX-06, FX-13 and FX-15 cover isolation, and WIN-01/SVC-01 repeat it in the lab.
- **Negatives.** 2,783 negatives, 550 of them collisions (a name in `hosts` answered by DNS),
  all from FX-16 and FX-02; every FX-16 stimulus is checked against the LAB-003 server log.
- **Stale-snapshot negatives are derived.** `stale_snapshot_listing_negatives_never_confirms`
  replays the real negative traces with a snapshot that lists their names and DNS addresses.
  This is a counterfactual on a real trace, not a lab observation, and it does not count toward
  the target.
- One build, one machine, sanitized exports: other applications' background events were dropped
  when the captures were made.
