# ADR-0022: Agent settings: file, native notifications, start at sign-in

- **Status:** Accepted (owner, 2026-12-09)
- **Date:** 2026-12-09
- **Decision owner:** project owner
- **Related requirements:** F-10, F-11, F-14, F-17, F-18, F-30, F-31, T-03, P-06
- **Related experiments / work items:** AGT-02, FX-18, FX-19
- **Supersedes:** —
- **Superseded by:** —

## Context
AGT-02 adds the agent's minimal settings window (F-30): language, sound (F-18), custom popup or
native notification (F-11) and start at sign-in (F-10), saved in AppData (F-31). Three choices
are not covered by an accepted ADR:

1. how the settings are stored and read, and what happens to a file that cannot be read;
2. how the agent raises a native Windows notification (FX-19 proved the registration, not the
   Rust binding, and not button activation);
3. who registers start at sign-in. `AGENTS.md` said a lab script does it until the installer
   (Phase 4), while AGT-02 asks for it as a setting.

The owner answered each on 2026-12-09 (below), after the design was approved
([docs/design/agent-ui](../design/agent-ui/README.md), sections 4 and 5).

## Decision
### 1. Settings file (owner: no new dependency)
- **Where:** `%APPDATA%\hostspd\settings.ini`, the signed-in user's own profile: one file per
  user. The agent creates the folder when it first saves.
- **Format:** UTF-8 text, at most 4 KiB, read with the standard library only:
  ```
  # hostspd settings: preferences only
  version = 1
  language = auto | en | es
  alerts = popup | native
  sound = off | on
  ```
- **What it holds:** only these enumerated preferences. The type that is written has no string
  field, so no hostname, mute, history, SID, user name or path can reach the file (ADR-0012); a
  test writes every combination and checks each line against this list.
- **Reading is strict.** A missing file means defaults (`auto`, `popup`, `off`) with no warning.
  Anything else that is not exactly the format above (unknown version, unknown key, repeated key,
  bad value, not UTF-8, larger than 4 KiB, unreadable) is **unreadable**:
  - the defaults are used;
  - the user is told: once at start through the amber notice card, and by a banner in the
    settings window;
  - the file is left as it is. It is only moved aside, to `settings.unreadable.ini` (or
    `settings.unreadable-2.ini` … `-9`, never over an existing file), when the user changes a
    setting. If no name is free, nothing is saved and the window says so.
- **Saving** happens on every change, through a temporary file renamed over the old one, so a
  crash leaves the old or the new file, never half of one.

### 2. Native notifications (owner: the `windows` crate already in the tree; default toast)
- **Binding:** `windows` **0.62.2**, the version Slint's dependencies (`accesskit_windows`,
  `fontique`) already bring, as a direct dependency of `hostspd-win` behind its `ui` feature,
  with the features `UI_Notifications` and `Data_Xml_Dom` added. No new crate enters the tree
  (ADR-0010 checklist below). The calls are safe Rust; no `unsafe` is added.
- **Registration (FX-19):** when the user picks native notifications, the agent writes
  `HKCU\Software\Classes\AppUserModelId\hostspd.agent` with `DisplayName` = `hostspd`, and
  removes it when the user goes back to the popup. No shortcut, no COM activator.
- **Kind (owner: option A):** a default toast, so Windows holds it back under Do Not Disturb
  (FX-19). It leaves the screen after a few seconds and stays in the notification centre: in
  native mode F-14 (until dismissed) is met by the notification centre, not on screen. No
  `scenario="reminder"`.
- **No buttons that reach the agent:** button activation needs a COM activator, not proven in
  FX-19. Mutes stay in the history window and the menu.
- **Content:** the classification is the first line of the toast (`Confirmed` or `Inferred`,
  security invariant 2), then the name and address. Every value is XML-escaped (a test feeds
  markup characters). Sound follows the setting (`<audio silent="true"/>` when off).
- **Only detections** go native. The degraded-state notices and the unreadable-settings notice
  stay hostspd cards, so the agent is never silent about its own state.
