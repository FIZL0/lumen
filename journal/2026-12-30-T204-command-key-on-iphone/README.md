# T204: Cmd+C and Cmd+V with Command key sends on Ctrl, on the iPhone 15 Pro

## Result

Passed on the iPhone 15 Pro, 2026-12-30. With Command key sends on Ctrl, Cmd+C reached the Test host as the same four
packets as Ctrl+C, and Cmd+V as Ctrl down, V down, V up, Ctrl up. With Command key sends on Super (the default), neither
Cmd+C nor Cmd+V sent a packet.

## What was run

- The released 0.7.0 IPA from the GitHub release, re-signed for the test iPhone as com.ryha.lumen
  (`scripts/iphone-check.sh sign`): version 0.7.0, build 21. `Lumen.ipa` sha256
  ef615b6f79cc303952ac657ddfc67d8fa519e51e95f0a292c1794f3107a965c2.
- `scripts/iphone-check.sh phone` passed with 0.7.0: install, pairing, changing picture, 69 pointer moves, 2 button
  events, typed text right.
- The chords, with `chords.sh` in this folder: POST `/wda/element/0/keyboardInput` in the session, with
  `{"keys":[{"key":"c","modifierFlags":16}]}`. Element 0 is the app in front; 16 is Command and 4 is Ctrl. Shift (2) and
  Option (8) were not tried.
- The Test host at 1280x1024 on the LAN address, with debug logging. The packets were read from its log.

## Key packets

- Command key sends on Super (default): c = C down, C up. Ctrl+C = Ctrl down, C down, C up, Ctrl up (keyCodes 80A2,
  8043; modifiers 02 on the C). Cmd+C = no packets. Cmd+V = no packets.
- Command key sends on Ctrl (set in Settings > Input; kept after lumen was terminated and relaunched): Cmd+C = the same
  four packets as Ctrl+C. Cmd+V = Ctrl down, V down, V up, Ctrl up (8056). Ctrl+C unchanged. A plain c afterwards had no
  modifier, so nothing stuck.
- The iPhone's own clipboard was not set for this check. So "Cmd+V sent nothing" under Super does not contradict F91's
  Simulator result, which typed the clipboard.
- The Test host has no input device, so nothing was copied or pasted on its screen. The packets are the proof.

## What went wrong

- The phone was busy twice: veil-T6, then veil-F10 held its lock, and this session waited for it each time.
- While it waited, another task in the same worktree folder replaced `target/iphone-check/Lumen.ipa` and
  `Lumen-signed.ipa` with B156's build (`b156-after.ipa`). The sha256 showed it. The release was downloaded and signed
  again before the install.

## Rerun

1. `export IPHONE_ME=<task id> TEST_HOST_BIND=<LAN address> TEST_HOST_RES=1280x1024`
2. `gh release download v0.7.0 -p lumen-ios.ipa -O target/iphone-check/Lumen.ipa --clobber`, and check its sha256
   against the one above. Then `scripts/iphone-check.sh sign`, then `scripts/iphone-check.sh host`.
3. `journal/2026-12-28-T157-iphone-rig-calls/phone.sh setup`, then `connect`.
4. `bash chords.sh LABEL` in this folder.
5. For Ctrl: tap Command key sends in Settings > Input and set it to Ctrl, then connect again and run step 4.
6. `phone.sh unlock` gives the phone's lock back, and `scripts/test-host/down.sh` removes the Test host.

Picture: `settings-ctrl.png` in this folder, the Settings > Input setting with Command key sends on Ctrl.

## Left

Command key sends is back on Super, the phone's lock is given back, and the Test host is removed. The phone keeps the
0.7.0 app, paired with the removed Test host.

## Not verified

- A physical keyboard pressed by hand. The keys were injected by WebDriverAgent, through iOS.
- An iPad.
- A visible copy and paste between Host apps.
- A real Mac.
