# ADR-0019: Desktop UI binding: Slint with its software renderer

- **Status:** Accepted (owner, 2026-12-08)
- **Date:** 2026-12-08
- **Decision owner:** project owner
- **Related requirements:** P-04, P-05, F-11, F-12, F-30, OD-14
- **Related experiments / work items:** DEP-02, AGT-01, AGT-02, ART-01
- **Supersedes:** —
- **Superseded by:** [ADR-0021](0021-agent-lint-and-tray-window.md) (in part: the `crates/agent` lint and the tray window kind)

## Context
The per-session agent (ADR-0016) draws a tray icon with a menu, a custom popup (F-11, F-12), a
history window and a minimal settings window (F-30). Three constraints apply:
- **P-04:** the product must be very light. The owner set OD-14's memory budget at 128 MB.
- **Design:** the owner rejected the look of standard Win32 controls and chose a design
  ([docs/design/agent-ui](../design/agent-ui/README.md)): flat dark and light cards, rounded
  corners, one accent colour, current UI patterns.
- **Rules:** `AGENTS.md` forbids a GUI framework or a new dependency without an ADR and the
  ADR-0010 review.

DEP-02 ([experiments/DEP-02](../../experiments/DEP-02/README.md)) measured four candidates on the
lab:

| Candidate | Draws the design | Memory (working set / private) | Idle CPU |
|---|---|---|---|
| plain Win32, standard controls | no | 16 / 2.3 MB | 0 |
| `winsafe` 0.0.29 | no | 16 / 2.4 MB | 0 |
| **Slint 1.19.1, software renderer** | **yes** | **16 / 6.6 MB, peak 28 MB** | **0** (with the focus rule below) |
| WebView2 (`wry` + `tao`) | yes | 335–420 / 168 MB, 8 processes | 0.5 % |

## Decision
- **Toolkit:** the agent's windows are drawn with **Slint 1.19.1** (pinned `=1.19.1`), from
  `.slint` markup compiled at build time by `slint-build`.
- **Features:** `default-features = false`, with `std`, `compat-1-2`, `backend-winit`,
  `renderer-software`, `accessibility` and `raw-window-handle-06`.
  - No OpenGL, Skia or femtovg renderer: femtovg measured 104 MB against 28 MB.
  - No Qt backend, no Wayland or X11 code on Windows.
- **Licence:** Slint is used under **GPL-3.0-only**, one of its three licences and the project's
  own (OD-03).
- **Crate layout:**
  - **`crates/agent`** (AGT-01) holds the `.slint` files and the agent logic, and keeps
    `#![forbid(unsafe_code)]`.
  - **`hostspd-win::ui`**, the one Windows FFI crate (ADR-0011), behind a cargo feature `ui` so
    the service does not build it, holds what Slint does not provide. Each item is a few safe
    functions over `windows-sys` 0.59.0:
    - the tray icon (`Shell_NotifyIconW` version 4, on a message-only window);
    - rounded corners and the tool-window style for the popup and menu (`DwmSetWindowAttribute`,
      `SetWindowLongPtrW`);
    - the work area for placing the popup.
  - The tray menu is a Slint window in the design's style, not a `TrackPopupMenu` menu.
- **DPI:** winit runs per-monitor v2, and normal windows follow DPI changes. Topmost tool
  windows do not get the change (DEP-02 runs 1 and 2), so the popup and the menu are created
  when shown, at the DPI of their monitor.
- **Theme:** the windows follow the Windows app theme through the std-widgets `Palette`. The
  design's colours derive from it.
- **Screen readers:**
  - AccessKit exposes every element through UI Automation.
  - Controls with visible text get it as their name.
  - Controls without visible text (the duration list, the filter box, icon buttons such as
    close) set `accessible-label`, with a test that walks the tree.
  - The `Confirmed` or `Inferred` classification is part of the name of every popup and history
    row (security invariant 2).
- **Keyboard:**
  - Tab moves between controls, Enter and Space activate, arrow keys change lists.
  - Each window gives focus to its first control when it is shown.
  - Esc dismisses the popup and closes the menu.
  - The tray icon answers `NIN_SELECT` and `NIN_KEYSELECT`, and the context-menu key (version 4).
- **Idle rule:** a text field takes focus only while its window is visible, and loses it when
  the window is hidden. Slint's cursor blink timer otherwise wakes the process every half second
  (0.16–0.23 % CPU in DEP-02, 0 without it).
- **Fonts:** Segoe UI Variable and Cascadia Mono come from Windows. No font is bundled.

## ADR-0010 checklist (new crates)

