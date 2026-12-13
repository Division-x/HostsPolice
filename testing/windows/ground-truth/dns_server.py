"""Ground-truth DNS server for the hostspd.test zone (LAB-003, minimal variant).

Stdlib only. Authoritative for the fixture names below; NXDOMAIN for anything else.
Every query is appended to a JSON-lines log: that log, not the detector, is the ground truth
("did the resolver go to DNS for this name?").

    python dns_server.py <bind-ip> <log.jsonl>
"""
import datetime
import ipaddress
import json
import socket
import struct
import sys

TTL = 300
# Synthetic names, documentation addresses only (experiments/README.md rule 3).
ZONE = {
    "d4.hostspd.test": {1: ["192.0.2.20"]},
    "d6.hostspd.test": {28: ["2001:db8::20"]},
    "c1.hostspd.test": {1: ["192.0.2.30"], 28: ["2001:db8::30"]},  # same as hosts
    "c2.hostspd.test": {1: ["192.0.2.41"], 28: ["2001:db8::41"]},  # differs from hosts
    "c3.hostspd.test": {1: ["192.0.2.50"]},  # cached from DNS, then added to hosts
}


def parse_qname(msg: bytes, off: int) -> tuple[str, int]:
    labels = []
    while True:
        n = msg[off]
        off += 1
        if n == 0:
            return ".".join(labels).lower(), off
        labels.append(msg[off : off + n].decode("ascii", "replace"))
        off += n


def answer(msg: bytes) -> tuple[bytes, str, int, int]:
    qid, flags = struct.unpack(">HH", msg[:4])
    qname, off = parse_qname(msg, 12)
    qtype, _qclass = struct.unpack(">HH", msg[off : off + 4])
    question = msg[12 : off + 4]
    rrs = ZONE.get(qname)
    rcode = 3 if rrs is None else 0
    records = (rrs or {}).get(qtype, [])
    body = b""
    for addr in records:
        rdata = ipaddress.ip_address(addr).packed
        body += struct.pack(">HHHIH", 0xC00C, qtype, 1, TTL, len(rdata)) + rdata
    rflags = 0x8000 | 0x0400 | (flags & 0x0100) | rcode  # QR, AA, copy RD
    hdr = struct.pack(">HHHHHH", qid, rflags, 1, len(records), 0, 0)
    return hdr + question + body, qname, qtype, rcode


def main() -> None:
    bind, log_path = sys.argv[1], sys.argv[2]
    sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    sock.bind((bind, 53))
    with open(log_path, "a", encoding="utf-8") as log:
        while True:
            msg, src = sock.recvfrom(4096)
            try:
                resp, qname, qtype, rcode = answer(msg)
            except (IndexError, struct.error, ValueError):
                continue
            sock.sendto(resp, src)
            ts = datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="milliseconds")
            log.write(json.dumps({"ts": ts, "qname": qname, "qtype": qtype, "rcode": rcode}) + "\n")
            log.flush()


if __name__ == "__main__":
    main()
