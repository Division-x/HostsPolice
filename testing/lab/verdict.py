#!/usr/bin/env python3
"""LAB-004: score one SVC-01 run (experiments/SVC-01/procedure/run.ps1 output) against OD-08.

Usage: verdict.py <run-dir> <budget.py>   prints one line per check and RESULT: PASS|FAIL
       verdict.py --self-test              scores SVC-01 run 1 (PASS) and broken copies (FAIL)

The FX-11 part is scored by FX-11's budget.py, unchanged; its output is kept as fx11-budget.txt.
Exit 0 only on PASS. A missing or unreadable file fails its check, never passes it."""
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ISOLATION_IDENTITIES = 5  # run.ps1 phase 2: owner elevated/limited, test user, SYSTEM, SSH account


def text(p):
    b = Path(p).read_bytes()
    return b.decode("utf-16") if b[:2] in (b"\xff\xfe", b"\xfe\xff") else b.decode("utf-8-sig")


def num(pattern, s):
    m = re.search(pattern, s)
    if not m:
        raise ValueError(f"no match for {pattern!r}")
    return [float(g) for g in m.groups()]


def checks(run, budget):
    out = subprocess.run([sys.executable, "-I", str(budget), str(run / "fx11")], capture_output=True, text=True, check=True).stdout
    (run / "fx11-budget.txt").write_text(out)
    neg, col, false_c = num(r"negatives=(\d+) \(collisions=(\d+)\) false_Confirmed=(\d+)", out)
    pos, pos_c, recall = num(r"positives=(\d+) Confirmed=(\d+) recall=([\d.]+)", out)
    (p95,) = num(r"p95=(\d+)", out)
    yield ("false Confirmed", false_c == 0 and neg >= 2000 and col >= 500,
           f"{false_c:.0f} in {neg:.0f} negatives, {col:.0f} collisions (0 in >= 2000, >= 500 collisions)")
    yield ("recall of Confirmed", recall >= 0.95, f"{pos_c:.0f}/{pos:.0f} = {recall:.2%} (>= 95 %)")
    yield ("detection-to-report P95", p95 <= 500, f"{p95:.0f} ms (<= 500 ms)")

    idle = json.loads(text(run / "fx11" / "idle.json"))
    cpu = idle["cpu_ms"] / (idle["idle_s"] * 1000)
    yield ("working set", idle["ws_mb"] <= 15, f"{idle['ws_mb']} MB (<= 15 MB)")
    yield ("CPU while idle", 0 < idle["idle_s"] and cpu < 0.01, f"{idle['cpu_ms']} ms in {idle['idle_s']} s = {cpu:.2%} (< 1 %)")

    iso = [l for l in text(run / "svc" / "isolation.txt").splitlines() if l.strip()]
    rows = [tuple(map(int, num(r"detections=(\d+) matching=(\d+) leaks=(-?\d+)", l))) for l in iso]
    other = text(run / "svc" / "sink-labelled.txt").count(" sid SID-OTHER")
    leaks = sum(r[2] for r in rows)
    ok = len(rows) == ISOLATION_IDENTITIES and all(d > 0 and d == m and lk == 0 for d, m, lk in rows) and other == 0
    yield ("isolation (FX-06 identities)", ok,
           f"{len(rows)}/{ISOLATION_IDENTITIES} identities detected, {leaks} leaks, {other} unknown SIDs (0 leaks)")

    stop = text(run / "svc" / "stop.txt")
    stopped = re.search(r"stopped exit=0 ", text(run / "marks.tsv"))
    ok = bool(stopped) and "after_stop=0" in stop and "etw_sessions_after_stop=0" in stop
    yield ("service stop (SCM)", ok, "exit 0, no 7031/7034 after stop, no ETW session left" if ok else stop.replace("\n", "; "))

    restore = text(run / "restore.txt").strip()
    yield ("restore (state after == state before)", restore.endswith("ok=True"), restore)


NOT_MEASURED = [
    ("resolutions failed because of the monitor", "FX-08 harness, not this protocol"),
    ("added latency per cached resolution", "FX-08 harness, not this protocol"),
    ("soak", "FX-11 24 h soak stands (owner 2026-12-07); SVC-01 load soak"),
]


def score(run, budget):
    lines, fail = [], 0
    try:
        for name, ok, detail in checks(Path(run), Path(budget)):
            lines.append(f"{'passed' if ok else 'failed':13}{name} -- {detail}")
            fail += not ok
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as e:
        lines.append(f"{'failed':13}run output incomplete -- {type(e).__name__}: {e}")
        fail += 1
    lines += [f"{'not measured':13}{n} -- {why}" for n, why in NOT_MEASURED]
    lines += ["", f"RESULT: {'FAIL' if fail else 'PASS'} against OD-08 ({fail} failed)"]
    return fail == 0, lines


def self_test():
    repo = Path(__file__).resolve().parents[2]
    ref, budget = repo / "experiments/SVC-01/raw/run1", repo / "experiments/FX-11/analysis/budget.py"
    with tempfile.TemporaryDirectory() as t:
        def copy(name):
            d = Path(t) / name
            shutil.copytree(ref, d)
            return d
        assert score(copy("ok"), budget)[0], "SVC-01 run 1 must pass"
        d = copy("false-confirmed")  # a Confirmed line on a collision negative
        neg = next(json.loads(l) for l in text(d / "fx11/stimuli.jsonl").splitlines() if '"neg-collision' in l)
        with open(d / "fx11/monitor.out", "a") as f:
            f.write(f"{neg['ms'] + 5} {neg['name']} -> 192.0.2.30 | Confirmed (S1 hosts-only companion) | session 0 pid 1 sid SID-SSH\n")
        assert not score(d, budget)[0], "a false Confirmed must fail"
        d = copy("leak")
        (d / "svc/isolation.txt").write_text(text(d / "svc/isolation.txt").replace("matching=5 leaks=0", "matching=4 leaks=1", 1))
        assert not score(d, budget)[0], "a leak must fail"
        d = copy("missing-identity")
        (d / "svc/isolation.txt").write_text("\n".join(text(d / "svc/isolation.txt").splitlines()[1:]))
        assert not score(d, budget)[0], "an identity with no line must fail"
        d = copy("restore")
        (d / "restore.txt").write_text("restore: changed=[hosts] ok=False")
        assert not score(d, budget)[0], "a failed restore must fail"
        d = copy("missing")
        (d / "fx11/idle.json").unlink()
        assert not score(d, budget)[0], "a missing file must fail"
    print("verdict.py self-test: ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        self_test()
        sys.exit(0)
    ok, lines = score(sys.argv[1], sys.argv[2])
    print("\n".join(lines))
    sys.exit(0 if ok else 1)
