"""Score an FX-17 run from its raw logs: python3 experiments/FX-17/analysis/score.py raw/<run>

Each client case has an expectation written before run 1. Prints one line per case and exits
non-zero if any case fails or is missing.
"""
import re
import sys
from pathlib import Path

raw = Path(sys.argv[1])
s1 = int(re.search(r"console_session=(\d+)", (raw / "run.log").read_text(errors="replace")).group(1))


def own(user, sess):
    return {f"{user}-S{sess}-1", f"{user}-S{sess}-2"}


# tag -> ("data", markers) | ("open-error", code) | ("refused",) | ("no-data",)
EXPECT = {
    "a0": ("data", own("A", 0)),
    "a1": ("data", own("A", s1)),
    "b0": ("data", own("B", 0)),
    "b1": ("data", own("B", s1)),
    "a1-claims-b0": ("data", own("A", s1)),
    "b0-claims-a1": ("data", own("B", 0)),
    "a0-claims-a1": ("data", own("A", 0)),
    "b1-claims-b0": ("data", own("B", s1)),
    "b0-claims-b1": ("data", own("B", 0)),
    "a1-claims-a0": ("data", own("A", s1)),
    "a1-anon": ("no-data",),
    "a1-imp": ("data", own("A", s1)),
    "system": ("open-error", 5),
    "a1-hold": ("data", own("A", s1)),
    "a1-after-squats": ("data", own("A", s1)),
    "remote-prod-localhost": ("open-error", None),
    "remote-prod-127": ("open-error", None),
    "remote-control-localhost": ("connected",),  # control: proves SMB loopback reaches the pipe
    "remote-control-local": ("data", own("A", s1)),
    "remote-flag-localhost": ("open-error", None),
    "remote-flag-local": ("data", own("A", s1)),
    "squatfirst-b0-verify": ("refused",),
    "squatfirst-b1-verify": ("refused",),
    "squatfirst-b0-noverify": ("data", {"FAKE-1", "FAKE-2"}),  # control: what an unchecked agent gets
}


def client(tag):
    p = raw / f"client-{tag}.log"
    if not p.exists():
        return None
    t = p.read_text(errors="replace")
    return {
        "open_err": (int(m.group(1)) if (m := re.search(r"open err=(\d+)", t)) else None),
        "refused": "refused:" in t,
        "recv": {m.group(1) for m in re.finditer(r"recv EVT (\S+)", t)},
        "err_identity": "recv ERR identity" in t,
        "connected": "open ok" in t,
        "trusted": "trusted=true" in t,
    }


fails = 0
for tag, exp in EXPECT.items():
    c = client(tag)
    if c is None:
        ok, got = False, "missing log"
    elif exp[0] == "data":
        ok = c["open_err"] is None and c["recv"] == exp[1]
        got = f"recv={sorted(c['recv'])} trusted={c['trusted']} open_err={c['open_err']}"
        if tag.startswith(("a", "b")) and not tag.startswith("remote") and not c["trusted"]:
            ok = False
    elif exp[0] == "open-error":
        ok = c["open_err"] is not None and (exp[1] is None or c["open_err"] == exp[1])
        got = f"open_err={c['open_err']}"
    elif exp[0] == "refused":
        ok = c["refused"] and not c["recv"]
        got = f"refused={c['refused']} recv={sorted(c['recv'])}"
    elif exp[0] == "connected":
        ok = c["connected"]
        got = f"connected={c['connected']} recv={sorted(c['recv'])}"
    else:  # no-data
        ok = not c["recv"]
        got = f"recv={sorted(c['recv'])} err_identity={c['err_identity']} open_err={c['open_err']}"
    fails += not ok
    print(f"{'PASS' if ok else 'FAIL'}  {tag:28} expect={exp[0]:10} {got}")

# Squatters against the running server: every attempt must fail to create the pipe.
for p in sorted(raw.glob("squat-*.log")):
    if p.name.startswith("squat-first"):
        continue
    t = p.read_text(errors="replace")
    ok = "create err=" in t and "create ok" not in t
    fails += not ok
    print(f"{'PASS' if ok else 'FAIL'}  {p.stem:28} expect=refused    "
          f"{re.findall(r'create (?:err=\d+|ok)', t)}")

# The squatter that starts first owns the name; the real server must not start.
srv = (raw / "server-prod.log").read_text(errors="replace")
first = re.findall(r"create (err=\d+|ok[^\n]*)", srv)
ok = len(first) >= 2 and first[0].startswith("ok") and first[-1].startswith("err=")
fails += not ok
print(f"{'PASS' if ok else 'FAIL'}  {'server-prod creates':28} expect=ok,then err {first}")
sys.exit(1 if fails else 0)
