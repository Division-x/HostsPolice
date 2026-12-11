# ADR-0023: Hosts writer: location, channel, operations, write sequence, backups

- **Status:** Accepted (owner, 2026-12-10)
- **Date:** 2026-12-10
- **Decision owner:** project owner
- **Related requirements:** F-32, F-33, F-34, F-35, R-05, R-07, R-09, OD-15, OD-16, OD-17, OD-18, OD-20
- **Related experiments / work items:** FX-21, FX-22, FX-23, WRT-00, WRT-01, CORE-04, AGT-04, LAB-012; threat model T3, T12
- **Supersedes:** —
- **Superseded by:** [ADR-0024](0024-writer-descriptor-write-back.md) (in part: the call that writes the descriptor back in rule 4 step 7)

## Context
ADR-0016 rule 4 fixes the shape of the writer: a separate executable started by the agent through
UAC for one save, then it exits; it accepts typed operations (new content plus the hash of the
content it replaces), never paths or commands, and backs up before writing (security invariants 5
and 7). It is the only elevated code in the product, so every detail of it is a privilege
question (T3). The owner decided where it runs from before the installer (OD-15), where backups go
(OD-16), that the editor restores backups through it (OD-17), that standard users save with an
administrator's credentials (OD-18), and that it flushes the DNS cache once after a successful
save (OD-20).

Three lab experiments on build 26300.10248 settle what the writer can rely on:

- **FX-21** (C-49, C-50, C-51, C-10): `ReplaceFileW` keeps attributes but **not** the security
  descriptor (the owner becomes Administrators, the group and an explicit ACE change); writing
  the original owner, group and DACL back restores it exactly. In-place writes keep everything but
  are not atomic. Both refuse a read-only `hosts`. A brief sharing violation (error 32) can follow
  a write. The DNS Client re-reads `hosts` within milliseconds in every common encoding. A hard
  link and a reparse point are visible by handle. Defender flagged one entry
  (`SettingsModifier:Win32/PossibleHostsFileHijack`) without reverting it.
- **FX-22** (C-53): `ShellExecuteExW` "runas" from the agent's limited token, a pipe the agent
  serves with a SYSTEM + Administrators DACL and `FILE_FLAG_FIRST_PIPE_INSTANCE`, the client PID
  checked against the started process and the server PID against the writer's parent: content
  delivered for an administrator and a standard user, same-user and squatter negatives refused.
  UAC shows the same prompt for a user-writable writer; only the agent's own level-based
  protected-path check refuses it.
- **FX-23** (C-52): `%SystemRoot%\System32\ipconfig.exe /flushdns` from the elevated token is the
  documented flush and the only resolver effect; `DnsFlushResolverCache` reports success without
  flushing from a limited token.

## Decision

### 1. Executable and location (OD-15)
- One binary, `hostspd-writer.exe`, with no window and no console output. It reads **no
  arguments**, no environment variable and no configuration: every path it uses comes from the
  system (`GetSystemDirectoryW`, the known folder `FOLDERID_ProgramData`).
