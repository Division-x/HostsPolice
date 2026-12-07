"""Build the replay corpus (CORE-02) from sanitized lab captures under experiments/.

    python3 testing/corpus/build.py          # rewrite the corpus and SHA256SUMS
    python3 testing/corpus/build.py --check  # fail if the committed corpus differs

Deterministic: same inputs, same bytes. Format and labels: testing/corpus/README.md.
"""
import collections
import hashlib
import json
import sys
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "testing" / "corpus"
BUILD = "26300.9974"
# APIs whose hosts answers carry S1 or S2 (FX-02); the others are single family, no bypass.
SIGNAL_APIS = {"Resolve-DnsName", "GetHostAddresses", "gai-unspec", "DnsQuery_W-bypass"}
POSITIVE = {"hosts", "collision-same", "collision-diff"}
# FX-09 run 5 per client: what ADR-0004 can reach for that request shape (README table).
FX09_EXPECT = {
    "ping": "confirmed", "pygai": "confirmed", "node": "confirmed", "edge": "confirmed",
    "chrome": "confirmed", "firefox": "confirmed", "ps5iwr": "confirmed",
    "curl": "inferred", "ping4": "inferred", "pyghbn": "inferred", "nslookup": "none",
}
FX02_HOSTS = [  # experiments/FX-02/procedure/capture.ps1, fixture block
    ("192.0.2.10", "h4.hostspd.test"), ("2001:db8::10", "h6.hostspd.test"),
    ("127.0.0.1", "lo.hostspd.test"), ("0.0.0.0", "null.hostspd.test"),
    ("::", "null6.hostspd.test"), ("192.0.2.30", "c1.hostspd.test"),
    ("2001:db8::30", "c1.hostspd.test"), ("192.0.2.40", "c2.hostspd.test"),
    ("2001:db8::40", "c2.hostspd.test"),
]
EVENT_COLS = "t_ms\tkind\tpid\tclient_pid\tblob\tname\tqtype\toptions\tstatus\tresults"
LABEL_COLS = "from_ms\tto_ms\tpid\tname\ttruth\tscenario\tapi\tphase\texpect"


def iso_ms(s):
    # 2026-12-05T08:33:27.9629183Z: keep microseconds, drop the 100 ns digit.
    head, frac = s.rstrip("Z").split(".")
    t = datetime.fromisoformat(f"{head}.{frac[:6].ljust(6, '0')}+00:00")
    return int(t.timestamp() * 1000)


def jsonl(path):
    with open(path, encoding="utf-8-sig") as f:
        return [json.loads(line) for line in f if line.strip()]


