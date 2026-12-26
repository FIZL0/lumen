# T142: B88's check on a real iPad, not run; it goes to a person

## Result

Not run on a real iPad. No machine in reach can drive one. No product code changed. The check goes to a person, with
the steps below.

## What the check is

B88's check, which was skipped: typing on the floating Soft keyboard of a real iPad, in a Stream, with every machine
in reach. The Simulator passed in B88 (journal/2026-12-25-B88-floating-keyboard-typing), but a Simulator is not a
real iPad, so this check is left open.

## Where I looked (2026-12-25)

- This desktop: USB and go-ios list only the iPhone 15 Pro. The only device pairing records in /var/lib/lockdown are
  for two devices, and neither was identified as an iPad (one is the iPhone 15 Pro).
- MacBook Air (read-only look): Xcode's devicectl lists two iPhones (iPhone16,1 and iPhone19,2), and no iPad.
- omarchy-corsairai and the NAS: no Apple USB device.
- T490, Steam Deck and the work laptop: ssh timed out, so they were not looked at.
- Tailnet device list: iPhones, no iPad.
- The Windows VM was not started: it cannot run iPadOS, and lumen may start it only as the Apollo test host.

An iPad does announce itself on the home network over mDNS and AirPlay, as "iPad". So there may be one in the house.
Whose it is and its model are not known.

## Why a person is needed

This desktop is not paired with the iPad. Driving it would need someone to plug it in, tap Trust, turn on Developer
Mode, and have a WebDriverAgent signed for it. Nothing was sent to it.

The iPhone 15 Pro cannot stand in. iPhones have no floating keyboard, and the changed code runs only on an iPad.

## Simulator, not rerun

B88 already passed in the Simulator (iPad Pro 13-inch and iPad mini). I wanted to rerun it with the merged code,
since B88's runs had extra logging, and to try the split keyboard. A build from this branch worked:
`IOS_SDK=~/.local/share/hst-ios/iPhoneSimulator.sdk scripts/build-ios-linux.sh --simulator` exited 0. But the
Simulator's lock was held by another project's agent (two tries, about a minute), and `agent-runner wait-for simulator`
says lumen has no such shared tool. So it was not rerun.

## Version

The published 0.2.4 does not have B88's fix, because its tag was cut without it. The person must use a version after
0.2.4, or a build of main.

## Steps for the person

On an iPad with a version after 0.2.4:

1. Install that version of lumen on the iPad, the same way as on the iPhone (the release's IPA or its source).
2. Open lumen and pair with a Host, if it is not paired yet.
3. Start a Stream and open a text editor on the Host.
4. Open the Soft keyboard from the Keyboard toolbar and type `g`.
5. Pinch the keyboard with two fingers so it floats. Type `h` without tapping the keyboard button first.
6. Spread the keyboard to dock it, and type `g` again.
7. Tap the hide key, then tap the Keyboard toolbar's keyboard button once.

Expect: every letter appears on the Host, and that one tap brings the keyboard back.

## Not verified

- The real iPad check (it needs hands, as above).
- The merged code without logging, in the Simulator.
- The split keyboard.

## Left in place

Nothing.
