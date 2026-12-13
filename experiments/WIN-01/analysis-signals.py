#!/usr/bin/env python3
"""WIN-01: per-signal check of FX-11 positives. Usage: analysis-signals.py <run dir>.

FX-11's budget.py credits each monitor line to the latest stimulus of the same name. When the
detection latency reaches the gap between stimuli (about 128 ms), an S1 detection of a
`gai-unspec` stimulus lands after the next same-name `dq-bypass` stimulus started and is credited
to it. This script matches by signal instead: S1 lines to `gai-unspec` stimuli, S2 lines to
`dq-bypass` ones, each within 1 s, and reports how many positives got their own detection."""
import json
import sys
from pathlib import Path

run = Path(sys.argv[1])
stim = [json.loads(l) for l in (run / "stimuli.jsonl").read_text(encoding="utf-8-sig").splitlines() if l.strip()]
lines = []
for l in (run / "monitor.out").read_text(encoding="utf-8", errors="replace").splitlines():
    ms, name, rest = l.split(" ", 2)
    lines.append((int(ms), name, "S1" if "S1 " in rest else "S2" if "S2 " in rest else "other"))
for api, sig in (("gai-unspec", "S1"), ("dq-bypass", "S2")):
    pos = [s for s in stim if s["kind"] == "pos" and s["api"] == api]
    lat = []
    for s in pos:
        hits = [ms - s["ms"] for ms, n, g in lines if n == s["name"] and g == sig and 0 <= ms - s["ms"] < 1000]
        if hits:
            lat.append(min(hits))
    lat.sort()
    p = lambda q: lat[min(len(lat) - 1, int(len(lat) * q))] if lat else None
    print(f"{api:11} {sig}: {len(lat)}/{len(pos)} detected, latency p50={p(0.5)} p95={p(0.95)} max={lat[-1] if lat else None} ms")
