# ART-01: Tray and application icons from the logo

- **Status:** In progress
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
- [ ] A simplified tray glyph for 16–24 px, with variants for light and dark taskbars.
- [ ] Distinct states that do not rely on colour alone: active, muted (F-16), degraded (service unavailable or events lost).
- [ ] Application icon for the settings window and future installer.
- [ ] Previews at 100 %, 150 % and 200 % scale checked on the lab, screenshots in the PR.
- [ ] The owner approves the set.

## Definition of Done
See `AGENTS.md` → Definition of Done.
