#!/usr/bin/env python3
"""SVC-01 run: did each burst lookup (Dnscache restart, service restart) get its own detection?
Usage: bursts.py <run dir>. A lookup counts as detected if a `Confirmed` line for its name
appears within 1 s after it started."""
import collections
import sys
from pathlib import Path

run = Path(sys.argv[1])
bursts = [l.split("\t") for l in (run / "bursts.tsv").read_text(encoding="utf-8-sig").splitlines() if l.strip()]
sink = []
for l in (run / "svc" / "sink-labelled.txt").read_text(encoding="utf-8-sig").splitlines():
    ms, name, rest = l.split(" ", 2)
    sink.append((int(ms), name, rest.split(" | ")[1]))
out = collections.defaultdict(lambda: [0, 0, 0])  # tag -> [lookups, ok, detected]
for ms, tag, name, rc in bursts:
    o = out[tag]
    o[0] += 1
    o[1] += rc == "0"
    o[2] += any(n == name and c.startswith("Confirmed") and 0 <= t - int(ms) < 1000 for t, n, c in sink)
for tag, (n, ok, det) in out.items():
    print(f"{tag:18} lookups={n} succeeded={ok} confirmed={det}")
