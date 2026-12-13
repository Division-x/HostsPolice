#!/usr/bin/env python3
"""Release version (ADR-0029): run by CI on a push to main, before the MSI is built.

    version.py <repo-root> [tag ...]      the existing tags, e.g. from `git ls-remote --tags`

The version is Cargo.toml's when it is above every v* tag (a minor or major step is made by
raising Cargo.toml in a PR), otherwise the highest tag's patch plus one. It is written into the
checkout only: Cargo.toml's workspace version and, when the version has none, a ProductCode line
in installer/product-codes.tsv, derived as UUIDv5(UpgradeCode, version) so that a rebuild of the
same version gets the same code. Prints the version. Nothing is committed.

    version.py --self-test
"""
import re
import sys
import uuid
from pathlib import Path

UPGRADE_CODE = uuid.UUID("92ca71f8-653f-4f74-beb2-26dcfa9031dc")  # installer/hostspd.wxs
SEMVER = re.compile(r"^v?(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})$")


def parse(s):
    m = SEMVER.match(s.strip())
    return tuple(int(g) for g in m.groups()) if m else None


def next_version(base, tags):
    """base: Cargo.toml's version; tags: tag names. Tags that are not vX.Y.Z are ignored."""
    b = parse(base)
    if b is None:
        raise SystemExit(f"Cargo.toml version {base!r} is not X.Y.Z")
    done = [t for t in (parse(x) for x in tags if x.startswith("v")) if t]
    if not done or b > max(done):
        return b
    hi = max(done)
    return (hi[0], hi[1], hi[2] + 1)


def product_code(version):
    return str(uuid.uuid5(UPGRADE_CODE, version))


def apply(root, version):
    cargo = root / "Cargo.toml"
    text = cargo.read_text(encoding="utf-8")
    new, n = re.subn(r'(?m)^version = "[^"]*"$', f'version = "{version}"', text, count=1)
    if n != 1:
        raise SystemExit("no workspace version line in Cargo.toml")
    cargo.write_text(new, encoding="utf-8")
    codes = root / "installer" / "product-codes.tsv"
    lines = codes.read_text(encoding="utf-8").splitlines()
    if not any(line.split("\t")[0] == version for line in lines):
        codes.write_text("\n".join(lines + [f"{version}\t{product_code(version)}"]) + "\n", encoding="utf-8")


def self_test():
    assert next_version("0.1.0", []) == (0, 1, 0)
    assert next_version("0.1.0", ["v0.1.0"]) == (0, 1, 1)
    assert next_version("0.1.0", ["v0.1.0", "v0.1.1", "v0.1.7"]) == (0, 1, 8)
    assert next_version("0.2.0", ["v0.1.7"]) == (0, 2, 0)  # Cargo.toml raised: minor step
    assert next_version("0.2.0", ["v0.2.0"]) == (0, 2, 1)
    assert next_version("0.1.0", ["v0.1.0", "junk", "v1.0", "x0.9.0", "v0.1.0-preview.1", "v00.1.2"]) == (0, 1, 1)
    for bad in ("0.1", "0.1.0-preview.1", "01.0.0", ""):
        try:
            next_version(bad, [])
        except SystemExit:
            continue
        raise AssertionError(bad)
    assert product_code("0.1.1") == product_code("0.1.1") != product_code("0.1.2")
    print("version.py self-test: ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        self_test()
    else:
        root = Path(sys.argv[1])
        base = re.search(r'(?m)^version = "([^"]*)"$', (root / "Cargo.toml").read_text(encoding="utf-8")).group(1)
        v = ".".join(map(str, next_version(base, sys.argv[2:])))
        apply(root, v)
        print(v)
