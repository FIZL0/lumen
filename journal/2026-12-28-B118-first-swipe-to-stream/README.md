# B118: the first swipe up goes to the Stream

Result: fixed.

The first swipe up from the bottom edge now stays in lumen during a Stream. Two swipes right after each other still
open the app switcher, so two swipes leave a Stream.

## Before

On main (10c0c371), before the fix, the check fails. The first swipe opened the app switcher: activeAppInfo
com.apple.springboard, with 9 mouse packets. The quick pair (`home-quick`) also left for com.apple.springboard.

## Fix

`crates/lumen-app/src/shell/home_indicator.rs` only asks iOS to defer the bottom edge's gestures. It no longer asks
to hide the Home indicator. iOS ignores the deferral while the indicator is hidden, which was the cause. The names
went from "hidden" to "deferring" there, with one call in `shell/draw.rs` and one comment in `shell/mod.rs`.

## After

- `home`: the first swipe stays in com.ryha.lumen, with 96 mouse packets. The Host's pointer went from y 512 to y 0.
- The next swipe, sent about 2 s or more later, also stayed in com.ryha.lumen, with 76 mouse packets.
- `home-quick` (two swipes right after each other): com.apple.springboard, so lumen leaves.
- `home-keyboard` (Soft keyboard up): com.ryha.lumen, 0 mouse packets, because the swipe is on the keyboard.
- `scripts/iphone-check.sh phone` passed on both builds.

## Pictures

- `before.jpg`: Stream, first swipe. (Two quick swipes ended on the phone's Home screen; that picture is left out.)
- `after.jpg`: Stream, first swipe, second slower swipe, two quick swipes, swipe with the Soft keyboard up.

## Output

- `before.txt`: the output of the check on main, before the fix.
- `after.txt`: the output of the check after the fix.

## Tried and failed

Nothing on the phone. The phone was busy with F612b at the start. Both builds were made while it was busy.

## **Not verified**

- The Home indicator is dimmed, not hidden, during a Stream. This is what Apple's behaviour says, but it is not checked.
  Screenshots do not show the indicator, so a person must look.
- A real finger. The swipes were sent as WebDriverAgent calls.
- The swipe with the phone held sideways.
- An iPad.

## Left in place

- The test phone has the fixed build installed.
- Test host removed.
- The phone's lock given back.

## Rerun

See the Rerun section of `journal/2026-12-28-T157-iphone-rig-calls/README.md`.
