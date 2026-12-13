# UPD-01: Signed update from the tray menu ("Update")

- **Status:** In progress
- **Owner:** Division-x
- **Type:** Feature / Release / Security

## Objective
Owner, 2026-12-13 (OD-26): an **Update** button in the tray menu that downloads, verifies and
installs the new release, so nobody installs an MSI by hand for every release.
[ADR-0032](../../docs/adr/0032-signed-update.md).

## Dependencies
ADR-0032 Accepted; the owner's release key in the repository secret `RELEASE_SIGNING_KEY`
(public half committed as `installer/release-signing.pub.pem`).

## Acceptance criteria
- [x] The release job signs the manifest and publishes `.msi.sig`. It refuses to publish without
      the secret, or with a key that does not match the committed public key
      (`scripts/release/sign.py`, its self-test in CI; CI's msi job also refuses binaries that
      carry the test key).
- [x] `hostspd_core`: manifest, `InstallUpdate` frame, version rule, unit tests and negative tests
      (`hostspd_core::update`, `hostspd_core::writer`).
- [x] Writer: `InstallUpdate`, with signature (CNG, test vectors), version, protected folder and
      msiexec start; negative tests (`hostspd_win::files::verify_p256`, run on Windows in CI).
- [x] Agent: Update button, download with the redirect allowlist and size limit, its own check,
      the steps shown and failures (EN/ES).
- [ ] Lab: N → N+1 from the button, for an administrator and for a standard user with
      credentials; a bad signature, a lower version and a UAC No change nothing; battery passes.

## Definition of Done
See `AGENTS.md` → Definition of Done.
