# Rust workspace

- **Responsibilities:** a workspace that builds and passes the gates, with product crates added only as their Phase 1 items become eligible (accepted ADRs).
- **Files:** `Cargo.toml` (workspace, lints, profile), `Cargo.lock`, `rust-toolchain.toml` (1.99.1, rustfmt, clippy, msvc target), `clippy.toml`, `crates/scaffold/` (anchor, no logic), `poc/hostspd-monitor/` (POC-01 experimental tray monitor; opts out of `forbid(unsafe)` per ADR-0011; Windows-only deps `ferrisetw`, `windows-sys`).
- **Invariants:** `unsafe_code = "forbid"` workspace-wide (PoC crates opt out only in their own manifest, ADR-0011); no `unwrap`/`expect`/`panic!`/wildcard enum arms outside tests; no new dependency without ADR-0010 review; `--locked` everywhere; `crates/*` never depends on `poc/*`.
- **ADRs:** 0001, 0010, 0011.
- **Tests:** `cargo test --workspace --locked` (PoC classifier tests until CORE-01 lands).
- **Validation:** the four cargo gates in `AGENTS.md`.
- **Known limitations:** without rustup, the local system toolchain ignores `rust-toolchain.toml`, so check `rustc --version`. The msvc target has not been built anywhere except the CI Windows job (Server runner), and was not run locally.
