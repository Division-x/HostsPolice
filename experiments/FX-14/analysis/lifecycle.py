#!/usr/bin/env python3
"""FX-14: does the DNS-Client capture survive lifecycle transitions?

Input: a run directory as in `raw/run1/` (sanitized or not): `dump.tsv[.gz]` from the service
(`--service --dump`), the driver logs `sys.log`, `u1.log`, `u2.log` (one resolution per line:
FILETIME, seq, ok, pid, session), `transitions.log`, `events.tsv` and `sampler.log`.

Event timestamps (ETW) and driver timestamps (wall clock) are different clocks, so events are
not matched to driver lines by time but by order: the driver started before the capture, so its
first lines have no events; after those, the k-th 3006/3018 of its pid and name is its k-th
line. Per segment of the driver log (cut at pauses over 3 s) it reports the ETW-minus-wall-clock
offset, which must stay tight if the alignment is right, the identity on 3006 against the
driver's session, and the header PID on 3018 against the live Dnscache PID. Prints one JSON
object.

Usage: lifecycle.py RUN_DIR
"""
import collections
import csv
import gzip
import json
import os
import sys

S = 1e7  # FILETIME units per second
GAP = 3 * S
DRIVERS = ("sys", "u1", "u2")


def lines(path):
    return [l.rstrip("\r\n").split("\t") for l in open(path, encoding="utf-8", errors="replace") if l.strip()]


def segments(items):
    out = []
    for it in items:
        if out and it[0] - out[-1][-1][0] <= GAP:
            out[-1].append(it)
        else:
            out.append([it])
    return out


def main(run):
    p = lambda f: os.path.join(run, f)
    dump = p("dump.tsv.gz") if os.path.exists(p("dump.tsv.gz")) else p("dump.tsv")
    fh = gzip.open(dump, "rt", encoding="utf-8") if dump.endswith(".gz") else open(dump, encoding="utf-8")
    rows = [r for r in csv.DictReader(fh, delimiter="\t") if r["name"].endswith(".fx14.hostspd.test") and r["qtype"] == "1"]
    marks = {l[1].split()[0]: (int(l[0]), l[1]) for l in lines(p("transitions.log"))}
    t0 = marks["start"][0]
    rel = lambda t: round((t - t0) / S, 1)
    kill, new_pid = marks["dnscache-kill"][0], marks["dnscache-running"][1].split("new_pid=")[1].split()[0]
    old_pid = marks["dnscache-kill"][1].split("old_pid=")[1].split()[0]

    out = {"marks_s": {k: rel(v[0]) for k, v in marks.items()},
           "windows_events_s": [(rel(int(l[0])), l[1].split("-")[-1] + " " + l[2], l[3] if len(l) > 3 else "")
                                for l in lines(p("events.tsv"))],
           "drivers": {}}
    for d in DRIVERS:
        if not os.path.exists(p(d + ".log")):
            continue
        dl = [(int(l[0]), l[2], l[3], l[4]) for l in lines(p(d + ".log"))]
        name = f"{d}.fx14.hostspd.test"
        pids = {pid for _, _, pid, _ in dl}
        ev = {eid: sorted(((int(r["ts"]), r) for r in rows if r["name"] == name and r["id"] == eid
                           and (r["hdr_pid"] if eid == "3006" else r["client_pid"]) in pids), key=lambda x: x[0])
              for eid in ("3006", "3018")}
        # Each resolution yields exactly one A-record 3006 and 3018 for this pid and name, in order
        # (FX-13: no reordering), so the k-th event of the capture is the k-th captured line.
        skip = len(dl) - len(ev["3006"])
        res = {"lines": len(dl), "failed": sum(ok != "1" for _, ok, _, _ in dl), "3006": len(ev["3006"]),
               "3018": len(ev["3018"]), "lines_before_capture": skip, "segments": []}
        if skip < 0 or len(ev["3018"]) != len(ev["3006"]):
            res["COUNT_MISMATCH"] = True
            out["drivers"][d] = res
            continue
        ident, hdr = collections.Counter(), collections.Counter()
        pos = 0
        for k, seg in enumerate(segments(dl[skip:])):
            pairs = list(zip(seg, ev["3006"][pos:pos + len(seg)], ev["3018"][pos:pos + len(seg)]))
            pos += len(seg)
            offs = [(e6[0] - line[0]) / 1e4 for line, e6, _ in pairs]
            med = sorted(offs)[len(offs) // 2]
            res["segments"].append({
                "wall_start_s": rel(seg[0][0]), "wall_end_s": rel(seg[-1][0]), "lines": len(seg),
                "pause_before_s": round((seg[0][0] - prev_end) / S, 1) if k else None,
                "etw_minus_wall_ms": [round(min(offs)), round(med), round(max(offs))],
                # A pair far from its segment's offset: the clock moved there, or the alignment is off.
                "offset_outliers": [(rel(line[0]), round(o)) for (line, _, _), o in zip(pairs, offs) if abs(o - med) > 100],
                # The 3018 must follow its 3006 by milliseconds (FX-13: max 5.4 ms).
                "max_3006_to_3018_ms": round(max((e8[0] - e6[0]) / 1e4 for _, e6, e8 in pairs), 1)})
            prev_end = seg[-1][0]
            for line, (_, r6), (ts8, r8) in pairs:
                ident[(r6["sid"], r6["session"], "driver_session=" + line[3])] += 1
                want = old_pid if ts8 < kill else new_pid
                hdr["dnscache" if r8["hdr_pid"] == want else "OTHER_PID"] += 1
        res["identity_3006"] = {",".join(k): v for k, v in ident.items()}
        res["header_pid_3018"] = dict(hdr)
        out["drivers"][d] = res
    out["sampler_loss_lines"] = dict(collections.Counter(l[6] if len(l) > 6 else "" for l in lines(p("sampler.log"))))
    out["sampler_service_pids"] = sorted({l[2] for l in lines(p("sampler.log")) if l[1] == "Running"})
    print(json.dumps(out, indent=1, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1])
