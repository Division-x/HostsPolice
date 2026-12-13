#!/usr/bin/env python3
"""FX-15: replay the ADR-0016 provenance rule over a `--dump` capture.

Rule: a 3016/3018-3020 is accepted only if its header PID is the Dnscache service process.
Ground truth, independent of the PID: the forger writes QueryBlob = 0x0F15_0000_0000 + i, a value
no real resolver pointer takes; every other event must come from the Dnscache process.
Prints one JSON object. Usage: provenance.py <run dir>
"""
import collections
import csv
import gzip
import json
import re
import sys


def main(d):
    ident = open(f"{d}/identity.txt").read()
    dnscache = re.search(r"dnscache_pid=(\d+)", ident).group(1)
    rows = list(csv.DictReader(gzip.open(f"{d}/dump-fx15.tsv.gz", "rt", encoding="utf-8"), delimiter="\t"))
    out = collections.Counter()
    sids = collections.defaultdict(set)
    for r in rows:
        if r["id"] not in ("3016", "3018", "3019", "3020"):
            continue
        forged = int(r["blob"], 16) >> 32 == 0x0F15
        accepted = r["hdr_pid"] == dnscache
        out[("forged" if forged else "genuine") + ("_accepted" if accepted else "_rejected")] += 1
        sids["forged" if forged else "genuine"].add(r["sid"])
        assert forged or r["hdr_pid"] == dnscache, r  # every non-forged event came from Dnscache
    res = dict(out)
    res["forger_pids"] = len({r["hdr_pid"] for r in rows if r["blob"] != "-" and int(r["blob"], 16) >> 32 == 0x0F15})
    res["extended_sid"] = {k: sorted(v) for k, v in sids.items()}
    print(json.dumps(res, indent=1, sort_keys=True))


if __name__ == "__main__":
    main(sys.argv[1])