- Until the installer (Phase 4) it lives in `C:\Program Files\hostspd\`, created by hand on the
  lab. The agent finds it at `<FOLDERID_ProgramFiles>\hostspd\hostspd-writer.exe`; the path is not
  a setting.
- Right before **every** elevation the agent runs the level-based protected-path check of FX-22
  on that path: every level from the file up to the volume root is owned by SYSTEM,
  Administrators or TrustedInstaller, and no other SID holds, on the file, any write-type right;
  on its folder, add file, add folder, delete, `WRITE_DAC` or `WRITE_OWNER`; on the folders above,
  delete, delete child, `WRITE_DAC` or `WRITE_OWNER`. A level that is a reparse point fails the
  check. On failure the agent does not elevate and tells the user why (the writer is not in a
  protected folder). There is no override.
- The writer's first call is `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`. It links
  the C runtime statically (WIN-02) and imports only system DLLs. Static imports are resolved
  before `main`, so the protected folder, not that call, is what stops a planted DLL next to the
  binary.

### 2. Elevation and channel (FX-22)
- **Agent.**
  1. Creates `\\.\pipe\hostspd-writer-<agent PID>` with `FILE_FLAG_FIRST_PIPE_INSTANCE`,
     `PIPE_REJECT_REMOTE_CLIENTS`, one instance, byte mode, and the DACL
     `D:P(A;;GA;;;SY)(A;;GA;;;BA)`. If creation fails, something already holds the name: the
     agent treats it as an attack, does not elevate and says so.
  2. Starts the writer with `ShellExecuteExW`, verb `runas`, no parameters,
     `SEE_MASK_NOCLOSEPROCESS`. `ERROR_CANCELLED` (1223) is the user's No: nothing happens and
     the editor keeps the unsaved edits.
  3. Keeps the returned process handle open until the session ends, so the PID cannot be reused,
     and accepts the first client only if `GetNamedPipeClientProcessId` is that process's PID and
     the client's image path (`QueryFullProcessImageNameW`) is the path it checked. Anything else:
     disconnect, terminate the started process, report.
  4. Waits at most 30 s for the client after `ShellExecuteExW` returns.
- **Writer.**
  1. Finds its parent PID (`CreateToolhelp32Snapshot`), opens it, and checks that the parent was
     created before itself (`GetProcessTimes`), so a reused PID is refused.
  2. Opens `\\.\pipe\hostspd-writer-<parent PID>` (waits at most 10 s) and accepts it only if
     `GetNamedPipeServerProcessId` is the parent PID. Otherwise it exits without reading.
  3. Reads only the frames below. It never receives a path, a file name or a command.
- The elevated parent is the agent for consent (administrator) and credential (standard user,
  OD-18) prompts alike (FX-22). This is an observation of build 26300.10248, not a documented
  contract: WRT-01 checks it again, and the writer's parent check refuses the session if it ever
  stops being true.

### 3. Messages, operations and results
- **Place.** The module `hostspd_core::writer`: frames, operations, result codes, backup
  identifiers and the retention rule. Std only, no `unsafe`, tested and fuzzed on Linux like
  `hostspd_core::ipc` (ADR-0020). It is a separate protocol from the agent–service one.
- **Frame.** `version: u8 | kind: u8 | len: u32 little-endian | body`. Version `1`; any other
  version, an unknown kind, a kind in the wrong direction (agent → writer `0x80`..; writer →
  agent below `0x80`), a body larger than its kind's limit (judged from the header alone), a
  truncated or malformed body, or bytes left over is rejected: the writer answers
  `Result(Rejected)` and exits.
- **Content limit:** 4 MiB. Larger content is refused by the agent before elevating and by the
  writer from the header.
- **Agent → writer** (exactly one operation per elevation, except `ListBackups`, which may be
  followed by one `Restore`):

  | Kind | Operation | Body |
  |---|---|---|
  | `0x80` | `Save { expected, content }` | `expected`: 32-byte SHA-256 of the `hosts` bytes the editor loaded; `content`: the new bytes, ≤ 4 MiB |
  | `0x81` | `ListBackups` | empty |
  | `0x82` | `Restore { backup, expected }` | `backup`: `u64` backup identifier from `Backups`; `expected`: as in `Save` |

- **Writer → agent:**

  | Kind | Message | Body |
  |---|---|---|
  | `0x01` | `Backups { entries }` | count `u8` (≤ 20), each: `id u64`, `size u32`, `sha256 [32]` |
  | `0x02` | `Result { code, detail }` | `code u8`, `detail u32` (the Win32 error or exit code, or 0) |

- **Result codes.** One per operation; when several apply, the first in this list wins. The
  agent shows each with its own text (EN/ES); unknown codes are shown as a failure, never as
  success.

  | Code | Meaning | `hosts` |
  |---|---|---|
  | `Rejected` | protocol error, oversize content, unknown backup identifier | unchanged |
  | `Unsafe` | `hosts`, `etc` or the backup folder failed a check of rule 4 or 5 | unchanged |
  | `ReadOnly` | `hosts` has the read-only attribute; the writer does not clear it | unchanged |
  | `Conflict` | the current bytes' hash is not `expected` (F-35); the agent re-reads and shows the external change | unchanged |
  | `BackupFailed` | the backup could not be written and flushed | unchanged |
  | `WriteFailed` | the replace failed after retries (`detail`: Win32 error) | unchanged |
  | `VerifyFailed` | the bytes read back are not the bytes sent; the agent offers the new backup | **changed** |
  | `SecurityNotRestored` | content saved and verified, the original owner, group or DACL could not be written back (`detail`) | changed |
  | `ChangedAfterSave` | content verified, then different or gone within the watch window (T12: Defender or another program) | changed, then changed again |
  | `FlushFailed` | saved and verified; `ipconfig` exited non-zero (`detail`: exit code) | changed |
  | `Saved` | saved, verified, descriptor restored, flushed, unchanged through the watch window | changed |

- If the writer exits without a `Result`, the agent reports the save as failed with an unknown
  outcome and re-reads `hosts`.

### 4. Write sequence (`Save` and `Restore`)
1. **Path.** `hosts` is `<GetSystemDirectoryW>\drivers\etc\hosts`. If
   `HKLM\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\DataBasePath` is not the default
   `%SystemRoot%\System32\drivers\etc`, the writer answers `Unsafe` and writes nothing: a moved
   database is not supported.
2. **Open by handle.** `etc` is opened with `FILE_FLAG_OPEN_REPARSE_POINT |
   FILE_FLAG_BACKUP_SEMANTICS` and must not be a reparse point. `hosts` is opened with
   `FILE_FLAG_OPEN_REPARSE_POINT`, `GENERIC_READ | READ_CONTROL`, sharing read and delete only, so
   no other process can write it while the handle is open. Through that handle: not a reparse
   point, `nNumberOfLinks == 1`, `GetFinalPathNameByHandleW` equal to the expected path. Any
   failure: `Unsafe`.
3. **Read and hash under the same handle.** The bytes (at most 4 MiB; larger: `Rejected`), their
   SHA-256, the owner, group and DACL (`GetSecurityInfo`) and the attributes. Read-only:
   `ReadOnly`. Hash differs from `expected`: `Conflict`.
4. **Backup** of the bytes just read (rule 5), written and flushed before anything else changes.
   Failure: `BackupFailed`.
5. **Temporary file** in `etc`: `CREATE_NEW`, a random name (`hosts.hostspd-<16 hex>.tmp`),
   checked by handle (not a reparse point, one link, final path in `etc`), the content written,
   `FlushFileBuffers`.
6. **Replace.** `ReplaceFileW(hosts, temp, no backup name, 0)`, keeping the step-2 handle open.
   Error 32 is retried up to 5 times, 300 ms apart (FX-21). Other errors, or the retries spent:
   the temporary file is deleted, `WriteFailed`.
7. **Descriptor.** The new `hosts` is opened by handle (`WRITE_OWNER | WRITE_DAC`, reparse and
   link checks again) and the owner, group and DACL read in step 3 are written back with
   `SetSecurityInfo`, so it ends exactly as before (FX-21 `replace+sd`). If setting the owner to
   SYSTEM needs `SeRestorePrivilege`, the writer enables it for that call only and disables it
   after. Failure: `SecurityNotRestored` (the rights are close to the original; the file works).
8. **Verify.** The new `hosts` is read by handle and its SHA-256 compared with the content's.
   Different: `VerifyFailed`.
9. **Flush (OD-20, F-34).** `%SystemRoot%\System32\ipconfig.exe /flushdns`, the path built from
   `GetSystemDirectoryW`, started once with `std::process::Command` (no `PATH` search, no shell).
   Non-zero exit: `FlushFailed`. Never `DnsFlushResolverCache`. Not run when any earlier step
   failed.
10. **Watch window (T12).** After 5 s, `hosts` is read by handle again. Missing or different:
    `ChangedAfterSave`. The writer then exits.

`Restore` is the same sequence with the backup's bytes as the content, read by handle from the
backup folder (rule 5's checks), after the same `expected` check on the current file. The current
file is itself backed up first, so a restore can be undone.

### 5. Backups (OD-16, F-33)
- **Folder:** `<FOLDERID_ProgramData>\hostspd\backups\`. The writer creates missing levels with
  the protected DACL `D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)`. A level that already exists must
  pass the same level-based check as rule 1 (owner SYSTEM, Administrators or TrustedInstaller; no
  write-type right for anyone else; not a reparse point), because a standard user can create
  folders in `ProgramData` and could otherwise point the elevated writer somewhere else. A level
  that fails is never deleted, re-owned or re-ACLed: the writer answers `Unsafe` and writes
  nothing.
- **Names:** `hosts-<id>.bak`, where `id` is the UTC time in milliseconds since the Unix epoch,
  printed as 13+ decimal digits. The writer creates the name itself (`CREATE_NEW`; an existing
  name is `BackupFailed`). Only names of exactly that form are listed, restored or deleted; the
  identifier on the wire is the `u64`, never a name or path.
- **Content:** the raw bytes read in step 3, `FlushFileBuffers` before the replace.
- **Retention:** after the backup is flushed, the backups beyond the newest 20 are deleted, each
  opened by handle with `FILE_FLAG_OPEN_REPARSE_POINT` and checked (no reparse point, one link)
  before `FILE_FLAG_DELETE_ON_CLOSE`. Retention failures do not stop the save.
- Backups hold `hosts` content outside `hosts` itself; this is the owner's decision (OD-16) and
  the folder is readable only by SYSTEM and Administrators. Nothing else the writer does persists
  anything: no log file, no event log entry, no registry value. Results travel only on the pipe
  (ADR-0012, invariant 6).

### 6. Defender (T12)
The writer does not query Defender and does not change its configuration or exclusions. It
detects a revert or quarantine only through the watch window (`ChangedAfterSave`). A detection
that leaves the file in place, as FX-21 saw, is not visible to the writer: the agent's save
result says that Defender may flag entries that block Microsoft names, and links nothing else.

### 7. Hashing
SHA-256 through CNG (`BCryptHash` with `BCRYPT_SHA256_ALG_HANDLE`) in `hostspd-win`, used by the
writer and by the agent over the exact bytes CORE-04's model was parsed from. No new crate.

### 8. Crates and `unsafe` (ADR-0011)
- **`crates/writer`** (`hostspd-writer`), a new binary crate: the sequence of rules 2–5 in safe
  code, the workspace `unsafe_code = "forbid"` unchanged. Off Windows `main` returns an error, as
  `hostspd-service` does; its decision logic (result precedence, retention, name parsing) is in
  `hostspd_core::writer` and tested on Linux.
- **`hostspd_win::writer`** (feature `writer`, `#[allow(unsafe_code)]`, every block with a
  `// SAFETY:` comment): handle-based file checks, security descriptors, `ReplaceFileW`, the
  backup folder, the pipe client, the parent checks, `SetDefaultDllDirectories`, CNG.
