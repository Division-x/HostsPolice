"""Confusion table: designed source vs observed signal, checked against the DNS server log.

    python3 signals.py <run-dir>      # run-dir holds events.jsonl, stimuli.jsonl, dns-log.jsonl

Signals (per stimulus window, events whose QueryName equals the stimulus name):
  S2   a 3018 with QueryOptions & 0x8 (BYPASS_CACHE), Status 0 and a non-empty result
  S1   a 3018 with QueryOptions & 0x38 == 0x38 (resolver-issued hosts-only companion)
  WIRE any 3019/3020 (request sent to the network)
Observed class: CONFIRMED if S1 or S2; else WIRE; else CACHE-HIT if a 3018 returned Status 0;
else OTHER.
"""
import collections
import datetime
import sys

sys.path.insert(0, __file__.rsplit("/", 1)[0])
from sequences import load, windows  # noqa: E402

run = sys.argv[1]
def t(x):
    return datetime.datetime.fromisoformat(x[:23].replace("Z", "") + "+00:00")


dns = [(t(q["ts"]), q["qname"]) for q in load(f"{run}/dns-log.jsonl")]
SLACK = datetime.timedelta(milliseconds=50)
table = collections.Counter()
gt_mismatch = []
for s, w in windows(run):
    r18 = [e["data"] for e in w if e["id"] == 3018]
    opts = [int(d["QueryOptions"]) for d in r18]
    s2 = any(int(d["QueryOptions"]) & 0x8 and d["Status"] == "0" and d.get("QueryResults") for d in r18)
    s1 = any(o & 0x38 == 0x38 for o in opts)
    wire = any(e["id"] in (3019, 3020) for e in w)
    hit = any(d["Status"] == "0" for d in r18)
    cls = "CONFIRMED" if (s1 or s2) else "WIRE" if wire else "CACHE-HIT" if hit else "OTHER"
    sig = "+".join(x for x, on in (("S1", s1), ("S2", s2)) if on)
    # Ground truth: did our DNS server see this name during the stimulus?
    t0, t1 = t(s["ts"]), t(s["end"]) + SLACK
    seen = any(t0 <= ts <= t1 and name == s["name"] for ts, name in dns)
    if s["name"].endswith(".hostspd.test"):
        gt = "dns" if seen else "not-dns"
        if s["expected"] in ("hosts", "collision-same", "collision-diff") and seen:
            gt_mismatch.append(s)
    else:
        gt = "n/a"
    table[(s["expected"], s["api"], s["phase"], cls + (f"[{sig}]" if sig else ""), gt)] += 1

print(f"{'expected':18}{'api':19}{'phase':17}{'observed':22}{'server saw':11}n")
for k in sorted(table):
    print(f"{k[0]:18}{k[1]:19}{k[2]:17}{k[3]:22}{k[4]:11}{table[k]}")
fp = sum(n for k, n in table.items() if k[3].startswith("CONFIRMED") and k[0] not in ("hosts", "collision-same", "collision-diff"))
print(f"\nCONFIRMED on a non-hosts source (false positives): {fp}")
print(f"hosts/collision stimuli where the DNS server saw the name: {len(gt_mismatch)}")
