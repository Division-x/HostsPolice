# Testing

| Path | Contents | Status |
|---|---|---|
| `windows/` | Lab procedures and scripts for Windows integration/experiments | Procedures only; scripts arrive with FX/LAB items |
| `fixtures/` | Synthetic test data (names, addresses, hosts files) | Name table defined |

Policy: [ADR-0009](../docs/adr/0009-testing-strategy.md). Results are **passed / failed / skipped /
not executed**; only passed counts. Windows desktop behaviour is validated only in the lab
([docs/lab/windows-lab.md](../docs/lab/windows-lab.md)), never by GitHub's Windows Server
runners, WSL or Linux.

Planned, introduced when the code they test exists (not before): property tests (`proptest`),
fuzzing (`cargo-fuzz`), Windows integration tests (`#[ignore = "needs:windows-lab"]`, run with
`--ignored` in a job that fails without the lab), smoke tests of real binaries, installer tests,
security regression tests, performance benchmarks, release rehearsals, signed-update validation.
