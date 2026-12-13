# Windows laboratory

The Windows lab is where Windows behaviour gets established: ETW, the DNS Client service, hosts
resolution, attribution, privileges, native builds. This file holds the **public** part: what the
lab is, its limits, and the procedures every agent follows.

> **Connection details are not in this repository.** Addresses, account names, machine identity,
> SSH host key, token handling and the unsanitized discovery evidence live in
> `docs/lab/private/` (git-ignored, kept only on the owner's workstation). Never copy anything
> from there into a tracked file. `<LAB_ROOT>` below is the lab work root defined there.

> **Read this first.** The lab is **not** a disposable VM. It is a physical laptop whose MCP
> server runs as an existing interactive user account. It has **no snapshots and no restore
> points**. Treat every change as manual-rollback-only and keep changes small, recorded and
> reversible.

## 1. Access paths

| Path | Identity on Windows | Verified |
|---|---|---|
| MCP (`windows-lab`), HTTP on Linux loopback → SSH local forward → Windows loopback | Interactive user, **elevated** | Yes (bearer auth enforced, bad Host rejected, no CORS grant, 21 tools) |
| SSH (`ssh winlab`) | Dedicated lab account, administrator token | Yes, host key pinned |
| SCP | Same as SSH | Round trip byte-exact (CRLF + UTF-8 preserved) |

The MCP server needs `Authorization: Bearer <token>` and does not support OAuth. The project
[`/.mcp.json`](../../.mcp.json) reads it from `WINLAB_MCP_TOKEN` and holds no secret. Fetch the
token only over the verified SSH connection, straight into the environment, CR stripped, never
into a file or shell trace.

Access is kept by [`scripts/lab/winlab.sh`](../../scripts/lab/winlab.sh) (owner decision
2026-12-05: this machine exists only for this project, so access must not be lost):

| Command | What it does |
|---|---|
| `winlab.sh run <agent-cli> [args]` | Start the agent CLI with the **current** token fetched over SSH in its environment (tunnel ensured). Use it for every session: a session started without the variable sends an empty bearer and gets HTTP 401 |
| `winlab.sh check` | Tunnel listening, 401 without a token, tools listed with the current token |
| `winlab.sh rotate` | New random token on the lab ([`Rotate-McpToken.ps1`](../../scripts/lab/Rotate-McpToken.ps1)): checks health first, writes the key in place, restarts the server, verifies new token = 200 and old/no token = 401, otherwise **rolls back automatically**. SSH is never touched. Running sessions keep the old token: restart them with `winlab.sh run` |
| `winlab.sh install-tunnel` | Install [`windows-lab-tunnel.service`](../../scripts/lab/windows-lab-tunnel.service) (systemd --user, `Restart=always`) and replace a hand-started forward |

[`scripts/lab/mcp_call.py`](../../scripts/lab/mcp_call.py) fetches the current token over SSH
when the variable is unset, so it keeps working after a rotation. SSH (key auth, pinned host
key) is the recovery path for everything else; nothing here changes it.

## 2. Inventory (public subset)

| Item | Value |
|---|---|
| OS | Windows 11 **Home**, DisplayVersion **26H2**, build **26300.9974**, x64; updated itself to **26300.10248** by 2026-12-09, validated by [FX-20](../../experiments/FX-20/README.md). Registry `ProductName` says "Windows 10 Home" (known quirk) |
| Machine | Physical laptop, 4C/8T, 16 GB, VBS/Hyper-V on (`HypervisorPresent=True` does not mean VM). UI locale Spanish |
| PowerShell | Windows PowerShell 5.1 over SSH; PowerShell 7 via MCP |
| Rust / MSVC / Windows SDK | Rust 1.99.1, default host `x86_64-pc-windows-msvc` (the `-gnu` toolchain is still installed); VS Build Tools 2022 17.14 with MSVC 14.44 and Windows SDK 10.0.26100 (LAB-002, §10). WPT absent |
| Other tools | git, Python, Zig, Sysinternals, built-in `wpr`, `logman`, `tracerpt`, `wevtutil`, `nslookup`, `Resolve-DnsName` |
| ETW provider | `Microsoft-Windows-DNS-Client` present (schema: [FX-01](../../experiments/FX-01/README.md)); Operational channel disabled |
| Active ETW sessions | About 40 system sessions; they count against session and provider limits |
| DNS Client | `Dnscache` running. One Wi-Fi adapter with a LAN DNS server. Built-in DoH list present, auto-upgrade off |
| hosts | **No active entries**; baseline SHA-256 in the private notes |
| Defender | Real-time on, **Tamper Protection on** (HostsFileHijack detection matters for hosts edits) |
| UAC | Enabled, default admin prompt |
| Test identities | `hostspd-user-a`, `hostspd-user-b`: standard local users, created 2026-12-08 (LAB-002, §9) |
| Snapshots / restore points | **None** |

## 3. MCP tools

21 tools: `App`, `Click`, `Clipboard`, `ControlStatus`, `DisplayInventory`, `FileSystem`, `Move`,
`MultiEdit`, `MultiSelect`, `Notification`, `PowerShell`, `Process`, `Registry`, `Scrape`,
`Screenshot`, `Scroll`, `Shortcut`, `Snapshot`, `Type`, `Wait`, `WaitFor`. Desktop tools act on a
real person's desktop: use them only when a task needs UI and release control when done.

## 4. Capability matrix

| Capability | Status | Notes |
|---|---|---|
| MCP connectivity / admin execution / PowerShell | Verified | |
| File transfer | Verified (SCP, MCP FileSystem) | SFTP not exercised |
| ETW provider listing | Verified | Real-time sessions not yet exercised by us |
| Native Rust build | Verified (MSVC host, 2026-12-08): workspace fmt, clippy, release build, 91 tests | LAB-002, §10 |
| Second interactive user | Two standard accounts with profiles; console sign-in not exercised | LAB-002, §9 |
| RDP | **Impossible** (Windows 11 Home) | |
| Other Windows versions | Not needed | Matrix is Windows 11 26H2 only (OD-06, ADR-0014) |
| Reboot / recovery | **Unverified** | LAB-001 |
| Snapshots / rollback | **None** | |
| Controlled DNS server (ground truth) | Not available | LAB-003 |

## 5. Lab lock protocol

The lock lives **on the lab**: `<LAB_ROOT>\Workspace\hostspd.lab.lock`. Read-only discovery does
not need it. **Anything that changes state does**: ETW sessions, hosts edits, DNS cache flushes,
installs, accounts, services, settings, reboots.

Acquire (fails if the file exists; `CreateNew` is atomic):

```powershell
$lock='<LAB_ROOT>\Workspace\hostspd.lab.lock'
$info=@{owner='<agent/person>';item='<ITEM-ID>';branch='<branch>';commit='<sha>';started=(Get-Date).ToString('o');expires=(Get-Date).AddHours(2).ToString('o');changes='<what you will modify>'} | ConvertTo-Json -Compress
$fs=[IO.File]::Open($lock,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write); $w=[IO.StreamWriter]::new($fs); $w.Write($info); $w.Close()
```

1. If the lock exists and has not expired, **stop**: "lab busy", check *not executed*.
2. Before modifying anything, record the initial state in the experiment folder (build, hosts
   SHA-256, `logman query -ets`, DNS client settings, anything you will change).
3. Write the cleanup procedure **before** running the procedure.
4. Only start ETW sessions named `hostspd-*`; never stop a session you did not start.
5. Never change the network adapter, firewall, SSH, the MCP task or the lab's config, or anything
   that could cut the agent off without a recovery path.
   Sole exception (owner, 2026-12-05): token rotation through `scripts/lab/winlab.sh rotate`.
6. A procedure that creates an account, service or virtual account also removes its profile
   (`Win32_UserProfile` … `Remove-CimInstance`) and checks it is gone; a profile still loaded
   needs a reboot (LAB-005).
7. Restore, verify against the recorded initial state, then delete the lock. An expired lock may
   be removed only after recording its content and confirming its owner's `hostspd-*` sessions and
   processes are gone.

## 6. Recovery procedures

- **MCP unavailable, tunnel up:** run the lab's restart script over SSH (path in the private notes).
- **Leftover ETW session:** `logman stop hostspd-<name> -ets`.
- **hosts restore:** back up to `<LAB_ROOT>\Backups\hostspd\<EXP>-<timestamp>.hosts` first; restore
  byte-exact, verify the SHA-256 against the baseline, flush the DNS cache.
- **Reboot:** needs the owner's go-ahead and someone at the console (the MCP task waits for logon).
  First run 2026-12-06 (LAB-005, `shutdown /r`): boot time changed and SSH answered afterwards.
  A console session already existed then, so "SSH before logon" and the MCP check remain
  LAB-001 work.
- **SSH down:** only the physical console can recover. Ask the owner.

## 7. Known limitations

- Single build (26H2/26300), Home edition, physical laptop on Wi-Fi with a Public profile.
  Results apply to this build only (ADR-0014, ADR-0015).
- Long benchmarks need AC power.
- The MCP worker is elevated, so "standard user" scenarios need a separate account (LAB-002).
- The MCP bearer token was once printed into an agent session (2026-12-04). Rotate it with
  `scripts/lab/winlab.sh rotate`.

## 8. Procedure for Windows-specific tasks

1. Check for the lock (and read it if present).
2. Acquire it if you will modify anything (§5).
3. Work under `<LAB_ROOT>\Workspace\hostspd\<ITEM-ID>\`.
4. Copy raw evidence back into `experiments/<ID>/raw/`, sanitized (`experiments/README.md`):
   no lab user, account, machine name, address or SID in tracked files.
5. Clean up, verify, release the lock, and report what was and was not executed.

## 9. Test accounts (LAB-002)

Two standard local users exist only for cross-user tests (FX-17, LAB-007) and are used for
nothing else. Owner approval: 2026-12-08.

| Account | Groups | Profile | Password |
|---|---|---|---|
| `hostspd-user-a` | Users only | created | in the private notes, never in this repository |
| `hostspd-user-b` | Users only | created | in the private notes, never in this repository |

**Creation** (lab lock held, elevated PowerShell):
- `New-LocalUser -Name <n> -Password <random 24 chars> -PasswordNeverExpires
  -AccountNeverExpires -UserMayNotChangePassword -Description 'hostspd test identity (LAB-002)'`,
  then `Add-LocalGroupMember` to the built-in Users group (`S-1-5-32-545`) if not already in it.
- Check that neither account is in Administrators (`S-1-5-32-544`).
- First logon without the console: `LogonUser(<n>, '.', <pw>, LOGON32_LOGON_INTERACTIVE)` and
  `LoadUserProfile`, which creates the profile. A scheduled task cannot do it: standard users lack
  the batch logon right (`0xC000015B`), and the lab's policy is not changed for that.
- Passwords travel to the lab in a temporary file that is deleted in the same run; they never
  appear on a command line or in a log.

**Fast User Switching:** done remotely with
[`testing/lab/session.ps1`](../../testing/lab/session.ps1) (LAB-010, 2026-12-10): nobody needs to
be at the console. It needs Sysinternals PsExec (signed by Microsoft) at
`<LAB_ROOT>\Tools\PSTools\PsExec64.exe`, installed 2026-12-10. A new sign-in is typed into
LogonUI by UI Automation, as SYSTEM, on the console session's Winlogon desktop. An existing session
is brought to the console with `WTSConnectSession` as SYSTEM, which needs no password; returning to
the console user's own session works the same way. Sign-out uses `WTSLogoffSession`. Before
LAB-010, the owner signed in at the console by hand. First interactive sign-in of both accounts (Windows' first-run setup): done
2026-12-09 for LAB-007. The same day the owner replaced the random passwords with short ones, for
typing at the console; they are still only in the private notes.

**Removal:**
- sign the account out if it has a session (`WTSLogoffSession`: Windows 11 Home has no `logoff.exe`, LAB-007);
- `Remove-CimInstance` on its `Win32_UserProfile` (removes the profile folder and registry);
- `Remove-LocalUser -Name <n>`;
- check that `C:\Users\<n>` and the `ProfileList` entry are gone.

## 10. Build toolchain (LAB-002)

Installed for the lab account on 2026-12-08, with owner approval:

| Component | Version | Source |
|---|---|---|
| rustup | 1.29.3 | rustup-init, installed 2026-12-05 |
| Rust toolchain | `1.99.1-x86_64-pc-windows-msvc` (default; rustfmt, clippy) | `rustup toolchain install` |
| Rust toolchain | `1.99.1-x86_64-pc-windows-gnu` (kept; also has the `-msvc` target) | installed 2026-12-05 |
| Visual Studio Build Tools 2022 | 17.14.37906.3; components `VC.Tools.x86.x64` (MSVC 14.44.35207) and `Windows11SDK.26100` | `https://aka.ms/vs/17/release/vs_buildtools.exe`, SHA-256 `8AAF70D164808D313EE6226AF5D1E3B2DB43C60BE551BFEB2B70CE139D792C37`, Authenticode valid, signer Microsoft Corporation; the installer was deleted after use |

- Install: `vs_buildtools.exe --quiet --wait --norestart --nocache --add
  Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add
  Microsoft.VisualStudio.Component.Windows11SDK.26100`. It returned 3010 (restart suggested); the
  only pending operations were temporary-file deletions, and builds work without a restart.
- Then `rustup toolchain install 1.99.1-x86_64-pc-windows-msvc --profile minimal --component
  rustfmt,clippy`, `rustup set default-host x86_64-pc-windows-msvc`, `rustup default
  1.99.1-x86_64-pc-windows-msvc`.
- Checked on commit `c216326`: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets
  --locked -- -D warnings`, `cargo build --workspace --release --locked` and `cargo test
  --workspace --locked` (91 passed, 7 ignored) all pass. `poc/ui-slint` builds in release
  (11.5 MB) with no `dlltool` or assembler stand-in.
- With the `-gnu` host, crates that link through `raw-dylib` (`windows-link`) still need `dlltool`,
  even when building for the `-msvc` target, because build scripts are compiled for the host.
  The MSVC host removes that.
- **Uninstall:** `rustup default 1.99.1-x86_64-pc-windows-gnu`, `rustup set default-host
  x86_64-pc-windows-gnu`, `rustup toolchain uninstall 1.99.1-x86_64-pc-windows-msvc`; Build Tools
  through `"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\setup.exe" uninstall
  --installPath "%ProgramFiles(x86)%\Microsoft Visual Studio\2022\BuildTools" --quiet`, then
  the Windows SDK entry in Settings → Apps.