def sha256(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def event_rows(events, t_of):
    """3006 v0 → request, 3018 v2 → lookup. Everything else is not read by the core."""
    rows, resolver = [], set()
    for e in events:
        d, t = e["data"], t_of(e)
        if e["id"] == 3006:
            rows.append((t, "request", e["pid"], "-", "-", d["QueryName"], d["QueryType"],
                         d["QueryOptions"], "-", "-"))
        elif e["id"] == 3018 and e["v"] >= 2:
            resolver.add(e["pid"])
            rows.append((t, "lookup", e["pid"], d["ClientPID"], d["QueryBlob"], d["QueryName"],
                         d["QueryType"], d["QueryOptions"], d["Status"],
                         d.get("QueryResults") or "-"))
    if len(resolver) != 1:
        raise SystemExit(f"expected one resolver PID, got {resolver}")
    return rows, resolver.pop()


def write(name, header, cols, rows):
    for r in rows:
        if any("\t" in str(x) or "\n" in str(x) for x in r):
            raise SystemExit(f"{name}: tab or newline in {r}")
    text = "".join(f"# {k}: {v}\n" for k, v in header) + cols + "\n"
    text += "".join("\t".join(str(x) for x in r) + "\n" for r in rows)
    return name, text


def fx02():
    src = ROOT / "experiments/FX-02/raw/run2"
    events, stimuli = jsonl(src / "events.jsonl"), jsonl(src / "stimuli.jsonl")
    t0 = min(iso_ms(stimuli[0]["ts"]), iso_ms(events[0]["ts"]))
    rows, resolver = event_rows(events, lambda e: iso_ms(e["ts"]) - t0)
    labels, hosts = [], [(0, "hosts", "-", "-", "-", n, "-", "-", "-", a) for a, n in FX02_HOSTS]
    for s in stimuli:
        frm, to = iso_ms(s["ts"]) - t0, iso_ms(s["end"]) - t0
        truth = "positive" if s["expected"] in POSITIVE else "negative"
        expect = "none" if truth == "negative" else (
            "confirmed" if s["api"] in SIGNAL_APIS else "inferred")
        labels.append((frm, to, s["pid"], s["name"], truth, s["expected"], s["api"],
                       s["phase"], expect))
        if s["phase"] == "dns-before-hosts":  # FX-04 P09: c3 joins hosts after this stimulus
            hosts.append((to, "hosts", "-", "-", "-", "c3.hostspd.test", "-", "-", "-",
                          "192.0.2.50"))
    rows = sorted(hosts + rows, key=lambda r: r[0])  # stable: hosts rows first at equal times
    return src, resolver, rows, labels, "FX-02 run 2 (and FX-04 P09 inside it)"


def fx09():
    src = ROOT / "experiments/FX-09/raw/run5"
    events, stimuli = jsonl(src / "events.jsonl"), jsonl(src / "stimuli.jsonl")
    t0 = min(stimuli[0]["ms"], events[0]["ms"])
    rows, resolver = event_rows(events, lambda e: e["ms"] - t0)
    hosts = [(0, "hosts", "-", "-", "-", f"n-{c}.hostspd.test", "-", "-", "-", "127.0.0.1")
             for c in FX09_EXPECT]
    labels = []
    for s in stimuli:
        expect = FX09_EXPECT[s["client"]]
        if s["client"] == "ps5iwr" and s["rep"] > 1:
            expect = "none"  # .NET Framework cache: no resolver event at all (FX-09)
        labels.append((s["ms"] - t0, s["end"] - t0, "-", s["name"], "positive", "hosts",
                       s["client"], f"rep{s['rep']}", expect))
    return src, resolver, hosts + rows, labels, "FX-09 run 5"


FX16_HOSTS = [  # experiments/FX-11/procedure/fx11.ps1, $fixture (d4 is toggled per stimulus)
    ("192.0.2.10", "h4.hostspd.test"), ("192.0.2.30", "c1.hostspd.test"),
    ("2001:db8::30", "c1.hostspd.test"), ("192.0.2.50", "c3.hostspd.test"),
]
D4 = ("192.0.2.20", "d4.hostspd.test")
FX11_WRITE_MS = 300  # fx11.ps1 writes hosts, then waits 300 ms before the toggle stimulus


def fx16():
    """FX-11's stimuli under a file session. Ground truth: the LAB-003 server log, checked per
    stimulus here (the build fails on any mismatch)."""
    src = ROOT / "experiments/FX-16/raw/run1"
    events, stim = jsonl(src / "events.jsonl"), sorted(jsonl(src / "stimuli.jsonl"),
                                                        key=lambda s: s["ms"])
    if (src / "loss.txt").read_text(encoding="utf-8-sig").split()[0] != "buffers_lost=0":
        raise SystemExit("FX-16: the capture lost buffers")
    dns = [(int(datetime.fromisoformat(d["ts"]).timestamp() * 1000), d["qname"])
           for d in jsonl(src / "dns-log.jsonl")]
    t0 = min(stim[0]["ms"], events[0]["ms"])
    rows, resolver = event_rows(events, lambda e: e["ms"] - t0)
    hosts = [(0, "hosts", "-", "-", "-", n, "-", "-", "-", a) for a, n in FX16_HOSTS]
    labels, seen = [], collections.Counter()
    for i, s in enumerate(stim):
        frm = s["ms"] - t0
        to = (stim[i + 1]["ms"] if i + 1 < len(stim) else s["ms"] + 1500) - t0
        saw = any(s["ms"] - 20 <= t < to + t0 and q == s["name"] for t, q in dns)
        before = any(t < to + t0 and q == s["name"] for t, q in dns)
        kind = s["kind"]
        if kind.startswith("pos"):
            ok, truth, expect = not saw, "positive", "confirmed"  # AF_UNSPEC or bypass: S1/S2
        elif kind.startswith("neg-collision"):
            ok, truth, expect = saw, "negative", "none"
        else:  # neg-plain: DNS-only names; a warm one is the cached answer of an earlier query
            ok, truth, expect = (saw if s["phase"] == "cold" else before), "negative", "none"
        if not ok:
            raise SystemExit(f"FX-16: ground truth disagrees with stimulus {s}")
        seen[kind] += 1
        if kind in ("pos-toggle", "neg-collision-toggle"):
            hosts.append((frm - FX11_WRITE_MS, "hosts" if kind == "pos-toggle" else "unhosts",
                          "-", "-", "-", D4[1], "-", "-", "-", D4[0]))
        labels.append((frm, to, "-", s["name"], truth, kind, s["api"], s["phase"], expect))
    rows = sorted(hosts + rows, key=lambda r: r[0])
    gt = ", ".join(f"{k} {v}" for k, v in sorted(seen.items()))
    return src, resolver, rows, labels, f"FX-16 run 1 (LAB-003 ground truth checked: {gt})"


def build():
    files = []
    for stem, (src, resolver, rows, labels, what) in (("fx02-run2", fx02()),
                                                       ("fx09-run5", fx09()),
                                                       ("fx16-run1", fx16())):
        rel = src.relative_to(ROOT)
        header = [
            ("source", f"{what}: {rel}/events.jsonl sha256={sha256(src / 'events.jsonl')}"),
            ("stimuli", f"{rel}/stimuli.jsonl sha256={sha256(src / 'stimuli.jsonl')}"),
            ("build", BUILD),
            ("resolver_pid", resolver),
            ("identity", "not captured; every request is one placeholder user (see README)"),
        ]
        files.append(write(f"{stem}.events.tsv", header, EVENT_COLS, rows))
        files.append(write(f"{stem}.labels.tsv", header[:3], LABEL_COLS, labels))
    sums = "".join(f"{hashlib.sha256(t.encode()).hexdigest()}  {n}\n" for n, t in files)
    return files + [("SHA256SUMS", sums)]


def main():
    check = sys.argv[1:] == ["--check"]
    stale = []
    for name, text in build():
        path = OUT / name
        if check:
            if not path.exists() or path.read_text(encoding="utf-8") != text:
                stale.append(name)
        else:
            path.write_text(text, encoding="utf-8", newline="\n")
    if stale:
        raise SystemExit(f"corpus out of date: {', '.join(stale)}; run build.py")
    print("corpus up to date" if check else "corpus written")


if __name__ == "__main__":
    main()
