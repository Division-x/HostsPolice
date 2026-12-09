# ADR-0021: Agent crate `unsafe` lint and tray window kind (amends ADR-0019)

- **Status:** Accepted (owner, 2026-12-09)
- **Date:** 2026-12-09
- **Decision owner:** project owner
- **Related requirements:** F-10, F-16, invariant 5 (`AGENTS.md`)
- **Related experiments / work items:** AGT-01
- **Supersedes:** two sentences of [ADR-0019](0019-desktop-ui-binding.md), *Crate layout*:
  "keeps `#![forbid(unsafe_code)]`" for `crates/agent`, and "on a message-only window" for the
  tray icon. The rest of ADR-0019 stands.
- **Superseded by:** —

## Context
Writing the agent (AGT-01) showed that two sentences of ADR-0019 cannot be followed:

1. **`forbid(unsafe_code)` in `crates/agent`.** The Rust code that `slint-build` generates from
   the `.slint` files carries `#[allow(unsafe_code)]` on items it emits. Under `forbid`, an inner
   `allow` is a hard error (E0453), so the crate does not compile. No Slint option removes it.
2. **A message-only window for the tray icon.** Message-only windows (`HWND_MESSAGE` parent) get
   no broadcasts: not `TaskbarCreated` (sent when Explorer restarts, after which every tray icon
   must be added again), not `WM_SETTINGCHANGE` (taskbar light or dark theme, which picks the
   icon variant), not `WM_POWERBROADCAST` (suspend, an F-21 reset). The documented
   `Shell_NotifyIconW` pattern needs a top-level window to receive them.

## Decision
- **`crates/agent` sets `unsafe_code = "deny"`** (crate lints and `#![deny(unsafe_code)]`). The
  generated code is included in one module, `mod markup`, the only place with
  `#[allow(unsafe_code)]` (plus the clippy lints the generated code trips). The agent's own code
  contains no `unsafe`; all FFI stays in `hostspd-win::ui` (ADR-0011, ADR-0019).
- **The tray icon lives on a hidden top-level window** of class `hostspd-agent-tray`
  (`WS_EX_TOOLWINDOW`, never shown, so no taskbar button or Alt+Tab entry). It receives
  `TaskbarCreated` (the icon is added again), `WM_SETTINGCHANGE`, `WM_POWERBROADCAST` and the
  session-lock notification, and nothing else is exposed on it besides the tray callback and a
  one-word "show history/menu" message from a second start in the same session.

## Alternatives
- **Generated code in a separate crate** so that `crates/agent` keeps `forbid`: moves the
  `.slint` files out of `crates/agent`, which ADR-0019 places there, and adds a crate whose only
  purpose is a lint setting. The `unsafe` is the same either way.
- **Post-process the generated file** to strip the `allow`: fragile across Slint releases, and
  the generated `unsafe` would still be there.
- **Message-only window plus polling** for Explorer restarts and theme: polling where Windows
  already sends a message, and a gap after each Explorer restart.

## Evidence
- LAB✓ AGT-01, build 26300.10248: with the hidden top-level window the icon is shown, opens the
  menu on left and right click (owner, 2026-12-09), and the battery's agent GUI check passes
  ([experiments/AGT-01](../../experiments/AGT-01/README.md)).
- DOC: `Shell_NotifyIconW` and `TaskbarCreated` (Microsoft Learn, "Notifications and the
  Notification Area"); message-only windows "do not receive broadcast messages"
  (Microsoft Learn, "Window Features").
- LAB✓ build, 2026-12-09: with `forbid` in `crates/agent`, `cargo check -p hostspd-agent` fails
  with E0453 ("allow(unsafe_code) incompatible with previous forbid") at the generated file's
  own `allow`s, not only at `mod markup`.

## Consequences
- The agent crate's guard against `unsafe` is `deny` plus review of the one `allow`, not
  `forbid`; a new `allow(unsafe_code)` outside `mod markup` would compile, so review must catch
  it.
- The tray window is a real top-level window: it can receive broadcast messages from any
  process of the desktop, as every tray application's window can. It acts only on the messages
  listed above.

## Security implications
No change of privilege: the agent stays unprivileged and its FFI stays in `hostspd-win::ui`. The
"show" message carries only a code (history or menu) and reaches only the window of the same
user's session and desktop.

## Validation requirements
The AGT-01 lab battery's agent GUI check passes (done, see Evidence). Owner acceptance.

## Conditions for reconsideration
Slint stops emitting `#[allow(unsafe_code)]` in generated code (then `forbid` returns), or
Windows gives message-only windows the tray broadcasts.
