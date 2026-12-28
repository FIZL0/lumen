# T180: triage the Try these by hand list (11 checks down to 7, two of them still to run on the iPhone)

The list is `.runner/outcome/by-hand.json` in the main checkout, not in git. No runner command edits one check, so it
was edited with a small script, as in T125, T134 and T155.

## Moved to a task an agent runs

- T165, a laptop's real Wi-Fi off and on during a Stream: T181, on the T490. The T490 did not answer today (ssh timed
  out). T165 passed the same thing with a virtual link.
- B109, a mouse button let go over the Keyboard toolbar in the Phone layout: noted on T74a, the Android phone checks.
  adb should be able to send a mouse; that is not tried yet.

## Merged into T56, the person's own iPhone

- B118, the line at the bottom edge is dimmed during a Stream. Needs a version after 0.5.0.
- T157, Ctrl+C on a hardware keyboard at an iPhone. T163's open iPad question asks for Ctrl+C on a real iPad too.

These are the same actions in fewer sittings, not fewer actions.

## To run on the iPhone 15 Pro (held by another project's R156 so far)

- V11, install the released IPA and open a Stream. The line names 0.4.2, which is stale: 0.5.0 is the latest release.
  Its IPA was downloaded from the GitHub release and signed for the test iPhone (`target/iphone-check/`).
- B100, turning the phone leaves the Host's pointer in place: `turn.sh` here. 0.5.0 has B100's fix.

## Left for a person

- B7: the speakers, by ear.
- T56: the person's own iPhone, by feel.
- T106: the person's own iPhone over Tailscale and mobile data. The test iPhone has neither.
- T162: a real Windows computer with a graphics card. None is reachable.
- B111a: a real iPad mini with lumen in a small window. Not a duplicate of T163, whose steps keep lumen full screen.

## Not verified

- V11 and B100 on the phone, see above.
