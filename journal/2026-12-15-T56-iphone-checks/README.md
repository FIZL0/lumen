# T56: run the iPhone group of docs/checks.md on the iPhone 15 Pro rig

## 2026-12-15, first try

- `scripts/iphone-tool.sh` exited 69: "the iPhone 15 (00008130-0018450C3661001C) isn't on USB, or isn't trusted".
- `lsusb` lists no Apple device, and `ios list` cannot reach usbmuxd. So the phone is not plugged in.
- Nothing run on the phone yet. Parked with `agent-runner wait-for iphone15`; the task goes on once the phone is back.

## 2026-12-16, on the phone

The branch was 99 commits behind main (F55's new Host list, F56, F57, B25, B26 and more landed meanwhile), so main
was merged into task/T56 first and the app built from that. Driven by hand with the script's own helpers: the
script can now be sourced (`. scripts/iphone-check.sh`) for tap, shot, ocr and wait_word, with the lock held by the
session. Multi-finger touches went through WebDriverAgent's W3C actions (two or three pointers), turning through
WebDriverAgent's orientation endpoint, and the Host's input from Sunshine's debug log.

Results (Test host: Sunshine 2026.1210 nightly, software H.264, no uinput):

- Discovery on the LAN (F14): passed. The Host list showed two Hosts on the same LAN ("Local network") on a fresh
  install. They are the person's own; nothing was paired or streamed with them.
- Pairing sheet and Host list (F55): the grouped list, the Add a computer sheet (+) and the pairing sheet show and
  work by hand. `scripts/iphone-check.sh phone` failed on two things in the script, both fixed: the PIN floor (the
  digits are 102 px high in their new boxes, under the old 150 px floor) and the Address read (tesseract read 78 as
  73 at the field's middle; it reads right at the text's middle). A full run of the fixed step is still to come.
- Follow device held upright (B25): passed. The wide desktop is upright and fitted, with black bars above and below.
- Extra-keys row (F33): passed. Host got: typed text as US key presses; Esc 0x1B; Tab 0x09; Ctrl+c (LCtrl down,
  C with modifier 0x02, up); Alt+x (LAlt, 0x04); Super+e (LWin, 0x08); the four arrows. Arrows and the Super key
  carry 0x10, Sunshine's extended-key flag, which lumen sets on purpose.
- Keyboard toolbar after a system hide (B8): an iPhone has no swipe-down hide. A swipe on the keyboard is
  QuickPath swipe-typing: it typed "the" (with the latched Ctrl on the t). Going Home and back, iOS shows the
  keyboard again by itself with Ctrl still latched, which is consistent. Hiding with the toolbar's keyboard button
  while Ctrl was latched, then one tap on the handle: the keyboard is back and Ctrl is not latched. Passed.
- Phone keyboard (F42): passed. A three-finger tap opens the Soft keyboard (and a second one closes it); the handle
  drags along the right edge and snaps to the left edge when dropped there; the ⋯ panel sits above the keyboard.
- Edge menu (F43): passed. A swipe in from the left edge opens it, the Stats row runs and closes it, and a tap
  beside it closes it. iOS has no system back swipe, so that part is Android's only.
- Settings (F44): Settings open from the gear on the Host list and scroll through every group. There is no Settings
  screen during a Stream, by design. Portrait during a Stream (⋯ panel and Edge menu): the action runs but
  nothing visibly changes: held upright with a Sunshine Host, Portrait toggles Follow device to Off, and since B25 both
  look the same. Finding, to file.
- Turning the phone (T40, F11): passed. During a Stream the picture follows to landscape, upright and fitted; the
  Host list in landscape fits the screen.
- One-time PIN form (F46): the form opens from the pairing sheet ("Nobody there? Use Apollo's one-time PIN"), both
  fields take the Soft keyboard (the passphrase masked), and the sheet moves above the keyboard. Against Sunshine,
  which has no one-time PIN, it waits for ever ("Pairing with the one-time PIN…"); the full pairing needs Apollo.
- Touch modes (F49, F53): Trackpad: tap is a left click, a still long press presses the left button at 500 ms,
  two fingers scroll, a two-finger tap is a right click. A long press then a drag in one gesture sent pointer moves
  but no button press, even with a 1.5 s hold; a still long press in the same session did press it, so the rig's
  synthetic press-then-drag may be the cause (not decided). Direct touch: tap = click at the finger, 0.9 s hold =
  right click, a drag holds the left button, two fingers scroll. Touch passthrough against this Sunshine (no touch
  device in the container) fell back to Direct touch, as F53 expects; passthrough's own touch packets need a Host
  that takes touch.
- Sound (B12): iOS's audio daemon logged Lumen's audio session starting to play when the Stream started and still
  playing 30 s later. Not heard: the Test host's sink is silent, and nobody listened.
- AV1 (F36): not possible here: this Sunshine's software encoder has no AV1 (`av1_mode = 2` logged "Encoder
  [software] does not support AV1 on this system"). The config was put back.
- Clipboard (F12): needs Apollo; Sunshine has no clipboard.
- Home indicator (F57): the rig's synthetic swipe up from the bottom edge went straight to the app switcher, and
  screenshots do not show the home indicator, so the deferral and the fade need a real finger and eyes.
- Discovery over Tailscale with Wi-Fi off (F22), and Wi-Fi to mobile data during a Stream (T67): the phone has no
  mobile service (the status bar shows SOS only), so there is no mobile data to move to.
- B11 (typed words on a Linux Host with working input): the Test host has no input device, so needs a Host with
  input.

Other findings:

- After pairing, the Test host shows twice: under My computers (paired) and under Found nearby ("Added by address",
  with Pair). Both rows came from typed addresses during the session.
- The pairing sheet tells the person to open `https://localhost:47990`, but this Host's base port is 57989, so its
  web page is on 57990.
- When the Test host restarted, lumen started the Stream again by itself (good), but said "This computer was too
  busy and the Host dropped the Stream", which blames the phone for a Host restart.

The phone's lock passed to another project's task (T194) after the `phone` step's exit freed it, so the run
paused with `agent-runner wait-for iphone15`.

## 2026-12-16, later

- Resumed in another worktree. The phone was held by F592 at once, so waited again.
- Resumed once more and took the lock. `iphone-check.sh all` failed at its first step: the Mac (`ssh mba`) timed
  out. The app built at 12:03 today from this branch (no app change since) was copied from the other worktree.
  The host step started the Test host but failed its probe, which runs from the Mac. In the meantime the phone's lock
  went to T198, so the `phone` step could not run.
- Filed B27 (paired Host also under Found nearby), B28 (web page port), B29 ("too busy" after a Host restart),
  B30 (Portrait does nothing visible) and R32 (long press then drag under the rig).
- docs/checks.md: passed lines moved to Already covered. The lines still open say why. Clipboard, Touch
  passthrough's packets and the one-time PIN pairing went to the Apollo group. docs/iphone.md: the handle tap, and
  how to source the script.

## 2026-12-16, last try

- The phone was free again, but WebDriverAgent would not launch, twice ("LaunchAppWithStdIo: failed to get PID:
  could not get pid from response"). That is a fault in iFizBox's rig, not in lumen, and the Mac was still offline.
  So the fixed `phone` step never ran end to end. Filed T69 to run it once the rig works. Test host stopped.

## Not verified

- `scripts/iphone-check.sh all` end to end with T56's fixes: the Mac was offline and WebDriverAgent would not
  launch. Each fix was checked by hand on the phone (T69).

- Hearing the Host's sound on the phone (B12): nobody listened, and the Test host's sound is silent.
- AV1 decoding (F36): no Host here encodes AV1.
- Clipboard sync (F12) and the one-time PIN pairing itself (F46): need Apollo.
- Touch passthrough's touch packets (F49): need a Host that takes touch.
- Long press then drag in one gesture in Trackpad mode: the rig's synthetic gesture got no button press.
- Home indicator fade and the deferred first swipe (F57): need a real finger and eyes.
- Tailscale over mobile data (F22) and Wi-Fi to mobile data (T67): the phone has no mobile service.
- B11's typed words on screen: needs a Linux Host with working input.
- Pinch to zoom (F56): needs a person, as docs/checks.md already says.
