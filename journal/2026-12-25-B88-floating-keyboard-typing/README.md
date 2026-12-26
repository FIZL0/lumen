# B88 floating Soft keyboard: typing fixed, checked in the Simulator

## Result

Fixed. Checked in an iPad Pro 13-inch (M5) and an iPad mini (A20 Pro) Simulator, iPadOS 27.2, on this desktop. The
Simulator streamed from a Test host of this worktree (port 55989, debug log). A real iPad is not checked.

## Before

`before.jpg`, left to right: `g` tapped on the docked Soft keyboard, the pinch that floats it, then `h` tapped on the
floating keyboard.

Main's code, with temporary logging of the keyboard notifications, was run for this. The `g` gave 2 key packets (press
and release, code 8047) in the Test host's log. The `h` on the floating keyboard gave none. lumen was still running and
the floating keyboard was on screen.

## Why B8's check missed it

B8's check was a unit test. It fed `SoftKeys::platform_visibility` a hide and expected a reset. It took for granted that
every keyboardDidHide means the keyboard is gone. The Rust code does what it is told. The wrong report came from
`ios/Sources/KeyboardBridge.swift`, which no test ran, on an iPad case nobody had tried. B8's journal says the Swift
was never compiled or run.

## What iOS posts

Measured in the Simulator. "Focus" means lumen's hidden text field has the focus.

| Event | Notifications | Focus |
| --- | --- | --- |
| Docked keyboard starts to float (pinch), or undocked on the iPad mini | willHide, didHide, no didShow | kept |
| Hide key on a docked keyboard | didHide | gone |
| Hide key on an undocked keyboard, or hiding a floating one from the Keyboard toolbar | didChangeFrame only, no didHide | gone |
| Keyboard comes up already floating or undocked | didChangeFrame only, no didShow | kept |

The frame in the notification does not tell the cases apart. Some didHides, while the keyboard floats, give a frame
below the screen.

## Fix

In `ios/Sources/KeyboardBridge.swift`, on an iPad only, "shown" is now whether the text field has the focus. It is
reported at didHide and at didChangeFrame. iPhone behaviour is unchanged. `soft_keys.rs` needed no change.

The first version looked only at didHide. It passed the task's check. But on the iPad mini's undocked keyboard the hide
key posts no didHide, so the Keyboard toolbar's keyboard button would have stayed on. So didChangeFrame is used too.

## After

`after.jpg`, left to right: `g` with the keyboard docked, the pinch that floats it, `h` on the floating keyboard, `g`
with the keyboard docked again, then the hide key.

iPad Pro 13:

- `g` docked: 2 packets.
- `h` floating, right after the pinch: 2 packets.
- `g` docked again: 2 packets.
- Hide key: keyboard gone. One tap on the Keyboard toolbar's keyboard button brought it back, so the button was off.
- `g` again: 2 packets.

Hiding and showing the floating keyboard from the Keyboard toolbar works.

iPad mini:

- Undocked from docked, then `h`: 2 packets.
- Hide key on the undocked keyboard: one tap on the Keyboard toolbar brought it back.
- A keyboard that came up undocked also types.

The final code has no logging. It builds for the Simulator and as the phone IPA. The Simulator runs used the same code
plus the logging.

## Swipe down and a hardware keyboard

- Swipe down: two swipes down over the docked Soft keyboard (iPad Pro 13 Simulator, in the Add a computer sheet) did
  not hide it. lumen has no scroll view that would add that gesture. So there is no swipe that hides it to report.
  On an iPhone every didHide still counts as hidden, as before.
- Hardware keyboard connected while the Soft keyboard is up: on main's code iOS posts didShow for it, with the focus
  kept. lumen already took that as shown, so nothing changes.

## No new unit test

A Rust test of the same reports would pass on the old code too. So it would prove nothing.

## Tried and failed

- lumen crashed several times in the Simulator (SIGTRAP or SIGSEGV). The first crash's stack is in Apple's
  MTLSimDriver, with "BUG in libdispatch" logged just before both looked at.
- The first "h is lost" was one of these crashes. lumen was already dead when `h` was tapped. That run was thrown out
  and redone with a check that lumen is running.
- In one run, a second `h` on the floating keyboard gave no packet. iOS's one-time tip about sliding to type covered
  the keys, as its screenshot shows.

## Not verified

- A real iPad, and swipe down on one.
- The split keyboard (Split in the iPad mini's hide-key menu). Not tried.
- An iPhone run. The iPhone code path is unchanged; it was only built.
- How the Keyboard toolbar's latched keys behave across floating. Not tried.

## Left in place

Nothing. Both Simulator devices were deleted, iFizBox's Simulator lock was given back, and the Test host and its state
were removed.