- **Privacy (ADR-0012):** Windows, not the product, keeps toasts in its notification centre
  database on disk. To bound that, every toast has `ExpiresOnReboot`, and the agent clears its
  own toasts (`History.Clear` for its AUMID) when it starts, when it quits and when the user
  goes back to the popup. A toast can still be on disk between a sign-out that kills the agent
  and the next start. Choosing native mode accepts that; the popup keeps everything in memory.

### 3. Start at sign-in (owner: the setting does it; `AGENTS.md` amended)
- The switch writes or deletes one value, `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\
  hostspd-agent` = the running agent's quoted path, the same value
  `scripts/lab/agent-logon.ps1` writes. Per user, no elevation.
- The switch shows whether that value exists; the settings file does not store it (it would be
  a path).
- `AGENTS.md`'s Phase 2 rule now says the agent's own setting registers it; the installer
  (Phase 4) may add a machine-wide default later.

### 4. Sound (F-18)
In popup mode the agent plays the Windows "Notification.Default" sound (`PlaySoundW` with
`SND_ALIAS | SND_ASYNC | SND_NODEFAULT`, `windows-sys` feature `Win32_Media_Audio`,
declarations only) when a card is shown, never while it is held back (F-17).

## ADR-0010 checklist (`windows` 0.62.2 as a direct dependency)

| Item | Value |
|---|---|
| Purpose | WinRT projections for `ToastNotificationManager`, `ToastNotification`, `XmlDocument` |
| Alternatives | Hand-written WinRT vtables over `windows-sys` (as `ui::focus_session` does): about 200 more lines of `unsafe`; rejected by the owner |
| Licence | MIT OR Apache-2.0 (already allowed) |
| Maintenance | Microsoft, `windows-rs`; already in `Cargo.lock` through Slint |
| Transitive crates | none new: `windows-core`, `windows-result`, `windows-strings`, `windows-link` 0.62-era versions are already in the tree |
| `unsafe` | inside the crate's generated bindings; none in our code |
| Features | `UI_Notifications`, `Data_Xml_Dom` (they pull `UI`, `Data`, `Data_Xml`, `Foundation`) |
| Build | no build script of its own beyond what the tree already builds |

## Alternatives
- **serde + toml or JSON:** new crates for four enumerated values; rejected (owner).
- **Settings in the registry:** works, but F-31 asks for AppData and a file is easier to inspect
  and to keep aside when broken.
- **Overwriting an unreadable file with defaults:** loses the user's file silently; rejected by
  AGT-02.
- **Reminder toasts:** stay on screen (F-14) but break through Do Not Disturb (FX-19); rejected
  (owner, option B).
- **Start at sign-in only by the lab script until Phase 4:** keeps the old rule but leaves the
  switch out of AGT-02; rejected (owner).

## Evidence
- LAB✓ [FX-19](../../experiments/FX-19/README.md): per-user AUMID key is enough; default toast
  held back under DND; reminder toast breaks through.
- LAB✓ [FX-18](../../experiments/FX-18/README.md): manual DND has no documented signal (T-03).
- LAB✓ [AGT-01](../../experiments/AGT-01/README.md): the `Run` value written by the lab script.
- Lab results of AGT-02 itself: [experiments/AGT-02](../../experiments/AGT-02/README.md).

## Consequences
- The agent now writes three things, all in the user's own profile: the settings file, the
  `Run` value (if switched on), the AUMID key (in native mode). The uninstaller (Phase 4) removes
  them and the notification-settings entry Windows adds for the AUMID.
- Native mode trades on-screen persistence and in-memory-only history for Do Not Disturb.

## Security implications
- No privilege: everything is under HKCU and `%APPDATA%`; the agent stays unelevated and
  without network.
- The settings file cannot carry sensitive data by construction, and a hostile file can only be
  rejected (strict parser, size bound), never executed or used as a path.
- Toast XML is built from escaped values, so a name cannot add actions or launch URIs.

## Validation requirements
Owner acceptance. AGT-02's lab run: settings persist across a restart, an unreadable file gives
defaults and the notice, a native toast shows and is cleared, and every key it wrote is gone
after cleanup.

## Conditions for reconsideration
Button activation proven (then native toasts may offer mutes); Windows exposes manual DND (then
the popup could respect it); a settings value that is not an enumeration.
