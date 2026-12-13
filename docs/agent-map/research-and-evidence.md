# Research and evidence

- **Responsibilities:** keep the research inputs intact; keep claims, contradictions and evidence traceable to experiments and ADRs.
- **Files:** `docs/research/llm-0{1,2,3}.md` (immutable), `consolidated.md`, `evidence-matrix.md`, `contradictions.md`, `README.md` (hashes).
- **Invariants:** never edit `llm-0*.md` (the SHA-256 values in README must keep matching); agreement between reports is not evidence; every level change in the matrix links a file under `experiments/` or a primary source; claims are not deleted, only given a verdict.
- **ADRs:** 0003, 0004, 0005.
- **Depends on:** experiments results (`experiments/`), lab facts (`docs/lab/`).
- **Validation:** `sha256sum docs/research/llm-0*.md` matches README; `python3 scripts/check_doc_links.py`.
- **Known limitations:** "DOC" rows cite sources the reports quoted; none re-checked yet (DOC✓ is empty).
