# Windows lab testing

How to run anything on Windows: [docs/lab/windows-lab.md](../../docs/lab/windows-lab.md) (access,
lock, recovery). Experiment protocol: [experiments/README.md](../../experiments/README.md).

Conventions for scripts added here:

- PowerShell 5.1-compatible (`powershell.exe` over SSH) unless the script says otherwise.
- Work directory on the lab: `C:\AgentLab\Workspace\hostspd\<ITEM-ID>\`.
- Every script that changes state has a paired `Undo-*.ps1` (or `-Undo` switch). Run it
  automatically in a `finally` block, and make it verify the restored state.
- ETW session names start with `hostspd-`.
- Native builds use the toolchain in [windows-lab §10](../../docs/lab/windows-lab.md#10-build-toolchain-lab-002).

## Building on the lab

With the lock held, in a clean work directory (the battery does the same,
[testing/lab](../lab/README.md)):

```powershell
git init -q src; cd src
git fetch -q <bundle> <ref>; git checkout -q FETCH_HEAD   # the commit travels as a git bundle
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --release --locked
cargo test --workspace --locked
```

`rust-toolchain.toml` selects 1.99.1; with the lab's default host that is
`1.99.1-x86_64-pc-windows-msvc`, the same target CI builds. No Visual Studio developer prompt is
needed: rustc finds MSVC and the SDK by itself.

Checks that need a dedicated Windows **desktop** machine (not GitHub runners): every FX
experiment, ETW semantics, attribution, privilege tests, tray/notifications, DND, session/power
events, installer, performance and soak tests.
