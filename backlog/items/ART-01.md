# ART-01: Tray and application icons from the logo

- **Status:** In review
- **Owner:** Division-x
- **Type:** Product asset (Phase 2)

## Objective
Derive the tray and application icons from the owner's logo (`assets/brand/`), readable at every Windows tray size and theme.

## Context
The logo is a mint eye drawn by two arrows with a near-white pupil (`assets/brand/README.md`). At 16 px the strokes are about 2 px and the pupil disappears on a light taskbar.

## Related requirements / ADRs
P-05 / —

## Constraints
Sources (SVG) and generated files are versioned; the generator is a script in the repo. No third-party icon sets.

## Dependencies
—

## Expected artifacts
`assets/icons/`: SVG sources, `.ico` files with 16, 20, 24, 32, 40, 48 and 256 px.

## Acceptance criteria
- [x] A simplified tray glyph for 16–24 px, with variants for light and dark taskbars.
- [x] Distinct states that do not rely on colour alone: active, muted (F-16), degraded (service unavailable or events lost).
- [x] Application icon for the settings window and future installer.
- [x] Previews at 100 %, 150 % and 200 % scale checked on the lab, screenshots in the PR. Done at 100, 125 and 150 % (dark taskbar) and 125 % (light). 200 % is not offered on the lab display (175 % maximum), and the 175 % capture was blocked (`assets/icons/README.md`).
- [ ] The owner approves the set. **Pending: owner.**

## Result
[`assets/icons/`](../../assets/icons/README.md):
- SVG sources, the generator `build.py` (reproducible: a second run gives identical files) and seven `.ico` files with 16, 20, 24, 32, 40, 48 and 256 px:
  - tray active, muted and degraded, each for dark and light taskbars;
  - the application icon.
- States differ by shape: pupil, slash, or `!` badge.
- Lab previews are in `assets/icons/preview/`.

## Definition of Done
See `AGENTS.md` → Definition of Done.
