# ADR-0017: Testing strategy, with the lab battery scoped to Windows-facing changes

- **Status:** Accepted (owner, 2026-12-07)
- **Date:** 2026-12-06
- **Decision owner:** project owner
- **Related requirements:** all gates
- **Related experiments / work items:** GOV-06, GOV-03, LAB-004, LAB-006, CORE-01, CORE-02
- **Supersedes:** ADR-0009
- **Superseded by:** —

## Context
ADR-0009 contradicts itself for code that has no Windows behaviour:
- Rule 4 says GitHub's Windows Server runners prove compilation and pure-logic tests.
- Rule 8 puts everything Linux or those runners can prove in CI.
- Rule 10 still requires the lab battery for **every** change that touches code, and rule 11
  keeps such a PR as a draft until the battery has passed.

The first product crate, `hostspd-core` (CORE-01), is std-only with `forbid(unsafe_code)`. Its
whole test suite already runs on Linux and natively on Windows in CI. A lab run would execute
the same `cargo test` and could not find anything more. The battery itself does not exist yet
(LAB-006), so rule 10 taken literally blocked #20 and #21 with nothing to test. The owner put it
this way (2026-12-06): if there is something to test in the lab, the task is not done without
it; if there is nothing, there is no exception to make either.

This ADR restates ADR-0009 in full. Rules 1–9 and 12 are unchanged. Rules 10 and 11 are scoped,
and rule 13 is new.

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
10. **Lab battery: Windows-facing changes.**
    - **What it is.** One versioned battery (`testing/lab/`, LAB-006). It is portable: plain
      scripts run on the machine itself, with no dependency on the owner's lab access path (MCP,
      tunnel, lock tooling).
    - **What it does.** It builds the change natively and runs:
      - the `needs:windows-lab` tests;
      - the smoke checks of the real binaries;
      - the GUI checks that exist at the time.

      It then restores the machine, verifies the restore, and prints one summary per check
      (passed / failed / skipped / not executed) with the commit, the Windows build and who ran it.
    - **It grows with the code.** Each new Windows-facing or GUI feature adds its checks in the
      same PR.
    - **When it is required.** For every change that adds or modifies **Windows-facing** code or
      its build configuration:
      - any crate or code path that is not platform-independent (rule 13);
      - `poc/`, `build.rs`, `rust-toolchain.toml`, `.cargo/`, and the scripts the battery itself
        runs;
      - in the workspace `Cargo.toml`, anything other than its member list;
      - in `Cargo.lock`, any entry other than a platform-independent crate's own.
    - **When it is not required.** Changes to platform-independent crates, their test data, docs
      or CI only. CI proves those (rules 4 and 8), and the PR records the battery as "not
      required (ADR-0017 rule 10)".
    - **Deciding.** `python3 scripts/check_platform_independent.py --battery <base>` decides from
      the diff, so it is never a judgement call or an exception. Deletions do not require it:
      removing code adds no Windows behaviour, and CI's Windows build catches a broken build.
11. **Gate before the PR.**
    - **Battery required.** A contributor with a lab machine runs the battery on the final commit
      **before opening the PR** (or before marking a draft ready) and pastes the summary into
      it. Without a lab machine, the PR stays a draft with the battery marked "not executed". It
      is not mergeable until a passed run on its final commit is recorded.
    - **Battery not required.** The gate is CI: Linux, Windows Server and supply chain must all
      pass on the final commit.
    - **Desktop or GUI behaviour.** A change that touches it is never opened as ready without a
      passed run.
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

    A PR for which rule 10 does not require the battery still gets the full diff review of
    step 1 before anyone builds it.
13. **Platform-independent crates.** A crate is platform-independent only if it is listed in
    `scripts/check_platform_independent.py` and that script passes on it in CI. The script
    rejects:
    - OS-conditional code (`cfg(windows|unix|target_*)`);
    - `std::os`, FFI and `unsafe` (and `src/lib.rs` must carry `#![forbid(unsafe_code)]`);
    - a build script or target-specific manifest sections;
    - any dependency other than another listed crate.

    Adding a crate to the list, or allowing a dependency in it, is a reviewed change to that
    script, which is a CODEOWNERS path. Today the list is `crates/core` (ADR-0011's core crate).

## Alternatives
- **Counting skipped tests as passed:** rejected (ADR-0009).
- **Keep rule 10 literal and build LAB-006 first:** a lab run of a std-only crate repeats CI's
  Windows job, and it costs a lab run per PR on the owner's machine for nothing.
- **Owner exception per PR:** rejected. Under it, merges depend on who asks rather than on what
  the change needs.
- **Judgement per PR without a script:** rejected. That is how #20/#21 were mis-gated.

## Evidence
- #20 and #21: the Windows CI job (`windows-2025`, msvc, rustc 1.99.1) ran the same 36 core
  tests natively and they passed.
- `crates/core` passes the rule 13 check.
- The script flags a `poc/` change, a new `Cargo.lock` package, `cfg(windows)`, `unsafe` and a
  `windows-sys` dependency in the core (GOV-06, run by hand).

## Consequences
- Platform-independent work merges on green CI; the lab is spent on what only the lab can
  show: WIN-01, SVC-01, the experiments and later the desktop.
- Moving code into the core and keeping it platform-independent becomes cheaper than leaving it
  in a Windows crate. That is the ADR-0011 direction.
- Every PR's checks table states the script's verdict.

## Security implications
- The isolation, attribution and provenance logic in the core is pure logic. Its tripwire tests
  (rule 6) run in CI on every change.
- Everything that touches ETW, privileges, the pipe or the hosts writer stays Windows-facing,
  under the full gate.
- The list in rule 13 is a CODEOWNERS path, so a crate cannot quietly escape the battery.

## Validation requirements
Owner acceptance. CI runs the rule 13 check.

## Conditions for reconsideration
- A defect in a platform-independent crate that only a Windows desktop shows.
- A dependency that the core needs.
