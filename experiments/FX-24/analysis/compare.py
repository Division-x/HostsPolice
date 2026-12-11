#!/usr/bin/env python3
"""Compare a FX-24 run (FX-20's script) with FX-02 run 2, stimulus by stimulus.

    python3 compare.py <run-sequences.txt> <run-signals.txt>

Both runs use the same capture.ps1, so the stimuli come in the same order. Prints every line of
the signal table that differs, and every stimulus whose event sequence differs, grouped by
designed source and API. `www.example.com` answers are real DNS: their addresses are masked
before comparing (their set and order change between days), nothing else is.
"""
import collections
import re
import sys
from pathlib import Path

REF = Path(__file__).resolve().parents[2] / "FX-02" / "analysis"
# Any address, or a truncated one, in a www.example.com line: digits around a dot.
ADDR = re.compile(r"[0-9a-f:.]*\d\.\d[0-9a-f:.]*")


def norm(line: str) -> str:
    if "www.e" in line[15:21]:
        line = ADDR.sub("<ip>", line)
    return line.rstrip()


def main() -> int:
    new_seq = Path(sys.argv[1]).read_text(encoding="utf-8").splitlines()
    new_sig = Path(sys.argv[2]).read_text(encoding="utf-8").splitlines()
    ref_seq = (REF / "run2-sequences.txt").read_text(encoding="utf-8").splitlines()
    ref_sig = (REF / "run2-signals.txt").read_text(encoding="utf-8").splitlines()
    print(f"signal table: {len(new_sig)} lines vs {len(ref_sig)}")
    sig_diff = sorted(set(new_sig) ^ set(ref_sig))
    for l in sig_diff:
        print(("  new  " if l in new_sig else "  ref  ") + l)
    print(f"sequences: {len(new_seq)} stimuli vs {len(ref_seq)}")
    diffs = collections.Counter()
    examples = {}
    for a, b in zip(ref_seq, new_seq):
        if norm(a) != norm(b):
            key = (a[:15].strip(), a[26:44].strip())
            diffs[key] += 1
            examples.setdefault(key, (a, b))
    for key, n in sorted(diffs.items()):
        print(f"  {n:3} differ: {key[0]} / {key[1]}")
        print(f"      ref {examples[key][0]}")
        print(f"      new {examples[key][1]}")
    print(f"\n{sum(diffs.values())} stimuli differ; {len(sig_diff)} signal-table lines differ")
    return 0 if not diffs and not sig_diff and len(new_seq) == len(ref_seq) else 1


if __name__ == "__main__":
    sys.exit(main())
