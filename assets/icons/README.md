# Icons (ART-01)

Generated from the SVG sources in [`svg/`](svg/) by [`build.py`](build.py) (needs `rsvg-convert`
and Pillow): `python3 assets/icons/build.py` rewrites the SVGs, the `.ico` files and
`preview.png`. Do not edit the generated files by hand: change `build.py` and run it again.

The drawing follows the owner's logo ([assets/brand](../brand/README.md)), an eye drawn by two
arrows with a pupil, redrawn on a 32-unit grid. It is not traced from the PNG: at tray sizes the
arrows are thicker and the arrowheads smaller, so they do not merge at 16 px.

| File | Use | Sizes |
|---|---|---|
| `tray-active-{dark,light}.ico` | tray, monitoring | 16, 20, 24, 32, 40, 48, 256 |
| `tray-muted-{dark,light}.ico` | tray, global mute on (F-16) | same |
| `tray-degraded-{dark,light}.ico` | tray, service unavailable or events lost | same |
| `app.ico` | settings window, future installer | same |

- **Taskbar theme:** `dark` uses the logo's mint `#16F0BF` and near-white pupil; `light` uses a
  darker mint `#0A7D63` and a dark pupil `#1F2A2E`, because the logo's colours have little contrast
  on a light taskbar. The agent picks the variant from the system theme.
- **States do not rely on colour:** active has a pupil; muted has no pupil and a slash cut
  through the eye; degraded has no pupil and an amber badge with a `!`.
- **App icon:** the logo in its own colours on a dark rounded tile, so it reads on any background.

Windows picks the tray size from the display scale: 16 px at 100 %, 20 px at 125 %, 24 px at 150 %,
32 px at 200 %.

[`preview.png`](preview.png) shows every icon at 16, 20, 24, 32 and 48 px on a dark and a light
strip.

## Checked on the lab (2026-12-08, build 26300.9974)
[`preview/`](preview/) holds crops of the taskbar's hidden-icons panel, with all seven icons in
the tray at once. The DEP-02 prototype ran once per icon. Other applications' icons are blanked.

| File | Scale | Taskbar | Tray icon size |
|---|---|---|---|
| `tray-100-dark.png` | 100 % | dark | 16 px |
| `tray-125-dark.png` | 125 % | dark | 20 px |
| `tray-150-dark.png` | 150 % | dark | 24 px |
| `tray-125-light.png` | 125 % | light | 20 px |

Order in the panel:
- top row: app, degraded-light, muted-light, active-light, degraded-dark;
- bottom row: muted-dark, active-dark.

What the screenshots show:
- On the dark taskbar, the `dark` variants read at every size, and the `light` ones are dim.
- On the light taskbar it is the reverse. There, `active-dark` loses its pupil, which is why
  both variants exist.
- The three states stay distinct at 16 px.

Not shown:
- 200 %: this 1920×1080 display offers at most 175 %.
- 175 %: the capture was blocked by a leftover system error box from DEP-02.
