# REL-02: Automatic release on every push to main

- **Status:** Done
- **Owner:** Division-x
- **Type:** CI / Release

## Objective
Merging `dev` into `main` releases by itself: version, tag, MSI build and GitHub release, with no
manual step (OD-24, owner 2026-12-13).

## Context
REL-01's plan had the owner tag by hand and publish a draft. The owner asked for none of that.
[ADR-0029](../../docs/adr/0029-automatic-release-on-main.md).

## Dependencies
REL-01 (version 0.1.0, release notes), ADR-0029 Accepted, the owner's two ruleset changes
(`docs/github-setup.md`).

## Acceptance criteria
- [x] CI computes the version from Cargo.toml and the `v*` tags, and builds the MSI with it on a
      push to `main` (`scripts/release/version.py`, self-test in CI).
- [x] A release job, after every other job, tags the pushed commit and publishes the MSI, its
      SHA-256 and its tables. It is a pre-release marked preview below 1.0.0, with notes in
      English and Spanish (`scripts/release/publish.sh`).
- [x] `scripts/git/release.sh`: one owner command that opens and merges the `dev` → `main` PR.
- [x] The first push to `main` publishes 0.1.0: run 49112154127 on 089f679, all five jobs pass;
      pre-release `v0.1.0` with the MSI, its SHA-256 (checked) and its tables.

## Definition of Done
See `AGENTS.md` → Definition of Done.
