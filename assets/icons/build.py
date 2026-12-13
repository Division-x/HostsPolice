#!/usr/bin/env python3
"""ART-01: writes the icon SVG sources (svg/) and renders the .ico files from them.

Needs rsvg-convert and Pillow. Run from anywhere: python3 assets/icons/build.py
Drawn on a 32-unit grid after assets/brand/logo.png: two arrows that make an eye, and a pupil.
The tray glyph keeps that drawing with thicker strokes; states differ by shape, not colour only:
active = pupil, muted = slash, degraded = no pupil and a "!" badge."""
import io
import subprocess
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
SIZES = [16, 20, 24, 32, 40, 48, 256]
THEMES = {  # taskbar theme -> (arrows, pupil)
    "dark": ("#16F0BF", "#FDFCFC"),  # the logo's colours, on a dark taskbar
    "light": ("#0A7D63", "#1F2A2E"),  # darker mint and dark pupil, readable on a light taskbar
}
BADGE, BADGE_INK, TILE = "#F5A623", "#1F2A2E", "#1F2A2E"

# One arrow; the other is the same turned 180 degrees about the centre.
ARROW = '<path d="M2.4 17.6 C7 10.2 13 7.2 22.2 7.8" fill="none" stroke="{c}" stroke-width="{w}"/>' \
        '<path d="M22.6 3.2 L28.6 9.4 L21.2 12.4 Z" fill="{c}"/>'


def eye(c, pupil, w):
    a = ARROW.format(c=c, w=w)
    p = f'<circle cx="16" cy="16" r="4.3" fill="{pupil}"/>' if pupil else ""
    return f'{a}<g transform="rotate(180 16 16)">{a}</g>{p}'


def svg(body, defs=""):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" width="32" height="32"><defs>{defs}</defs>{body}</svg>\n'


def tray(state, theme):
    c, pupil = THEMES[theme]
    if state == "active":
        return svg(eye(c, pupil, 3.6))
    if state == "muted":
        # The slash is cut out of the eye (mask), then drawn: readable on any background.
        mask = '<mask id="m"><rect width="32" height="32" fill="#fff"/><path d="M4 4 L28 28" stroke="#000" stroke-width="6"/></mask>'
        return svg(f'<g mask="url(#m)">{eye(c, None, 3.6)}</g><path d="M5 5 L27 27" stroke="{c}" stroke-width="3" stroke-linecap="round"/>', mask)
    # degraded: no pupil, badge with "!" in the bottom-right corner
    mask = '<mask id="m"><rect width="32" height="32" fill="#fff"/><circle cx="26" cy="26" r="7.2" fill="#000"/></mask>'
    badge = f'<circle cx="26" cy="26" r="5.9" fill="{BADGE}"/><rect x="24.7" y="21.4" width="2.6" height="5.2" rx="1" fill="{BADGE_INK}"/><circle cx="26" cy="29.1" r="1.35" fill="{BADGE_INK}"/>'
    return svg(f'<g mask="url(#m)">{eye(c, None, 3.6)}</g>{badge}', mask)


def app():
    c, pupil = THEMES["dark"]
    return svg(f'<rect x="0.5" y="0.5" width="31" height="31" rx="7" fill="{TILE}"/><g transform="translate(16 16) scale(0.84) translate(-16 -16)">{eye(c, pupil, 3.4)}</g>')


def render(src, px):
    png = subprocess.run(["rsvg-convert", "-w", str(px), "-h", str(px)], input=src.encode(), capture_output=True, check=True).stdout
    return Image.open(io.BytesIO(png)).convert("RGBA")


def ico(src, path):
    imgs = [render(src, s) for s in SIZES]
    imgs[-1].save(path, format="ICO", sizes=[(s, s) for s in SIZES], append_images=imgs[:-1])


def main():
    (HERE / "svg").mkdir(exist_ok=True)
    sources = {f"tray-{s}-{t}": tray(s, t) for s in ("active", "muted", "degraded") for t in THEMES}
    sources["app"] = app()
    for name, src in sources.items():
        (HERE / "svg" / f"{name}.svg").write_text(src)
        ico(src, HERE / f"{name}.ico")
    # Preview sheet: every icon at 16, 20, 24, 32 and 48 px, on a dark and a light strip.
    cell, sizes = 56, [16, 20, 24, 32, 48]
    sheet = Image.new("RGBA", (cell * len(sizes), cell * len(sources) * 1), "#202020")
    for row, (name, src) in enumerate(sources.items()):
        bg = "#F3F3F3" if name.endswith("-light") else "#202020"
        for col, s in enumerate(sizes):
            tile = Image.new("RGBA", (cell, cell), bg)
            img = render(src, s)
            tile.alpha_composite(img, ((cell - s) // 2, (cell - s) // 2))
            sheet.paste(tile, (col * cell, row * cell))
    sheet.save(HERE / "preview.png")
    print("\n".join(sorted(sources)))


if __name__ == "__main__":
    main()
