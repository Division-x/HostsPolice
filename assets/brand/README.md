# Brand assets

`logo.png`: the project logo, provided by the owner on 2026-12-08 (PLAN-02). Licensed under the
repository's licence, GPL-3.0. It is the source for the tray and application icons ([assets/icons](../icons/README.md), ART-01).

| Property | Value |
|---|---|
| Size | 1254 × 1254 px, RGBA, transparent background |
| Shape | an eye drawn by two curved arrows, with a round pupil; content box about 922 × 592 px |
| Mint (arrows) | about `#16F0BF` |
| Pupil | near-white, about `#FDFCFC`, opaque |

Notes for small sizes (ART-01):
- At 16 px the arrows are about 2 px thick, and the arrowheads merge.
- The near-white pupil disappears on a light taskbar, and the mint has low contrast on white.
  The tray glyph needs its own simplified drawing and light and dark variants.

## Derived files

`logo-readme-light.png` and `logo-readme-dark.png` (480 px wide) are for the repository README,
made from `logo.png` (DOC-01):
- cropped to the drawing with a 40 px margin;
- faint generation noise outside the drawing removed;
- **light theme only:** the pupil drawn dark (`#1F2A2E`), because the original near-white
  pupil is invisible on a white page. The dark-theme file keeps the original colours.
