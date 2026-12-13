# CI

- **Responsibilities:** run the gates that apply to what exists, honestly.
- **Files:** `.github/workflows/ci.yml`, `.github/dependabot.yml`, `deny.toml`, `scripts/check_doc_links.py`, templates in `.github/`.
- **Jobs:** `lint-test-linux` (fmt, clippy, test, doc links), `build-test-windows-server` (msvc build + test on GitHub's **Windows Server** runner: compilation evidence only; also fails if the release `hostspd-service.exe` imports a C runtime DLL, WIN-02), `cargo-deny`.
- **Invariants:** Actions pinned by full SHA with a version comment; `permissions: contents: read` only; no secrets; no `pull_request_target`; timeouts and concurrency on every job; toolchain read from `rust-toolchain.toml`; `--locked`. Never add a job that always succeeds or claims Windows desktop validation.
- **ADRs:** 0002, 0009, 0010.
- **Validation:** `actionlint` (when available) and YAML parse; for changes to `scripts/`, run them locally.
- **CI vs lab (ADR-0017 rules 8–13; `scripts/check_platform_independent.py` keeps the platform-independent list honest):** CI runs what Linux/Windows Server can prove; Windows desktop and GUI behaviour is gated by the lab battery (LAB-006) before the PR, and a code owner (`.github/CODEOWNERS`) runs it on their own Windows machine for external/fork PRs. CI never runs PR code on the lab.
- **Deferred until their subject exists:** property/fuzz jobs, Windows lab integration (self-hosted, never for untrusted PRs), smoke, installer, benchmarks, release rehearsal, release with attestations/SBOM, signed update checks.
- **Known limitations:** CI has never run (no remote yet). Action SHAs were verified against upstream tags on 2026-12-04 with `git ls-remote`.
