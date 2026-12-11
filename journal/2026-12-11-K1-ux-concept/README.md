# K1: UX concept for the lumen screens and in-stream controls

The concept page is `concept.html` beside this file. Its published copy is https://claude.ai/artifact/HJ8YsFfqySDGGccP5x48Kf.
The short written version, which F10 builds from, is `docs/ux.md`.

## What was read

- `docs/features.md` (the R2 desktop feature inventory)
- `README.md` and `GLOSSARY.md`
- Plan tasks F6, F10, F11 and F14 in `plan/TODO.md`
- agent-runner's STYLE.md. lumen has no `docs/STYLE.md`, so the page uses the run page's colour tokens and button
  style.

## Starting point

No lumen UI exists yet. The lumen-app main only prints its version. So the mock-ups are hand-drawn HTML, and no
before screenshots are possible.

## Options

All three options share the same host list, Pairing screen, settings and stats overlay. They differ in how the
person reaches lumen's controls while a Stream runs.

- **A. Quiet stream (recommended).** Nothing is drawn over the desktop. Holding the prefix for 0.5 s shows a
  cheat sheet of Key combos. On a phone: Trackpad mode, a keyboard handle, a toolbar with sticky modifiers, and
  an edge swipe for the action list.
- **B. Connection bar.** A bar at the top centre of the screen, shown on pointer or swipe. It covers the Host's
  top panel and menu bar, and it is hidden during Input grab.
- **C. Command palette.** Prefix + Space searches every action, Key combo, Virtual display and setting. It is the
  most to build, and it needs names and descriptions on the `lumen-input` actions.

Recommendation: A. It keeps the desktop pixel for pixel, the prefix is already central in the README and in F6,
and it is the least to build. C can be added later behind prefix + Space without throwing A away.

## Checks done

- Headless screenshots with `agent-runner shot`, at 390 px wide in dark and at 1280 px wide in light. The page
  has no sideways overflow at either width.
- The first pass had option B's desktop bar clipped, and the B and C desktop mock-ups shrank to about 210 px at
  390 px wide. The fix was to shorten the bar and give the desktop mock-ups `flex-basis: 300px`.
- Published with `publish-page`, at the URL above.
- The pick links were made with `pick-links`.

## Not verified

- Whether egui on winit shows the soft keyboard on iOS and Android (IME support there). No device is available
  here and there is no UI code yet. The F10 build must check this.
- How the mock-ups look to the person. They have not been shown to them yet; that is the pick.
