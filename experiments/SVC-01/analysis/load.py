#!/usr/bin/env python3
"""SVC-01 load soak: score a load run. Usage: load.py <run dir>.

- Every successful lookup must have its own `Confirmed` detection (per-name counts).
- Resources: medians of the first and the last 2 minutes of sampling, after a 1-minute warm-up;
  growth is the ratio last/first. One service PID for the whole run (no crash)."""
import statistics
import sys
from pathlib import Path

run = Path(sys.argv[1])
det = dict(l.split("\t") for l in (run / "svc" / "detections.tsv").read_text(encoding="utf-8-sig").splitlines() if l.strip())
tot_ok = tot_det = 0
span = []
for f in sorted(run.glob("worker-*.txt")):
    name, ok, fail, t0, t1 = f.read_text(encoding="utf-8-sig").strip().split("\t")
    tot_ok += int(ok)
    tot_det += int(det.get(name, 0))
    span += [int(t0), int(t1)]
    print(f"{name}: lookups ok={ok} failed={fail} confirmed={det.get(name)}")
secs = (max(span) - min(span)) / 1000
print(f"total: {tot_ok} lookups, {tot_det} confirmed, missed={tot_ok - tot_det}, {secs:.0f} s, {tot_ok / secs:.0f} lookups/s")
s = [l.split("\t") for l in (run / "sampler.tsv").read_text(encoding="utf-8-sig").splitlines() if l.strip()]
s = [(int(r[0]), r[2], int(r[3]), int(r[4]), int(r[5])) for r in s if r[3]]
t0 = s[0][0] + 60_000
w = [r for r in s if r[0] >= t0]
first = [r for r in w if r[0] < t0 + 120_000]
last = [r for r in w if r[0] >= w[-1][0] - 120_000]
m = lambda rows, i: statistics.median(r[i] for r in rows)
print(f"samples={len(s)} pids={len({r[1] for r in s})}")
for i, k in ((2, "working set"), (3, "private bytes"), (4, "handles")):
    a, b = m(first, i), m(last, i)
    unit = 2**20 if i < 4 else 1
    print(f"{k}: first {a / unit:.1f}, last {b / unit:.1f}, max {max(r[i] for r in s) / unit:.1f}, last/first x{b / a:.2f}")
