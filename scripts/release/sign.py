#!/usr/bin/env python3
"""Release signature (ADR-0032 §1): run by publish.sh, with the private key in the environment
variable RELEASE_SIGNING_KEY (PEM) and the openssl command line tool.

    sign.py <msi> <version> <public-pem>   writes <msi>.sig: 64 bytes, r || s, big-endian
    sign.py --check-binaries <public-pem> <exe> ...
    sign.py --self-test

The signed bytes are the manifest, exactly:

    HostsPolice update 1
    version X.Y.Z
    sha256 <the MSI's SHA-256, 64 lowercase hex>

ECDSA P-256 over its SHA-256. Before writing the .sig, the raw signature is verified against
<public-pem>, the public key the app ships with: a secret that does not match it fails here.
Without the secret it fails too: there is no unsigned release. The key only ever goes to a
0600 file in a private temporary folder, never to a command line.

--check-binaries (CI, msi job): each executable carries the release key of <public-pem> and not
the test key of crates/core/src/update.rs, so no lab build (`--cfg hostspd_update_test_key`) is
released.
"""
import base64
import hashlib
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

VERSION = re.compile(r"^(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})$")


def manifest(version, msi_bytes):
    if not VERSION.fullmatch(version):
        raise SystemExit(f"version {version!r} is not X.Y.Z")
    digest = hashlib.sha256(msi_bytes).hexdigest()
    return f"HostsPolice update 1\nversion {version}\nsha256 {digest}\n".encode()


def _der_int(b, at):
    if b[at] != 0x02 or b[at + 1] > 33:
        raise ValueError("not a short DER INTEGER")
    n = b[at + 1]
    v = b[at + 2 : at + 2 + n]
    if len(v) != n or n == 0 or v[0] & 0x80 or (n > 1 and v[0] == 0 and not v[1] & 0x80):
        raise ValueError("not a minimal positive INTEGER")
    return int.from_bytes(v, "big"), at + 2 + n


def der_to_raw(der):
    """ECDSA-Sig-Value (SEQUENCE of two INTEGERs) to r || s, 32 bytes each."""
    if len(der) < 8 or der[0] != 0x30 or der[1] != len(der) - 2:
        raise ValueError("not a DER SEQUENCE")
    r, at = _der_int(der, 2)
    s, at = _der_int(der, at)
    if at != len(der) or not (0 < r < 1 << 256 and 0 < s < 1 << 256):
        raise ValueError("bad ECDSA signature")
    return r.to_bytes(32, "big") + s.to_bytes(32, "big")


def raw_to_der(raw):
    if len(raw) != 64:
        raise ValueError("raw signature is not 64 bytes")

    def integer(x):
        v = x.lstrip(b"\0") or b"\0"
        if v[0] & 0x80:
            v = b"\0" + v
        return bytes([0x02, len(v)]) + v

    body = integer(raw[:32]) + integer(raw[32:])
    return bytes([0x30, len(body)]) + body


def openssl(*args, data):
    return subprocess.run(["openssl", *args], input=data, capture_output=True)


def verify(public_pem, data, raw, tmp):
    sig = Path(tmp) / "check.der"
    sig.write_bytes(raw_to_der(raw))
    r = openssl("dgst", "-sha256", "-verify", str(public_pem), "-signature", str(sig), data=data)
    return r.returncode == 0


def sign(msi, version, public_pem):
    key = os.environ.get("RELEASE_SIGNING_KEY", "")
    if "PRIVATE KEY" not in key:
        raise SystemExit("RELEASE_SIGNING_KEY is not set: no unsigned release (ADR-0032)")
    data = manifest(version, Path(msi).read_bytes())
    with tempfile.TemporaryDirectory() as tmp:
        kf = Path(tmp) / "key.pem"
        fd = os.open(kf, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, "w") as f:
            f.write(key)
        r = openssl("dgst", "-sha256", "-sign", str(kf), data=data)
        kf.unlink()
        if r.returncode != 0:
            raise SystemExit("openssl could not sign with RELEASE_SIGNING_KEY")
        raw = der_to_raw(r.stdout)
        if not verify(public_pem, data, raw, tmp):
            raise SystemExit(f"the signature does not verify against {public_pem}: wrong key")
    Path(f"{msi}.sig").write_bytes(raw)
    print(f"signed {Path(msi).name}")


def pem_point(pem_text):
    der = base64.b64decode("".join(l for l in pem_text.splitlines() if not l.startswith("-----")))
    if len(der) != 91 or der[26] != 0x04:
        raise SystemExit("not an uncompressed P-256 public key")
    return der[27:]


def rust_key(source, name):
    m = re.search(name + r": \[u8; 64\] = \[([^\]]*)\]", source)
    return bytes(int(x, 16) for x in re.findall(r"0x([0-9a-f]{2})", m.group(1))) if m else None


