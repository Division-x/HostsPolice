# GitHub and owner setup

Remote: `github.com/Division-x/HostsPolice` (public). Settings below were **applied and verified
with `gh api` on 2026-12-05** unless marked pending. Re-verify after any change
(`gh api repos/Division-x/HostsPolice/rulesets`, `…/rules/branches/<branch>`) and update the date.

## 1. Before publishing (blockers)

- [x] **License chosen (OD-03): GPL-3.0** (`LICENSE`, `Cargo.toml`).
- [ ] Name decided (OD-02); the repository is `HostsPolice`, the crate working name `hostspd`.
- [x] Lab specifics (accounts, addresses, machine identity, raw discovery) moved to git-ignored `docs/lab/private/`; only a sanitized `docs/lab/windows-lab.md` is tracked.
- [x] Reviewer model (OD-04, decided 2026-12-05): agents push and open PRs as `@Division-x`; the owner merging is the human review. A separate agent identity comes with a new ADR when needed.

## 2. Repository settings (applied)

| Setting | Value |
|---|---|
| Default branch | `dev` (integration; `main` receives only `dev`) |
| Merge methods | Squash (title = PR title, body = PR body) and merge commit; rebase off. Per-branch limits in §3 |
| Auto-delete head branches | On |
| Auto-merge | Off |
| Actions permissions | Enabled, all actions allowed but **SHA pinning required**. Default `GITHUB_TOKEN`: read; Actions cannot approve PRs |
| Fork PR workflows | Approval required for first-time contributors; never `pull_request_target` |
| Private vulnerability reporting | On (SECURITY.md relies on it) |
| Secret scanning + push protection | On |
| Dependabot alerts / security updates | On |

## 3. Rulesets (applied, no bypass actors)

| Ruleset | Target | Rules |
|---|---|---|
| `protect-dev` | `refs/heads/dev` | PR required, **squash only**; required checks (strict, up to date); linear history; resolved review threads; no deletion, no force-push |
| `protect-main` | `refs/heads/main` | PR required, **merge commit only** (a `dev` → `main` PR keeps `dev`'s commits, so the branches never diverge; hence no linear-history rule here); required checks, **not strict** (ADR-0029: after the first merge commit `dev` can never be "up to date" with `main`); resolved review threads; no deletion, no force-push |
| `release-tags` | `refs/tags/v*` | No update, no deletion: a release stays where it was made. Creation is open, so that CI's release job can tag (ADR-0029) |

The two ADR-0029 changes, applied by the owner:

```bash
gh api -X PUT repos/Division-x/HostsPolice/rulesets/28823311 --input - <<<'{"rules":[{"type":"update"},{"type":"deletion"},{"type":"non_fast_forward"}]}'
id=$(gh api repos/Division-x/HostsPolice/rulesets -q '.[]|select(.name=="protect-main")|.id')
gh api repos/Division-x/HostsPolice/rulesets/$id -q '{rules: [.rules[] | if .type == "required_status_checks" then .parameters.strict_required_status_checks_policy = false else . end]}' \
  | gh api -X PUT repos/Division-x/HostsPolice/rulesets/$id --input -
```

Required status checks (GitHub Actions, job names from `.github/workflows/ci.yml`):
`Linux · fmt, clippy, tests, docs integrity`,
`Windows Server · build and tests (not desktop validation)`,
`cargo-deny · advisories, licenses, bans, sources`.

By OD-04: required approvals are **0** and Code Owner review is **off**, because the only
identity is the owner, who cannot approve their own PRs. Raise to ≥ 1 and turn Code Owner review
on once a second identity exists. Signed commits: optional until OD-04. Merge queue: off
(ADR-0002).

## 4. CODEOWNERS

`.github/CODEOWNERS` names `@Division-x` on the security-critical paths. It requests review but
enforces nothing until Code Owner review is enabled (§3). PRs touching those paths must say that
independent review is pending (`AGENTS.md`).

## 5. Pending owner actions outside GitHub

| Action | Why |
|---|---|
| **Rotate the windows-lab MCP bearer token** | It was printed once in an agent session on 2026-12-04 (`docs/lab/windows-lab.md` §7) |
| Decide whether to install `windows-lab-tunnel.service` | Persistent tunnel; currently a manual `ssh -L` |
| Approve LAB-002 (rustup/MSVC/SDK installs, two test accounts) on the lab laptop | FX-06/FX-07 need them |
| Approve LAB-003 topology (DNS server for `hostspd.test`, NRPT rule on the lab) | Ground truth for FX-04 |
| Decide OD-01, OD-05..OD-11 | See `docs/requirements.md` §6 |
