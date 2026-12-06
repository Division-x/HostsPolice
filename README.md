# hostspd (working name)

A planned open-source Windows tray utility, written in Rust, that tells you when a name resolution
on your machine came from the Windows `hosts` file.

> **Status: feasibility GO (2026-12-06); the product is not built yet.** Windows 11 26H2 can
> passively show that a specific resolution came from `hosts`, and which user asked, within the
> limits below. See the [feasibility decision](docs/feasibility-decision.md).

## What it can and cannot see

- **Confirmed** `hosts` answers for applications that ask for both address families or bypass
  the DNS cache: every browser and runtime tested with default settings.
- **Inferred** only (name and address match the current `hosts` file) for single-family
  requests, such as `curl` or `ping -4`.
- **Invisible: DNS over HTTPS done by the application itself**, such as Chrome with secure DNS
  on. Such applications read `hosts` and resolve on their own, bypassing the Windows resolver,
  so nothing is reported. The same goes for any program that does its own DNS, such as
  `nslookup`. WSL, containers and VMs were not measured.
- Windows 11 26H2 x64 only.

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
