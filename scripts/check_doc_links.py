#!/usr/bin/env python3
"""Fail if a relative Markdown link in the repository points to a file that does not exist.

Checks `[text](path)` links in tracked-style *.md files outside target/ and .git/. External
links (scheme://, mailto:) and pure #anchors are ignored; anchors after a path are stripped.
The verbatim research inputs (docs/research/llm-0*.md) are skipped: they are immutable and
their links point outside this repository.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LINK = re.compile(r"\[[^\]]*\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")
SKIP_DIRS = {".git", "target"}


def main() -> int:
    broken = []
    for md in sorted(ROOT.rglob("*.md")):
        rel = md.relative_to(ROOT)
        if SKIP_DIRS & set(rel.parts) or re.fullmatch(r"docs/research/llm-0\d\.md", rel.as_posix()):
            continue
        in_fence = False
        for lineno, line in enumerate(md.read_text(encoding="utf-8").splitlines(), 1):
            if line.lstrip().startswith("```"):
                in_fence = not in_fence
                continue
            if in_fence:
                continue
            for target in LINK.findall(line):
                if re.match(r"^[a-z][a-z0-9+.-]*:", target, re.I) or target.startswith("#"):
                    continue
                path = target.split("#", 1)[0]
                resolved = (ROOT / path.lstrip("/")) if path.startswith("/") else (md.parent / path)
                if not resolved.exists():
                    broken.append(f"{rel}:{lineno}: {target}")
    for b in broken:
        print(f"broken link: {b}")
    print(f"{len(broken)} broken link(s)" if broken else "all relative links resolve")
    return 1 if broken else 0


if __name__ == "__main__":
    sys.exit(main())
