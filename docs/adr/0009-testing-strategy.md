# ADR-0009: Testing strategy and honest reporting

- **Status:** Superseded
- **Date:** 2026-12-04 (amended 2026-12-06: lab gate, GOV-03)
- **Decision owner:** project owner
- **Related requirements:** all gates
- **Related experiments / work items:** GOV-03, LAB-004, LAB-006
- **Supersedes:** —
- **Superseded by:** [ADR-0017](0017-testing-strategy-battery-scope.md)

## Context
Integration tests that return early with `eprintln!("skipped")` when their environment is
missing are reported by Cargo as passed. Windows desktop behaviour can only be validated on
Windows desktop machines.

## Decision
1. Every result is one of: **passed, failed, skipped, not executed**. Only *passed* counts.
2. Tests needing an environment use `#[ignore = "needs:<resource>"]` and run with `--ignored` in a
   job that **fails** when the resource is missing. Never return early from a test as a pass.
3. Levels, introduced when the code they test exists:
   unit (Linux + Windows) → property tests (`proptest`, fixed seed in PRs, long runs scheduled) →
   fuzzing (`cargo-fuzz`, scheduled) → Windows integration (lab) → E2E/smoke (lab) → security
   negatives → performance/soak (lab, AC power) → installer → release rehearsal.
4. GitHub-hosted Windows runners are **Windows Server**. They prove compilation and pure-logic
   tests only, never desktop behaviour, ETW semantics or compatibility.
5. Lab experiments follow `experiments/README.md` (ID, hypothesis, preconditions, procedure,
   expected vs actual, raw evidence, interpretation, limitations, cleanup, verdict, commit).
6. Every fixed defect gets a regression test; security logic gets negative "tripwire" tests that
   fail if a rule is relaxed.
7. Lab CI runners (if ever) never run code from untrusted PRs automatically.
8. **Split by where behaviour can be proven.** Everything that Linux or GitHub's runners can
   prove (unit, property, fuzz, pure-logic, lint, supply chain) runs in CI. Anything that
   depends on Windows desktop behaviour runs on a Windows lab machine: the service, ETW,
   attribution, and every user-facing part (tray, popup, notifications, hosts editor, installer,
   updater, settings UI) when its phase allows it.
9. **Lab machines.** A lab machine is a Windows desktop on a supported build (ADR-0014) that
   belongs to, and is run by, the person who uses it. The project lab described in
   `docs/lab/windows-lab.md` is the owner's personal machine, used only by the owner and the
   owner's agents; it is never lent to other contributors. Every other code owner provides their
   own machine (physical, VM, whatever they choose) and is responsible for it.
10. **Lab battery.** One versioned battery (`testing/lab/`, LAB-006) is run on a lab machine for
    **every change that touches code or build configuration** (crates, `poc/`, `Cargo.*`,
    `rust-toolchain.toml`, `build.rs`, scripts the battery itself runs). It is portable: plain
    scripts run on the machine itself, with no dependency on the owner's lab access path (MCP,
    tunnel, lock tooling). It builds the change natively, runs the `needs:windows-lab` tests, the
    smoke checks of the real binaries and the GUI checks that exist at the time, restores the
    machine and verifies the restore, and prints one summary per check (passed / failed / skipped
    / not executed) with the commit, the Windows build and who ran it. Documentation-only changes
    record the battery as "not executed (docs-only)". The battery grows with the code: each new
    Windows-facing or GUI feature adds its checks in the same PR.
11. **Gate before the PR.** A contributor with a lab machine runs the battery on the final commit
    **before opening the PR** (or before marking a draft ready) and pastes the summary into it.
    A change that touches desktop or GUI behaviour is never opened as ready without a passed run.
    Without a lab machine, the PR stays a draft with the battery marked "not executed"; it is not
    mergeable until a passed run on its final commit is recorded.
12. **External and fork PRs.** Contributors without a lab machine do not run the battery. Any code
    owner listed in `.github/CODEOWNERS`, on their own lab machine:
    1. reviews the **whole** diff first, including `build.rs`, proc macros, `Cargo.lock`,
       dependency changes, scripts and CI, since building alone executes code on that machine;
    2. fetches the PR head into a local branch (`git fetch origin pull/<N>/head:pr-<N>`) without
       merging or pushing it;
    3. runs the battery against that exact commit, with no secrets in the process environment,
       and verifies the restore;
    4. posts the summary and the tested commit on the PR. The PR is approved only if that commit
       passed; any new push needs a new run.

## Alternatives
Counting skipped tests as passed (rejected).

## Evidence
llm-01 §AE, llm-02 §AE, llm-03 §AE.

## Consequences
More visible red/not-executed states; honest coverage. Every code PR costs one lab run; external PRs wait
until a code owner runs the battery on their machine. Lab machines differ, so every summary names
the build it ran on.

## Security implications
Prevents "green" CI from hiding missing security validation. Running an external PR on a lab machine
executes untrusted code on it: rule 12 (review before build, no secrets in the environment,
verified restore) is the only barrier, so it is never skipped. The owner's lab, whose MCP
account is elevated and has no snapshots, is never opened to other contributors (rule 9).

## Validation requirements
Owner acceptance; first Windows integration job implemented this way.
Owner acceptance given 2026-12-06 (GOV-03). The first lab job built this way is LAB-006, still
open; the owner accepted the decision before it exists.

## Conditions for reconsideration
—
