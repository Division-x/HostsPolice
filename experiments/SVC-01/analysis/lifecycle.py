#!/usr/bin/env python3
"""SVC-01 lifecycle and soak: score a lifecycle run. Usage: lifecycle.py <run dir>.

- Each driver lookup that succeeded must have one `Confirmed` line for its name and PID within
  2 s (missed otherwise), carrying the driver's session and the expected SID label
  (misattributed otherwise). Both clocks are the system clock.
- Controls the service received, from the sink's notes.
- Soak (OD-08): working set, private bytes and handles per hour, the first full hour after a
  10-minute warm-up against the last hour; service PID changes (a crash or a restart)."""
import collections
import re
import statistics
import sys
from pathlib import Path

run = Path(sys.argv[1]) / "results"
EPOCH = 116444736000000000


def ms(ft):
    return (int(ft) - EPOCH) // 10_000


expect = {"sys.lc.hostspd.test": ("sys.log", "SID-SYSTEM"), "u1.lc.hostspd.test": ("u1.log", "SID-OWNER"),
          "u2.lc.hostspd.test": ("u2.log", "SID-TEST-USER")}
sink = collections.defaultdict(list)
pat = re.compile(r"^(\d+) (\S+) -> .* \| (\S+) .*\| session (\d+) pid (\d+) sid (\S+)$")
for l in (run / "sink-labelled.txt").read_text(encoding="utf-8-sig").splitlines():
    m = pat.match(l)
    if m:
        sink[m[2]].append((int(m[1]), m[3], int(m[4]), int(m[5]), m[6]))
for name, (log, sid) in expect.items():
    p = run / log if (run / log).exists() else run.parent / "drivers" / log
    if not p.exists():
        print(f"{name}: no driver log")
        continue
    rows = [l.split("\t") for l in p.read_text(encoding="utf-8-sig").splitlines() if l.strip()]
    ok = [(ms(r[0]), int(r[3]), int(r[4])) for r in rows if r[2] == "1"]
    lines = sink[name]
    missed = sum(1 for t, pid, _ in ok if not any(c == "Confirmed" and p2 == pid and 0 <= t2 - t < 2000 for t2, c, _, p2, _ in lines))
    sessions = {s for _, _, s in ok}
    wrong = sum(1 for _, _, s, _, sd in lines if sd != sid or s not in sessions)
    print(f"{name}: attempts={len(rows)} succeeded={len(ok)} detections={len(lines)} missed={missed} misattributed={wrong}")

notes = (run / "sink.txt.notes").read_text(encoding="utf-8-sig").splitlines()
controls = collections.Counter(re.sub(r"Some\(\d+\)", "id", l.split(" ", 2)[2]) for l in notes if " control " in l)
for c, n in sorted(controls.items()):
    print(f"{c}: {n}")
print("service starts:", sum(" running;" in l for l in notes), "| resolver changes:", sum(" resolver " in l for l in notes))
last = [l for l in notes if " counters " in l or " stopped;" in l]
if last:
    print("last counters:", last[-1].split(" ", 1)[1])

s = [l.split("\t") for l in (run / "sampler.log").read_text(encoding="utf-8-sig").splitlines() if l.strip()]
s = [(ms(r[0]), r[1], r[2], int(r[3] or 0), int(r[4] or 0), int(r[5] or 0)) for r in s if r[3]]
if s:
    t0 = s[0][0] + 10 * 60_000
    hours = collections.defaultdict(list)
    for t, _, _, ws, pb, h in s:
        if t >= t0:
            hours[(t - t0) // 3_600_000].append((ws, pb, h))
    med = {k: tuple(statistics.median(x[i] for x in v) for i in range(3)) for k, v in sorted(hours.items())}
    for k, (ws, pb, h) in med.items():
        print(f"hour {k:2}: working_set={ws / 2**20:.1f} MB private={pb / 2**20:.1f} MB handles={h:.0f}")
    first, lastk = min(med), max(med)
    span = (s[-1][0] - s[0][0]) / 3_600_000
    print(f"span={span:.1f} h; last/first hour: private x{med[lastk][1] / med[first][1]:.2f}, handles x{med[lastk][2] / med[first][2]:.2f}")
    print("service PIDs:", len({p for _, _, p, *_ in s}))
