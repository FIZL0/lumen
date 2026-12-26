# T154: the split keyboard check on a real iPad: not run, it needs a person.

## Result

Not run. No iPad is attached to or paired with any machine that could be reached, so the check is asked of the person (CONFIRM). Nothing in the app changed.

## Why no new Simulator run

`git diff --stat 86132f6 HEAD -- ios crates` is empty, so the app is the same as in T153's Simulator run. The task is about real hardware, which the Simulator cannot show.

## Where I looked (2026-12-26, about 03:20)

- This desktop: USB and go-ios list only an iPhone.
- Another desktop and a NAS: ssh works, no Apple USB device on either.
- The Mac: T153 could not reach it. This time ssh answered on some tries and timed out on others. No iPhone or iPad on its USB. Xcode's device list (`DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer xcrun devicectl list devices`; plain `xcrun devicectl` fails there, as the selected developer tools do not include it) has two iPhones and no iPad.
- Two other laptops and a handheld: ssh timed out.
- An iPad still announces itself on the home network over mDNS, but it is not in the Mac's device list, and go-ios here does not list it. Its model is not known. Nothing was sent to it.

## What would let an agent run it

An iPad mini plugged into this desktop, with Trust tapped and Developer Mode turned on.

## Steps for a person

Use the steps in journal/2026-12-26-T153-real-ipad-split-keyboard (README.md), under "Steps for a person". They are not repeated here.

## Not verified

- The real iPad check itself.
- Whether the iPad on the home network is a model whose keyboard menu shows Split.
- T153's late toolbar and its cause.
- Esc after the Soft keyboard was dragged down again. T153 left it open; not tried here.

## Left in place

Nothing.
