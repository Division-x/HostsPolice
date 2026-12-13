# Security policy

## Supported versions

None. No release exists. The project is in feasibility research.

## Reporting a vulnerability

Do **not** open a public issue. Once the GitHub repository exists, use **private vulnerability
reporting** ("Report a vulnerability" in the Security tab; to be enabled per
`docs/github-setup.md`). Until then, contact the maintainer privately through the channel you
received this repository from.

Please include the affected file or component, the commit, reproduction steps and impact. We
will acknowledge reports as soon as practicable. Response-time targets will be set with the first
release.

## Scope notes

Security-relevant areas, even before a product exists: CI workflows and pinned dependencies,
scripts, lab access tooling (`scripts/lab/`), and any experiment code that runs with privileges
on the lab. The design-level threat model is in [docs/threat-model.md](docs/threat-model.md).
