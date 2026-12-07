# Lab and experiments

- **Responsibilities:** run Windows-specific work in the lab safely and turn it into committed, reproducible evidence.
- **Files:** `docs/lab/windows-lab.md` (public: access model, inventory subset, **lock**, recovery), `docs/lab/private/` (git-ignored, local only: addresses, accounts, raw discovery), `experiments/README.md` + `TEMPLATE.md`, `experiments/<ID>/`, `testing/windows/`, `testing/fixtures/`, `testing/corpus/` (replay corpus generated from `experiments/*/raw` by `build.py`; a new capture is added there, CORE-02), `docs/poc/README.md`, `scripts/lab/mcp_call.py`, `/.mcp.json`.
- **Invariants:** hold the lab lock before any state change; record initial state and cleanup before running; restore and verify; synthetic names/addresses only; no tokens or unsanitized captures in Git; never change MCP/SSH/network/firewall on the lab; a skipped or impossible Windows check is "not executed".
- **ADRs:** 0003, 0005, 0006, 0008, 0009, 0014.
- **Depends on:** lab reachability (tunnel on 127.0.0.1:8000, `ssh winlab`), `WINLAB_MCP_TOKEN`.
- **Per-change battery:** `testing/lab/battery.ps1` ([README](../../testing/lab/README.md); owner's lab: `scripts/lab/winlab.sh battery <commit> [ITEM]`, which takes and releases the lock) (LAB-006, ADR-0017 rules 9–13): every Windows-facing change, before the PR; `scripts/check_platform_independent.py --battery <base>` decides. Portable: runs on any code owner's own Windows machine, not only on this lab, which is the owner's and never shared. External PRs are reviewed in full before anything is built.
- **Tests / validation:** every experiment README complete per template; evidence matrix updated; `raw/SHA256SUMS` verifies.
- **Known limitations:** single physical laptop, Windows 11 Home 26300 only, no snapshots, no RDP, no Rust/MSVC yet (LAB-002), no ground truth DNS yet (LAB-003), reboot recovery unverified (LAB-001).