- **`hostspd_win::ui`** (the agent's existing feature) gains the agent side: the protected-path
  check, the pipe server, `ShellExecuteExW` and the client checks.
- New `windows-sys` features (declarations only, same pinned crate, no new crate in the tree):
  `Win32_Security_Cryptography`, `Win32_System_Diagnostics_ToolHelp`,
  `Win32_System_LibraryLoader` for the writer; `Win32_UI_Shell` (already in `ui`) for
  `ShellExecuteExW` and known folders. No ADR-0010 review is needed because no crate is added.
- `crates/writer/` joins `.github/CODEOWNERS` with the writer and updater line already there.

## Alternatives
| Alternative | Why not |
|---|---|
| In-place write (truncate and write) | Keeps the descriptor and file ID (FX-21) but is not atomic: a crash mid-write leaves a truncated `hosts`. Chosen instead: `ReplaceFileW` plus the descriptor written back, which FX-21 showed restores it exactly |
| `MoveFileExW(REPLACE_EXISTING)` | Changes the descriptor like `ReplaceFileW` and refuses a hidden file (FX-21) |
| `ReplaceFileW` without writing the descriptor back | Leaves the elevated user's owner, group and an explicit ACE on a system file (FX-21, C-49 refuted) |
| Clearing the read-only attribute to save | Silently undoes a choice someone made; the user is told instead |
| Content by command line, temporary file or stdin | A path or command from a less privileged caller (invariant 5); stdin does not survive `runas` (PLAN-03) |
| A writer that serves the pipe | The elevated side would have to trust whoever connects; with the agent serving, both ends check each other by PID (FX-22) |
| Writer in a user-writable folder, signed and checked by signature | No signing exists before Phase 4 (OD-15); UAC does not tell the folders apart for an unsigned writer (FX-22) |
| `DnsFlushResolverCache` or `MSFT_DNSClientCache.Clear` | Undocumented and falsely successful, or no checkable result (FX-23) |
| No flush | New entries work without one (C-50), but names already cached from the network keep their old answer until they expire; F-34 asks for the flush |
| Query Defender (WMI `MSFT_MpThreat`, event 1116) after a save | COM/WMI or event-log code in the elevated process for a message the agent can give anyway; reconsider if Defender starts reverting writes |
| `sha2` crate in `hostspd-core` | A new dependency (ADR-0010) for what CNG already does on the only platform that writes |
| Agent lists backups itself | The folder is readable only by SYSTEM and Administrators (OD-16); the list comes from the elevated writer, in the same elevation as the restore |
| Backups next to `hosts` in `etc` | Mixes product files into a system folder; OD-16 chose `ProgramData` |

## Evidence
- LAB✓ [FX-21](../../experiments/FX-21/README.md): write methods, descriptor, attributes,
  sharing violations, pickup, encodings, limits, hard links, reparse points, Defender (C-49,
  C-50, C-51, C-10).
- LAB✓ [FX-22](../../experiments/FX-22/README.md): `runas`, prompts, pipe DACL, first instance,
  PID checks both ways, squatter and same-user negatives, protected-path check (C-53).
- LAB✓ [FX-23](../../experiments/FX-23/README.md): flush methods by token (C-52).
- DOC: `ReplaceFileW`, `GetFinalPathNameByHandleW`, `FILE_FLAG_OPEN_REPARSE_POINT`,
  `SetDefaultDllDirectories`, `BCryptHash` with the SHA-256 pseudo-handle, `ShellExecuteExW`
  behave as documented.
- HYP (checked in WRT-01, rule "Validation requirements"): `ReplaceFileW` succeeds while the writer
  holds `hosts` open with read and delete sharing; writing owner SYSTEM back from a UAC-elevated
  token; the parent-PID result under both prompts with the real writer; the `ProgramData` checks
  against a folder a standard user created first.

## Consequences
- Each save and each restore asks for UAC once. A standard user needs an administrator's
  credentials (OD-18) and sees every local administrator in the prompt (FX-22).
- The prompt says "unknown publisher" until the writer is signed (Phase 4).
- No user can use the editor before the installer: the writer is placed by hand on the lab
  (OD-15). Phase 3 is validated on the lab only.
- The file ID of `hosts` changes on every save (any replace gives a new one); its content,
  attributes and descriptor do not.
- A Defender detection that leaves the file in place is not reported as such.
- The writer stays alive for about 5 s after the write (watch window), and during a restore
  while the user picks a backup (at most 5 minutes without a frame, then it exits).
- One new binary crate; `hostspd-win` grows a `writer` feature and agent-side functions.

## Security implications
- **Trust boundary:** the pipe between the agent (user, limited) and the writer (elevated). Only
  the agent's started process can connect, only the agent's PID can serve, and the content is
  the only input: bytes, a hash and a `u64`. No path, name, command, flag or setting crosses.
- **What a malicious same-user process can do:** start its own writer (UAC asks the user; the
  writer then refuses any pipe not served by its parent and writes only `hosts` with what that
  parent sends, which the user approved), or squat the pipe name (the agent refuses to elevate).
  It cannot connect to the agent's pipe (DACL) or replace the writer (protected folder).
- **Arbitrary write as administrator:** prevented by fixed system paths, handle-based reparse and
  link checks on `etc`, `hosts`, the temporary file and every backup level, and by refusing a
  backup folder someone else created.
- **Privileges:** the writer holds the elevated token for one operation and exits; it enables
  `SeRestorePrivilege` only for the owner write-back, if at all.
- **Privacy:** nothing logged; backups only in the protected folder (ADR-0012, OD-16).
- **Invariant 1:** the flush is the product's only resolver effect, done by the writer after a
  user's verified save (OD-20); the monitor still never flushes or resolves.
- **Invariant 7:** `hosts` is written only after an explicit save or restore in the agent, the
  hash check, and a flushed backup.

## Validation requirements
Before Accepted: owner review of this text. The ADR states FX-21..FX-23's results; nothing here is
accepted on research reports.

WRT-01 then shows on the lab, with negative tests, before it is Done: wrong hash → `Conflict`, no
backup, no write; reparse point on `etc`, extra hard link on `hosts`, read-only `hosts`, a
pre-created `ProgramData\hostspd` owned by a standard user → refused, nothing written; the
descriptor identical after a save; a change during the watch window → `ChangedAfterSave`; backup
present before the replace and only 20 kept; flush only after a verified write; the parent-PID
checks under both prompts; and the four HYP rows above. If one of them does not hold, WRT-01 stops
and this ADR is reopened.

## Conditions for reconsideration
- A Windows build where `ReplaceFileW` plus the descriptor write-back does not restore `hosts`
  exactly, or where the elevated writer's parent is not the agent.
- Defender starting to revert or quarantine `hosts` writes (C-10).
- A signed writer or the installer (Phase 4) changing where the writer lives or how the agent
  trusts it.
- Users needing `hosts` files over 4 MiB, a moved `DataBasePath`, or backups outside OD-16.
