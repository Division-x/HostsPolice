# DEP-02: desktop UI binding, prototypes on the lab

| Field | Value |
|---|---|
| Experiment ID | DEP-02 (runs 1 and 2) |
| Backlog item | [backlog/items/DEP-02.md](../../backlog/items/DEP-02.md) |
| Research question | Which binding draws the agent's tray icon, popup and small windows within P-04 and OD-14, with per-monitor DPI, screen-reader names and keyboard access, and, since run 2, with the owner's design ([docs/design/agent-ui](../../docs/design/agent-ui/README.md))? |
| Hypothesis | Run 1, stated before the run: plain Win32 and a thin Win32 wrapper cost about the same at idle. Run 2, stated before the run: Slint's software renderer can draw the design within 128 MB; a WebView2 UI cannot |
| Related requirements | P-04, P-05, F-11, F-12, F-30, OD-14 |
| Related ADRs | ADR-0010, ADR-0011, ADR-0018; result: [ADR-0019](../../docs/adr/0019-desktop-ui-binding.md) |
| Related claims | C-40 |
| Git commit | prototypes as committed in this PR (`poc/ui-win32`, `poc/ui-winsafe`, `poc/ui-slint`, `poc/ui-webview`) |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64; one 1920×1080 display, 125 % (recommended) |
| Toolchain | Rust 1.99.1, `x86_64-pc-windows-gnu` (the lab has no MSVC) |
| Date / operator | 2026-12-08 / Division-x (agent) |
| Lab lock | run 1: about 12:40 to 13:35; run 2: from 15:02, released after the cleanup below (lab time) |

## Summary

| Candidate | Looks like the design | Memory, all surfaces (working set / private) | Idle CPU, 300 s | Result |
|---|---|---|---|---|
| A: plain Win32, standard controls | no: grey dialog look | 16.2 / 2.25 MB | 0 ms | rejected by the owner on looks (2026-12-08) |
| B: `winsafe` 0.0.29 | no | 16.1 / 2.4 MB | 0 ms | rejected: looks, DPI, supply chain |
| **C: Slint 1.19.1, software renderer** | **yes** | **16.1 / 6.6 MB** (peak 28 MB) | **0–15.6 ms** | **chosen (ADR-0019, accepted)** |
| D: WebView2 (wry + tao) | yes | 335–420 / 168 MB, 8 processes | 594 ms in 120 s (0.5 %) | rejected: over OD-14's 128 MB |

## Run 1: unstyled Win32 (A) and `winsafe` (B)
Raw: [`raw/run1/`](raw/run1/).

Both prototypes put the three surfaces on screen:
- a tray icon (`Shell_NotifyIcon` version 4) with a context menu;
- a popup: a topmost tool window with two labels, `Dismiss` and `Mute 15 min`;
- a history window: a list box and `Close`.

A uses plain Win32 on `windows-sys` 0.59.0 and declares per-monitor v2 awareness. B uses the
`gui` module of `winsafe` 0.0.29, which is system-DPI aware only.

| | A | B |
|---|---|---|
| Idle, 300 s, two clean runs | 0 ms CPU, 16.2 MB working set, 2.25 MB private | 0 ms CPU, 16.1 MB, 2.36–2.39 MB |
| Binary (release, GNU) | 1.25 MB | 2.41 MB |
| Display scale changed while running | history window relaid out at DPI 96/144/168/120; the existing popup got no `WM_DPICHANGED` | no message; Windows bitmap-stretches every window (blurry); the popup went partly off screen at 150 and 175 % |
| UIA names | from the control text | from the control text |
| Keyboard | Tab and Enter work (after focusing the first control on activation); Alt+M not confirmed | history Tab and Enter work; popup Enter did nothing |

Findings that also apply to run 2:
- An existing topmost popup does not follow a DPI change. A popup created when it is shown has
  the right DPI.
- B needed import libraries the GNU toolchain lacks, plus a Common Controls v6 manifest to start
  at all. Its first start without the manifest left a system error box on the lab.

The owner saw run 1's screenshots and rejected the look ("a 2001 Visual Basic program"). Before
any more code, they chose a visual design, [docs/design/agent-ui](../../docs/design/agent-ui/README.md).

