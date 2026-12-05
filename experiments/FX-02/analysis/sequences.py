"""Per-stimulus event sequences from a FX-02 run: raw/<run>/{events,stimuli}.jsonl -> stdout.

    python3 sequences.py <run-dir> [api-filter]
"""
import json
import sys


def load(path):
    return [json.loads(line) for line in open(path, encoding="utf-8-sig") if line.strip()]


def name_of(e):
    d = e["data"]
    return (d.get("QueryName") or d.get("Name") or "").lower()


def windows(run):
    ev, st = load(f"{run}/events.jsonl"), load(f"{run}/stimuli.jsonl")
    for i, s in enumerate(st):
        t1 = st[i + 1]["ts"][:23] if i + 1 < len(st) else "9"
        yield s, [e for e in ev if s["ts"][:23] <= e["ts"][:23] < t1 and name_of(e) == s["name"]]


def summary(w):
    out = []
    for e in w:
        d = e["data"]
        if e["id"] in (3016, 3018, 3006, 3008):
            opt = hex(int(d.get("QueryOptions") or 0))
            st = d.get("Status") or d.get("QueryStatus") or ""
            res = d.get("QueryResults") or ""
            out.append(f"{e['id']}/t{d.get('QueryType')}/{opt}/{st}/{res}".rstrip("/"))
        else:
            out.append(str(e["id"]))
    return " ".join(out)


if __name__ == "__main__":
    flt = sys.argv[2] if len(sys.argv) > 2 else ""
    for s, w in windows(sys.argv[1]):
        if flt in s["api"]:
            print(f"{s['expected']:15}{s['name'][:5]:6}{s['type']:5}{s['api']:18}{s['phase'][:6]:7}{s['result'][:22]:23}| {summary(w)}")
