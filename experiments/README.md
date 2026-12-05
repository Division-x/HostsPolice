# Experiments

Each experiment lives in `experiments/<ID>/` (ID = its backlog item, e.g. `FX-01`) and is
reproducible from what is committed here. **Evidence lives in this repository, not only on the
lab.** Copy `TEMPLATE.md` to `experiments/<ID>/README.md`.

```
experiments/<ID>/
  README.md        protocol + results + interpretation (from TEMPLATE.md)
  procedure/       exact scripts/commands that were run (PowerShell, stimulus sources)
  raw/             sanitized raw evidence, byte-for-byte as produced (plus SHA256SUMS)
  analysis/        derived tables and scripts that produced them from raw/
```

Rules:

1. **Raw is separate from interpretation.** Never edit files in `raw/`. Derivations go to `analysis/`.
2. Record the **Git commit** the procedure ran from (`git rev-parse HEAD`, clean tree), plus the
   Windows build, edition and UBR.
3. **Sanitize before committing.** Use only synthetic names (`*.hostspd.test`) and documentation
   addresses (192.0.2.0/24, 198.51.100.0/24, 203.0.113.0/24, 2001:db8::/32). Strip or replace any
   non-test hostname, real user name and SID that a capture picks up (record the substitution
   rule in `analysis/`). Never commit tokens. Large binary captures (`.etl`, `.pcapng`) stay out
   of Git: commit the decoded, sanitized form with the original file's SHA-256 and lab path.
4. Negative and inconclusive results are complete results. Never "fix" a protocol after the fact
   to obtain a result. Write a new run instead.
5. Hold the lab lock for any state change and fill *Cleanup* before running (`docs/lab/windows-lab.md` §5).
6. After the run, update `docs/research/evidence-matrix.md` and any affected contradiction.
