# T157 iPhone rig calls: pinch and turn, hardware keys, Home swipe

## Result

On the iPhone 15 Pro (iOS 27, main f45a333b), against the Test host at 1280x1024 on the LAN address:

- The pinch and the turn pass when sent as WebDriverAgent calls (F81a1, B98).
- The hardware keys pass (B94, F82). Chords do not work this way.
- The Home swipe fails. The first swipe up from the bottom edge leaves lumen for the app switcher instead of
  being held back. Filed as B118.

`scripts/iphone-check.sh phone` also passed whole: 69 pointer moves, 2 button events, typed text right. That proves
B99's fix on the phone.

## The three checks

1. Pinch and turn (F81a1, B98): pass, in Trackpad mode (a fresh install's default). Two touch pointers pinched the Stream to 2x from the fit. The turn sent the
   phone sideways and back. The Host's pointer at the bottom right corner (1279,1023) stayed in view at 2x, with the
   Soft keyboard up above the Keyboard toolbar, upright and sideways. Each turn sent one mouse packet and no keyboard
   packet. An earlier run at a higher zoom moved the pointer by 1 px per turn; it still passed.
2. Hardware keys (B94, F82): pass, except chords. From the start of the Stream, with no tap first, each of a, Tab, Esc,
   Right, Left, Down, Up and left Ctrl gave one key down and one key up in the Test host's debug log, with the right
   key code. A Ctrl chord such as Ctrl+C does not work (see Calls).
3. Home swipe (T56): fail. The rig's swipe up from the bottom edge made iOS's swipe, and the first swipe opened the
   app switcher (activeAppInfo: springboard). Cause, proven with a throwaway build that was never committed:
   `crates/lumen-app/src/shell/home_indicator.rs` asks to hide the Home indicator and to defer system gestures at
   the bottom edge. iOS ignores the deferral while the indicator is auto-hidden. With only the hidden request set to
   false, the first swipe stayed in lumen and moved the Host's pointer (96 mouse packets). With the Soft keyboard up it stayed in lumen too (0 mouse packets, as the swipe is on the keyboard).
   Two swipes right after each other opened the app switcher, as designed.

Pictures: `pointer-upright.jpg` (corner, 2x, then upright with the keyboard up), `pointer-sideways.jpg` (turned, then the
keyboard up), `home-swipe-main.jpg` (Stream, first swipe, second), `home-swipe-deferral-only.jpg` (the same three with
the deferral only), `home-swipe-deferral-only-more.jpg` (keyboard up before and after the swipe, then two quick swipes).

## Calls

Calls go to WebDriverAgent at 127.0.0.1:8100, in the session. `phone.sh` has each one.

- Pinch: POST `/actions` with two touch pointers side by side (`pinch` in `phone.sh`).
- Turn: POST `/orientation` with `{"orientation":"LANDSCAPE"}`.
- Hardware key: POST `/wda/performIoHidEvent` with `{"page":7,"usage":N,"duration":0.05}`. Use HID usage numbers:
  a 4, Tab 43, Esc 41, Right 79, Left 80, Down 81, Up 82, left Ctrl 224.
- Home swipe: POST `/wda/dragfromtoforduration` with `{"fromX":196,"fromY":851,"toX":196,"toY":450,"duration":0.1}`.
  It makes iOS's own swipe up.

Limits:

- No chord. To hold Ctrl, `/actions` with a `key` type refuses it ("Key Down action must have a closing Key Up
  successor"), and `/wda/keyboardInput` is an unknown endpoint. Two overlapping calls (Ctrl held 2 s, C during it) run
  one after the other, so the Host gets Ctrl down, Ctrl up, C down, C up.
- The keyboard button on the Keyboard toolbar, sideways, is at 2313,1052 in the sideways screenshot's pixels.

## Tried and failed

- The phone was held by owl-F26b at first. The run waited for it.
- The first sideways tap at 2430,1060 px missed the keyboard button, which is at 2313,1052.
- Launching lumen without terminating it first goes on with the old zoomed Stream.

## Not verified

- Ctrl+C or any chord on a real iPhone.
- Whether the Home indicator dims or shows. Screenshots do not show it. The deferral alone should only dim it (not checked).
- A Home swipe held sideways, a real finger, a real iPad, and how sliding feels.

## Left in place

- Nothing of ours is running. The Test host was removed.
- The phone has main's build installed, as after every iphone-check run.

## Filed bug

B118 (`agent-runner plan`, needs the iphone15 shared tool): on an iPhone during a Stream, the first swipe up from the
bottom edge leaves lumen. The wanted result is that the first swipe goes to the Stream and a quick second one leaves.
The suggested fix is not to ask to hide the Home indicator while deferring. The Home indicator is then dimmed, not
hidden, and the module's doc comment needs the same change.

## Rerun

Needs lumen's signed IPA (`scripts/iphone-check.sh build`, then `sign`), and xdotool in the Test host's container.

```
export IPHONE_ME=<task id> TEST_HOST_NAME=lumen-test-host-<task id> TEST_HOST_PORT=29989 TEST_HOST_BIND=<LAN address> TEST_HOST_RES=1280x1024
scripts/iphone-check.sh host
bash journal/2026-12-28-T157-iphone-rig-calls/phone.sh setup
bash journal/2026-12-28-T157-iphone-rig-calls/phone.sh connect
bash journal/2026-12-28-T157-iphone-rig-calls/phone.sh keys
bash journal/2026-12-28-T157-iphone-rig-calls/phone.sh chord
bash journal/2026-12-28-T157-iphone-rig-calls/phone.sh pointer
bash journal/2026-12-28-T157-iphone-rig-calls/phone.sh connect
bash journal/2026-12-28-T157-iphone-rig-calls/phone.sh home
bash journal/2026-12-28-T157-iphone-rig-calls/phone.sh connect
bash journal/2026-12-28-T157-iphone-rig-calls/phone.sh home-keyboard
bash journal/2026-12-28-T157-iphone-rig-calls/phone.sh connect
bash journal/2026-12-28-T157-iphone-rig-calls/phone.sh home-quick
bash journal/2026-12-28-T157-iphone-rig-calls/phone.sh unlock
```

`connect` starts a fresh Stream, not zoomed and with the Soft keyboard hidden: run it before each swipe step.
Pictures go to `target/iphone-check/t157/`. Always end with `unlock`, which gives the phone's lock back. For the Home
swipe, after the first swipe activeAppInfo should say com.ryha.lumen, and after two quick ones com.apple.springboard.
Until B118 is fixed, the first swipe fails.
