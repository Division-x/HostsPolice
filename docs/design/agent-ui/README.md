# Agent UI design (DEP-02)

The agreed visual direction for the per-session agent (AGT-01, AGT-02). The owner chose it on
2026-12-08, after rejecting the unstyled standard-control look of DEP-02's first prototypes.

- [`mockup.html`](mockup.html): the reference page (open it in a browser);
  [`mockup.png`](mockup.png) is its rendering.
- Shown: the popup (`Confirmed`, `Inferred`, light theme), the history window, the tray menu and the settings window.
- Section 3 (owner, 2026-12-09, AGT-01): the degraded state. When the service is unavailable
  for more than 10 s, or events were lost, an amber notice card appears in the popup, on top of
  the degraded tray icon, because Windows 11 hides new tray icons in the overflow by default.
  The global mute is an on/off item; `Settings…` stays disabled until AGT-02.
- Sections 4 and 5 (AGT-02, approved by the owner 2026-12-09): the settings window, dark in English and
  light in Spanish. Language, alert kind (hostspd popup or Windows notification) with the
  Do Not Disturb note (T-03), sound, start at sign-in. Changes are saved at once; a footer says
  where and that only preferences are kept. A settings file that cannot be read shows an amber
  banner; the menu's `Settings…` opens the window. The maximize button is greyed: Windows draws
  it disabled while the window keeps its minimize button (seen on the lab, AGT-02).

Rules the design carries:
- **Plain and calm:** one flat card, rounded corners, a thin border, one accent colour (the
  logo's mint), no gradients or animation beyond what Windows does.
- **Themes:** dark and light, following the Windows app theme. The accent is `#16F0BF` on dark
  and `#0A7D63` on light, as in the icons ([assets/icons](../../../assets/icons/README.md)).
- **Classification is never ambiguous (security invariant 2):** `Confirmed` is a mint badge
  stating that Windows confirmed the source; `Inferred` is an amber badge saying "probably", with
  its own explanation line.
- **Actions:** close (X), mute for a chosen time (5, 15, 30, 60 minutes), mute for the session
  (F-15, F-16). No permanent mute.
- **History:** a table with a name filter and the note that it is kept in memory only (F-20,
  R-08).
- **Type:** Segoe UI Variable for text, Cascadia Mono for addresses (the mockup falls back to
  other fonts outside Windows).

The mockup is a design reference, not product code. The binding that draws it is chosen in
DEP-02 by how closely it matches this page on the lab, within OD-14's 128 MB.
