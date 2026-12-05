# GitHub and owner setup (pending)

Nothing below exists yet. As of 2026-12-04 there is **no remote repository**, so branch
protection, rulesets, required reviews, secret scanning and private vulnerability reporting are
**not active**. Local files (`.github/`) only take effect once a remote is configured as
described here. After applying each setting, verify it (e.g.
`gh api repos/OWNER/REPO/rulesets`) and record the date here.

## 1. Before creating the remote (blockers)

- [x] **License chosen (OD-03): GPL-3.0** (`LICENSE`, `Cargo.toml`).
- [ ] Name decided (OD-02), or the working name `hostspd` accepted for the repository.
- [x] Lab specifics (accounts, addresses, machine identity, raw discovery) moved to git-ignored `docs/lab/private/`; only a sanitized `docs/lab/windows-lab.md` is tracked.
- [ ] Reviewer identities (OD-04): owner's GitHub handle; whether agents use a separate bot/GitHub App identity so the owner can approve their PRs.

## 2. Repository settings

| Setting | Value |
|---|---|
| Default branch | `dev` (integration; `main` receives only `dev`) |
| Merge methods | Squash only; "Default to PR title" |
| Auto-delete head branches | On |
| Actions permissions | Allow only actions pinned by SHA (or allow-list: `actions/checkout`). Default `GITHUB_TOKEN` permissions: read |
| Fork PR workflows | Require approval for first-time contributors; never `pull_request_target` |
| Private vulnerability reporting | On (SECURITY.md relies on it) |
| Secret scanning + push protection | On |
| Dependabot alerts / security updates | On |

## 3. Ruleset for `dev` and `main`

- Require a pull request (≥ 1 approval once a second identity exists; Code Owner review on).
- Required status checks (job names from `.github/workflows/ci.yml`):
  `Linux · fmt, clippy, tests, docs integrity`,
  `Windows Server · build and tests (not desktop validation)`,
  `cargo-deny · advisories, licenses, bans, sources`.
- Block force pushes and deletion; require linear history.
- Signed commits: optional until OD-04 decides (squash merges made in the web UI are signed by GitHub).
- Ruleset for tags `v*`: only maintainers can create them.
- Merge queue: off (ADR-0002, revisit trigger).

## 4. CODEOWNERS

Uncomment `.github/CODEOWNERS` with real handles. Until then, **no review is enforced**, and
PRs touching critical paths must say so (`AGENTS.md`).

## 5. Pending owner actions outside GitHub

| Action | Why |
|---|---|
| **Rotate the windows-lab MCP bearer token** | It was printed once in an agent session on 2026-12-04 (`docs/lab/windows-lab.md` §7) |
| Decide whether to install `windows-lab-tunnel.service` | Persistent tunnel; currently a manual `ssh -L` |
| Approve LAB-002 (rustup/MSVC/SDK installs, two test accounts) on the lab laptop | FX-06/FX-07 need them |
| Approve LAB-003 topology (DNS server for `hostspd.test`, NRPT rule on the lab) | Ground truth for FX-04 |
| Provide a Windows 10 22H2 machine | GATE-005 |
| Decide OD-01, OD-05..OD-11 | See `docs/requirements.md` §6 |
