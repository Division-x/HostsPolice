# ADR-0019: Desktop UI binding: plain Win32 on `windows-sys`, no GUI framework

- **Status:** Proposed
- **Date:** 2026-12-08
- **Decision owner:** project owner
- **Related requirements:** P-04, P-05, F-11, F-12, F-30, OD-14
- **Related experiments / work items:** DEP-02, AGT-01, AGT-02, ART-01
- **Supersedes:** —
- **Superseded by:** —

## Context
The per-session agent (ADR-0016) draws a tray icon with a menu, a custom popup (F-11, F-12), a
history window and a minimal settings window (F-30). P-04 asks for an extremely lightweight
product: the detector service runs in 7.6 MB. `AGENTS.md` forbids a GUI framework or a new
dependency without an ADR and the ADR-0010 review.

DEP-02 built the same three surfaces twice and ran them on the lab
([experiments/DEP-02](../../experiments/DEP-02/README.md)):
- **A:** plain Win32 on `windows-sys` 0.59.0, already a product dependency (ADR-0018);
- **B:** `winsafe` 0.0.29, safe wrappers over Win32 with a high-level `gui` module.

Heavier stacks were not prototyped: GPU or web-view toolkits (egui/eframe, Slint, Tauri) start
above the 7.6 MB service on their own and pull in large dependency trees. The prototypes below
leave no gap for them to close.

## Decision
- The agent's UI is **plain Win32 on `windows-sys` 0.59.0**: `Shell_NotifyIconW` (version 4),
  `TrackPopupMenu`, top-level windows with standard controls (`STATIC`, `BUTTON`, `LISTBOX`, and
  later `SysListView32` and the common controls). No GUI framework, no new crate.
- **Where the `unsafe` lives:** in `hostspd-win`, the one Windows FFI crate (ADR-0011), in a `ui`
  module behind a cargo feature `ui`, so the service does not build it. The agent binary
  (`crates/agent`, AGT-01) keeps `#![forbid(unsafe_code)]` and talks to safe types: windows,
  controls and the tray icon own their handles and free them in `Drop`.
- **DPI:** the process declares per-monitor v2 awareness in its embedded manifest. It handles
  `WM_DPICHANGED` by moving to the suggested rectangle, rebuilding the message font for the new DPI
  and laying out again. Sizes are written in 96-DPI units and scaled. The popup is created when
  it is shown, at the DPI of its monitor: DEP-02 saw an existing topmost popup get no
  `WM_DPICHANGED`.
- **Visual styles:** the embedded manifest also loads Common Controls v6. The manifest is a
  resource compiled into the binary, never a loose file (DEP-02 found loose manifests are cached
  per binary).