| Item | Slint 1.19.1 (chosen) |
|---|---|
| Purpose | Declarative UI toolkit: markup compiler, runtime, winit backend, software renderer, AccessKit bridge |
| Licence | `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0`; used under GPL-3.0-only. The tree also brings `clipboard-win` and `error-code` under BSL-1.0 (permissive). `deny.toml` would allow `GPL-3.0-only` and `BSL-1.0`; today `cargo deny` rejects those 12 crates and nothing else |
| Maintenance (crates.io, 2026-12-08) | Company-backed (SixtyFPS GmbH), 1.x since 2023; minor release about every two months (1.16.0 2026-04-16 … 1.19.1 2026-11-24); 3.1 million downloads |
| Transitive crates | 246 unique packages on `x86_64-pc-windows-msvc` (normal edges), 545 in the prototype's lock file for all targets. Main ones: `winit`, `accesskit_windows`, `i-slint-*`, `windows` / `windows-sys`, `tiny-skia`, `parley`, `fontique`, `swash` (text layout and shaping) |
| `unsafe` | Inside the dependencies: about 800 lines with `unsafe` in `i-slint-core` (73,000 lines), 940 in `winit`, 95 in `accesskit_windows`. In our code: none in `crates/agent`; the tray and window-style FFI in `hostspd-win::ui`, each block with `// SAFETY:` |
| `cargo deny check` | advisories, bans and sources ok; licences fail only on the GPL-3.0 and BSL-1.0 crates above; duplicate-version warnings (`windows-sys` ×4, `hashbrown` ×3, …) |
| Build | `build.rs` with `slint-build` compiles the markup. On MSVC (CI) it builds as is. On the lab's GNU toolchain, the `windows` crates' `raw-dylib` needs `dlltool` and an assembler (DEP-02, Procedure) |
| Size and cost | 11.2 MB binary. Working set 16 MB, private 3.4 MB tray only and 6.6 MB with every surface up, peak 28 MB. Idle CPU 0 |

## Alternatives
- **Plain Win32 on `windows-sys`, standard controls:** the lightest option (2.3 MB private, no
  new crate). Rejected by the owner on looks. Drawing the design by hand (owner-drawn controls or
  Direct2D) would mean writing our own controls, layout, text input and UI Automation provider:
  several thousand lines of `unsafe` FFI, with accessibility as the main risk.
- **`winsafe`:** standard-control look, system DPI only, pre-1.0, single maintainer.
- **WebView2 (`wry`, Tauri):** the design as HTML, nearly identical, but 8 processes and
  335–420 MB. That is three times OD-14 on its own.
- **egui / eframe:** immediate mode redraws on input and animation, the look is its own rather
  than the design's, and the usual renderers are GPU-based. Not prototyped.
- **Iced, Freya and other GPU toolkits:** GPU renderers start at the memory Slint's OpenGL
  renderer showed (about 100 MB). Not prototyped.
- **WinUI 3 / Windows App SDK:** needs the Windows App SDK runtime and COM/WinRT projections
  from Rust, with no maintained binding. Not prototyped.

## Evidence
- LAB✓ [DEP-02](../../experiments/DEP-02/README.md), build 26300.9974:
  - run 1: plain Win32 and `winsafe`;
  - run 2: Slint and WebView2 drawing the owner's design;
  - idle cost, memory, per-monitor DPI at 100, 125, 150 and 175 % (200 % is not offered on the
    lab display), UIA tree, keyboard.
- DOC: crates.io metadata, `cargo tree`, `cargo deny check`, the Slint 1.19.1 sources (cursor
  blink timer in `i-slint-core`, winit event loop timers).
- C-40 in the evidence matrix.

## Consequences
- **Supply chain:** the agent gains a large dependency tree that the service does not have. It
  is pinned, reviewed by `cargo deny` on every PR, and confined to the agent binary.
- **Upgrades:** they follow Slint's releases. A minor version is a reviewed PR that re-runs the
  lab battery and the OD-14 measurement (LAB-007).
- **`deny.toml`:** it allows `GPL-3.0-only` and `BSL-1.0` in AGT-01's PR. That is a change to
  `deny.toml` with this ADR as its justification, not a weakening of a check.
- **Build:** a build script compiles the markup at build time.
- **Lab:** builds on the GNU toolchain need `dlltool` and an assembler. A small `scripts/lab`
  helper prepares them, or the lab gets the MSVC build tools (owner decision).
- **What we own:** the tray icon and the window-style FFI in `hostspd-win::ui`, a few hundred
  lines at most.

## Security implications
- The agent runs as the user, unprivileged (ADR-0016). The toolkit adds no trust boundary.
- No web view, no HTML and no script engine render hostnames. Slint's `Text` shows plain text.
- The UI has no network access and writes no files: no telemetry, no caches. ADR-0012 still
  applies: no hostnames or addresses in logs.
- AccessKit exposes the window content to UI Automation clients of the same user. That is the
  purpose of accessibility, and the same as standard controls.

## Validation requirements
- The owner accepted this ADR on 2026-12-08 and set OD-14: at most 128 MB and at most 3 % idle
  CPU, the lower the better.
- AGT-01 shows on the lab that the product agent keeps the design, per-monitor DPI, UIA names
  (tree test) and keyboard access, and stays within OD-14 with the service connected (LAB-007).

## Conditions for reconsideration
- A Slint release breaks the GPL-3.0 option, the software renderer or AccessKit support.
- The agent exceeds OD-14, or the idle CPU stays above 0 for reasons we cannot fix.
- A screen reader test (Narrator or NVDA) in AGT-01 shows gaps that `accessible-label` cannot
  close.
