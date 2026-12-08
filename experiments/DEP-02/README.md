# DEP-02: desktop UI binding, two prototypes on the lab

| Field | Value |
|---|---|
| Experiment ID | DEP-02 |
| Backlog item | [backlog/items/DEP-02.md](../../backlog/items/DEP-02.md) |
| Research question | Which binding draws the agent's tray icon, popup and small windows within P-04, with per-monitor DPI, screen-reader names and keyboard access? |
| Hypothesis | Stated before the runs: plain Win32 and a thin Win32 wrapper cost about the same at idle; they differ in DPI handling, `unsafe` and supply chain |
| Related requirements | P-04, P-05, F-11, F-12, F-30, OD-14 |
| Related ADRs | ADR-0010, ADR-0011, ADR-0018; result proposed as [ADR-0019](../../docs/adr/0019-desktop-ui-binding.md) |
| Related claims | C-40 |
| Git commit | prototypes as committed in this PR (`poc/ui-win32`, `poc/ui-winsafe`) |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64; one 1920×1080 display, 125 % (recommended) |
| Toolchain | Rust 1.99.1, `x86_64-pc-windows-gnu` (the lab has no MSVC) |
| Date / operator | 2026-12-08 / Division-x (agent) |
| Lab lock | taken about 12:40, released about 13:35 (lab time), shared with ART-01, FX-18 and FX-19 |

## Procedure
Two prototypes, outside the product workspace (`poc/ui-win32`, `poc/ui-winsafe`), each with:
- a tray icon (`Shell_NotifyIcon` version 4) with a context menu;
- a popup: topmost tool window, bottom-right, two labels, `Dismiss` and `Mute 15 min`;
- a small history window: list box and `Close`.

The two candidates:
- **A, `windows-sys` 0.59.0:** plain Win32. It declares per-monitor v2 awareness at start
  (`SetProcessDpiAwarenessContext`). On `WM_DPICHANGED` it moves to the suggested rectangle,
  rebuilds the message font for the new DPI and lays out again. Each window logs its DPI.
- **B, `winsafe` 0.0.29:** the crate's `gui` module (`WindowMain`, `WindowModeless`, `Label`,
  `Button`, `ListBox`) and its `Shell_NotifyIcon`. winsafe offers only system DPI awareness
  (`SetProcessDPIAware`).

Both get the same external manifest (Common Controls v6). Lab harness scripts (not committed;
described here) did the following:
- built both prototypes;
- started them in the owner's session through the lab MCP;
- measured idle cost over 300 s: CPU time delta, working set and private bytes from
  `Get-Process`;
- read the window rectangles and their DPI (`GetDpiForWindow`);
- changed the display scale with `SPI_SETLOGICALDPIOVERRIDE` (undocumented, lab harness only);
- read the UI Automation tree with the MCP Snapshot tool;
- sent keys with the MCP Shortcut tool.

## Expected observations
Idle CPU near 0 for both; working set dominated by shared system DLLs. A follows DPI changes; B
is bitmap-scaled by Windows.

## Actual observations
Raw: [`raw/`](raw/) (`idle-*.json`, `logs.txt`, `shots/`, `SHA256SUMS`).

**Idle cost**, 300 s, all three surfaces up:

| Run | A: CPU | A: working set | A: private | B: CPU | B: working set | B: private |
|---|---|---|---|---|---|---|
| clean run 1 | 0 ms | 16.2 MB | 2.25 MB | 0 ms | 16.1 MB | 2.36 MB |
| clean run 2 | 0 ms | 16.2 MB | 2.25 MB | 0 ms | 16.1 MB | 2.39 MB |
| first run (disturbed, see below) | 0 ms | 12.2 MB | 2.56 MB | 15.6 ms (0.005 %) | 11.1 MB | 2.60 MB |

- In the first run, earlier desktop clicks had hidden A's popup and minimized B's window. That
  is why its working set is lower. The clean runs each started from a fresh launch.
- Handles: about 190–200, 3–4 threads.

**Binary size** (release, GNU, not stripped): A 1.25 MB, B 2.41 MB.

**Per-monitor DPI** (`logs.txt`, `shots/`):

| | A, history window | A, popup | B |
|---|---|---|---|
| Change 125 → 100 → 150 → 175 → 125 % while running | `WM_DPICHANGED` each time, DPI 96/144/168/120, relaid out with a crisp font (`shots/dpi*-win32-history.png`) | no `WM_DPICHANGED`, stayed at DPI 120 and its 125 % size (`shots/dpi100-win32-popup.png`) | no message; every window bitmap-stretched by Windows, blurry. At 150 % and 175 % the stretched popup lay partly off screen |
| Started at 150 % | DPI 144 | **DPI 144**, correct size | (not repeated) |

