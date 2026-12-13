"""Sanitize a FX-02 run for the public repository (experiments/README.md rule 3).

    python3 sanitize.py <original-run-dir> <out-dir> <lab-hostname>

Rules: keep only events whose QueryName/Name is a fixture name, `localhost`, `www.example.com`
or the lab host name (renamed `labhost.invalid`); every other event (background resolutions of
other applications) is dropped. In kept events, private-LAN IPv4 (192.168.0.0/16), link-local
IPv6 (fe80::/10) and the adapter name are replaced by placeholders. Public example.com answers
stay. Stimuli and the DNS server log get the same host-name substitution.
"""
import json
import re
import sys

src, out, host = sys.argv[1], sys.argv[2], sys.argv[3].lower()
KEEP = re.compile(r"(^|\.)hostspd\.test$|^localhost$|^www\.example\.com$")
LAN = re.compile(r"192\.168\.\d{1,3}\.\d{1,3}")
LL6 = re.compile(r"fe80:[0-9a-f:]*(%\d+)?", re.I)


def scrub(text):
    text = re.sub(re.escape(host), "labhost.invalid", text, flags=re.I)
    return LL6.sub("<link-local-v6>", LAN.sub("<lan-ipv4>", text))


kept = dropped = 0
with open(f"{out}/events.jsonl", "w", encoding="utf-8") as f:
    for line in open(f"{src}/events.jsonl", encoding="utf-8-sig"):
        e = json.loads(line)
        d = e["data"]
        name = (d.get("QueryName") or d.get("Name") or d.get("KeyName") or "").lower().strip(".")
        if not (KEEP.search(name) or name == host):
            dropped += 1
            continue
        if "AdapterName" in d:
            d["AdapterName"] = "<adapter>"
        kept += 1
        f.write(scrub(json.dumps(e, ensure_ascii=False)) + "\n")
for fn in ("stimuli.jsonl", "dns-log.jsonl"):
    with open(f"{out}/{fn}", "w", encoding="utf-8") as f:
        for line in open(f"{src}/{fn}", encoding="utf-8-sig"):
            f.write(scrub(line.rstrip("\n")) + "\n")
print(f"events kept={kept} dropped={dropped}")