- **Screen readers:** every control is a standard control whose UI Automation name comes from
  its text, so there is no custom drawing without an accessible name. Windows have titles (the
  popup's title is its UIA name). Where a control has no visible text, its name is set with
  `SetWindowTextW` on a label placed before it.
- **Keyboard:** the message loop sends input for the agent's windows through `IsDialogMessageW`,
  and a window that becomes active gives focus to its first tab stop, as a dialog does. Controls
  have `WS_TABSTOP` and mnemonics (`&Dismiss`, `&Mute 15 min`). Enter is the default button and
  Esc closes the popup. The tray icon answers `NIN_KEYSELECT` and the context-menu key
  (version 4). DEP-02 showed Tab and Enter working. Mnemonics and Esc are not confirmed yet;
  AGT-01 confirms them.
- **Features:** each `windows-sys` feature that `ui` adds is justified in its PR. The prototype
  needed `Win32_Graphics_Gdi`, `Win32_System_LibraryLoader`, `Win32_UI_HiDpi`, `Win32_UI_Shell`
  and `Win32_UI_WindowsAndMessaging`.

## ADR-0010 checklist

| Item | `windows-sys` 0.59.0 (chosen) | `winsafe` 0.0.29 (rejected) |
|---|---|---|
| Purpose | Raw Win32 declarations | Safe wrappers over Win32, plus a `gui` module (windows, controls, layout) |
| New to the product | No (ADR-0018) | Yes |
| License | MIT OR Apache-2.0 | MIT |
| Maintenance (crates.io, 2026-12-08) | Microsoft; latest 0.101.0 | One maintainer; 0.0.x, about one release every 1–3 months, latest 0.0.29 on 2026-09-01; no 1.0 |
| Transitive crates | 2 (`windows-targets`, `windows_x86_64_*`) | 0 |
| `unsafe` | At our call sites, in `hostspd-win` only | About 3,400 lines with `unsafe` in 105,000 lines of its own; still needed `unsafe` in our code for the tray (`raw_copy` of the window and icon handles) |
| Build | Works on the lab's GNU toolchain | Needs import libraries the GNU toolchain lacks (`propsys`, `shlwapi` and others): DEP-02 generated them with `zig dlltool`. Fine on MSVC |
| Per-monitor DPI | Ours (`WM_DPICHANGED` handled) | `gui` scales once by the system DPI at start; no `WM_DPICHANGED` handling. Per-monitor v2 needs a manifest and our own code anyway |
| Manifest | Needed for Common Controls v6 | Needed at load time: without it the binary does not start (`TaskDialog` import missing) |
| `cargo deny check` | ok | ok |

## Alternatives
- **`winsafe`:** rejected. Same idle cost as plain Win32 (DEP-02), but it adds a pre-1.0,
  single-maintainer crate of about 105,000 lines to the agent. It does not remove the `unsafe` the
  tray needs, does not handle per-monitor DPI, and makes the GNU build depend on generated
  import libraries.
- **A GUI framework (egui/eframe, Slint, Iced, Tauri):** not prototyped. GPU or web-view
  rendering, large dependency trees and memory well above the budget are the opposite of P-04.
  The custom popup needs no more than standard controls.
- **`windows` (non-sys) crate:** ADR-0010 keeps it for COM/WinRT. The agent needs it only if
  native toasts are offered (FX-19), and that is decided there.
- **`native-windows-gui`:** no release since 2021.

## Evidence
- LAB✓ [DEP-02](../../experiments/DEP-02/README.md), build 26300.9974:
  - idle cost of both candidates with all three surfaces shown;
  - binary sizes;
  - DPI at 100, 125, 150 and 175 % (per-monitor `WM_DPICHANGED` in A, none in B; 200 % is not
    offered on the lab display);
  - UI Automation names of the controls;
  - keyboard activation.
- DOC: crates.io metadata, `cargo tree`, `cargo deny check`, `winsafe` 0.0.29 source (`gui::dpi`
  from `GetDeviceCaps` at start, `SetProcessDPIAware` only).
- C-40 in the evidence matrix.

## Consequences
- We write and own the windowing code: window classes, layout, fonts, DPI and the message loop.
  That is a few hundred lines of `unsafe` FFI in `hostspd-win::ui`, each block with a `// SAFETY:`
  comment, behind safe types the agent uses.
- No new crate. The agent's supply chain stays the service's.
- A resource compiler step is needed to embed the manifest (and the icon, ART-01). It belongs to
  AGT-01: a small build script, or a pre-built `.res` checked in. It is not a new runtime
  dependency.
- Any dependency the build script needs gets its own ADR-0010 line in AGT-01's PR.

## Security implications
- The agent runs as the user, unprivileged (ADR-0016). Its UI code adds no trust boundary.
- Fewer third-party crates in a process that shows hostnames: no framework telemetry, caches or
  files. ADR-0012 still applies: no hostnames or addresses in logs.
- Standard controls show text only. No HTML, no web view and no rich-text parsing of hostnames.

## Validation requirements
- The owner reviews DEP-02's measurements and sets OD-14 (the agent's budget).
- AGT-01 shows on the lab that the product agent keeps per-monitor DPI, UIA names and keyboard
  access as the prototype did, and stays within OD-14 (LAB-007).

## Conditions for reconsideration
- The settings window or popup needs controls that standard Win32 cannot provide accessibly.
- A maintained, small, safe Win32 GUI crate appears with per-monitor DPI support.
- OD-14 cannot be met with plain Win32 (unlikely: DEP-02 measured about 2.3 MB private).
