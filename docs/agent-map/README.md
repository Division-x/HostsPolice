# Agent map

Short guides per responsibility: what it owns, where its files are, what must never break, and
how to validate it. Search them before editing: `rg -in 'term' docs/agent-map`. A map exists only
for things that exist. Add one when a component appears; never write maps for code that is not
there. Keep each under ~100 lines; rules shared by everyone stay in `AGENTS.md`.

| Map | Covers |
|---|---|
| [research-and-evidence.md](research-and-evidence.md) | `docs/research/`, evidence matrix, contradictions |
| [lab-and-experiments.md](lab-and-experiments.md) | Windows lab, `experiments/`, `testing/`, `docs/poc/` |
| [rust-workspace.md](rust-workspace.md) | `Cargo.toml`, `crates/`, lints, toolchain |
| [security-boundaries.md](security-boundaries.md) | Invariants and the paths that enforce them |
| [ci.md](ci.md) | `.github/`, `scripts/`, `deny.toml` |

Release engineering and Windows integration maps are created when those components exist.
