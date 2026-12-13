# ADR-0029: Automatic release on every push to main

- **Status:** Accepted (owner, 2026-12-13)
- **Date:** 2026-12-13
- **Decision owner:** project owner (Accepted needs the project owner)
- **Related requirements:** OD-22, OD-24, F-47, invariant 8
- **Related experiments / work items:** REL-02, REL-01, INS-01
- **Supersedes:** ADR-0025 §1, the sentence "The MSI is built only by CI, on GitHub's Windows
  runner, from a tag"; ADR-0025 §2, the sentence "`ProductCode` is fixed per version in the
  source"
- **Superseded by:** —

## Context
The owner (OD-24, 2026-12-13) wants a release to happen by itself when `dev` reaches `main`,
without manual steps: the version, the tag, the build and the GitHub release.

Until now, ADR-0025 and REL-01's plan had the owner:
1. tag a commit by hand;
2. have CI build from that tag;
3. publish a draft the agent prepared.

Every version also needed a ProductCode line committed by hand. The owner's ruleset reserves
`v*` tags for administrators, and `main` has never received `dev`.

## Decision
1. **Trigger.** Every push to `main` is a release. `main` only receives `dev` through a PR
   (`protect-main`), so a release is the owner's merge of `dev` into `main`.
2. **Version.**
   - It is Cargo.toml's workspace version when that version is above every `vX.Y.Z` tag.
   - Otherwise it is the highest tag's patch plus one.
   - A minor or major step is made by raising Cargo.toml in a PR. Nothing else bumps by hand.
   - CI writes the version into its own checkout before building
     ([`scripts/release/version.py`](../../scripts/release/version.py)). Nothing is committed
     back: `dev` and `main` keep the base version, and the binaries carry the released one.
3. **ProductCode.** A version listed in `installer/product-codes.tsv` keeps its listed code
   (0.0.0, 0.1.0). Any other version gets `UUIDv5(UpgradeCode, "X.Y.Z")`. That code is fixed per
   version and reproducible, as ADR-0025 §2 requires, without a committed line.
4. **Build.** CI's `msi` job builds and checks the MSI as for every PR: two builds with identical
   tables, the ADR-0025 table check, and the install smoke.
5. **Publish.** A `release` job runs only on a push to `main`, after every other job has passed. It
   is the only job with `contents: write`. It runs
   [`scripts/release/publish.sh`](../../scripts/release/publish.sh), which:
   - creates tag `vX.Y.Z` on the pushed commit;
   - creates a GitHub release with the MSI, its SHA-256 and its table dump;
   - refuses a version that is already released.

   Below 1.0.0 the release is a pre-release titled "(preview)" (OD-22).
6. **Notes.**
   - A version with its own `docs/releases/vX.Y.Z.md` uses that file.
   - Any other version uses `docs/releases/preview-notice.md`: the preview warning, how to
     install, and the known limitations, in English and Spanish. GitHub's list of the pull
     requests merged since the last release goes between the two languages.
7. **Repository settings (owner).** Two rulesets change:
   - `release-tags` keeps the bans on updating and deleting `v*` tags, so a release stays where it
     was made. It drops the ban on creating them, so CI's token can create them.
   - `protect-main` stops requiring the PR branch to be up to date. After the first merge commit,
     `main` holds a commit `dev` does not, and `dev`'s linear history cannot take it back.

## Security
- **Nothing downloaded is run.** The update notice (ADR-0028) only links to the release, so
  invariant 8 is unchanged.
- **Unsigned (F-47).** The SHA-256 is published with the MSI.
- **Write access in one job only.** The release job checks out without credentials and has
  `contents: write`. It runs only after the checks pass, and only on `main`, which takes PRs
  only.
- **Tags stay put.** Releases cannot be moved or deleted by anyone without the owner changing
  the ruleset back.

## Consequences
- Releasing is one action: merging `dev` into `main`.
- A push to `main` with no change still makes a new patch release. `main` only takes reviewed
  PRs, so that is a deliberate act.
- Cargo.toml on `dev` says the base version, not the last released one. The released version is
  in the tags and in the binaries.
- `build.ps1`'s check that a tag matches Cargo.toml no longer applies. CI stops building on `v*`
  tags, since tags are now made by the release.

## Validation
- `version.py --self-test` in CI: the base version, patch steps, a raised Cargo.toml, junk tags.
- The first push to `main` releases 0.1.0: no tag exists, and the base is 0.1.0, the LAB-015
  candidate's version.
- A later release installs over 0.1.0 as an upgrade. The ProductCode differs, the UpgradeCode is
  the same, and LAB-014 checks upgrades. A lab run on it is LAB-015's successor's work.
