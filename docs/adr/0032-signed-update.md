# ADR-0032: Signed update from the tray menu ("Update")

- **Status:** Accepted (project owner, 2026-12-13)
- **Date:** 2026-12-13
- **Decision owner:** project owner (Accepted needs the project owner)
- **Related requirements:** OD-21, OD-26, invariant 8, invariant 5
- **Related experiments / work items:** UPD-01, UPD-00, WRT-01, REL-02
- **Supersedes:** ADR-0028 §4's last sentence ("it does not install anything") and §6 ("Nothing
  downloaded or run"). It amends ADR-0023 §3 with one more writer operation. ADR-0028's check,
  request and off switch stay as they are.
- **Superseded by:** —

## Context
The owner, 2026-12-13: having to download and install a new MSI by hand for every release is not
acceptable. HostsPolice must update itself from a button, **Update**, in the tray menu (OD-26).
This brings forward the signed updates that the roadmap had kept for Phase 5. Invariant 8 still
holds: nothing downloaded runs with privileges unless its authenticity was verified against a key
the app ships with. The MSI is not Authenticode-signed (F-47), so authenticity comes from the
project's own key.

## Decision
### 1. Release signature
- **Key and algorithm.** One ECDSA P-256 key pair, the project's release key, with SHA-256.
  Windows' CNG verifies it (`BCryptVerifySignature`), so no new crate is needed.
- **Private key.** It lives only in the repository secret `RELEASE_SIGNING_KEY`, written once by
  the owner, and in the owner's own offline copy.
- **Public key.** It is a constant in `hostspd_core::update` and a PEM file,
  `installer/release-signing.pub.pem`.
- **What is signed.** The release job (ADR-0029) signs a manifest whose bytes are exactly:
  ```
  HostsPolice update 1
  version X.Y.Z
  sha256 <MSI's SHA-256, 64 lowercase hex>
  ```
- **Published.** The signature is published next to the MSI as `HostsPolice-X.Y.Z-x64.msi.sig`:
  64 bytes, `r || s`, big-endian.
- **Self-check.** Before publishing, the job verifies the signature against the committed public
  key, so a secret that does not match the key the app ships fails the release.
- **No secret, no release.** The release fails without the secret: there is no unsigned release.

### 2. The agent: Update
- **Button.** When ADR-0028's check finds a higher version X, the tray menu shows "HostsPolice X is
  available" with an **Update** button ("Actualizar"). A link to the release notes stays.
- **Download.**
  - The agent downloads `https://github.com/Division-x/HostsPolice/releases/download/vX/HostsPolice-X-x64.msi`
    and its `.sig` through WinHTTP. The URL is built from the constant base and the parsed
    version only.
  - It follows at most 3 redirects, HTTPS only, and only to `github.com` and hosts ending in
    `.githubusercontent.com`.
  - The MSI is read up to 32 MiB, and the signature must be exactly 64 bytes.
- **Agent's own check.** The agent verifies the signature itself, before asking for elevation, so
  a bad file never brings up UAC.
- **Steps shown.** The menu shows the steps: downloading, waiting for approval, installing.
  - A failure is shown with its reason, and the link to the release page stays.
  - The user's No to UAC cancels, and nothing changes.

### 3. The writer: `InstallUpdate` (amends ADR-0023 §3)
- **Channel.** One more operation over the same elevation, pipe and checks as `Save`:

  | Kind | Operation | Body |
  |---|---|---|
  | `0x83` | `InstallUpdate { version, signature, msi }` | `version`: three `u32`; `signature`: 64 bytes; `msi`: the package bytes, ≤ 32 MiB |

- **Checks, in this order.** The writer does not trust the agent's own check.
  1. It hashes the bytes it received.
  2. It builds the manifest from `version` and that hash, and verifies `signature` against the
     public key compiled into the writer.
  3. It requires `version` to be higher than its own version, which is the installed version.
     This refuses replays and downgrades.
- **Install.**
  - It writes the bytes to `%ProgramData%\hostspd\update\HostsPolice-X.Y.Z-x64.msi`. The folder is
    created with the protected DACL of ADR-0025 §4, owned by Administrators, and checked like the
    backup folder (ADR-0023 rule 5). Earlier files in it are deleted first.
  - It starts `%SystemRoot%\System32\msiexec.exe /i "<that file>" /qn /norestart`, with fixed
    arguments and no input from the agent beyond the checked version.
  - It answers `Result(UpdateStarted)` and exits at once. It does not wait for msiexec, so its own
    executable is not in use when msiexec replaces it.
- **Result codes.** `Rejected` covers a protocol error, size or version. Then `BadSignature`,
  `Unsafe` (folder checks), `WriteFailed`, `StartFailed` (`detail`: Win32 error) and
  `UpdateStarted`.
- **What follows.** The upgrade itself is ADR-0025's major upgrade.
  - Running agents restart into the new version on their own (ADR-0027).
  - ADR-0031's choice is kept.
  - The agent that asked shows "installing" until it is replaced. If it is still the old version
    after 5 minutes, it shows that the update failed.

### 4. Unchanged
- ADR-0028's once-a-day check, its request and its off switch stay. With the check off, there is
  no notice and so no Update button.
- Nothing is downloaded without the user's click, and nothing is installed without the user's
  approval in UAC.

## Alternatives
- **Authenticode signing with a purchased certificate:** cost and identity checks, and it is the
  OS's trust, not the app's. Kept as F-47's later work; both can coexist.
- **The elevated writer downloads:** network access in an elevated process. Refused; the
  unprivileged agent downloads, and the writer only verifies.
- **Install without asking:** the owner chose a button.
- **A new elevated binary instead of a writer operation:** a second protected executable with the
  same channel code. The writer already has the protected path, the elevation and the checked
  channel.
- **Ed25519:** not in CNG, so it needs a crate (ADR-0010). P-256 is.

## Consequences
- Every release after this one can be installed from the menu.
- Versions up to 0.1.2 have no button: users install the first version that has it by hand,
  once.
- Losing the private key means the next release must be installed by hand once, with a new key.
  The owner keeps an offline copy.
- The release job needs the secret before the next merge into `main`.

## Security implications
- Invariant 8: the elevated writer verifies the project's signature over the exact bytes it
  installs, against a key compiled into it, and refuses older or equal versions.
- Invariant 5: the writer still takes typed operations only. It gets no path, URL or command line,
  and the msiexec command is fixed.
- The download runs as the user. A tampered download fails the signature check in the agent and
  again in the writer.
- The package is written to an administrators-only folder before msiexec reads it, so a user
  cannot swap it in between.
- The private key is a GitHub secret. Someone who can change the release workflow could sign, but
  that already needs write access to `main` through a pull request (ruleset `protect-main`).

## Validation requirements
UPD-01's lab run passes:
- with version N installed and a signed N+1 published, Update downloads, asks UAC, installs, and
  the agent comes back as N+1, for an administrator and for a standard user with an
  administrator's credentials;
- a package with a wrong signature, a lower or equal version, or the user's No to UAC changes
  nothing.

Unit tests:
- the manifest, the frame and the version rule;
- the signature against fixed test vectors, on Windows;
- negative tests for every refusal.
