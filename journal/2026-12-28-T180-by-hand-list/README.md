# T180: triage the Try these by hand list (11 checks down to 5)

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

## Ran on the iPhone 15 Pro, passed, dropped

Both ran with the released 0.5.0 IPA, downloaded from the GitHub release and re-signed for the test iPhone with its own
bundle id (com.ryha.lumen), as a fresh install. The Test host ran at 1280x1024 on the desktop's LAN address.

- V11, install the released IPA and open a Stream. The line named 0.4.2, which is stale: 0.5.0 is the latest release.
  `scripts/iphone-check.sh phone` passed whole: install, Add by address, pairing, a changing picture for 10 s, 69 pointer
  moves, 2 button events, and typed text right.
- B100, turning the phone in Trackpad mode leaves the Host's pointer in place on a Host desktop of another shape: the
  `turn.sh` here. The pointer was at 640,512 at the start, 958,830 after one swipe, 958,830 sideways and 958,830 upright
  again. The turn was sent with WebDriverAgent's orientation call, not a hand. The picture is `turn.jpg` here: the start,
  after the swipe, sideways, and upright again.

## Tried and failed

- The iPhone 15 Pro was held by another project's R156 at first. This session gave up its slot, and went on when it was free.
- The T490's ssh timed out, so T165's real Wi-Fi drop (T181) did not run.
- The `android` tool has no phone on adb (`scripts/android-tool.sh` exits 69), so B109 could not run today.

## Left for a person

- B7: the speakers, by ear.
- T56: the person's own iPhone, by feel.
- T106: the person's own iPhone over Tailscale and mobile data. The test iPhone has neither.
- T162: a real Windows computer with a graphics card. None is reachable.
- B111a: a real iPad mini with lumen in a small window. It overlaps T163, but the steps T163's
  open question gives the person keep lumen full screen, so only this line asks for the small window.

## Not verified

- The 5 checks left need a person (B7, T56, T106, T162, B111a).
- T181 and T74a's new line have not run.
- Whether adb can send a mouse that lumen sees as one (B109).
- A turn by a real hand: B100's turn was sent with WebDriverAgent.
- The 0.5.0 IPA under its own bundle id and signature, as a person installs it (AltStore or sideload).
- The run page's card was not looked at (it is hidden while T180 is open).

## Left in place

- The test iPhone has 0.5.0 installed.
- Its lock was given back.
- The Test host was removed.
- The by-hand list was edited directly in runner state.