def check_binaries(public_pem, exes):
    release = pem_point(Path(public_pem).read_text())
    test = rust_key(Path(__file__).parents[2].joinpath("crates/core/src/update.rs").read_text(), "TEST_KEY")
    if test is None or len(test) != 64:
        raise SystemExit("TEST_KEY not found in crates/core/src/update.rs")
    for exe in exes:
        b = Path(exe).read_bytes()
        if release not in b or test in b:
            raise SystemExit(f"{exe}: does not carry the release key alone")
        print(f"{Path(exe).name}: release key, no test key")


def self_test():
    # DER round trips, including leading zero bytes and high bits.
    for raw in [
        bytes(range(64)),
        b"\x80" + bytes(31) + b"\x00\x00\x01" + bytes(29),
        b"\x00" * 31 + b"\x01" + b"\xff" * 32,
    ]:
        assert der_to_raw(raw_to_der(raw)) == raw
    for bad in [b"", b"\x30\x00", raw_to_der(bytes(range(64)))[:-1], b"\x31" + raw_to_der(bytes(range(64)))[1:]]:
        try:
            der_to_raw(bad)
            raise AssertionError(f"accepted {bad!r}")
        except ValueError:
            pass
    assert manifest("1.2.3", b"test msi") == (
        b"HostsPolice update 1\nversion 1.2.3\n"
        b"sha256 " + hashlib.sha256(b"test msi").hexdigest().encode() + b"\n"
    )
    src = "pub const TEST_KEY: [u8; 64] = [\n    " + ", ".join(f"0x{i:02x}" for i in range(64)) + ",\n];"
    assert rust_key(src, "TEST_KEY") == bytes(range(64))
    for v in ["1.2", "01.2.3", "1.2.3-preview.1", "v1.2.3", "1.2.3\n"]:
        try:
            manifest(v, b"")
            raise AssertionError(f"accepted version {v!r}")
        except SystemExit:
            pass
    with tempfile.TemporaryDirectory() as tmp:
        t = Path(tmp)
        for name in ("a", "b"):
            subprocess.run(["openssl", "genpkey", "-algorithm", "EC", "-pkeyopt",
                            "ec_paramgen_curve:P-256", "-out", str(t / f"{name}.pem")],
                           check=True, capture_output=True)
            subprocess.run(["openssl", "pkey", "-in", str(t / f"{name}.pem"), "-pubout",
                            "-out", str(t / f"{name}.pub.pem")], check=True, capture_output=True)
        point = pem_point((t / "a.pub.pem").read_text())
        assert len(point) == 64
        test = rust_key(Path(__file__).parents[2].joinpath("crates/core/src/update.rs").read_text(), "TEST_KEY")
        (t / "good.exe").write_bytes(b"MZ" + point + b"tail")
        (t / "lab.exe").write_bytes(b"MZ" + point + test)
        (t / "none.exe").write_bytes(b"MZ")
        check_binaries(t / "a.pub.pem", [t / "good.exe"])
        for exe in ("lab.exe", "none.exe"):
            try:
                check_binaries(t / "a.pub.pem", [t / exe])
                raise AssertionError(f"accepted {exe}")
            except SystemExit:
                pass
        msi = t / "HostsPolice-1.2.3-x64.msi"
        msi.write_bytes(b"package bytes")
        os.environ["RELEASE_SIGNING_KEY"] = (t / "a.pem").read_text()
        sign(msi, "1.2.3", t / "a.pub.pem")
        raw = Path(f"{msi}.sig").read_bytes()
        assert len(raw) == 64
        data = manifest("1.2.3", msi.read_bytes())
        assert verify(t / "a.pub.pem", data, raw, tmp)
        assert not verify(t / "b.pub.pem", data, raw, tmp), "another key"
        assert not verify(t / "a.pub.pem", manifest("1.2.4", msi.read_bytes()), raw, tmp)
        assert not verify(t / "a.pub.pem", data, bytes([raw[0] ^ 1]) + raw[1:], tmp)
        for env, pub in [("b", "a"), (None, "a")]:
            if env:
                os.environ["RELEASE_SIGNING_KEY"] = (t / f"{env}.pem").read_text()
            else:
                del os.environ["RELEASE_SIGNING_KEY"]
            try:
                sign(msi, "1.2.3", t / f"{pub}.pub.pem")
                raise AssertionError("signed with a wrong or missing key")
            except SystemExit:
                pass
    print("sign.py self-test passed")


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        self_test()
    elif sys.argv[1:2] == ["--check-binaries"] and len(sys.argv) > 3:
        check_binaries(sys.argv[2], sys.argv[3:])
    elif len(sys.argv) == 4:
        sign(*sys.argv[1:])
    else:
        raise SystemExit(__doc__)
