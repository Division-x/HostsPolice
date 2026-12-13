#!/usr/bin/env python3
"""FX-13: compare 3006 -> 3018 binding strategies on a `--dump` capture.

Input: a TSV from `poc-hostspd-monitor --dump` (raw or sanitized). Ground truth: the first
letter of a `*.fx13.hostspd.test` name says which identity resolved it (a = SSH user,
s = SYSTEM). Prints one JSON object with the counts.

Usage: binding.py dump.tsv
"""
import collections
import csv
import json
import sys

TICK_MS = 1e-4  # FILETIME units (100 ns) to ms


def main(path):
    rows = [r for r in csv.DictReader(open(path, encoding="utf-8"), delimiter="\t")
            if r["name"].endswith(".fx13.hostspd.test")]
    e3006 = [r for r in rows if r["id"] == "3006"]
    e3018 = [r for r in rows if r["id"] == "3018"]

    # Identity seen on each 3006, per identity letter (sanity: one SID per letter).
    sids = collections.defaultdict(set)
    for r in e3006:
        sids[r["name"][0]].add(r["sid"])

    # PID reuse: the same PID used by processes of both identities.
    letters = collections.defaultdict(set)
    keys = collections.defaultdict(set)
    for r in e3006:
        letters[r["hdr_pid"]].add(r["name"][0])
        keys[r["hdr_pid"]].add(r["start_key"])
    reused_cross = sum(len(v) > 1 for v in letters.values())
    reused_key = sum(len(v - {"-"}) > 1 for v in keys.values())

    # Strategies, replayed in delivery order.
    last_pid, last_pid_name = {}, {}
    wrong = collections.Counter()
    unbound = collections.Counter()
    lat = []
    for r in rows:
        if r["id"] == "3006":
            last_pid[r["hdr_pid"]] = r
            last_pid_name[(r["hdr_pid"], r["name"], r["qtype"])] = r
        elif r["id"] == "3018":
            truth = r["name"][0]
            for strat, b in (("pid", last_pid.get(r["client_pid"])),
                             ("pid_name_type", last_pid_name.get((r["client_pid"], r["name"], r["qtype"])))):
                if b is None:
                    unbound[strat] += 1
                elif b["name"][0] != truth:
                    wrong[strat] += 1
            b = last_pid_name.get((r["client_pid"], r["name"], r["qtype"]))
            if b is not None:
                lat.append((int(r["ts"]) - int(b["ts"])) * TICK_MS)

    # Out-of-order delivery: a 3018 delivered before any 3006 of the same pid/name/type.
    seen = set()
    early = 0
    for r in rows:
        k = (r["hdr_pid"] if r["id"] == "3006" else r["client_pid"], r["name"], r["qtype"])
        if r["id"] == "3006":
            seen.add(k)
        elif r["id"] == "3018" and k not in seen:
            early += 1

    # Shortest gap between the last 3018 of one process and the first 3006 of the next
    # process with the same PID (different identity), versus the 3006 -> 3018 latency.
    gaps = []
    prev = {}
    for r in rows:
        pid = r["hdr_pid"] if r["id"] == "3006" else r["client_pid"]
        if r["id"] not in ("3006", "3018"):
            continue
        p = prev.get(pid)
        if r["id"] == "3006" and p is not None and p["name"][0] != r["name"][0]:
            gaps.append((int(r["ts"]) - int(p["ts"])) * TICK_MS)
        prev[pid] = r

    lat.sort()
    gaps.sort()
    q = lambda a, f: round(a[min(len(a) - 1, int(f * len(a)))], 3) if a else None
    print(json.dumps({
        "events_3006": len(e3006), "events_3018": len(e3018),
        "sids_per_identity": {k: len(v) for k, v in sids.items()},
        "start_key_on_3006": sum(r["start_key"] != "-" for r in e3006),
        "start_key_on_3018": sum(r["start_key"] != "-" for r in e3018),
        "pids_used_by_both_identities": reused_cross,
        "pids_with_two_start_keys": reused_key,
        "wrong_identity": dict(wrong), "unbound": dict(unbound),
        "delivered_before_its_3006": early,
        "latency_3006_to_3018_ms": {"p50": q(lat, .5), "p99": q(lat, .99), "max": q(lat, 1)},
        "pid_reuse_gap_ms": {"min": q(gaps, 0), "p01": q(gaps, .01), "n": len(gaps)},
    }, indent=1))


if __name__ == "__main__":
    main(sys.argv[1])
