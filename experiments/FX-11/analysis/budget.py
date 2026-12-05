#!/usr/bin/env python3
"""FX-11: score a run against the OD-08 budget. Usage: budget.py <run-dir>.

Each monitor line is attributed to the latest stimulus with the same name that started at or
before it. Ground truth for negatives: the LAB-003 server log (dns-log.jsonl)."""
import collections
import datetime
import json
import sys
from pathlib import Path


def jl(p):
    return [json.loads(l) for l in Path(p).read_text(encoding="utf-8-sig").splitlines() if l.strip()]


run = Path(sys.argv[1])
stim = sorted(jl(run / "stimuli.jsonl"), key=lambda s: s["ms"])
dns = [(int(datetime.datetime.fromisoformat(d["ts"]).timestamp() * 1000), d["qname"]) for d in jl(run / "dns-log.jsonl")]
lines = []
for l in (run / "monitor.out").read_text(encoding="utf-8", errors="replace").splitlines():
    parts = l.split(" ", 2)
    if len(parts) == 3 and " | " in parts[2]:
        ms, name = int(parts[0]), parts[1]
        label = parts[2].split(" | ")[1].split(" ")[0]
        lines.append((ms, name, label))

by_name = collections.defaultdict(list)
for i, s in enumerate(stim):
    by_name[s["name"]].append(i)
hits = collections.defaultdict(list)  # stimulus index -> [(ms, label)]
for ms, name, label in lines:
    cand = [i for i in by_name.get(name, []) if stim[i]["ms"] <= ms]
    if cand:
        hits[cand[-1]].append((ms, label))


nxt = {i: (stim[i + 1]["ms"] if i + 1 < len(stim) else stim[i]["ms"] + 1500) for i in range(len(stim))}


def server_saw(i):
    """Did the server get a query for this stimulus's name before the next stimulus started?"""
    s = stim[i]
    return any(s["ms"] - 20 <= t < nxt[i] and q == s["name"] for t, q in dns)


table = collections.defaultdict(collections.Counter)
lat = []
missed = collections.Counter()
for i, s in enumerate(stim):
    labels = {lab for _, lab in hits.get(i, [])}
    cls = "Confirmed" if "Confirmed" in labels else ("Inferred" if "Inferred" in labels else "none")
    key = (s["kind"], s["api"])
    table[key][cls] += 1
    table[key]["n"] += 1
    if s["kind"].startswith("neg") and server_saw(i):
        table[key]["server_saw"] += 1
    if s["kind"].startswith("pos") and not server_saw(i):
        table[key]["server_silent"] += 1
    if s["kind"].startswith("pos") and cls == "Confirmed":
        lat.append(min(ms for ms, lab in hits[i] if lab == "Confirmed") - s["ms"])
    if s["kind"].startswith("pos") and cls != "Confirmed":
        missed[s["name"]] += 1

print(f"{'kind':24} {'api':12} {'n':>5} {'Confirmed':>9} {'Inferred':>8} {'none':>5} {'srv_saw':>7} {'srv_silent':>10}")
neg = negcol = falsec = pos = posc = 0
for (k, a), c in sorted(table.items()):
    print(f"{k:24} {a:12} {c['n']:5} {c['Confirmed']:9} {c['Inferred']:8} {c['none']:5} {c['server_saw']:7} {c['server_silent']:10}")
    if k.startswith("neg"):
        neg += c["n"]; falsec += c["Confirmed"]
        negcol += c["n"] if "collision" in k else 0
    else:
        pos += c["n"]; posc += c["Confirmed"]
lat.sort()
p = lambda q: lat[min(len(lat) - 1, int(q * (len(lat) - 1)))] if lat else None
print(f"\nnegatives={neg} (collisions={negcol}) false_Confirmed={falsec}")
print(f"positives={pos} Confirmed={posc} recall={posc / pos:.4f}" if pos else "no positives")
print(f"positives not Confirmed by name: {dict(missed)}")
print(f"detection_to_report_ms p50={p(0.5)} p95={p(0.95)} max={lat[-1] if lat else None} (n={len(lat)})")