## Run 2: the owner's design in Slint (C) and WebView2 (D)
Raw: [`raw/run2/`](raw/run2/) (`*.json`, `logs.txt`, `uia.txt`, `shots/`, `SHA256SUMS`).

### Procedure
- **C, [`poc/ui-slint`](../../poc/ui-slint):**
  - The design is redrawn in Slint markup (`ui/app.slint`): popup, history window and a styled
    tray menu, in the dark and light themes.
  - The tray icon is our own `Shell_NotifyIcon` code on a message-only window. Win32 also gives
    the DWM rounded corners and the tool-window style for the popup and menu.
  - Slint 1.19.1 runs with the winit backend, the software renderer and AccessKit
    accessibility.
- **D, [`poc/ui-webview`](../../poc/ui-webview):** the design's HTML in two WebView2 windows
  (`wry` 0.58.2 on `tao` 0.38.0). It has no tray icon, because only the cost of a web-view UI was
  measured.
- **Lab harness** (not committed; described here):
  - prototypes were started in the owner's session through the lab MCP;
  - idle cost over 300 s (C) or 120 s (D, summed over its process tree), from `Get-Process`;
  - window DPI from `GetDpiForWindow`;
  - display scale changed with `SPI_SETLOGICALDPIOVERRIDE` (undocumented, harness only);
  - UIA tree with `System.Windows.Automation`;
  - keys sent with the MCP Shortcut tool.
- **Build on the GNU toolchain:** the `windows` crates Slint and wry use link through
  `raw-dylib`, which needs `dlltool`.
  - The toolchain ships `dlltool.exe` in `lib\rustlib\…\bin\self-contained`, but not the
    assembler it calls.
  - A stand-in `as.exe`, which assembles through zig's clang, was placed next to it for the
    build and removed afterwards.
  - zig's own `dlltool` produced import libraries that made build scripts crash.
  - On MSVC, as on CI, none of this applies.

### Observations, C (Slint)
- **Looks:** popup and history window match the design in both themes (`shots/slint-*-125.png`).
  - The real Windows fonts are used (Segoe UI Variable, Cascadia Mono).
  - The design's `↳` glyph is missing from them, so the prototype shows `→`.
  - The std-widgets theme had to follow the same colour scheme as ours, or the duration list and
    the filter box stayed dark in the light theme.
- **Renderer:** the default OpenGL renderer (femtovg) used 104 MB working set. The software
  renderer uses 28 MB with the same look. The binary dropped from 31.7 MB to 11.2 MB with the
  software renderer only, `strip`, thin LTO and `opt-level = "s"`.
- **Idle cost, 300 s:**

  | State | CPU | Working set | Private | Peak working set |
  |---|---|---|---|---|
  | all surfaces, text field focused (runs 1, 2) | 578 / 703 ms (0.19 / 0.23 %) | 16.4 / 16.1 MB | 6.9 / 6.8 MB | 27.8 MB |
  | tray only, text field focused at creation | 469 ms (0.16 %) | 16.2 MB | 4.7 MB | 22.5 MB |
  | **tray only, no focus** | **0 ms** | 16.1 MB | 3.4 MB | 21.1 MB |
  | **all surfaces, no text focus (runs 1, 2)** | **15.6 / 0 ms** | 16.1 / 16.1 MB | 6.5 / 6.6 MB | 25.7 MB |

  The idle CPU comes from Slint's text-cursor blink timer. It runs while a text field has focus,
  even in a window that was never shown (per-thread times showed only the main thread waking).
  Without that focus the prototype is as quiet as plain Win32.
- **Per-monitor DPI:**
  - With the scale changed while running, the history window followed at DPI 96, 144, 168 and
    120, crisp at 175 % (`shots/slint-history-dark-*-live.png`).
  - The topmost popup and menu kept DPI 120 (`shots/slint-popup-dark-175-live.png`), as in run 1.
  - Started at 150 %, the popup has DPI 144 and the right size
    (`shots/slint-popup-dark-150-started.png`).
