# hostspd (working name)

A planned open-source Windows tray utility, written in Rust, that tells you when a name resolution
on your machine came from the Windows `hosts` file.

> **Status: feasibility research (Phase 0).** Nothing is built yet. Whether the product is possible
> at all depends on an open question: can Windows passively prove that a *specific* resolution
> came from `hosts` and not from a DNS answer cached with the same name and address, and tell
> which user asked? If the answer is no, the project stops. See
> [docs/requirements.md](docs/requirements.md) and [ADR-0015](docs/adr/0015-feasibility-gates-budget.md).

The name is a placeholder. Licensed under the [GNU General Public License v3.0](LICENSE).

## Where things are

| You want | Read |
|---|---|
| Rules for working here (humans and AI agents) | [AGENTS.md](AGENTS.md) |
| What the product must do | [docs/requirements.md](docs/requirements.md) |
| What is decided and what is not | [docs/architecture.md](docs/architecture.md), [docs/adr/](docs/adr/README.md) |
| What we know vs. what is claimed | [docs/research/](docs/research/README.md) |
| What to do next | [backlog/](backlog/README.md) |
| The Windows lab | [docs/lab/windows-lab.md](docs/lab/windows-lab.md) |
| How experiments are recorded | [experiments/README.md](experiments/README.md) |
| Roadmap | [docs/roadmap.md](docs/roadmap.md) |

## Checks

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny check
python3 scripts/check_doc_links.py
```
