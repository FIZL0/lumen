# T153: B93's check on a real iPad: not run; it passed upright in the Simulator, and a turn bug was found

## Result

Not run on a real iPad. None is in reach that can be driven, so the check goes to a person.

Rerun in an iPad mini (A20 Pro) Simulator, iPadOS 27.2, on main at 86132f6. That has B93, F81a, F81b and B94. The app is
unchanged. The Simulator streamed from the Test host (port 55989, debug log). Upright passed, except that the toolbar was once late after a drag (see Seen once). One bug was found when
turning sideways, filed as B97.

## Why rerun

F81a and F81b (the picture slides above the Soft keyboard) and B94 changed code that uses the same keyboard height,
after B93's build. B93 had not tried sideways or Undock.

## Upright checks

`upright.jpg`, left to right: split low, split dragged up, dragged down until docked, undocked low, undocked dragged up.

- Split low: the whole Keyboard toolbar is on top. Esc gave 2 key packets.
- Split dragged up: the toolbar is at the bottom, uncovered. It was already there in the first screenshot, 0.1 s after
  the drag. Esc gave 2 key packets.
- Dragged down until docked: the toolbar is on top.
- Undock without split: the same. Esc gave 2 key packets low and 2 raised. Dragged low again: uncovered, with a small
  gap (about 10 points) between toolbar and keyboard. This is the known guide inaccuracy from B93.

## Sideways checks

`turned.jpg`, top left, top right, bottom left, bottom right:

- Top left: split picked while sideways. Fine.
- Top right: split, after turning upright to sideways. Covered.
- Bottom left: undocked, after the turn. Covered, and still covered 15 s later.
- Bottom right: the same, after touching the keyboard. Fine.

Turning from sideways to upright with a split keyboard: uncovered. Esc was tapped once sideways while covered: 0 packets.

## Seen once

In one earlier run, a screenshot about 3 s after the split keyboard was dragged up showed the toolbar still behind the
keyboard, at its middle (`late-after-drag.jpg`). In the next screenshot, at least 5 s later, it was at the bottom. Not
seen in the two later timed drags (one split, one undocked). Cause unknown; the Simulator was slow (load 14 to 15). A
person should watch for it.

## Tried and failed

- The first Esc tap missed (wrong coordinates). One undocked drag down did not register; repeated.
- lumen crashed 3 times in Streams with the Simulator's SIGSEGV that B93 describes (same address each time): twice on
  the build from b708b6a, once on 86132f6. After the first, the device stopped answering and was rebooted. Runs from
  after a crash are not counted.
- The Simulator was locked by lumen-B94 on two tries, so the session waited.

## Steps for a person

Needs an iPad mini, with a lumen version that has B93. `git tag --contains 20efb4c` gives v0.3.0, so use v0.3.0 or later.

1. Start a Stream, held upright.
2. Tap the keyboard button on the Keyboard toolbar.
3. Hold the keyboard's hide key, slide to Split.
4. Tap Esc.
5. Drag the keyboard up by its hide key, and let go. Watch the Keyboard toolbar for 10 s, then tap Esc. Do this 3 times,
   dragging it down again in between.
6. Drag it down to the bottom edge, and tap Esc.
7. Hold the hide key, slide to Undock, and do steps 4 to 6 again.

Expect: the whole Keyboard toolbar can be seen at every step, and Esc reaches the Host each time. If the toolbar stays
behind the keyboard after a drag, say for how long (see Seen once). Sideways is a known bug
(B97): leave it out until it is fixed.

Only iPads whose keyboard menu shows Split have it (the mini did, iPad Pro 13 did not, in the Simulator).

## Why a person

No iPad is attached. The iPad seen on the home network is not paired with this desktop, so someone must plug it in, tap
Trust and turn on Developer Mode. An iPhone has no split keyboard.

## Where I looked for a real iPad (2026-12-26)

- This desktop: USB and go-ios list only the iPhone 15 Pro. `/var/lib/lockdown` holds pairing records for two devices,
  the iPhone 15 Pro and one more (T142 saw the same two; the Mac's list had an iPhone 15 Pro and an iPhone19,2).
- omarchy-corsairai: ssh works, no Apple USB device.
- NAS: ssh works as `truenas-ro` and `truenas-dev`, no Apple USB device on either.
- MacBook Air (tried twice, before and after the Simulator run), T490, Steam Deck, work laptop: ssh timed out. iPhone 4S and iPhone 7: no route (and not iPads).
- Tailnet: iPhones, no iPad.
- An iPad announces itself on the home network over mDNS. This desktop is not paired with it, so it cannot be driven:
  someone has to plug it in, tap Trust and turn on Developer Mode. Nothing was sent to it.

## Not verified

- A real iPad.
- The late toolbar's cause (see Seen once).
- Esc after the keyboard was dragged down again. The toolbar was seen uncovered there, but Esc was not tapped.
- The cause of the turn bug (B97).
- The More keys panel and hiding and showing the keyboard in this rerun. B93 passed them.

## Left in place

Nothing (the Simulator device was deleted, the Test host and its state were removed, the Simulator lock was given back,
and the scratch worktree was removed).
