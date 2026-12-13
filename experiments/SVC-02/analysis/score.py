#!/usr/bin/env python3
"""SVC-02 lab run scorer. Expectations written before the first run.

Usage: score.py <raw run dir>

Inputs (all with SIDs already replaced by labels on the lab):
  <LABEL>.txt               pipe_client output of each identity
  <LABEL>.who.labelled      account label and session the client actually ran as
  SYS.txt                   pipe_client run as SYSTEM
  sink.txt.labelled         every detection the service made (lab-sink), with its identity
  sink.txt.notes.labelled   service notes (counters)

Cases:
  identity   each client ran as the account and session its label says
  owner      first line: the pipe owner is the service SID
  hello      second line: Hello, same instance for every client
  own        each client received at least one resolution of its own fixture name
  leaks      no client received a resolution of another identity's name (must be 0)
  complete   each client received exactly the sink's detections for its (SID, session)
  clean      each client ended by timeout, without a protocol error or a closed pipe
  system     SYSTEM (not an interactive user) is refused at CreateFile with error 5
  queues     the service's last counters show queue_full 0 and unsendable 0
"""
import re
import sys
from pathlib import Path

IDS = {  # label -> (account label, session ("S1" = console session), fixture name)
    "A-S0": ("USER-A", "0", "a0.svc02.hostspd.test"),
    "A-S1": ("USER-A", "S1", "a1.svc02.hostspd.test"),
    "B-S0": ("USER-B", "0", "b0.svc02.hostspd.test"),
    "B-S1": ("USER-B", "S1", "b1.svc02.hostspd.test"),
    "OWNER-S1": ("OWNER", "S1", "own.svc02.hostspd.test"),
}
SINK = re.compile(r"^\d+ (\S+) -> .* \| session (\d+) pid \d+ sid (\S+)$")


def lines(p: Path) -> list[str]:
    return p.read_text(encoding="utf-8-sig", errors="replace").splitlines() if p.exists() else []


def main(d: Path) -> int:
    results: list[tuple[str, bool, str]] = []
    s1 = next((l.split("=", 1)[1] for l in lines(d / "run.log") if l.startswith("S1=")), "?")
    sink = [m.groups() for m in map(SINK.match, lines(d / "sink.txt.labelled")) if m]
    outs = {k: lines(d / f"{k}.txt") for k in IDS}
    names = {v[2]: k for k, v in IDS.items()}

    for label, (acct, sess, name) in IDS.items():
        want_sess = s1 if sess == "S1" else sess
        who = lines(d / f"{label}.who.labelled")
        got = who[0].split("|") if who else []
        results.append(("identity " + label, got[1:] == [acct, want_sess], "|".join(got[1:]) or "missing"))
        out = outs[label]
        results.append(("owner " + label, bool(out) and out[0] == "owner SID-SERVICE", out[0] if out else "no output"))
        results.append(("hello " + label, len(out) > 1 and re.fullmatch(r"hello \d+", out[1]) is not None, out[1] if len(out) > 1 else "-"))
        res = [l.split()[1] for l in out if l.startswith("resolution ")]
        own = res.count(name)
        foreign = [n for n in res if n != name]
        results.append(("own " + label, own > 0, f"{own} of its own"))
        results.append(("leaks " + label, not foreign, f"{len(foreign)} foreign: {sorted(set(names.get(n, n) for n in foreign))}" if foreign else "0"))
        expected = sum(1 for n, s, sid in sink if sid == acct and s == want_sess)
        results.append(("complete " + label, len(res) == expected, f"received {len(res)}, sink {expected} for {acct}/{want_sess}"))
        end = [l for l in out if l.startswith("end ")]
        results.append(("clean " + label, end == ["end timeout"], ";".join(end) or "no end line"))

    hellos = {o[1] for o in outs.values() if len(o) > 1}
    results.append(("hello same instance", len(hellos) == 1, f"{len(hellos)} distinct"))
    sys_out = lines(d / "SYS.txt")
    results.append(("system refused", any(re.match(r"end error connect CreateFileW failed: Win32 error 5$", l) for l in sys_out), ";".join(sys_out) or "no output"))
    router = [m.group(0) for l in lines(d / "sink.txt.notes.labelled") if (m := re.search(r"Counters \{ delivered.*?\}", l))]
    last = router[-1] if router else ""
    ok = bool(re.search(r"queue_full: 0\b", last)) and bool(re.search(r"unsendable: 0\b", last))
    results.append(("queues", ok, last or "no router counters"))

    for case, ok, detail in results:
        print(f"{'PASS' if ok else 'FAIL'}  {case}: {detail}")
    passed = sum(ok for _, ok, _ in results)
    leaks = sum(1 for c, ok, _ in results if c.startswith("leaks ") and not ok)
    print(f"\n{passed}/{len(results)} passed; identities leaking: {leaks}")
    return 0 if passed == len(results) else 1


if __name__ == "__main__":
    sys.exit(main(Path(sys.argv[1])))