- 200 % is not offered on this 1920×1080 display: 175 % is the maximum.
- So: plain Win32 follows per-monitor DPI changes. A popup that already exists does not; one
  created at show time has the right DPI. winsafe's `gui` sizes everything once from the system
  DPI (`gui::dpi`, `GetDeviceCaps` at start).

**Screen reader names** (MCP Snapshot of the UI Automation tree, 125 %): in both candidates,
buttons and list items carry their visible text as name (`botón "Dismiss"`, `botón "Mute 15 min"`,
`botón "Close"`, `elemento de lista "10:02 example.test 127.0.0.1 Confirmed"`). Windows are named
by their titles (`window "hostspd: hosts answered"`).

**Keyboard** (window brought to the foreground, keys sent by the MCP):

| | A | B |
|---|---|---|
| History: Tab then Enter | `Close` pressed | `Close` pressed |
| Popup: Enter | default button `Dismiss` pressed (`popup command 10`) | nothing: no control had focus |
| Popup: Alt+M (mnemonic) | nothing | nothing |

A needed one change for this: on `WM_ACTIVATE`, focus moves to the first tab stop, as a dialog
does. Alt+M did nothing in either candidate; whether the MCP's key injection or the windows are
the cause was not settled.

**Build and start-up findings:**
- B does not link on the lab's GNU toolchain: `propsys`, `shlwapi` and other import libraries
  are missing (`-lpropsys` not found). It linked after import libraries were generated from
  zig's mingw `.def` files with `zig dlltool`. A links as is (`windows-targets` ships its import
  libraries).
- B does not start without a Common Controls v6 manifest: the loader stops on the missing
  `TaskDialog` export. That left a system error box on the lab (below).
- An external `.exe.manifest` added after a binary's first start was ignored until the binary's
  timestamp changed (manifest lookup is cached per binary).
- B's `WindowModeless` takes its position relative to the parent window, so the first popup was
  off screen. The prototype now sets the position in `WM_CREATE`.

**Dependency review** (`cargo tree`, `cargo deny check` with the repository's `deny.toml`, both
on the msvc target):
- A: `windows-sys` → `windows-targets` → `windows_x86_64_msvc`; deny ok.
- B: `winsafe` alone (no dependencies, no build script); deny ok. About 105,000 lines, 3,400 of
  them containing `unsafe`. B's own code still needed 3 `unsafe` blocks: `raw_copy` of the
  window and icon handles for `NOTIFYICONDATA`.

## Interpretation
- Idle cost does not separate the candidates: both use 0 ms CPU in 300 s and about 2.3 MB
  private. The 16 MB working set is mostly shared system DLLs (Common Controls, theme, GDI) that
  any native window loads.
- What separates them:
  - A handles per-monitor DPI; B cannot without our own FFI.
  - B adds a pre-1.0, single-maintainer crate of about 105,000 lines.
  - B still needs `unsafe` in our code for the tray.
  - B complicates the GNU build.
- Plain Win32 meets the need. ADR-0019 proposes it.
- For AGT-01:
  - create the popup at show time, at the DPI of its monitor;
  - give focus to the first control on activation;
  - embed the manifest.

## Limitations
- One display, one machine. The DPI change was made with an undocumented call (the same path
  the Settings app uses). A second monitor with a different DPI was not available.
- The two clean idle runs used the build from before two later fixes: B's popup position
  (that popup was off screen during those runs) and A's focus on activation. Neither touches the
  idle path, but the numbers are from those builds.
- The prototypes ran elevated, because the MCP session that started them is elevated. The
  product agent runs unelevated (ADR-0016).
- Alt+M not confirmed in either candidate.
- The sources were run through `cargo fmt` after the runs (whitespace only), so the committed
  files do not hash to the binaries in `raw/logs.txt`.
- Heavier toolkits (egui, Slint, Tauri) were not prototyped (ADR-0019, Alternatives).

## Cleanup and rollback
Removed after the runs and checked:
- prototype processes stopped;
- the two tray entries Windows added under `HKCU\Control Panel\NotifyIconSettings` removed;
- display back to 125 %, and the `PerMonitorSettings` key the scale changes created removed
  (it did not exist before);
- build trees and full-screen screenshots deleted from the lab;
- lock released.

**Left on the lab:** one loader error box from B's first start, owned by `csrss`. The elevated
MCP session cannot press its OK button (UIPI). The owner closes it by hand.

## Verdict
**Supported** for build 26300.9974: plain Win32 on `windows-sys` draws the three surfaces at
0 ms idle CPU and about 2.3 MB private memory, with per-monitor DPI, UIA names and Tab/Enter
keyboard access. `winsafe` costs the same at idle and gives less.
