# T163 real iPad keyboards

## Result

No real iPad was checked: none was within reach, so the real check is asked of a person (CONFIRM). In the iPad mini
Simulator (0.4.1), the whole check ran again. Everything passed, with Undock's 2 s not measured, except one new bug: with the Soft keyboard undocked and
lumen's window smaller than the screen, the Keyboard toolbar stays behind the keyboard (B111). B112 is a squashed picture
after a corner resize, seen twice in the Simulator.

## Where I looked for an iPad (2026-12-27)

- This desktop's USB and go-ios: only the iPhone 15 Pro.
- The other desktop (ssh works) and the NAS (ssh works): no Apple USB device.
- The Mac and the T490: ssh timed out, again at the end, so they were not looked at.
- The Windows VM is only for Apollo checks (AGENTS.md), so it was not started.
- The tailnet: iPhones, no iPad.
- mDNS now shows only two Apple TVs and no iPad (T153 and T154 saw one).
- The iPhone 15 Pro was held by another project. A hardware keyboard on it is T157's.

## Why a Simulator rerun

B97 changed `ios/Sources/KeyboardBridge.swift` after F82's hardware key run, so the whole check had not run together on
0.4.1. This run was built from main at 87662d7 (0.4.1). It used an iPad mini (A20 Pro), iPadOS 27.2, and a Test host on
port 54989 with debug log.

## After

- Hardware keyboard, nothing touched first: `h`, `e`, `l`, `l` and `o` gave 2 key packets each. After a restart, Tab,
  Up, Down, Left, Right and Esc gave 2 each, Ctrl+C gave 4, and `h` gave 2. The Host's terminal shows them. Pass.
- No hardware keyboard: `g` on the docked keyboard gave 2. Pinched to floating, `h` gave 2. The Host's terminal shows
  both (floating-typed.jpg). Pass.
- Split, with lumen's window smaller than the screen when sideways (iPadOS made it smaller itself): upright, sideways,
  upright. The whole Keyboard toolbar showed each time (split-small-window.jpg). In a second turn it was covered about
  1 s after the turn, and whole about 2 s after. Esc after turning back upright gave 2 packets (B97 had left that open).
  Pass.
- Undock, lumen full screen: sideways, upright, sideways. The whole toolbar was on the keyboard each time
  (undock-full-screen.jpg), looked at 12 s after each turn. Pass. The 2 s was not measured: the desktop's load was about
  65 from other tasks, and the Simulator lagged by seconds.
- Undock, lumen's window smaller than the screen: FAIL. The toolbar was behind the keyboard 15 s after the turn, and at
  the bottom after turning back upright (undock-small-window-fail.jpg). Filed as B111, with the likely cause from the
  code. The cause is not proven by a fix.
- Squashed window: filed as B112 (window-squashed.jpg, left half).

## Crashes

- lumen crashed twice in Streams with the Simulator's known SIGSEGV at pc 0x1c0093800. It also closed once more
  just after a Stream started; that reason was not read.
- lumen crashed once with SIGTRAP, a few seconds after a turn. This time the stack was read: libdispatch's
  dispatch_group code, called from Apple's MTLSimDriver (the Simulator's Metal driver), with no lumen frame. That is
  likely the one-off SIGTRAP that B97 left open.

## Tried and failed

- Sunshine hung on the first PIN: POST /api/pin timed out after 10 s. A Test host restart fixed it.
- A first Undock run did not count, because the keyboard was still docked.
- Another Undock run did not count, because the tap to connect came before the Host list was up (load 77).

## Steps for a person

Use 0.4.1 or later, with lumen full screen, and a terminal open on the computer.

1. With a hardware keyboard, start a Stream. Without touching the Keyboard toolbar, type hello, Tab, the arrows, Esc and
   Ctrl+C. All reach the computer.
2. Disconnect it, tap the toolbar's keyboard button, type g, pinch the Soft keyboard so it floats, type h. Both arrive.
3. iPad mini only: make the keyboard full size again, hold its hide key and slide to Split. Turn the iPad sideways and
   back. The whole toolbar shows within about 2 s each time.
4. The same with Undock.

## Not verified

- Everything on a real iPad.
- Undock's 2 s at normal load.
- Split turned sideways with lumen full screen in this run (B97 passed it).
- Esc tapped with the keyboard undocked in this run.
- The cause of B111 is not proven by a fix.
- Whether B112 happens on a real iPad.

## Left in place

Nothing: Simulator device deleted, lock given back, Test host and its state removed.
