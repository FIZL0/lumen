# B150: the phone's greyed-out blue button can be read (2026-12-29)

A greyed-out blue button on the phone (Pair in Add a computer, with no address typed) now uses the look's own text
colour (dark in light mode, white in dark mode) at 75 % opacity, on the same pale blue. The fill did not change.

## What was reported

Seen in B144, in the picture test `add_sheet_pictures` (add-empty-light.png).

## Cause

egui fades everything in a disabled Ui to half. White words on blue became pale words on pale blue.

## Reproduced before the fix

The new test crates/lumen-app/src/shell/ui/look/ios5/contrast_tests.rs
(`a_greyed_out_blue_glossy_button_can_be_read_in_light_and_dark`) FAILED on main's button code (d3577963):

- Light: 1.61:1
- Dark: 3.09:1

The limit is 3:1. The test draws the real button and takes the lowest WCAG contrast over the height of the words'
ink, on the ground's main colour (without the pinstripes). So dark mode, which passed the limit, was only just over it.

## After the fix

The same test passes:

- Light: 5.30:1
- Dark: 4.83:1

The desktop's test still passes with the same numbers as before (4.55, 4.24, 3.41, 3.26).

Pictures from `add_sheet_pictures` (add-empty-light.png and add-empty-dark.png) were made before and after and looked
at. Pair is readable in both after. before-after.png in this folder runs left to right: light before, dark before,
light after, dark after (half size, cropped to the buttons).

## Decisions

- Same treatment and same opacity as the desktop. The constant GREYED_WORDS in mac2012.rs is now shared, so the
  desktop and the phone agree.
- The desktop test's measuring code is now a shared helper, `least_contrast` in mac2012/contrast_tests.rs, used by
  both tests instead of a copy. That is why mac2012.rs and its test file changed too.
- Only Blue is changed. The grey buttons are readable, and nothing in the app draws a greyed-out Red or Dark one
  through `primary`.

## Failed on the way and notes

- The first edits to the test files were made with a Python script and a shell heredoc, not the edit tool, against
  the brief. The diff was read and is as intended.

## Not verified

The look on a real phone (iPhone or Android). The button code and colours are shared, and only pictures made on
Linux were looked at.
