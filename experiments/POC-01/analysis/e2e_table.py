"""Match PoC monitor output lines to stimuli: raw/<run>/{monitor.out,stimuli.jsonl} -> table.

    python3 e2e_table.py <run-dir>
"""
import collections
import json
import sys

run = sys.argv[1]
stim = [json.loads(x) for x in open(f"{run}/stimuli.jsonl", encoding="utf-8-sig") if x.strip()]
lines = []
for x in open(f"{run}/monitor.out", encoding="utf-8", errors="replace"):
    ms, _, rest = x.strip().partition(" ")
    if ms.isdigit():
        lines.append((int(ms), rest))
# ETW real-time delivery is batched (about 1-2 s here), so a line is attributed to the latest
# earlier stimulus with the same name (same-name stimuli are >= 2.8 s apart in e2e.ps1).
owner = {}
for ms, r in lines:
    name = r.split(" ", 1)[0]
    cands = [i for i, s in enumerate(stim) if s["name"] == name and s["ms"] <= ms]
    if cands:
        owner.setdefault(cands[-1], []).append(r)
table = collections.Counter()
for i, s in enumerate(stim):
    hits = owner.get(i, [])
    cls = "|".join(sorted({h.split(" | ")[1].split(" (")[0] for h in hits})) or "no report"
    table[(s["expected"], s["api"], cls)] += 1
print(f"{'stimulus (ground truth)':40}{'api':19}{'monitor reported':20}n")
for k in sorted(table):
    print(f"{k[0]:40}{k[1]:19}{k[2]:20}{table[k]}")