- **Screen readers (`uia.txt`):**
  - Every button, menu item and history row has a UIA name. History rows are list items whose
    name carries all columns, classification included.
  - The duration list and the filter box had no name until `accessible-label` was set.
- **Keyboard:**
  - Tab moves between controls, Down changes the duration and Enter activates; this held in the
    popup, the menu and the history window (`logs.txt`).
  - Esc was not implemented in the prototype.
- **Taskbar:** the popup and menu stay out of the taskbar once the tool-window style is set
  before they are shown again.

### Observations, D (WebView2)
- **Looks:** the same HTML as the design, so it is nearly identical
  (`shots/webview-*-125.png`).
- **Memory:** 8 processes (ours plus 7 `msedgewebview2`), 420 MB working set and 168 MB private
  10 s after start; 335 MB and 168 MB after 120 s idle.
- **Idle CPU:** 594 ms in 120 s over the tree (0.5 %).
- **Start-up problems:**
  - The GNU build loads `WebView2Loader.dll` dynamically. Its first start without the DLL left
    a second system error box on the lab.
  - With the user data folder next to the exe, the renderer never started and the pages stayed
    blank. In `%LOCALAPPDATA%` they render.

## Interpretation
- Only C and D draw the design. D needs three times OD-14's 128 MB on its own, so it is out.
- C meets OD-14 with a wide margin: 16 MB working set and under 7 MB private with every surface
  up, peak 28 MB, idle CPU 0 once text fields take focus only while their window is visible.
  That is the same idle cost as run 1's unstyled Win32.
- C also gives per-monitor DPI for normal windows, UIA names and keyboard access. The DPI
  limitation of topmost windows is the platform's, not Slint's: run 1 saw the same thing in
  plain Win32.
- The price is a large dependency tree (Slint, winit, AccessKit), weighed in ADR-0019. ADR-0019
  chooses C (accepted by the owner, 2026-12-08).
- For AGT-01:
  - software renderer only;
  - create the popup and menu when shown, at the DPI of their monitor;
  - focus text fields only while their window is visible;
  - name every control without text (`accessible-label`);
  - add Esc to dismiss;
  - follow the Windows theme through the std-widgets palette;
  - keep the WebView2 lesson out of the product: no web view.

## Limitations
- One display and one machine. The DPI change used an undocumented call, and no second monitor
  with a different DPI was available.
- The prototypes ran elevated, because the MCP session is elevated. The product agent runs
  unelevated (ADR-0016).
- C's history list is a plain repeated layout without a scroll view; 100 rows were not tried.
- No screen reader was run (Narrator, NVDA). Names were read from the UIA tree.
- D was measured without a tray icon and briefly (120 s); its numbers are the order of magnitude,
  not a budget.
- The prototype's popup used sample data; nothing came from the service.
- The run 1 sources were run through `cargo fmt` after the runs (whitespace only), so they do
  not hash to the binaries in `raw/run1/logs.txt`.

## Cleanup and rollback
Removed after each run and checked:
- prototype processes stopped, including D's `msedgewebview2` processes;
- tray entries Windows added under `HKCU\Control Panel\NotifyIconSettings` (one per run);
- the `PerMonitorSettings` key the scale changes created (it did not exist before); the display
  was back at 125 % (`DisplayInventory`: effective DPI 120);
- D's WebView2 user data folders;
- the `as.exe` stand-in next to the toolchain's `dlltool` (`as_left=False`), and the build helper
  folder;
- screenshots on the lab;
- the lock was released.

**Left on the lab:** two loader error boxes owned by `csrss`, from B's first start (run 1, since
closed by the owner) and from D's first start (run 2). The elevated MCP session cannot press their
OK button (UIPI), so the owner closes them. Later launches set `SetErrorMode` so that a missing
DLL fails without a box.

## Verdict
For build 26300.9974:
- **Supported:** Slint 1.19.1 with its software renderer draws the owner's design within OD-14
  (16 MB working set, under 7 MB private, idle CPU 0 with the focus rule), with per-monitor DPI,
  UIA names and keyboard access.
- **Refuted:** a WebView2 UI within 128 MB.
- Run 1's unstyled Win32 meets the cost but not the owner's design.
