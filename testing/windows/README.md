# Windows lab testing

How to run anything on Windows: [docs/lab/windows-lab.md](../../docs/lab/windows-lab.md) (access,
lock, recovery). Experiment protocol: [experiments/README.md](../../experiments/README.md).

Conventions for scripts added here:

- PowerShell 5.1-compatible (`powershell.exe` over SSH) unless the script says otherwise.
- Work directory on the lab: `C:\AgentLab\Workspace\hostspd\<ITEM-ID>\`.
- Every script that changes state has a paired `Undo-*.ps1` (or `-Undo` switch). Run it
  automatically in a `finally` block, and make it verify the restored state.
- ETW session names start with `hostspd-`.
- No native Rust builds on the lab until LAB-002 is done.

Checks that need a dedicated Windows **desktop** machine (not GitHub runners): every FX
experiment, ETW semantics, attribution, privilege tests, tray/notifications, DND, session/power
events, installer, performance and soak tests.
