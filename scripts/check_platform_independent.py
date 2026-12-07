"""Platform-independent crates and the lab battery (ADR-0017).

    python3 scripts/check_platform_independent.py              # CI: verify the listed crates
    python3 scripts/check_platform_independent.py --battery B  # does HEAD (vs base B) need it?

A crate listed in PLATFORM_INDEPENDENT is proven by CI (Linux and Windows Server run its whole
test suite, ADR-0017 rule 4), so changing it does not need the lab battery. The check keeps the
list honest: such a crate may not contain OS-conditional code, OS-specific std modules,
`unsafe`, a build script, or dependencies other than other listed crates.
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PLATFORM_INDEPENDENT = ["crates/core"]
# Data read only by the tests of the crates above.
PLATFORM_INDEPENDENT_DATA = ["testing/corpus/"]
FORBIDDEN = [
    (re.compile(r"cfg\s*\(.*\b(windows|unix|target_os|target_family|target_env|target_vendor)\b"),
     "OS-conditional code"),
    (re.compile(r"\bstd::os::|\bcore::arch::|\bextern\s+\"(C|system)\""), "OS-specific API or FFI"),
    (re.compile(r"\bunsafe\b"), "unsafe"),
]
# ADR-0017 rule 10: paths whose change needs the battery (unless platform-independent).
BATTERY_PATHS = re.compile(
    r"^(crates/|poc/|testing/lab/|\.cargo/|rust-toolchain\.toml$|Cargo\.toml$|Cargo\.lock$)"
    r"|(^|/)build\.rs$")


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, check=True, capture_output=True,
                          text=True).stdout


def package_name(crate):
    m = re.search(r'^name\s*=\s*"([^"]+)"', (ROOT / crate / "Cargo.toml").read_text(), re.M)
    if not m:
        raise SystemExit(f"{crate}: no package name")
    return m.group(1)


def check():
    names = {package_name(c) for c in PLATFORM_INDEPENDENT}
    errors = []
    for crate in PLATFORM_INDEPENDENT:
        base = ROOT / crate
        manifest = (base / "Cargo.toml").read_text()
        if (base / "build.rs").exists() or re.search(r"^\s*build\s*=", manifest, re.M):
            errors.append(f"{crate}: build script")
        if re.search(r"^\[target\.", manifest, re.M):
            errors.append(f"{crate}: target-specific section in Cargo.toml")
        for section in re.findall(r"^\[(?:dev-|build-)?dependencies\]\n((?:(?!\[).*\n?)*)",
                                  manifest, re.M):
            for dep in re.findall(r"^([A-Za-z0-9_-]+)\s*=", section, re.M):
                if dep not in names:
                    errors.append(f"{crate}: dependency {dep} is not platform-independent")
        lib = base / "src" / "lib.rs"
        if lib.exists() and "#![forbid(unsafe_code)]" not in lib.read_text():
            errors.append(f"{crate}: src/lib.rs lacks #![forbid(unsafe_code)]")
        for path in sorted(base.rglob("*.rs")):
            for n, line in enumerate(path.read_text().splitlines(), 1):
                code = line.split("//")[0]
                for pattern, what in FORBIDDEN:
                    if pattern.search(code) and "forbid(unsafe_code)" not in code:
                        errors.append(f"{path.relative_to(ROOT)}:{n}: {what}")
    if errors:
        raise SystemExit("not platform-independent (ADR-0017):\n" + "\n".join(errors))
    print(f"platform-independent: {', '.join(PLATFORM_INDEPENDENT)}")


def lock_packages(text):
    out = {}
    for block in text.split("[[package]]")[1:]:
        m = re.search(r'^name = "([^"]+)"', block, re.M)
        if m:
            out.setdefault(m.group(1), []).append(block.strip())
    return out


def battery(base):
    merge_base = git("merge-base", base, "HEAD").strip()
    # Deletions are skipped: removing code adds no Windows behaviour, and a broken build fails
    # CI's Windows job.
    changed = git("diff", "--name-only", "--diff-filter=d", merge_base, "HEAD").split()
    names = {package_name(c) for c in PLATFORM_INDEPENDENT}
    reasons = []
    for path in changed:
        if not BATTERY_PATHS.search(path):
            continue
        if any(path.startswith(c + "/") for c in PLATFORM_INDEPENDENT) and \
                not path.endswith("build.rs"):
            continue
        if path == "Cargo.lock":
            old = lock_packages(git("show", f"{merge_base}:Cargo.lock"))
            new = lock_packages((ROOT / "Cargo.lock").read_text())
            moved = {n for n in new if old.get(n) != new[n]} - names
            if moved:
                reasons.append(f"Cargo.lock: {', '.join(sorted(moved))}")
            continue
        if path == "Cargo.toml":
            diff = git("diff", "-U0", merge_base, "HEAD", "--", "Cargo.toml").splitlines()
            lines = [l[1:].strip() for l in diff
                     if l[:1] in "+-" and not l.startswith(("+++", "---"))]
            if any(l and not l.startswith(("members", "#")) for l in lines):
                reasons.append("Cargo.toml: workspace settings changed")
            continue
        reasons.append(path)
    if reasons:
        print("battery REQUIRED (ADR-0017 rule 10):\n  " + "\n  ".join(reasons))
    else:
        print("battery not required: only platform-independent code, data, docs or CI changed"
              " (ADR-0017 rule 10)")
    return bool(reasons)


if __name__ == "__main__":
    if sys.argv[1:2] == ["--battery"] and len(sys.argv) == 3:
        check()
        battery(sys.argv[2])
    elif len(sys.argv) == 1:
        check()
    else:
        raise SystemExit(__doc__)
